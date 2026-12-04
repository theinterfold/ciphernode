// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! The playground's world. Each operator runs the production `Node` inside the production `Engine`
//! on a memory store. Everything between them is in flight: gossip, job results, signatures,
//! transactions, the chain's logs and the nodes' timers, each due at a virtual time. The clock moves
//! only when the next thing in flight is delivered, one at a time.
//!
//! Around each node the world does what the node's runtime does: it asks the node to classify an
//! announcement before journaling it, stops work the node no longer owes, and after a restart lets
//! the chain reader catch up before it runs the effects the outbox still holds.

mod report;

pub use report::{Body, Event};

use crate::{
    contracts::{Contracts, RELEASE_DELAY},
    settings::{Network, Setup, Span, Terms, Timing},
    view::{self, e3_number, Label, Names},
};
use alloy_primitives::{Address, B256, U256};
use e3_engine::{EffectKey, Engine, MemoryStore, Pending, Store};
use e3_protocol::{
    dkg::DkgWork,
    node::{
        BlobFetch, ChainEvent, ChainFact, Classified, Effect, Eligibility, FetchFailed, Fetched,
        Input, Job, JobDone, LogPosition, Node, Scope, Stage, Submission, Work, WorkResult,
    },
    testing::{address, e3, sign},
    BlobRef, E3Id, Machine, UnixSecs,
};
use e3_sim::{Jobs, MockJobs};
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use report::{EffectView, FactView, RestartView, StepView, TxView};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A run stops after this many deliveries, whatever it waits for.
pub const MAX_RUN: usize = 20_000;
/// The registry's chain.
const CHAIN_ID: u64 = 1;

/// Where an item waits in flight: its due time, its priority within that second, its number.
type Slot = (UnixSecs, u8, u64);

/// What the user moved to the front.
const EXPEDITED: u8 = 0;
/// A result the runtime applies at once, as it does a signature.
const AT_ONCE: u8 = 1;
const NORMAL: u8 = 2;

#[derive(Clone, Debug)]
struct Item {
    id: u64,
    sent: UnixSecs,
    /// The event whose step sent it.
    cause: Option<u64>,
    what: What,
}

#[derive(Clone, Debug)]
enum What {
    /// An input for operator `to`'s node.
    Input {
        to: usize,
        input: Box<Input>,
        answers: Option<Answer>,
        flight: Flight,
    },
    /// The node's timer, at the machine's next deadline.
    Tick { to: usize },
    /// The chain reader has read every confirmed log once since the node started.
    CaughtUp { to: usize },
    /// A call the contracts execute when it lands.
    Tx { from: Party, call: Box<Call> },
}

/// The effect an input answers, and what its life depends on.
#[derive(Clone, Copy, Debug)]
struct Answer {
    key: EffectKey,
    e3: E3Id,
    scope: Scope,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flight {
    Chain,
    Gossip,
    Job,
    Signature,
    Blobs {
        attempt: u32,
    },
    Ciphertext,
    Eligibility,
    /// The operator's own setting, such as draining.
    Setting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Party {
    Operator(usize),
    Requester,
    Randomness,
    Governance,
    Registry,
}

#[derive(Clone, Debug)]
enum Call {
    Operator(Submission),
    Request {
        e3: E3Id,
        terms: Terms,
    },
    Seed {
        e3: E3Id,
    },
    Ciphertext {
        e3: E3Id,
        blob: BlobRef,
    },
    Release {
        e3: E3Id,
    },
    /// The bonding registry changes an operator's standing.
    Registry {
        operator: u64,
        fact: ChainFact,
    },
}

impl Call {
    fn e3(&self) -> Option<E3Id> {
        match self {
            Call::Operator(submission) => Some(submission.e3),
            Call::Request { e3, .. }
            | Call::Seed { e3 }
            | Call::Ciphertext { e3, .. }
            | Call::Release { e3 } => Some(*e3),
            Call::Registry { .. } => None,
        }
    }
}

pub struct Operator {
    pub number: u64,
    pub address: Address,
    store: MemoryStore,
    /// None while the node is down.
    engine: Option<Engine<Node, MemoryStore>>,
    pub lag: UnixSecs,
    pub stalled: bool,
    pub faulty: bool,
    /// Submissions a stalled writer holds: they stay in the outbox.
    held: Vec<(EffectKey, Submission)>,
    /// Effects recovered at the last start, which wait for the reader's first catch-up.
    recovering: Option<Vec<Pending<Effect>>>,
    /// The node as it stopped, to compare with what a start rebuilds.
    stopped_as: Option<Node>,
    tick: Option<Slot>,
    /// The due time of the last chain read sent, so the node reads the log in order.
    reads_until: UnixSecs,
    /// Every input the engine journaled, with its time, from the first.
    journal: Vec<(UnixSecs, Input)>,
    /// The E3s this node held at some point.
    held_e3s: BTreeSet<E3Id>,
}

impl Operator {
    fn node(&self) -> Option<&Node> {
        self.engine.as_ref().map(Engine::machine)
    }
}

/// What a run waits for.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Until {
    Steps {
        count: usize,
    },
    /// The contracts take the E3 to this stage.
    Stage {
        e3: u64,
        stage: String,
    },
    /// No operator holds the E3 any more.
    Ended {
        e3: u64,
    },
    /// The clock reaches this time.
    Time {
        at: UnixSecs,
    },
    /// A call that lands with a fact.
    Fact,
    /// A step whose input has this name, and this kind when one is given: `announced Ready`.
    Step {
        input: String,
        #[serde(default)]
        source: Option<String>,
    },
    /// Nothing is in flight.
    Idle,
}

#[derive(Debug, Serialize)]
pub struct Ran {
    pub steps: usize,
    pub reached: bool,
}

pub struct World {
    run: u64,
    setup: Setup,
    network: Network,
    timing: Timing,
    now: UnixSecs,
    rng: ChaCha8Rng,
    names: Names,
    operators: Vec<Operator>,
    contracts: Contracts,
    queue: BTreeMap<Slot, Item>,
    items: u64,
    events: Vec<Event>,
    jobs: MockJobs,
    /// Mock jobs whose shares fail their C2a proof, for each dealer that cheats.
    cheats: BTreeMap<Address, MockJobs>,
    /// The chain's confirmed log.
    log: Vec<ChainEvent>,
    /// The bytes the availability layer serves.
    available: BTreeMap<B256, BlobRef>,
    /// Each step's operator and place in its journal, by event.
    steps: BTreeMap<u64, (usize, usize)>,
    requested: u64,
    /// Gossip the network lost in the step being applied: the lane, the message, its E3, and why.
    lost: Vec<(u64, Label, E3Id, &'static str)>,
    /// While the registry is set up at time 0.
    setting_up: bool,
}

fn key_name(key: EffectKey) -> String {
    format!("{}.{}", key.seq, key.index)
}

/// The E3 an input is about, if any.
fn input_e3(input: &Input) -> Option<E3Id> {
    match input {
        Input::Chain(event) => fact_e3(&event.fact),
        Input::Announced(message) | Input::Peer(message) => Some(message.e3),
        Input::FetchFailed(failed) => Some(failed.e3),
        Input::Job(done) => Some(done.e3),
        Input::Signed(signed) => Some(signed.e3),
        Input::Fetched(fetched) => Some(fetched.e3),
        Input::Eligibility(answer) => Some(answer.e3),
        Input::Tick | Input::Drain(_) => None,
    }
}

pub fn fact_e3(fact: &ChainFact) -> Option<E3Id> {
    match fact {
        ChainFact::E3Requested { e3, .. }
        | ChainFact::SeedReady { e3, .. }
        | ChainFact::CommitteeFinalized { e3, .. }
        | ChainFact::KeyPublished { e3, .. }
        | ChainFact::CiphertextReady { e3, .. }
        | ChainFact::StageChanged { e3, .. }
        | ChainFact::FailureSettled { e3 }
        | ChainFact::DependenciesReleased { e3 }
        | ChainFact::Failed { e3, .. }
        | ChainFact::MemberExpelled { e3, .. } => Some(*e3),
        _ => None,
    }
}

pub fn parse_stage(stage: &str) -> Option<Stage> {
    Some(match stage {
        "Requested" => Stage::Requested,
        "CommitteeFinalized" => Stage::CommitteeFinalized,
        "KeyPublished" => Stage::KeyPublished,
        "CiphertextReady" => Stage::CiphertextReady,
        "Complete" => Stage::Complete,
        "Failed" => Stage::Failed,
        _ => return None,
    })
}

impl World {
    pub fn new(setup: Setup, run: u64) -> Self {
        let operators: Vec<Operator> = (1..=setup.operators)
            .map(|number| {
                let store = MemoryStore::default();
                let genesis = Node::new(address(number));
                let (engine, _) = Engine::open(store.clone(), genesis, setup.snapshot_every)
                    .expect("a fresh memory store opens");
                Operator {
                    number,
                    address: address(number),
                    store,
                    engine: Some(engine),
                    lag: 0,
                    stalled: false,
                    faulty: false,
                    held: Vec::new(),
                    recovering: None,
                    stopped_as: None,
                    tick: None,
                    reads_until: 0,
                    journal: Vec::new(),
                    held_e3s: BTreeSet::new(),
                }
            })
            .collect();
        let names = Names::new(operators.iter().map(|op| (op.address, op.number)));
        let mut world = Self {
            run,
            rng: ChaCha8Rng::seed_from_u64(setup.seed),
            jobs: MockJobs::new(setup.seed),
            network: setup.network.clone(),
            timing: setup.timing,
            setup,
            now: 0,
            names,
            operators,
            contracts: Contracts::default(),
            queue: BTreeMap::new(),
            items: 0,
            events: Vec::new(),
            cheats: BTreeMap::new(),
            log: Vec::new(),
            available: BTreeMap::new(),
            steps: BTreeMap::new(),
            requested: 0,
            lost: Vec::new(),
            setting_up: true,
        };
        world.register();
        while world.next_due() == Some(0) {
            world.step();
        }
        world.setting_up = false;
        world
            .request(world.setup.terms)
            .expect("the setup's terms were checked");
        world
    }

