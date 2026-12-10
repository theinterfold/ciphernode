// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! What the browser sees of the world: one event for each row it draws, the state of each lane
//! and of the chain, and what is in flight.

use super::{input_e3, key_name, Call, Flight, Item, Operator, Party, Slot, What, World};
use crate::{
    settings::{Network, Setup, Terms, Timing},
    view::{self, e3_number, Fact, Label, Link, Part, Told},
};
use alloy_primitives::Address;
use e3_engine::{EffectKey, Store};
use e3_protocol::{
    node::{ChainFact, Effect, Input, LogPosition, Node, Stage, Transaction},
    Machine, UnixSecs,
};
use serde::Serialize;

/// One thing that happened, as the browser draws it: a row in one lane.
#[derive(Clone, Debug, Serialize)]
pub struct Event {
    pub id: u64,
    pub at: UnixSecs,
    /// 0 is the chain; n is operator n.
    pub lane: u64,
    pub e3: Option<u64>,
    /// The event whose step sent what this one delivers.
    pub cause: Option<u64>,
    /// The item in flight this event delivered.
    pub item: Option<u64>,
    /// The Gossip entry in the sender's outbox, including for copies and losses at send time.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gossip_key: Option<String>,
    pub sent: Option<UnixSecs>,
    /// Part of the registry's setup at time 0.
    pub setup: bool,
    /// The step of the protocol it belongs to, if it belongs to one.
    pub part: Option<Part>,
    /// What happened, after the lane's name: "sent its shares to op 3 and op 1".
    pub did: String,
    /// The same in a few full sentences.
    pub summary: String,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    /// The node applied an input: one engine step.
    Step(Box<StepView>),
    /// The node's admission dropped an announcement before the journal.
    Refused {
        input: Label,
        verdict: String,
    },
    /// A message that reached no running node.
    Lost {
        input: Label,
        reason: String,
    },
    /// A call reached the contracts.
    Tx(TxView),
    Restart(RestartView),
    /// The reader caught up after a start: the outbox's recovered effects run or end.
    CaughtUp {
        owed: Vec<EffectView>,
        over: Vec<EffectView>,
    },
    Offline {
        abandoned: Vec<String>,
    },
    Note {
        text: String,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct StepView {
    /// The step's number in the node's journal.
    pub seq: u64,
    pub input: Label,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub proofs: Vec<view::ProofOutput>,
    /// Two readers of the same confirmed log have the same position, even after a restart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log: Option<LogPosition>,
    /// Progress and changes of aggregator for the E3 on the row.
    #[serde(flatten)]
    pub change: view::Change,
    /// Other E3s whose state changed in the same journal entry.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_e3s: Vec<view::OtherE3>,
    /// The outbox entry this input answers, which ends in the same commit.
    pub answers: Option<String>,
    /// What admission decided, for an announcement.
    pub admission: Option<String>,
    /// The effects of the deadlines that had passed, which every step applies first.
    pub deadlines: Vec<EffectView>,
    /// The effects of the input itself.
    pub effects: Vec<EffectView>,
    /// Outbox entries the node no longer owes after this step, which the runtime stops.
    pub stopped: Vec<String>,
    pub snapshot: bool,
    /// Journal entries after the latest snapshot.
    pub since_snapshot: usize,
    pub outbox: Vec<OutboxEntry>,
}

#[derive(Clone, Debug, Serialize)]
pub struct EffectView {
    pub key: String,
    pub e3: u64,
    #[serde(flatten)]
    pub label: Label,
    /// The items in flight it sent.
    pub items: Vec<u64>,
    /// The operators a gossip message did not reach.
    pub lost: Vec<u64>,
    /// `sent`: something is in flight for it; `done`: it finished at once; `held`: it waits in
    /// the outbox.
    pub status: &'static str,
    pub repeated: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct OutboxEntry {
    pub key: String,
    pub e3: u64,
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
    /// What the node asked for, in plain words.
    pub words: String,
    /// `running`, `held` by a stalled writer, or `recovered` and waiting for the catch-up.
    pub state: &'static str,
}

#[derive(Clone, Debug, Serialize)]
pub struct TxView {
    pub from: String,
    /// The operator that sent it, if one did.
    pub from_lane: Option<u64>,
    pub name: String,
    pub detail: String,
    pub link: Option<Link>,
    pub accepted: bool,
    pub reason: Option<&'static str>,
    /// The call that landed, and the contract's copy of its E3 at that instant.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) call: Option<Box<Call>>,
    pub before_stage: Option<Stage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<Box<crate::contracts::Request>>,
    pub facts: Vec<FactView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FactView {
    /// The position stays the same when a recovering reader queues a new delivery.
    pub log: LogPosition,
    pub value: ChainFact,
    pub name: String,
    pub detail: String,
    /// What the fact says, as the object of "logged".
    pub phrase: String,
    pub link: Option<Link>,
    /// The reads it sent, one per operator.
    pub items: Vec<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct RestartView {
    pub why: &'static str,
    /// The step the snapshot was taken after.
    pub snapshot: Option<u64>,
    /// Journal entries replayed after it.
    pub replayed: usize,
    /// Whether the rebuilt state equals the state the node stopped in.
    pub matches: Option<bool>,
    pub pending: Vec<OutboxEntry>,
    /// Results in flight that died with the process; the outbox runs their effects again.
    pub abandoned: Vec<String>,
    /// Chain logs the reader reads again now.
    pub catch_up: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlightView {
    pub id: u64,
    pub due: UnixSecs,
    pub sent: UnixSecs,
    /// Where it goes: 0 is the chain.
    pub lane: u64,
    /// Where it comes from, if from a lane.
    pub from: Option<u64>,
    /// The sender or local service that supplies this delivery.
    pub source: String,
    /// The input variant this item carries, e.g. Peer or FetchFailed from the blob fetcher.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gossip_key: Option<String>,
    /// A delivery that the current network or process cannot take.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unavailable: Option<&'static str>,
    pub cause: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log: Option<LogPosition>,
    pub kind: &'static str,
    pub name: String,
    pub detail: String,
    /// What is on its way, in plain words.
    pub words: String,
    pub e3: Option<u64>,
    pub actions: Vec<&'static str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OperatorView {
    pub number: u64,
    pub address: String,
    pub short: String,
    pub up: bool,
    pub recovering: bool,
    pub stalled: bool,
    pub faulty: bool,
    /// The node takes no new E3.
    pub draining: bool,
    /// Its ticket balance and activity in the registry.
    pub tickets: u64,
    pub active: bool,
    pub lag: UnixSecs,
    pub steps: usize,
    pub snapshot: Option<u64>,
    pub since_snapshot: usize,
    pub outbox: Vec<OutboxEntry>,
    pub next_deadline: Option<UnixSecs>,
    pub e3s: Vec<OperatorE3>,
}

#[derive(Clone, Debug, Serialize)]
pub struct OperatorE3 {
    pub e3: u64,
    /// Where the node is, as a place on its card's track.
    pub progress: Option<view::Progress>,
    /// It held the E3, and has let it go.
    pub ended: bool,
    pub party: Option<usize>,
    pub roster: bool,
    pub expelled: bool,
    pub ticket: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RequestView {
    pub e3: u64,
    pub size: String,
    pub n: usize,
    pub h: usize,
    pub t: usize,
    pub requested_at: UnixSecs,
    pub stage: String,
    pub stages: Vec<(String, UnixSecs)>,
    pub deadline: UnixSecs,
    pub committee: Vec<u64>,
    pub roster: Vec<u64>,
    pub expelled: Vec<u64>,
    pub tickets: Vec<u64>,
    pub key_by: Option<u64>,
    pub plaintext_by: Option<u64>,
    pub failed: Option<String>,
    pub failure_words: Option<&'static str>,
    pub settled: bool,
    pub released: bool,
    /// What the request fixed for its windows and its computation.
    pub terms: Terms,
    /// Operators that still hold the E3.
    pub holders: Vec<u64>,
    /// Every node has let the E3 go, for good, as `Until::Ended` waits for.
    pub ended: bool,
    /// Whether a run to the next chain fact still has a possible target.
    pub can_log_fact: bool,
}

#[derive(Serialize)]
pub struct State<'a> {
    pub run: u64,
    pub now: UnixSecs,
    pub next: Option<UnixSecs>,
    pub cursor: u64,
    pub setup: &'a Setup,
    pub network: Network,
    pub timing: Timing,
    pub operators: Vec<OperatorView>,
    pub chain: Vec<RequestView>,
    pub flights: Vec<FlightView>,
    pub events: &'a [Event],
}

#[derive(Serialize)]
pub struct Inspection<'a> {
    pub operator: u64,
    pub seq: u64,
    pub e3: Option<u64>,
    /// Chain stage in this node's copy of the E3, at this entry.
    pub stage: Option<Stage>,
    /// The actual journal input and its effects in machine order (deadlines first).
    pub input: &'a Input,
    pub effects: Vec<Effect>,
    /// What the node holds after the step, as short facts in plain words: for the selected E3, or
    /// for the node itself when the step has none. A fact the step changed says what it was.
    pub facts: Vec<Fact>,
    /// Facts present just before the step that no longer belong to the state after it.
    pub removed: Vec<Fact>,
    /// The node's whole state for the E3 after the step, as `Debug` prints it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub state: String,
}

impl World {
    pub(crate) fn next_flight(&self) -> Option<FlightView> {
        self.queue
            .first_key_value()
            .map(|(slot, item)| self.flight(slot, item))
    }

    pub fn state(&self, since: u64) -> State<'_> {
        let since = usize::try_from(since).unwrap_or(usize::MAX);
        State {
            run: self.run,
            now: self.now,
            next: self.next_due(),
            cursor: self.events.len() as u64,
            setup: &self.setup,
            network: self.network.clone(),
            timing: self.timing,
            operators: self
                .operators
                .iter()
                .map(|op| self.operator_view(op))
                .collect(),
            chain: self.request_views(),
            flights: self
                .queue
                .iter()
                .map(|(slot, item)| self.flight(slot, item))
                .collect(),
            events: self.events.get(since..).unwrap_or_default(),
        }
    }

    /// The node's state for the E3 of an event, rebuilt from its journal up to that step.
    pub fn inspect(&self, event: u64) -> Option<Inspection<'_>> {
        self.inspect_step(event, None, true)
    }

    /// The card uses only the facts. Formatting a big committee's raw state can wait until asked.
    pub(crate) fn inspect_step(
        &self,
        event: u64,
        selected: Option<u64>,
        raw: bool,
    ) -> Option<Inspection<'_>> {
        let (to, index) = *self.steps.get(&event)?;
        let row = &self.events[event as usize - 1];
        let Body::Step(step) = &row.body else {
            return None;
        };
        let e3 = match selected {
            None => row.e3,
            Some(id) if Some(id) == row.e3 || step.other_e3s.iter().any(|other| other.e3 == id) => {
                Some(id)
            }
            Some(_) => return None,
        };
        let operator = &self.operators[to];
        let mut node = Node::new(operator.address);
        for (now, input) in &operator.journal[..index] {
            node.step(*now, input.clone());
        }
        let id = e3.map(e3_protocol::testing::e3);
        let facts = |node: &Node| view::facts(node, id.as_ref(), operator.address, &self.names);
        let before = facts(&node);
        let (now, input) = &operator.journal[index];
        let effects = node.step(*now, input.clone());
        let after = facts(&node);
        let state = if raw {
            let printed = match id {
                Some(id) => match node.e3(&id) {
                    Some(state) => format!("{state:#?}"),
                    None => format!("The node holds no state for E3 {}.", e3_number(&id)),
                },
                None => format!("{node:#?}"),
            };
            self.names.readable(&printed)
        } else {
            String::new()
        };
        let (facts, removed) = view::changed(before, after);
        Some(Inspection {
            operator: operator.number,
            seq: index as u64 + 1,
            e3,
            stage: id.and_then(|id| node.e3(&id).map(|state| state.stage)),
            input,
            effects,
            facts,
            removed,
            state,
        })
    }

    pub(super) fn operator_view(&self, op: &Operator) -> OperatorView {
        let stored = op.store.read().expect("a memory store reads");
        let node = op.node().or(op.stopped_as.as_ref());
        let e3s = self
            .contracts
            .requests
            .values()
            .map(|request| {
                // A node that is down stays where it stopped.
                let progress = node.and_then(|node| view::progress(node, &request.e3));
                let party = request
                    .committee
                    .as_ref()
                    .and_then(|members| members.iter().position(|m| *m == op.address));
                OperatorE3 {
                    e3: e3_number(&request.e3),
                    ended: op.held_e3s.contains(&request.e3)
                        && node.is_some_and(|node| node.e3(&request.e3).is_none()),
                    progress,
                    party,
                    roster: request
                        .key
                        .as_ref()
                        .is_some_and(|key| key.roster.contains(&op.address)),
                    expelled: request.expelled.contains(&op.address),
                    ticket: request.tickets.contains_key(&op.address),
                }
            })
            .collect();
        OperatorView {
            number: op.number,
            address: format!("{}", op.address),
            short: view::short(&op.address),
            up: op.engine.is_some(),
            recovering: op.recovering.is_some(),
            stalled: op.stalled,
            faulty: op.faulty,
            draining: node.is_some_and(Node::draining),
            tickets: op.tickets,
            active: op.active,
            lag: op.lag,
            steps: op.journal.len(),
            snapshot: stored.snapshot.as_ref().map(|(seq, _)| *seq),
            since_snapshot: stored.journal.len(),
            outbox: self.outbox(op),
            next_deadline: op.node().and_then(Machine::next_deadline),
            e3s,
        }
    }

    pub(super) fn outbox(&self, op: &Operator) -> Vec<OutboxEntry> {
        let stored = op.store.read().expect("a memory store reads");
        stored
            .outbox
            .iter()
            .filter_map(|(key, bytes)| {
                let effect: Effect = bincode::deserialize(bytes).ok()?;
                Some(self.outbox_entry(op, *key, &effect))
            })
            .collect()
    }

    pub(super) fn outbox_entry(
        &self,
        op: &Operator,
        key: EffectKey,
        effect: &Effect,
    ) -> OutboxEntry {
        let label = view::effect(effect, &self.names);
        let state = if op.held.iter().any(|(held, _)| *held == key) {
            "held"
        } else if op
            .recovering
            .as_ref()
            .is_some_and(|pending| pending.iter().any(|p| p.key == key))
        {
            "recovered"
        } else if op.engine.is_none() {
            "stopped"
        } else {
            "running"
        };
        OutboxEntry {
            key: key_name(key),
            e3: e3_number(&effect.e3()),
            kind: label.kind,
            name: label.name,
            detail: label.detail,
            words: label.words,
            state,
        }
    }

    pub(super) fn request_views(&self) -> Vec<RequestView> {
        let numbers = |addresses: &mut dyn Iterator<Item = &Address>| -> Vec<u64> {
            addresses.filter_map(|a| self.names.number(a)).collect()
        };
        self.contracts
            .requests
            .values()
            .map(|request| {
                let values = request.size().values();
                RequestView {
                    e3: e3_number(&request.e3),
                    size: format!("{:?}", request.size()),
                    n: values.n,
                    h: values.h,
                    t: values.threshold,
                    requested_at: request.requested_at,
                    stage: format!("{:?}", request.stage),
                    stages: request
                        .stages
                        .iter()
                        .map(|(stage, at)| (format!("{stage:?}"), *at))
                        .collect(),
                    deadline: request.timeout.0,
                    committee: request
                        .committee
                        .as_ref()
                        .map(|c| numbers(&mut c.iter()))
                        .unwrap_or_default(),
                    roster: request
                        .key
                        .as_ref()
                        .map(|key| numbers(&mut key.roster.iter()))
                        .unwrap_or_default(),
                    expelled: numbers(&mut request.expelled.iter()),
                    tickets: numbers(&mut request.tickets.keys()),
                    key_by: request.key.as_ref().and_then(|k| self.names.number(&k.by)),
                    plaintext_by: request
                        .plaintext
                        .as_ref()
                        .and_then(|p| self.names.number(&p.by)),
                    failed: request.failed.map(|reason| format!("{reason:?}")),
                    failure_words: request.failed.map(view::failure),
                    settled: request.settled,
                    released: request.released,
                    terms: request.terms,
                    holders: self.holders(&request.e3),
                    ended: self.ended(&request.e3),
                    can_log_fact: self.can_log_fact(request),
                }
            })
            .collect()
    }

    pub(super) fn flight(&self, slot: &Slot, item: &Item) -> FlightView {
        let lane_of = |to: &usize| self.operators[*to].number;
        // What every item in flight has, whatever it carries.
        let flight = |lane: u64, kind: &'static str, source: String| FlightView {
            id: item.id,
            due: slot.0,
            sent: item.sent,
            lane,
            from: None,
            source,
            input_kind: None,
            gossip_key: item.gossip_key(),
            unavailable: None,
            cause: item.cause,
            log: None,
            kind,
            name: String::new(),
            detail: String::new(),
            words: String::new(),
            e3: None,
            actions: Vec::new(),
        };
        match &item.what {
            What::Input {
                to,
                input,
                flight: carried,
                ..
            } => {
                let failure = self.unavailable_fetch(*to, *carried, input);
                let arriving = failure.as_ref().unwrap_or(input);
                let label = view::input(arriving, &self.names);
                let unavailable = if self.gossip_loss(*to, *carried, input).is_some() {
                    Some("lost on arrival")
                } else if self.operators[*to].engine.is_none() {
                    Some(if *carried == Flight::Chain {
                        "reader offline"
                    } else {
                        "operator offline"
                    })
                } else {
                    None
                };
                let lane = lane_of(to);
                let (kind, from, source, actions) = match carried {
                    Flight::Chain => ("chain", Some(0), "chain".into(), vec![]),
                    Flight::Gossip(_) => (
                        "gossip",
                        label.from,
                        label
                            .from
                            .map_or_else(|| "peer".into(), |n| format!("op {n}")),
                        vec!["expedite", "delay", "duplicate", "drop"],
                    ),
                    Flight::Job => (
                        "job",
                        Some(lane),
                        "local job runner".into(),
                        vec!["expedite", "delay"],
                    ),
                    Flight::Signature => ("signature", Some(lane), "local signer".into(), vec![]),
                    Flight::Blobs { .. } => {
                        let fetching = matches!(input.as_ref(), Input::Peer(_));
                        let actions = match fetching {
                            true => vec!["expedite", "delay", "fail"],
                            false => vec!["expedite", "delay"],
                        };
                        ("blobs", label.from, "blob fetcher".into(), actions)
                    }
                    Flight::Ciphertext => (
                        "ciphertext",
                        None,
                        "availability layer".into(),
                        vec!["expedite", "delay"],
                    ),
                    Flight::Eligibility => (
                        "eligibility",
                        Some(0),
                        "bonding registry".into(),
                        vec!["expedite", "delay"],
                    ),
                    Flight::Setting => ("setting", Some(lane), "operator setting".into(), vec![]),
                };
                FlightView {
                    from,
                    unavailable,
                    input_kind: Some(label.kind),
                    log: match input.as_ref() {
                        Input::Chain(event) => Some(event.at),
                        _ => None,
                    },
                    name: label.name,
                    detail: label.detail,
                    words: view::flight_noun(arriving, &self.names),
                    e3: input_e3(input).as_ref().map(e3_number),
                    actions,
                    ..flight(lane, kind, source)
                }
            }
            What::Tick { to } => FlightView {
                from: Some(lane_of(to)),
                name: "Tick".into(),
                detail: "the machine's next deadline".into(),
                words: "its timer".into(),
                actions: vec!["delay"],
                ..flight(lane_of(to), "tick", "local timer".into())
            },
            What::CaughtUp { to } => FlightView {
                from: Some(0),
                name: "CaughtUp".into(),
                detail: "the reader has reached the confirmed head it can see".into(),
                words: "its catch-up with the chain".into(),
                actions: vec!["delay"],
                ..flight(lane_of(to), "caught_up", "chain reader".into())
            },
            What::Tx { from, call } => {
                let (name, detail) = self.call_label(call);
                let from_lane = match from {
                    Party::Operator(index) => Some(lane_of(index)),
                    _ => None,
                };
                FlightView {
                    from: from_lane,
                    name,
                    detail: format!("from {}: {detail}", self.party_name(*from)),
                    words: self.call_title(*from, call),
                    e3: call.e3().as_ref().map(e3_number),
                    actions: vec!["expedite", "delay", "drop"],
                    ..flight(0, "tx", self.party_name(*from))
                }
            }
        }
    }

    pub(super) fn party_name(&self, party: Party) -> String {
        match party {
            Party::Operator(index) => format!("op {}", self.operators[index].number),
            Party::Requester => "requester".into(),
            Party::Randomness => "randomness".into(),
            Party::Governance => "governance".into(),
            Party::Registry => "bonding registry".into(),
        }
    }

    /// A call as a thing the chain takes: "op 4's call to choose the committee".
    pub(super) fn call_title(&self, from: Party, call: &Call) -> String {
        match call {
            Call::Operator(submission) => {
                let what = match &submission.transaction {
                    Transaction::SubmitTicket { .. } => "ticket".to_owned(),
                    Transaction::FinalizeCommittee => "call to choose the committee".into(),
                    Transaction::PublishCommittee(_) => "call to publish the committee key".into(),
                    Transaction::PublishPlaintext(_) => "call to publish the plaintext".into(),
                    Transaction::MarkFailed => "call to mark the E3 failed".into(),
                    Transaction::SettleFailure => "call to settle the failure".into(),
                    Transaction::ProposeSlash { accused, .. } => {
                        format!("proposal to slash {}", self.names.name(accused))
                    }
                };
                format!("{}'s {what}", self.party_name(from))
            }
            Call::Request { e3, .. } => format!("the request for E3 {}", e3_number(e3)),
            Call::Seed { e3 } => format!("the randomness for E3 {}", e3_number(e3)),
            Call::Ciphertext { e3, .. } => {
                format!("the requester's ciphertext for E3 {}", e3_number(e3))
            }
            Call::Release { e3 } => format!("governance's call to release E3 {}", e3_number(e3)),
            Call::Registry { operator, .. } => {
                format!("the bonding registry's update of op {operator}")
            }
        }
    }

    /// The step of the protocol a call belongs to.
    pub(super) fn call_part(call: &Call) -> Option<Part> {
        Some(match call {
            Call::Operator(submission) => view::transaction_part(&submission.transaction),
            Call::Request { .. } | Call::Seed { .. } => Part::Selection,
            Call::Ciphertext { .. } => Part::Decryption,
            Call::Release { .. } => Part::End,
            Call::Registry { .. } => return None,
        })
    }

    /// What an event says, for the events whose maker did not write it: the rest of the sentence
    /// that its lane's name starts, and the same in full.
    pub(super) fn tell(&self, event: &Event) -> Told {
        let who = match event.lane {
            0 => "The chain".to_owned(),
            lane => format!("op {lane}"),
        };
        let plural = |count: usize, one: &str, many: &str| match count {
            1 => format!("1 {one}"),
            count => format!("{count} {many}"),
        };
        let said = |did: String| Told {
            story: format!("{who} {did}."),
            did,
        };
        match &event.body {
            Body::Step(_) => said(String::new()),
            Body::Refused { input, verdict } => match verdict.as_str() {
                "Full" => Told {
                    did: format!(
                        "had no room to hold {}: a re-send brings it again",
                        input.words
                    ),
                    story: format!(
                        "{who} had no room to hold {}. Nothing is journaled, and a re-send \
                         brings it again.",
                        input.words
                    ),
                },
                _ => Told {
                    did: format!("dropped {} at admission: it has no use for it", input.words),
                    story: format!(
                        "{who} dropped {} at admission. It has no use for it, so nothing is \
                         journaled.",
                        input.words
                    ),
                },
            },
            Body::Lost { input, reason } => said(format!("never got {}: {reason}", input.words)),
            Body::Tx(tx) => said(format!(
                "lists {}, at time 0: every node reads these {} facts",
                tx.detail,
                tx.facts.len()
            )),
            Body::Restart(restart) => {
                let start = match restart.why {
                    "crash" => "crashed and started again",
                    _ => "came back up",
                };
                let entries = plural(restart.replayed, "journal entry", "journal entries");
                let rebuilt = match (restart.snapshot, restart.replayed) {
                    (Some(seq), 0) => {
                        format!(
                            "loaded the snapshot of step {seq}, with nothing after it to replay"
                        )
                    }
                    (Some(seq), _) => {
                        format!("loaded the snapshot of step {seq}, and replayed the {entries} after it")
                    }
                    (None, _) => format!("replayed its {entries} from the start"),
                };
                let same = match restart.matches {
                    Some(true) => " That gives the same state it stopped in.",
                    Some(false) => " That gives another state than it stopped in.",
                    None => "",
                };
                let held = match restart.pending.len() {
                    0 => "It had asked for nothing that is still unfinished.".to_owned(),
                    count => format!(
                        "It holds the {} until its chain reader has caught up.",
                        plural(count, "unfinished effect", "unfinished effects")
                    ),
                };
                Told {
                    did: format!("{start}: it rebuilt its state"),
                    story: format!("{who} {start}. Its engine {rebuilt}.{same} {held}"),
                }
            }
            Body::CaughtUp { owed, over } => {
                let again = match owed.len() {
                    0 => "had no work to run again".to_owned(),
                    count => format!(
                        "ran again the {} it still owed",
                        plural(count, "effect", "effects")
                    ),
                };
                let ended = match over.len() {
                    0 => String::new(),
                    count => format!(
                        ", and ended the {} it no longer owed",
                        plural(count, "effect", "effects")
                    ),
                };
                Told {
                    did: format!("caught up with the chain and {again}"),
                    story: format!(
                        "{who}'s chain reader caught up to the confirmed head it can see. \
                         The node {again}{ended}."
                    ),
                }
            }
            Body::Offline { abandoned } => Told {
                did: format!(
                    "went down: {} in flight died with its process",
                    plural(abandoned.len(), "result", "results")
                ),
                story: format!(
                    "{who} went down. Its store stays; {} in flight died with the process.",
                    plural(abandoned.len(), "result", "results")
                ),
            },
            Body::Note { text } => said(text.clone()),
        }
    }

    pub(super) fn call_label(&self, call: &Call) -> (String, String) {
        match call {
            Call::Operator(submission) => {
                let (name, detail, _) = view::transaction(&submission.transaction, &self.names);
                (name, detail)
            }
            Call::Request { e3, terms } => (
                "RequestE3".into(),
                format!("E3 {} with a {:?} committee", e3_number(e3), terms.size),
            ),
            Call::Seed { e3 } => (
                "FulfillRandomness".into(),
                format!("the seed of E3 {}", e3_number(e3)),
            ),
            Call::Ciphertext { e3, .. } => (
                "PublishCiphertext".into(),
                format!("the output of E3 {}'s computation", e3_number(e3)),
            ),
            Call::Release { e3 } => (
                "ReleaseDependencies".into(),
                format!("close E3 {} in the slashing manager", e3_number(e3)),
            ),
            Call::Registry { fact, .. } => {
                let (_, detail, _) = view::fact(fact, &self.names);
                ("UpdateRegistry".into(), detail)
            }
        }
    }
}