    /// The registry at time 0: a slashing manager and the vote validity, which requests snapshot
    /// for accusations, and each operator active, with ten tickets, its own bond owner, and listed.
    fn register(&mut self) {
        let id = self.next_event();
        let mut facts = vec![
            ChainFact::SlashingManager {
                manager: Address::repeat_byte(0x5a),
            },
            ChainFact::VoteValidity { secs: 3_600 },
        ];
        for operator in self.operators.iter().map(|op| op.address) {
            facts.extend([
                ChainFact::OperatorActive {
                    operator,
                    active: true,
                },
                ChainFact::TicketBalance {
                    operator,
                    balance: U256::from(self.setup.tickets),
                },
                ChainFact::BondOwner {
                    operator,
                    owner: operator,
                },
                ChainFact::OperatorEnabled {
                    operator,
                    enabled: true,
                },
            ]);
        }
        let facts = facts
            .into_iter()
            .map(|fact| self.confirm(fact, Some(id)))
            .collect();
        self.push(Event {
            id,
            at: 0,
            lane: 0,
            e3: None,
            cause: None,
            item: None,
            sent: None,
            setup: true,
            summary: String::new(),
            body: Body::Tx(TxView {
                from: "governance".into(),
                from_lane: None,
                name: "Registry".into(),
                detail: format!(
                    "{} operators, each with {} tickets",
                    self.operators.len(),
                    self.setup.tickets
                ),
                link: None,
                accepted: true,
                reason: None,
                facts,
            }),
        });
    }

    // ---- Reading the world ------------------------------------------------------------------

    pub fn run_id(&self) -> u64 {
        self.run
    }

    pub fn next_due(&self) -> Option<UnixSecs> {
        self.queue.keys().next().map(|(at, _, _)| *at)
    }

    /// The operators whose node still holds `e3`; a node that is down counts by its store.
    pub fn holders(&self, e3: &E3Id) -> Vec<u64> {
        self.operators
            .iter()
            .filter(|op| match op.node() {
                Some(node) => node.e3(e3).is_some(),
                None => op
                    .stopped_as
                    .as_ref()
                    .is_some_and(|node| node.e3(e3).is_some()),
            })
            .map(|op| op.number)
            .collect()
    }

    fn index(&self, number: u64) -> Result<usize, String> {
        self.operators
            .iter()
            .position(|op| op.number == number)
            .ok_or_else(|| format!("there is no operator {number}"))
    }

    // ---- Moving the world -------------------------------------------------------------------

    /// Delivers the next thing in flight. Whether there was one.
    pub fn step(&mut self) -> bool {
        let Some((slot, item)) = self.queue.pop_first() else {
            return false;
        };
        self.now = self.now.max(slot.0);
        match item.what.clone() {
            What::Input {
                to,
                input,
                answers,
                flight,
            } => self.deliver(to, *input, answers, flight, &item),
            What::Tick { to } => {
                self.operators[to].tick = None;
                if self.operators[to].engine.is_some() {
                    self.apply(to, Input::Tick, None, &item, None);
                }
            }
            What::CaughtUp { to } => self.caught_up(to, &item),
            What::Tx { from, call } => self.land(from, *call, &item),
        }
        true
    }

    pub fn run(&mut self, until: &Until) -> Result<Ran, String> {
        let target = match until {
            Until::Stage { e3, stage } => Some((
                *e3,
                parse_stage(stage).ok_or_else(|| format!("no stage {stage}"))?,
            )),
            _ => None,
        };
        let start = self.events.len();
        let mut steps = 0;
        loop {
            let reached = match until {
                Until::Steps { count } => steps >= *count,
                Until::Stage { .. } => {
                    let (e3, stage) = target.expect("parsed above");
                    let request = self.contracts.requests.get(&e3_protocol::testing::e3(e3));
                    request.is_some_and(|r| r.stages.iter().any(|(s, _)| *s == stage))
                }
                Until::Ended { e3 } => {
                    let id = e3_protocol::testing::e3(*e3);
                    let request = self.contracts.requests.get(&id);
                    let over =
                        request.is_some_and(|r| matches!(r.stage, Stage::Complete | Stage::Failed));
                    over && self.holders(&id).is_empty()
                }
                Until::Time { at } => self.next_due().is_none_or(|due| due > *at),
                Until::Fact => self.events[start..]
                    .iter()
                    .any(|event| matches!(&event.body, Body::Tx(tx) if !tx.facts.is_empty())),
                Until::Idle => self.queue.is_empty(),
                Until::Step { input, source } => self.events[start..].iter().any(|event| {
                    let Body::Step(step) = &event.body else {
                        return false;
                    };
                    step.input.name == *input
                        && source
                            .as_ref()
                            .is_none_or(|source| step.input.kind == *source)
                }),
            };
            if reached {
                if let Until::Time { at } = until {
                    self.now = self.now.max(*at);
                }
                return Ok(Ran { steps, reached });
            }
            if steps >= MAX_RUN || !self.step() {
                return Ok(Ran {
                    steps,
                    reached: false,
                });
            }
            steps += 1;
        }
    }

    /// The requester asks for an E3 on `terms`; its transaction lands a second later.
    pub fn request(&mut self, terms: Terms) -> Result<u64, String> {
        terms.check()?;
        self.requested += 1;
        let call = Call::Request {
            e3: e3(self.requested),
            terms,
        };
        let from = Party::Requester;
        self.send(
            self.now + 1,
            NORMAL,
            None,
            What::Tx {
                from,
                call: Box::new(call),
            },
        );
        Ok(self.requested)
    }

    /// The node stops without warning and starts again on its store.
    pub fn crash(&mut self, number: u64) -> Result<(), String> {
        let to = self.index(number)?;
        let engine = self.operators[to]
            .engine
            .take()
            .ok_or_else(|| format!("op {number} is down"))?;
        let before = engine.machine().clone();
        drop(engine);
        let abandoned = self.abandon(to);
        self.start(to, "crash", Some(before), abandoned);
        Ok(())
    }

    pub fn set_online(&mut self, number: u64, online: bool) -> Result<(), String> {
        let to = self.index(number)?;
        let up = self.operators[to].engine.is_some();
        match (up, online) {
            (true, true) => Err(format!("op {number} is up")),
            (false, false) => Err(format!("op {number} is down")),
            (true, false) => {
                let id = self.next_event();
                let engine = self.operators[to].engine.take().expect("up");
                self.operators[to].stopped_as = Some(engine.machine().clone());
                drop(engine);
                let abandoned = self.abandon(to);
                self.operators[to].recovering = None;
                self.push(Event {
                    id,
                    at: self.now,
                    lane: number,
                    e3: None,
                    cause: None,
                    item: None,
                    sent: None,
                    setup: false,
                    summary: String::new(),
                    body: Body::Offline { abandoned },
                });
                Ok(())
            }
            (false, true) => {
                let before = self.operators[to].stopped_as.take();
                self.start(to, "back online", before, Vec::new());
                Ok(())
            }
        }
    }

    pub fn set_stalled(&mut self, number: u64, stalled: bool) -> Result<(), String> {
        let to = self.index(number)?;
        self.operators[to].stalled = stalled;
        let text = match stalled {
            true => format!("op {number}'s chain writer stalls: its calls stay in the outbox"),
            false => {
                let held = std::mem::take(&mut self.operators[to].held);
                let count = held.len();
                for (key, submission) in held {
                    self.acknowledge(to, key);
                    let from = Party::Operator(to);
                    let call = Call::Operator(submission);
                    let at = self.now + self.draw(self.timing.inclusion);
                    self.send(
                        at,
                        NORMAL,
                        None,
                        What::Tx {
                            from,
                            call: Box::new(call),
                        },
                    );
                }
                format!("op {number}'s chain writer runs again: it sends {count} held calls")
            }
        };
        self.note(number, text);
        Ok(())
    }

    pub fn set_faulty(&mut self, number: u64, faulty: bool) -> Result<(), String> {
        let to = self.index(number)?;
        self.operators[to].faulty = faulty;
        let text = match faulty {
            true => {
                format!("op {number} cheats: the shares it deals next carry a C2a proof that fails")
            }
            false => format!("op {number} deals honestly again"),
        };
        self.note(number, text);
        Ok(())
    }

    pub fn set_lag(&mut self, number: u64, lag: UnixSecs) -> Result<(), String> {
        let to = self.index(number)?;
        if lag > 86_400 {
            return Err("a chain lag is at most a day".into());
        }
        self.operators[to].lag = lag;
        self.note(
            number,
            format!("op {number} now reads each log {lag} s after its block"),
        );
        Ok(())
    }

    pub fn set_network(&mut self, network: Network) -> Result<(), String> {
        network.check(self.operators.len() as u64)?;
        self.network = network;
        Ok(())
    }

    pub fn set_timing(&mut self, timing: Timing) -> Result<(), String> {
        timing.check()?;
        self.timing = timing;
        Ok(())
    }

    /// The operator's drain setting, which its node takes as an input at once.
    pub fn set_draining(&mut self, number: u64, draining: bool) -> Result<(), String> {
        let to = self.index(number)?;
        if self.operators[to].engine.is_none() {
            return Err(format!("op {number} is down"));
        }
        let what = What::Input {
            to,
            input: Box::new(Input::Drain(draining)),
            answers: None,
            flight: Flight::Setting,
        };
        self.send(self.now, AT_ONCE, None, what);
        Ok(())
    }

    /// The bonding registry changes the operator's ticket balance or activity; every node reads
    /// the change from the chain.
    pub fn set_registry(
        &mut self,
        number: u64,
        tickets: Option<u64>,
        active: Option<bool>,
    ) -> Result<(), String> {
        let to = self.index(number)?;
        let operator = self.operators[to].address;
        if tickets.is_some_and(|tickets| tickets > 1_000) {
            return Err("an operator holds at most 1,000 tickets".into());
        }
        let facts = tickets
            .map(|balance| ChainFact::TicketBalance {
                operator,
                balance: U256::from(balance),
            })
            .into_iter()
            .chain(active.map(|active| ChainFact::OperatorActive { operator, active }));
        for fact in facts.collect::<Vec<_>>() {
            let at = self.now + self.draw(self.timing.inclusion);
            let call = Call::Registry {
                operator: number,
                fact,
            };
            self.send(
                at,
                NORMAL,
                None,
                What::Tx {
                    from: Party::Registry,
                    call: Box::new(call),
                },
            );
        }
        Ok(())
    }

    /// Acts on one item in flight.
    pub fn act(&mut self, id: u64, action: &str, secs: UnixSecs) -> Result<(), String> {
        let slot = *self
            .queue
            .iter()
            .find(|(_, item)| item.id == id)
            .ok_or("that item has already landed")?
            .0;
        let view = self.flight(&slot, &self.queue[&slot]);
        if !view.actions.contains(&action) {
            return Err(format!(
                "{action} does not apply to a {} in flight",
                view.kind
            ));
        }
        let mut item = self.queue.remove(&slot).expect("found above");
        match action {
            "drop" => {
                let reason = format!("you dropped this {} in flight", view.kind);
                let lane = view.lane;
                let input = Label {
                    kind: view.kind,
                    name: view.name,
                    from: view.from,
                    detail: view.detail,
                    link: None,
                };
                let id = self.next_event();
                self.push(Event {
                    id,
                    at: self.now,
                    lane,
                    e3: view.e3,
                    cause: item.cause,
                    item: Some(item.id),
                    sent: Some(item.sent),
                    setup: false,
                    summary: String::new(),
                    body: Body::Lost { input, reason },
                });
            }
            "fail" => {
                let What::Input {
                    input,
                    flight: Flight::Blobs { attempt },
                    ..
                } = &item.what
                else {
                    unreachable!("only a blob fetch fails");
                };
                let Input::Peer(message) = input.as_ref() else {
                    unreachable!("a blob fetch brings a peer's message");
                };
                let failed = Input::FetchFailed(FetchFailed {
                    e3: message.e3,
                    sender: message.sender,
                    kind: message.body.kind(),
                    id: message.id(),
                    attempt: *attempt,
                });
                if let What::Input { input, .. } = &mut item.what {
                    **input = failed;
                }
                self.queue.insert(slot, item);
            }
            "delay" => {
                if !(1..=86_400).contains(&secs) {
                    self.queue.insert(slot, item);
                    return Err("a delay is 1 s to a day".into());
                }
                let later = (slot.0 + secs, slot.1, slot.2);
                if let What::Tick { to } = item.what {
                    self.operators[to].tick = Some(later);
                }
                self.queue.insert(later, item);
            }
            "duplicate" => {
                self.items += 1;
                let copy = Item {
                    id: self.items,
                    ..item.clone()
                };
                self.queue.insert((slot.0, slot.1, copy.id), copy);
                self.queue.insert(slot, item);
            }
            "expedite" => {
                self.queue.insert((self.now, EXPEDITED, slot.2), item);
            }
            _ => return Err(format!("no action {action}")),
        }
        Ok(())
    }

    // ---- Inside a delivery ------------------------------------------------------------------

    fn next_event(&self) -> u64 {
        self.events.len() as u64 + 1
    }

    fn push(&mut self, mut event: Event) {
        debug_assert_eq!(event.id, self.next_event());
        if event.summary.is_empty() {
            event.summary = self.summarize(&event);
        }
        self.events.push(event);
    }

    fn note(&mut self, lane: u64, text: String) {
        let id = self.next_event();
        self.push(Event {
            id,
            at: self.now,
            lane,
            e3: None,
            cause: None,
            item: None,
            sent: None,
            setup: false,
            summary: String::new(),
            body: Body::Note { text },
        });
    }

    fn send(&mut self, at: UnixSecs, priority: u8, cause: Option<u64>, what: What) -> u64 {
        self.send_at(at, priority, cause, what).2
    }

    fn send_at(&mut self, at: UnixSecs, priority: u8, cause: Option<u64>, what: What) -> Slot {
        self.items += 1;
        let id = self.items;
        let item = Item {
            id,
            sent: self.now,
            cause,
            what,
        };
        let slot = (at.max(self.now), priority, id);
        self.queue.insert(slot, item);
        slot
    }

    fn draw(&mut self, span: Span) -> UnixSecs {
        span.draw(&mut self.rng)
    }

    /// Whether gossip can pass between two operators: not across the network's split.
    fn linked(&self, a: usize, b: usize) -> bool {
        let cut = |op: usize| self.network.link(self.operators[op].number).cut;
        cut(a) == cut(b)
    }

    fn acknowledge(&mut self, to: usize, key: EffectKey) {
        if let Some(engine) = self.operators[to].engine.as_mut() {
            engine
                .acknowledge(key)
                .expect("a memory store acknowledges");
        }
    }

    fn deliver(
        &mut self,
        to: usize,
        input: Input,
        answers: Option<Answer>,
        flight: Flight,
        item: &Item,
    ) {
        if self.operators[to].engine.is_none() {
            // The reader reads the log again after a start, and the outbox runs again what an
            // answer would have ended. A gossip message is lost.
            if flight == Flight::Gossip {
                let id = self.next_event();
                let lane = self.operators[to].number;
                self.push(Event {
                    id,
                    at: self.now,
                    lane,
                    e3: input_e3(&input).as_ref().map(e3_number),
                    cause: item.cause,
                    item: Some(item.id),
                    sent: Some(item.sent),
                    setup: false,
                    summary: String::new(),
                    body: Body::Lost {
                        input: view::input(&input, &self.names),
                        reason: format!("op {lane} was down"),
                    },
                });
            }
            return;
        }
        // A peer that is down, or across the network's split, serves no blobs.
        let unreachable = |message: &e3_protocol::node::PeerMessage| {
            self.operators
                .iter()
                .position(|op| op.address == message.sender)
                .is_some_and(|from| self.operators[from].engine.is_none() || !self.linked(from, to))
        };
        let input = match (flight, input) {
            (Flight::Blobs { attempt }, Input::Peer(message)) if unreachable(&message) => {
                Input::FetchFailed(FetchFailed {
                    e3: message.e3,
                    sender: message.sender,
                    kind: message.body.kind(),
                    id: message.id(),
                    attempt,
                })
            }
            (_, input) => input,
        };
        let mut admission = None;
        if let Input::Announced(message) = &input {
            let node = self.operators[to].node().expect("up");
            match node.classify(self.now, message) {
                verdict @ (Classified::Drop | Classified::Full) => {
                    let id = self.next_event();
                    self.push(Event {
                        id,
                        at: self.now,
                        lane: self.operators[to].number,
                        e3: Some(e3_number(&message.e3)),
                        cause: item.cause,
                        item: Some(item.id),
                        sent: Some(item.sent),
                        setup: self.setting_up,
                        summary: String::new(),
                        body: Body::Refused {
                            input: view::input(&input, &self.names),
                            verdict: format!("{verdict:?}"),
                        },
                    });
                    return;
                }
                verdict => admission = Some(format!("{verdict:?}")),
            }
        }
        self.apply(to, input, answers, item, admission);
    }

    /// One engine step of operator `to`, and the effects it asks for.
    fn apply(
        &mut self,
        to: usize,
        input: Input,
        answers: Option<Answer>,
        item: &Item,
        admission: Option<String>,
    ) {
        let id = self.next_event();
        let now = self.now;
        let label = view::input(&input, &self.names);
        let e3 = input_e3(&input);
        let operator = &mut self.operators[to];
        let engine = operator.engine.take().expect("a running node");
        // Every step first applies the deadlines that have passed; a tick applies only those.
        let mut probe = engine.machine().clone();
        let passed = probe.step(now, Input::Tick);
        let before = e3.and_then(|e3| view::phase(engine.machine(), &e3));
        let stepped = match answers {
            Some(answer) => engine.answer(now, input.clone(), answer.key),
            None => engine.apply(now, input.clone()),
        };
        let (engine, pending) = stepped.expect("a memory store commits");
        let split = match pending
            .iter()
            .map(|p| &p.effect)
            .take(passed.len())
            .eq(&passed)
        {
            true => passed.len(),
            false => 0,
        };
        debug_assert_eq!(
            split,
            passed.len(),
            "a step's first effects are its deadlines'"
        );
        let asked: Vec<Effect> = pending.iter().map(|p| p.effect.clone()).collect();
        let outside = matches!(
            &input,
            Input::Chain(ChainEvent {
                fact: ChainFact::CommitteeFinalized { members, .. },
                ..
            }) if !members.contains(&operator.address)
        );
        let mut story = view::step_story(
            operator.number,
            &input,
            admission.as_deref(),
            &asked[..split],
            &asked[split..],
            &self.names,
        );
        operator.engine = Some(engine);
        operator.journal.push((now, input));
        let seq = operator.journal.len() as u64;
        let node = operator.node().expect("up");
        let held: Vec<E3Id> = node.held().copied().collect();
        operator.held_e3s.extend(held);
        let e3 = e3.or_else(|| pending.first().map(|p| p.effect.e3()));
        self.steps.insert(id, (to, seq as usize - 1));
        let mut views: Vec<EffectView> = pending
            .into_iter()
            .map(|Pending { key, effect }| self.dispatch(to, key, effect, Some(id)))
            .collect();
        let effects = views.split_off(split);
        let stopped = self.stop_ended(to);
        self.schedule_tick(to, matches!(item.what, What::Tick { .. }));
        let operator = &self.operators[to];
        let lane = operator.number;
        let after = e3.and_then(|e3| view::phase(operator.node().expect("up"), &e3));
        // A step with no effects can still move the node on, or end its part in the E3.
        const QUIET: &str = " Nothing follows from it yet.";
        let quiet = story.ends_with(QUIET);
        let left = before.is_some() && after.is_none();
        if left || (quiet && before != after) {
            if quiet {
                story.truncate(story.len() - QUIET.len());
            }
            match (&after, left, outside) {
                (_, true, true) => {
                    story.push_str(" It is not on the committee, so it lets the E3 go.")
                }
                (_, true, false) => story.push_str(" It lets the E3 go."),
                (Some(after), false, _) => story.push_str(&format!(" It moves on: {after}.")),
                (None, false, _) => {}
            }
        }
        let stored = operator.store.read().expect("a memory store reads");
        let step = StepView {
            seq,
            input: label,
            answers: answers.map(|answer| key_name(answer.key)),
            admission,
            deadlines: views,
            effects,
            stopped,
            snapshot: stored.snapshot.as_ref().is_some_and(|(at, _)| *at == seq),
            since_snapshot: stored.journal.len(),
            outbox: self.outbox(operator),
            before,
            after,
        };
        self.push(Event {
            id,
            at: now,
            lane,
            e3: e3.as_ref().map(e3_number),
            cause: item.cause,
            item: Some(item.id),
            sent: Some(item.sent),
            setup: self.setting_up,
            summary: story,
            body: Body::Step(Box::new(step)),
        });
        self.report_losses(id);
    }

    /// A row for each gossip message the network lost in the step `cause`, in its peer's lane.
    fn report_losses(&mut self, cause: u64) {
        for (lane, input, e3, reason) in std::mem::take(&mut self.lost) {
            let id = self.next_event();
            self.push(Event {
                id,
                at: self.now,
                lane,
                e3: Some(e3_number(&e3)),
                cause: Some(cause),
                item: None,
                sent: Some(self.now),
                setup: self.setting_up,
                summary: String::new(),
                body: Body::Lost {
                    input,
                    reason: reason.into(),
                },
            });
        }
    }

    /// Carries out one effect, as the runtime's adapters would.
    fn dispatch(
        &mut self,
        to: usize,
        key: EffectKey,
        effect: Effect,
        cause: Option<u64>,
    ) -> EffectView {
        let mut view = EffectView {
            key: key_name(key),
            label: view::effect(&effect, &self.names),
            items: Vec::new(),
            lost: Vec::new(),
            status: "sent",
        };
        let answer = Some(Answer {
            key,
            e3: effect.e3(),
            scope: effect.scope(),
        });
        let now = self.now;
        match effect {
            Effect::Run(job) => {
                let result = self.work(to, &job);
                let input = Input::Job(JobDone { e3: job.e3, result });
                let span = match job.work.proves() {
                    true => self.timing.proving,
                    false => self.timing.checking,
                };
                let at = now + self.draw(span);
                let flight = Flight::Job;
                let what = What::Input {
                    to,
                    input: Box::new(input),
                    answers: answer,
                    flight,
                };
                view.items.push(self.send(at, NORMAL, cause, what));
            }
            Effect::Sign(signing) => {
                let input = sign(self.operators[to].number, &signing);
                let flight = Flight::Signature;
                let what = What::Input {
                    to,
                    input: Box::new(input),
                    answers: answer,
                    flight,
                };
                view.items.push(self.send(now, AT_ONCE, cause, what));
            }
            Effect::Gossip(message) => {
                self.acknowledge(to, key);
                view.status = "done";
                let announced = Input::Announced(message.clone());
                let label = view::input(&announced, &self.names);
                let from = self.network.link(self.operators[to].number);
                for peer in 0..self.operators.len() {
                    // The network hands a share only to its recipient.
                    if peer == to || !message.is_for(self.operators[peer].address) {
                        continue;
                    }
                    let lane = self.operators[peer].number;
                    if !self.linked(to, peer) {
                        view.lost.push(lane);
                        self.lost
                            .push((lane, label.clone(), message.e3, "the network is split"));
                        continue;
                    }
                    // Each end's link can lose it as well as the network.
                    let link = self.network.link(lane);
                    let kept = (1.0 - self.network.drop) * (1.0 - from.drop) * (1.0 - link.drop);
                    if self.rng.random_bool(1.0 - kept) {
                        view.lost.push(lane);
                        self.lost
                            .push((lane, label.clone(), message.e3, "the network lost it"));
                        continue;
                    }
                    let copies = 1 + u32::from(self.rng.random_bool(self.network.duplicate));
                    for _ in 0..copies {
                        let latency = self.draw(self.network.latency);
                        let at = now + latency + from.latency + link.latency;
                        let what = What::Input {
                            to: peer,
                            input: Box::new(Input::Announced(message.clone())),
                            answers: None,
                            flight: Flight::Gossip,
                        };
                        view.items.push(self.send(at, NORMAL, cause, what));
                    }
                }
            }
            Effect::Submit(submission) => {
                if self.operators[to].stalled {
                    self.operators[to].held.push((key, submission));
                    view.status = "held";
                } else {
                    self.acknowledge(to, key);
                    view.status = "done";
                    let at = now + self.draw(self.timing.inclusion);
                    let from = Party::Operator(to);
                    let call = Call::Operator(submission);
                    view.items.push(self.send(
                        at,
                        NORMAL,
                        cause,
                        What::Tx {
                            from,
                            call: Box::new(call),
                        },
                    ));
                }
            }
            Effect::Fetch(fetch) => match self.available.get(&fetch.data.hash).copied() {
                Some(blob) => {
                    let input = Input::Fetched(Fetched { e3: fetch.e3, blob });
                    let at = now + self.draw(self.timing.fetching);
                    let what = What::Input {
                        to,
                        input: Box::new(input),
                        answers: answer,
                        flight: Flight::Ciphertext,
                    };
                    view.items.push(self.send(at, NORMAL, cause, what));
                }
                None => view.status = "held",
            },
            Effect::FetchBlobs(BlobFetch { message, attempt }) => {
                let at = now + self.draw(self.timing.fetching);
                let what = What::Input {
                    to,
                    input: Box::new(Input::Peer(message)),
                    answers: answer,
                    flight: Flight::Blobs { attempt },
                };
                view.items.push(self.send(at, NORMAL, cause, what));
            }
            Effect::ReadEligibility(read) => {
                let eligible = Some(read.operators.into_iter().collect());
                let input = Input::Eligibility(Eligibility {
                    e3: read.e3,
                    eligible,
                });
                let at = now + self.draw(self.timing.fetching);
                let what = What::Input {
                    to,
                    input: Box::new(input),
                    answers: answer,
                    flight: Flight::Eligibility,
                };
                view.items.push(self.send(at, NORMAL, cause, what));
            }
            Effect::Note(_) => {
                self.acknowledge(to, key);
                view.status = "done";
            }
        }
        view
    }

    /// Mock work; a cheating dealer's shares carry a C2a proof that fails its check.
    fn work(&mut self, to: usize, job: &Job) -> WorkResult {
        if let Work::Dkg(DkgWork::MakeShares { dealer, .. }) = &job.work {
            if self.operators[to].faulty {
                let seed = self.setup.seed ^ 0xfa;
                let cheat = self
                    .cheats
                    .entry(*dealer)
                    .or_insert_with(|| MockJobs::with_faulty(seed, *dealer));
                return cheat.run(to, job);
            }
        }
        self.jobs.run(to, job)
    }

    /// Stops the work the node no longer owes, as the runtime does after each step: what is in
    /// flight for it is called off, and its outbox entry ends.
    fn stop_ended(&mut self, to: usize) -> Vec<String> {
        let Some(node) = self.operators[to].node() else {
            return Vec::new();
        };
        let ended: Vec<(Slot, EffectKey)> = self
            .queue
            .iter()
            .filter_map(|(slot, item)| match &item.what {
                What::Input {
                    to: target,
                    answers: Some(answer),
                    ..
                } if *target == to && !node.owes(&answer.e3, answer.scope) => {
                    Some((*slot, answer.key))
                }
                _ => None,
            })
            .collect();
        let held: Vec<EffectKey> = self.operators[to]
            .held
            .iter()
            .filter(|(_, submission)| {
                let effect = Effect::Submit(submission.clone());
                !node.owes(&submission.e3, effect.scope())
            })
            .map(|(key, _)| *key)
            .collect();
        let mut stopped = Vec::new();
        for (slot, key) in ended {
            self.queue.remove(&slot);
            self.acknowledge(to, key);
            stopped.push(key_name(key));
        }
        for key in held {
            self.operators[to].held.retain(|(held, _)| *held != key);
            self.acknowledge(to, key);
            stopped.push(key_name(key));
        }
        stopped
    }

    /// The node's timer, set to the machine's next deadline.
    fn schedule_tick(&mut self, to: usize, ticked: bool) {
        if let Some(slot) = self.operators[to].tick.take() {
            self.queue.remove(&slot);
        }
        let Some(at) = self.operators[to].node().and_then(Machine::next_deadline) else {
            return;
        };
        // A deadline the tick just passed comes back a second later, not at once.
        let at = match ticked && at <= self.now {
            true => self.now + 1,
            false => at,
        };
        let slot = self.send_at(at, NORMAL, None, What::Tick { to });
        self.operators[to].tick = Some(slot);
    }

    /// What dies with the node's process: results in flight for it, its timer, a catch-up it
    /// waited for, and the calls its writer held. Their effects stay in the outbox.
    fn abandon(&mut self, to: usize) -> Vec<String> {
        let mut abandoned = Vec::new();
        let names = &self.names;
        self.queue.retain(|_, item| match &item.what {
            What::Input {
                to: target,
                input,
                answers: Some(answer),
                ..
            } if *target == to => {
                let label = view::input(input, names);
                abandoned.push(format!(
                    "{} {} ({})",
                    label.kind,
                    label.name,
                    key_name(answer.key)
                ));
                false
            }
            What::Tick { to: target } | What::CaughtUp { to: target } => *target != to,
            _ => true,
        });
        let operator = &mut self.operators[to];
        operator.tick = None;
        for (key, submission) in std::mem::take(&mut operator.held) {
            let (name, _, _) = view::transaction(&submission.transaction, names);
            abandoned.push(format!("held call {name} ({})", key_name(key)));
        }
        abandoned
    }

    /// The node starts on its store: the engine replays the journal after the snapshot, the
    /// reader reads again from the last log the machine applied, and the recovered effects wait
    /// for that catch-up.
    fn start(
        &mut self,
        to: usize,
        why: &'static str,
        before: Option<Node>,
        abandoned: Vec<String>,
    ) {
        let id = self.next_event();
        let stored = self.operators[to]
            .store
            .read()
            .expect("a memory store reads");
        let snapshot = stored.snapshot.as_ref().map(|(seq, _)| *seq);
        let replayed = stored.journal.len();
        let genesis = Node::new(self.operators[to].address);
        let store = self.operators[to].store.clone();
        let (engine, pending) =
            Engine::open(store, genesis, self.setup.snapshot_every).expect("the store reopens");
        let matches = before.as_ref().map(|node| node == engine.machine());
        self.operators[to].engine = Some(engine);
        self.operators[to].stopped_as = None;
        self.operators[to].recovering = Some(pending);
        let operator = &self.operators[to];
        let pending = operator
            .recovering
            .as_ref()
            .expect("set above")
            .iter()
            .map(|p| self.outbox_entry(operator, p.key, &p.effect))
            .collect();
        let catch_up = self.catch_up(to, Some(id));
        self.send(self.now, NORMAL, Some(id), What::CaughtUp { to });
        self.schedule_tick(to, false);
        self.push(Event {
            id,
            at: self.now,
            lane: self.operators[to].number,
            e3: None,
            cause: None,
            item: None,
            sent: None,
            setup: false,
            summary: String::new(),
            body: Body::Restart(RestartView {
                why,
                snapshot,
                replayed,
                matches,
                pending,
                abandoned,
                catch_up,
            }),
        });
    }

    /// Sends the node every confirmed log after the last one it applied, in order; those older
    /// than its lag at once. Returns how many it reads at once.
    fn catch_up(&mut self, to: usize, cause: Option<u64>) -> usize {
        let applied = self.operators[to]
            .node()
            .and_then(|node| node.applied(CHAIN_ID));
        self.queue.retain(|_, item| {
            !matches!(item.what, What::Input { to: target, flight: Flight::Chain, .. } if target == to)
        });
        self.operators[to].reads_until = self.now;
        let lag = self.operators[to].lag;
        let unread: Vec<ChainEvent> = self
            .log
            .iter()
            .filter(|event| applied.is_none_or(|last| event.at > last))
            .cloned()
            .collect();
        let mut now = 0;
        for event in unread {
            let visible = event.time + lag;
            now += usize::from(visible <= self.now);
            self.read(to, event, visible, cause);
        }
        now
    }

    fn read(&mut self, to: usize, event: ChainEvent, visible: UnixSecs, cause: Option<u64>) -> u64 {
        let at = visible.max(self.now).max(self.operators[to].reads_until);
        self.operators[to].reads_until = at;
        let what = What::Input {
            to,
            input: Box::new(Input::Chain(event)),
            answers: None,
            flight: Flight::Chain,
        };
        self.send(at, NORMAL, cause, what)
    }

    fn caught_up(&mut self, to: usize, item: &Item) {
        let Some(recovered) = self.operators[to].recovering.take() else {
            return;
        };
        let id = self.next_event();
        let node = self.operators[to].node().expect("a recovering node runs");
        let (owed, over): (Vec<_>, Vec<_>) = recovered
            .into_iter()
            .partition(|p| node.owes(&p.effect.e3(), p.effect.scope()));
        let over = over
            .into_iter()
            .map(|Pending { key, effect }| {
                self.acknowledge(to, key);
                EffectView {
                    key: key_name(key),
                    label: view::effect(&effect, &self.names),
                    items: Vec::new(),
                    lost: Vec::new(),
                    status: "done",
                }
            })
            .collect();
        let owed = owed
            .into_iter()
            .map(|Pending { key, effect }| self.dispatch(to, key, effect, Some(id)))
            .collect();
        self.push(Event {
            id,
            at: self.now,
            lane: self.operators[to].number,
            e3: None,
            cause: item.cause,
            item: Some(item.id),
            sent: Some(item.sent),
            setup: false,
            summary: String::new(),
            body: Body::CaughtUp { owed, over },
        });
        self.report_losses(id);
    }

    /// A call lands: the contracts execute it, and log what it changed.
    fn land(&mut self, from: Party, call: Call, item: &Item) {
        let id = self.next_event();
        let now = self.now;
        let e3 = call.e3();
        let (name, detail) = self.call_label(&call);
        let title = self.call_title(from, &call);
        let (link, outcome) = match call {
            Call::Operator(submission) => {
                let Party::Operator(index) = from else {
                    unreachable!("operators send operator calls");
                };
                let sender = self.operators[index].address;
                let (_, _, link) = view::transaction(&submission.transaction, &self.names);
                let outcome =
                    self.contracts
                        .execute(sender, submission.e3, &submission.transaction, now);
                (link, outcome)
            }
            Call::Request { e3, terms } => {
                let fact = self.contracts.request(e3, terms, now);
                let from = Party::Randomness;
                let call = Call::Seed { e3 };
                self.send(
                    now + terms.seed,
                    NORMAL,
                    Some(id),
                    What::Tx {
                        from,
                        call: Box::new(call),
                    },
                );
                (None, Ok(vec![fact]))
            }
            Call::Seed { e3 } => {
                let offset = U256::from(e3_number(&e3) - 1);
                let seed = U256::from(self.setup.seed) + offset;
                (None, self.contracts.seed(e3, seed).map(|fact| vec![fact]))
            }
            Call::Ciphertext { e3, blob } => {
                let outcome = self.contracts.ciphertext(e3, blob, now);
                (None, outcome.map(|fact| vec![fact]))
            }
            Call::Release { e3 } => (None, self.contracts.release(e3).map(|fact| vec![fact])),
            Call::Registry { fact, .. } => (None, Ok(vec![fact])),
        };
        let (accepted, reason, facts) = match outcome {
            Ok(facts) => (true, None, facts),
            Err(reason) => (false, Some(reason), Vec::new()),
        };
        let logged: Vec<String> = facts
            .iter()
            .map(|fact| view::fact_phrase(fact, &self.names))
            .collect();
        let summary = match (reason, logged.is_empty()) {
            (Some(reason), _) => format!("{title} landed, and the contracts refused it: {reason}."),
            (None, true) => {
                format!("{title} landed. The contracts took it, and logged nothing the nodes read.")
            }
            (None, false) => format!(
                "{title} landed. The contracts logged {}.",
                view::list(&logged)
            ),
        };
        let mut views = Vec::new();
        for fact in facts {
            self.follow(&fact, id);
            views.push(self.confirm(fact, Some(id)));
        }
        let from_lane = match from {
            Party::Operator(index) => Some(self.operators[index].number),
            _ => None,
        };
        self.push(Event {
            id,
            at: now,
            lane: 0,
            e3: e3.as_ref().map(e3_number),
            cause: item.cause,
            item: Some(item.id),
            sent: Some(item.sent),
            setup: false,
            summary,
            body: Body::Tx(TxView {
                from: self.party_name(from),
                from_lane,
                name,
                detail,
                link,
                accepted,
                reason,
                facts: views,
            }),
        });
    }

    /// What others do after a fact: the requester computes once the key is out, and governance
    /// releases a settled failure.
    fn follow(&mut self, fact: &ChainFact, cause: u64) {
        match fact {
            ChainFact::KeyPublished { e3, .. } => {
                let request = &self.contracts.requests[e3];
                let (params, compute) = (request.params, request.compute());
                let public_key = request.key.as_ref().expect("published").blob;
                let Some(compute) = compute else {
                    return;
                };
                let blob = self.jobs.ciphertext(*e3, &params, public_key);
                self.available.insert(blob.hash, blob);
                let call = Call::Ciphertext { e3: *e3, blob };
                let from = Party::Requester;
                self.send(
                    self.now + compute,
                    NORMAL,
                    Some(cause),
                    What::Tx {
                        from,
                        call: Box::new(call),
                    },
                );
            }
            ChainFact::FailureSettled { e3 } => {
                let call = Call::Release { e3: *e3 };
                let from = Party::Governance;
                let at = self.now + RELEASE_DELAY;
                self.send(
                    at,
                    NORMAL,
                    Some(cause),
                    What::Tx {
                        from,
                        call: Box::new(call),
                    },
                );
            }
            _ => {}
        }
    }

    /// The chain confirms `fact` in the block of now; each operator reads it after its lag.
    fn confirm(&mut self, fact: ChainFact, cause: Option<u64>) -> FactView {
        let block = self.now;
        let log_index = self
            .log
            .iter()
            .rev()
            .take_while(|event| event.at.block == block)
            .count() as u64;
        let event = ChainEvent {
            at: LogPosition {
                chain_id: CHAIN_ID,
                block,
                log_index,
            },
            time: block,
            fact,
        };
        let (name, detail, link) = view::fact(&event.fact, &self.names);
        let phrase = view::fact_phrase(&event.fact, &self.names);
        let items = (0..self.operators.len())
            .map(|to| {
                let visible = block + self.operators[to].lag;
                self.read(to, event.clone(), visible, cause)
            })
            .collect();
        self.log.push(event);
        FactView {
            name,
            detail,
            phrase,
            link,
            items,
        }
    }
}

/// What the tests read of a world.
#[cfg(test)]
impl World {
    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn stage(&self, e3: u64) -> Option<Stage> {
        self.contracts
            .requests
            .get(&e3_protocol::testing::e3(e3))
            .map(|request| request.stage)
    }

    pub fn committee(&self, e3: u64) -> Option<Vec<u64>> {
        let request = self.contracts.requests.get(&e3_protocol::testing::e3(e3))?;
        let committee = request.committee.as_ref()?;
        Some(
            committee
                .iter()
                .filter_map(|a| self.names.number(a))
                .collect(),
        )
    }

    pub fn key_publisher(&self, e3: u64) -> Option<u64> {
        let request = self.contracts.requests.get(&e3_protocol::testing::e3(e3))?;
        self.names.number(&request.key.as_ref()?.by)
    }

    pub fn roster(&self, e3: u64) -> Vec<u64> {
        let Some(request) = self.contracts.requests.get(&e3_protocol::testing::e3(e3)) else {
            return Vec::new();
        };
        let roster = request.key.iter().flat_map(|key| &key.roster);
        roster.filter_map(|a| self.names.number(a)).collect()
    }

    pub fn tickets(&self, e3: u64) -> Vec<u64> {
        let Some(request) = self.contracts.requests.get(&e3_protocol::testing::e3(e3)) else {
            return Vec::new();
        };
        let tickets = request.tickets.keys();
        tickets.filter_map(|a| self.names.number(a)).collect()
    }

    /// When the E3 reached `stage` on chain.
    pub fn reached(&self, e3: u64, stage: &str) -> Option<UnixSecs> {
        let stage = parse_stage(stage)?;
        let request = self.contracts.requests.get(&e3_protocol::testing::e3(e3))?;
        let reached = request.stages.iter().find(|(at, _)| *at == stage);
        reached.map(|(_, time)| *time)
    }

    pub fn expelled(&self, e3: u64) -> Vec<u64> {
        let Some(request) = self.contracts.requests.get(&e3_protocol::testing::e3(e3)) else {
            return Vec::new();
        };
        request
            .expelled
            .iter()
            .filter_map(|a| self.names.number(a))
            .collect()
    }
}
