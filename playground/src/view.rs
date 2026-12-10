// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! What the browser shows of the protocol's values: a short name, a line of detail and a few plain
//! words for each input, effect and chain fact, with operators by number, the step of the protocol
//! it belongs to, and the book's section about it.

mod facts;
mod proofs;
mod tree;
mod words;

pub use facts::{changed, facts, Fact};
pub use proofs::{proof_outputs, ProofOutput};
pub use tree::Tree;
pub use words::{
    effect_phrase, fact_phrase, failure, flight_noun, input_noun, kind_name, list, proof_name,
    proof_words, sent_again, told, After, Told, Turn,
};

use alloy_primitives::Address;
use e3_protocol::{
    accusation::{AccusationMessage, AccusationWork, AccusationWorkResult, Verdict},
    decryption::{DecryptionWork, DecryptionWorkResult},
    dkg::{DkgFailure, DkgMessage, DkgSignature, DkgWork, DkgWorkResult},
    node::{
        Body, ChainFact, Effect, Input, Kind, Node, Noted, PeerMessage, Purpose, Stage,
        Transaction, Work, WorkResult, E3,
    },
    E3Id,
};
use serde::Serialize;
use std::{collections::BTreeMap, fmt::Debug};

/// A section of the book, which the explorer opens at `#book/{page}/{section}`.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Link {
    pub page: &'static str,
    pub section: &'static str,
    pub title: &'static str,
}

const fn link(page: &'static str, section: &'static str, title: &'static str) -> Option<Link> {
    Some(Link {
        page,
        section,
        title,
    })
}

pub const STEP: Option<Link> = link(
    "02-the-architecture",
    "time-is-an-input",
    "2 · Time is an input",
);
pub const SIGNING: Option<Link> = link(
    "02-the-architecture",
    "a-machine-that-only-decides",
    "2 · A machine that only decides",
);
pub const FETCHING: Option<Link> = link(
    "06-the-network",
    "fetching-the-blobs",
    "6 · Fetching the blobs",
);
const REGISTRY: Option<Link> = link(
    "03-the-protocol",
    "the-nodes-copy-of-the-registry",
    "3 · The node's copy of the registry",
);
const TICKETS: Option<Link> = link(
    "03-the-protocol",
    "from-request-to-ticket",
    "3 · From request to ticket",
);
const FINALIZE: Option<Link> = link(
    "03-the-protocol",
    "after-the-ticket-deadline",
    "3 · After the ticket deadline",
);
const DKG_SHAPE: Option<Link> = link("03-the-protocol", "the-dkg", "3 · The DKG");
const DKG_KEY: Option<Link> = link(
    "03-the-protocol",
    "1-encryption-key",
    "3 · DKG 1 · Encryption key",
);
const DKG_SHARES: Option<Link> = link("03-the-protocol", "2-shares", "3 · DKG 2 · Shares");
const DKG_READY: Option<Link> = link("03-the-protocol", "3-ready", "3 · DKG 3 · Ready");
const DKG_ROSTER: Option<Link> = link("03-the-protocol", "4-the-roster", "3 · DKG 4 · The roster");
const DKG_DECRYPTION_KEY: Option<Link> = link(
    "03-the-protocol",
    "5-the-secret-key-share",
    "3 · DKG 5 · The secret key share",
);
const DKG_KEYSHARE: Option<Link> = link(
    "03-the-protocol",
    "6-share-of-the-public-key",
    "3 · DKG 6 · Share of the public key",
);
const DKG_FOLD: Option<Link> = link("03-the-protocol", "7-node-fold", "3 · DKG 7 · Node fold");
const DKG_COMMITTEE_KEY: Option<Link> = link(
    "03-the-protocol",
    "8-the-committee-key",
    "3 · DKG 8 · The committee key",
);
const DKG_STOPS: Option<Link> = link(
    "03-the-protocol",
    "when-a-dkg-stops-here",
    "3 · When a DKG stops here",
);
const AUTHORITY: Option<Link> = link(
    "03-the-protocol",
    "one-chain-fact-is-the-authority",
    "3 · One chain fact is the authority",
);
const CIPHERTEXT: Option<Link> = link(
    "03-the-protocol",
    "the-ciphertext-is-fetched",
    "3 · The ciphertext is fetched",
);
const DECRYPTION_SHARES: Option<Link> = link(
    "03-the-protocol",
    "any-member-can-aggregate",
    "3 · Any member can aggregate",
);
const AGGREGATION: Option<Link> = link(
    "03-the-protocol",
    "what-the-aggregator-checks",
    "3 · What the aggregator checks",
);
const FAULT: Option<Link> = link(
    "03-the-protocol",
    "what-counts-as-a-fault",
    "3 · What counts as a fault",
);
const ACCUSER: Option<Link> = link("03-the-protocol", "the-accuser", "3 · The accuser");
const VOTERS: Option<Link> = link("03-the-protocol", "the-voters", "3 · The voters");
const QUORUM: Option<Link> = link("03-the-protocol", "quorum", "3 · Quorum");
const EXPULSION: Option<Link> = link("03-the-protocol", "expulsion", "3 · Expulsion");
const FROZE: Option<Link> = link(
    "03-the-protocol",
    "what-the-request-froze",
    "3 · What the request froze",
);
const TURNS: Option<Link> = link(
    "03-the-protocol",
    "duties-and-turns",
    "3 · Duties and turns",
);
const COMPLETES: Option<Link> = link(
    "03-the-protocol",
    "when-the-chain-completes-an-e3",
    "3 · When the chain completes an E3",
);
const FAILS: Option<Link> = link(
    "03-the-protocol",
    "when-the-chain-fails-an-e3",
    "3 · When the chain fails an E3",
);

/// The operators by address, so values read with operator numbers.
pub struct Names {
    numbers: BTreeMap<Address, u64>,
    /// Each address as `Debug` and `Display` print it, and what replaces it.
    replacements: Vec<(String, String)>,
}

impl Names {
    pub fn new(operators: impl IntoIterator<Item = (Address, u64)>) -> Self {
        let numbers: BTreeMap<Address, u64> = operators.into_iter().collect();
        let mut replacements = Vec::new();
        for (address, number) in &numbers {
            let name = format!("op {number}");
            replacements.push((format!("{address}"), name.clone()));
            replacements.push((format!("{address:?}"), name.clone()));
            replacements.push((format!("{address:#x}"), name));
        }
        replacements.sort();
        replacements.dedup();
        Self {
            numbers,
            replacements,
        }
    }

    pub fn number(&self, address: &Address) -> Option<u64> {
        self.numbers.get(address).copied()
    }

    pub fn name(&self, address: &Address) -> String {
        match self.number(address) {
            Some(number) => format!("op {number}"),
            None => short(address),
        }
    }

    pub fn list<'a>(&self, addresses: impl IntoIterator<Item = &'a Address>) -> String {
        let names: Vec<String> = addresses.into_iter().map(|a| self.name(a)).collect();
        names.join(", ")
    }

    /// `text` with every operator's address replaced by its name.
    pub fn readable(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (address, name) in &self.replacements {
            if text.contains(address.as_str()) {
                text = text.replace(address.as_str(), name);
            }
        }
        text
    }
}

pub fn short(address: &Address) -> String {
    let full = format!("{address}");
    format!("{}…{}", &full[..6], &full[full.len() - 4..])
}

/// The name of an enum value's variant, as `Debug` prints it first.
pub fn variant(value: &impl Debug) -> String {
    let printed = format!("{value:?}");
    printed
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .unwrap_or_default()
        .to_owned()
}

pub fn e3_number(e3: &E3Id) -> u64 {
    e3.number.saturating_to()
}

/// What the browser shows of one input, effect or fact.
#[derive(Clone, Debug, Serialize)]
pub struct Label {
    pub kind: &'static str,
    /// Its name in the code.
    pub name: String,
    /// The operator it came from, if one did.
    pub from: Option<u64>,
    pub detail: String,
    /// The same in plain words: an input as a thing ("op 3's shares"), an effect as what the node
    /// did ("started checking op 3's shares").
    pub words: String,
    pub link: Option<Link>,
}

pub fn input(input: &Input, names: &Names) -> Label {
    Label {
        words: input_noun(input, names),
        ..input_label(input, names)
    }
}

fn input_label(input: &Input, names: &Names) -> Label {
    match input {
        Input::Chain(event) => {
            let (name, detail, link) = fact(&event.fact, names);
            Label {
                kind: "chain",
                name,
                from: None,
                detail,
                words: String::new(),
                link,
            }
        }
        Input::Announced(message) => Label {
            kind: "announced",
            from: names.number(&message.sender),
            ..message_label(message, names)
        },
        Input::Peer(message) => Label {
            kind: "peer",
            from: names.number(&message.sender),
            ..message_label(message, names)
        },
        Input::FetchFailed(failed) => Label {
            kind: "fetch_failed",
            name: format!("{:?}", failed.kind),
            from: names.number(&failed.sender),
            detail: format!(
                "the blobs of {}'s message did not come (try {})",
                names.name(&failed.sender),
                failed.attempt + 1
            ),
            words: String::new(),
            link: FETCHING,
        },
        Input::Job(done) => {
            let (name, detail, link) = job_result(&done.result, names);
            Label {
                kind: "job",
                name,
                from: None,
                detail,
                words: String::new(),
                link,
            }
        }
        Input::Signed(signed) => Label {
            kind: "signed",
            name: purpose(&signed.purpose),
            from: None,
            detail: format!(
                "Signatures from the operator key: {}",
                signed.signatures.len()
            ),
            words: String::new(),
            link: SIGNING,
        },
        Input::Fetched(_) => Label {
            kind: "fetched",
            name: "Ciphertext".into(),
            from: None,
            detail: "the ciphertext's bytes are in the blob store".into(),
            words: String::new(),
            link: CIPHERTEXT,
        },
        Input::Tick => Label {
            kind: "tick",
            name: "Tick".into(),
            from: None,
            detail: "the node's timer fired".into(),
            words: String::new(),
            link: STEP,
        },
        Input::Eligibility(answer) => Label {
            kind: "eligibility",
            name: "Eligibility".into(),
            from: None,
            detail: match &answer.eligible {
                Some(eligible) => format!("eligible: {}", names.list(eligible)),
                None => "the read failed".into(),
            },
            words: String::new(),
            link: TICKETS,
        },
        Input::Drain(draining) => Label {
            kind: "drain",
            name: "Drain".into(),
            from: None,
            detail: format!("take new E3s: {}", !draining),
            words: String::new(),
            link: None,
        },
    }
}

fn message_label(message: &PeerMessage, names: &Names) -> Label {
    let kind = message.body.kind();
    let detail = match &message.body {
        Body::Dkg(DkgMessage::Shares(shares)) => format!("for {}", names.name(&shares.recipient)),
        Body::Dkg(DkgMessage::Ready(dealers)) => {
            format!("verified {}", names.list(dealers.iter().map(|d| &d.member)))
        }
        Body::Dkg(DkgMessage::Roster(dealers)) => {
            format!("roster {}", names.list(dealers.iter().map(|d| &d.member)))
        }
        Body::Accusation(AccusationMessage::Accuse {
            accused,
            proof_type,
            ..
        }) => format!(
            "{}'s {} fails",
            names.name(accused),
            proof_name(*proof_type)
        ),
        Body::Accusation(AccusationMessage::Vote(vote)) => {
            format!("{}'s vote", names.name(&vote.vote.voter))
        }
        _ => String::new(),
    };
    Label {
        kind: "message",
        name: format!("{kind:?}"),
        from: names.number(&message.sender),
        detail,
        words: String::new(),
        link: message_link(kind),
    }
}

pub fn message_link(kind: Kind) -> Option<Link> {
    match kind {
        Kind::EncryptionKey => DKG_KEY,
        Kind::Shares => DKG_SHARES,
        Kind::Ready => DKG_READY,
        Kind::Roster => DKG_ROSTER,
        Kind::DecryptionKey => DKG_DECRYPTION_KEY,
        Kind::Keyshare => DKG_KEYSHARE,
        Kind::NodeFold => DKG_FOLD,
        Kind::DecryptionShares => DECRYPTION_SHARES,
        Kind::Accusation => ACCUSER,
        Kind::Vote => VOTERS,
    }
}

fn purpose(purpose: &Purpose) -> String {
    match purpose {
        Purpose::Dkg(signature) => format!("{signature:?}"),
        Purpose::Decryption(signature) => format!("{signature:?}"),
        Purpose::Accusation(_) => "Vote".into(),
    }
}

fn job_result(result: &WorkResult, names: &Names) -> (String, String, Option<Link>) {
    let checked = |who: &Address, what: &str, found: &Verdict| {
        format!("{}'s {what}: {}", names.name(who), words::verdict(found))
    };
    match result {
        WorkResult::Dkg(result) => {
            let name = variant(result);
            let (detail, link) = match result {
                DkgWorkResult::EncryptionKeyMade(_) => {
                    ("made this node's key and C0".into(), DKG_KEY)
                }
                DkgWorkResult::EncryptionKeyChecked { sender, verdict } => {
                    (checked(sender, "key", verdict), DKG_KEY)
                }
                DkgWorkResult::SharesMade(_) => ("dealt shares with C1–C3".into(), DKG_SHARES),
                DkgWorkResult::SharesChecked { dealer, verdict } => {
                    (checked(dealer, "shares", verdict), DKG_SHARES)
                }
                DkgWorkResult::DecryptionKeyMade(_) => (
                    "made its secret key share, with the C4 proofs".into(),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWorkResult::DecryptionKeyChecked { member, verdict } => (
                    checked(member, "secret key share proofs", verdict),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWorkResult::ProofsFolded(_) => ("folded this node's C0–C4".into(), DKG_FOLD),
                DkgWorkResult::KeyshareChecked { member, verdict } => (
                    checked(member, "share of the public key", verdict),
                    DKG_KEYSHARE,
                ),
                DkgWorkResult::RosterFolded { slot, .. } => {
                    (format!("folded roster slot {slot}"), DKG_COMMITTEE_KEY)
                }
                DkgWorkResult::KeyAggregated(_) => (
                    "summed the committee key, with C5".into(),
                    DKG_COMMITTEE_KEY,
                ),
            };
            (name, detail, link)
        }
        WorkResult::Decryption(result) => {
            let name = variant(result);
            let (detail, link) = match result {
                DecryptionWorkResult::SharesMade(_) => (
                    "this node's decryption share, with C6".into(),
                    DECRYPTION_SHARES,
                ),
                DecryptionWorkResult::SharesChecked { member, verdict } => {
                    (checked(member, "decryption share", verdict), AGGREGATION)
                }
                DecryptionWorkResult::PlaintextMade(_) => {
                    ("combined T + 1 shares, with C7".into(), AGGREGATION)
                }
            };
            (name, detail, link)
        }
        WorkResult::Accusation(AccusationWorkResult::Verified {
            proof_type, fails, ..
        }) => (
            "Verified".into(),
            format!(
                "the {} proof {}",
                proof_name(*proof_type),
                if *fails { "fails" } else { "holds" }
            ),
            VOTERS,
        ),
    }
}

fn work(work: &Work, names: &Names) -> (String, String, Option<Link>) {
    let about = |who: &Address| format!("{}'s", names.name(who));
    match work {
        Work::Dkg(dkg) => {
            let name = variant(dkg);
            let (detail, link) = match dkg {
                DkgWork::MakeEncryptionKey => ("make this node's BFV key and C0".into(), DKG_KEY),
                DkgWork::CheckEncryptionKey { sender, .. } => {
                    (format!("check {} key", about(sender)), DKG_KEY)
                }
                DkgWork::MakeShares { .. } => ("deal shares to every member".into(), DKG_SHARES),
                DkgWork::CheckShares { dealer, .. } => {
                    (format!("check {} shares", about(dealer)), DKG_SHARES)
                }
                DkgWork::MakeDecryptionKey { .. } => (
                    "sum the roster's shares into this member's secret key share".into(),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWork::CheckDecryptionKey { member, .. } => (
                    format!("check {} secret key share proofs", about(member)),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWork::FoldProofs { .. } => ("fold this node's proofs".into(), DKG_FOLD),
                DkgWork::CheckKeyshare { member, .. } => (
                    format!("check {} share of the public key", about(member)),
                    DKG_KEYSHARE,
                ),
                DkgWork::FoldRoster { slot, .. } => {
                    (format!("fold roster slot {slot}"), DKG_COMMITTEE_KEY)
                }
                DkgWork::AggregateKey { .. } => (
                    "sum the committee key and prove it".into(),
                    DKG_COMMITTEE_KEY,
                ),
            };
            (name, detail, link)
        }
        Work::Decryption(decryption) => {
            let name = variant(decryption);
            let (detail, link) = match decryption {
                DecryptionWork::MakeShares { .. } => (
                    "make this node's decryption share".into(),
                    DECRYPTION_SHARES,
                ),
                DecryptionWork::CheckShares { member, .. } => (
                    format!("check {} decryption share", about(member)),
                    AGGREGATION,
                ),
                DecryptionWork::AggregatePlaintext { shares, .. } => (
                    format!("combine {} checked shares into the plaintext", shares.len()),
                    AGGREGATION,
                ),
            };
            (name, detail, link)
        }
        Work::Accusation(AccusationWork::Verify { proof_type, .. }) => (
            "Verify".into(),
            format!("check the accused {} proof", proof_name(*proof_type)),
            VOTERS,
        ),
    }
}

pub fn transaction(transaction: &Transaction, names: &Names) -> (String, String, Option<Link>) {
    let name = variant(transaction);
    let (detail, link) = match transaction {
        Transaction::SubmitTicket { ticket } => (format!("ticket {ticket}"), TICKETS),
        Transaction::FinalizeCommittee => ("pick the committee".into(), FINALIZE),
        Transaction::PublishCommittee(publication) => (
            format!(
                "key and proof, {} roster attestations",
                publication.attestations.len()
            ),
            DKG_COMMITTEE_KEY,
        ),
        Transaction::PublishPlaintext(_) => ("plaintext and proof".into(), AGGREGATION),
        Transaction::MarkFailed => ("the stage stalled past its deadline".into(), TURNS),
        Transaction::SettleFailure => ("refund the requester, pay honest members".into(), TURNS),
        Transaction::ProposeSlash {
            accused,
            proof_type,
            votes,
            ..
        } => (
            format!(
                "{}'s {} proof, with {} votes",
                names.name(accused),
                proof_name(*proof_type),
                votes.len()
            ),
            QUORUM,
        ),
    };
    (name, detail, link)
}

pub fn fact(fact: &ChainFact, names: &Names) -> (String, String, Option<Link>) {
    let name = variant(fact);
    let (detail, link) = match fact {
        ChainFact::E3Requested { e3, params, .. } => {
            let size = params.committee_size;
            let values = size.values();
            (
                format!(
                    "E3 {} · {size:?}: N {}, H {}, T {}",
                    e3_number(e3),
                    values.n,
                    values.h,
                    values.threshold
                ),
                TICKETS,
            )
        }
        ChainFact::SeedReady { seed, .. } => (
            format!("Seed: {} · Tickets close at {} s", seed.seed, seed.deadline),
            TICKETS,
        ),
        ChainFact::CommitteeFinalized { members, dkg, .. } => (
            format!("{} · DKG deadline {}", names.list(members), dkg.deadline),
            DKG_SHAPE,
        ),
        ChainFact::KeyPublished { roster, .. } => {
            (format!("roster {}", names.list(roster)), AUTHORITY)
        }
        ChainFact::CiphertextReady { deadline, .. } => {
            (format!("decrypt by {deadline}"), CIPHERTEXT)
        }
        ChainFact::StageChanged { stage, .. } => (format!("{stage:?}"), COMPLETES),
        ChainFact::FailureSettled { .. } => ("the payment is settled".into(), FAILS),
        ChainFact::DependenciesReleased { .. } => ("no more accusations".into(), FAILS),
        ChainFact::Failed { reason, .. } => (format!("{reason:?}"), FAILS),
        ChainFact::MemberExpelled { member, .. } => (names.name(member), EXPULSION),
        ChainFact::VoteValidity { secs } => (format!("votes last {secs} s"), FROZE),
        ChainFact::RandomnessProvider { provider } => (short(provider), TICKETS),
        ChainFact::SlashingManager { manager } => (short(manager), FROZE),
        ChainFact::OperatorActive { operator, active } => (
            format!(
                "{} {}",
                names.name(operator),
                if *active { "active" } else { "inactive" }
            ),
            REGISTRY,
        ),
        ChainFact::TicketBalance { operator, balance } => (
            format!("{}: {balance} tickets", names.name(operator)),
            REGISTRY,
        ),
        ChainFact::BondOwner { operator, owner } => (
            format!("{} owned by {}", names.name(operator), names.name(owner)),
            REGISTRY,
        ),
        ChainFact::EligibilityReset => ("every operator must refresh".into(), REGISTRY),
        ChainFact::OperatorEnabled { operator, enabled } => (
            format!(
                "{} {}",
                names.name(operator),
                if *enabled { "listed" } else { "unlisted" }
            ),
            REGISTRY,
        ),
    };
    (name, detail, link)
}

pub fn effect(effect: &Effect, names: &Names) -> Label {
    let (kind, name, detail, link) = match effect {
        Effect::Run(job) => {
            let (name, detail, link) = work(&job.work, names);
            ("run", name, detail, link)
        }
        Effect::Sign(signing) => (
            "sign",
            purpose(&signing.purpose),
            format!("Hashes for the operator key: {}", signing.hashes.len()),
            SIGNING,
        ),
        Effect::Gossip(message) => {
            let label = message_label(message, names);
            ("gossip", label.name, label.detail, label.link)
        }
        Effect::Submit(submission) => {
            let (name, detail, link) = transaction(&submission.transaction, names);
            ("submit", name, detail, link)
        }
        Effect::Fetch(_) => (
            "fetch",
            "Ciphertext".into(),
            "from the availability layer".into(),
            CIPHERTEXT,
        ),
        Effect::FetchBlobs(fetch) => (
            "fetch_blobs",
            format!("{:?}", fetch.message.body.kind()),
            format!(
                "the blobs of {}'s message (try {})",
                names.name(&fetch.message.sender),
                fetch.attempt + 1
            ),
            FETCHING,
        ),
        Effect::ReadEligibility(read) => (
            "read",
            "Eligibility".into(),
            format!(
                "which of {} operators may hold a seat",
                read.operators.len()
            ),
            TICKETS,
        ),
        Effect::Note(note) => (
            "note",
            variant(&note.event),
            names.readable(&note.event.to_string()),
            match note.event {
                Noted::Ready { .. } => DKG_READY,
                Noted::RosterAccepted { .. } => DKG_ROSTER,
                Noted::ProofFailed { .. } => FAULT,
                Noted::DkgFailed { .. } => DKG_STOPS,
            },
        ),
    };
    Label {
        kind,
        name,
        from: None,
        detail,
        words: effect_phrase(effect, names),
        link,
    }
}

/// Where a node is with an E3, as a place on the track its lane's card draws: 0 the ticket, then
/// the DKG's key (1), shares (2) and roster (3), the key share and the share of the public key
/// (4), the decryption (5), and the end (6).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub step: u8,
    /// The part of the E3 the step belongs to: `selection`, `dkg`, `decryption` or `end`.
    pub part: &'static str,
    /// What the node is doing there, in a few words.
    pub label: String,
    /// The node's part of the E3 failed there.
    pub failed: bool,
}

/// Who aggregates one phase of an E3, as one node has it by its own clock: nodes can differ for a
/// while, and no message says who took over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Round {
    /// What the aggregator makes: `the roster`, `the key` or `the plaintext`.
    pub phase: &'static str,
    pub aggregator: Address,
    /// Members whose time ran out in this phase, by this node's clock.
    timed_out: Vec<Address>,
    convicted: Vec<Address>,
    expelled: Vec<Address>,
}

fn round(phase: &'static str, failover: &Tree, expelled: &Tree) -> Option<Round> {
    Some(Round {
        phase,
        aggregator: failover.get("round").get("aggregator").address()?,
        timed_out: failover.get("unresponsive").addresses(),
        convicted: failover.get("convicted").addresses(),
        expelled: expelled.addresses(),
    })
}

/// Where a node is with an E3, and whom it takes for the aggregator of the work under way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub progress: Progress,
    pub rounds: Vec<Round>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Handover {
    pub part: Part,
    pub took_over: bool,
    pub words: String,
}

/// One E3's progress and handovers in a journal entry, even if its deadline passed on an
/// input for another E3.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Change {
    pub before: Option<String>,
    pub after: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub handovers: Vec<Handover>,
}

impl Change {
    pub fn between(was: &Node, node: &Node, id: &E3Id, me: &Address, names: &Names) -> Self {
        let before = place(was, id);
        let after = place(node, id);
        let handovers = match (&before, &after) {
            (Some(before), Some(after)) => handovers(me, before, after, names),
            _ => Vec::new(),
        };
        Self {
            before: before.map(|p| p.progress.label),
            after: after.map(|p| p.progress.label),
            handovers,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct OtherE3 {
    pub e3: u64,
    #[serde(flatten)]
    pub change: Change,
}

/// What a step changed in whom the node takes for an aggregator, as things the node did, each
/// with the step of the protocol it belongs to: "took over as the aggregator for the key: op 4's
/// time ran out by its clock".
fn handovers(me: &Address, before: &Place, after: &Place, names: &Names) -> Vec<Handover> {
    let moved = after.rounds.iter().filter_map(|now| {
        let was = before.rounds.iter().find(|was| was.phase == now.phase)?;
        let from = was.aggregator;
        if from == now.aggregator {
            return None;
        }
        let who = names.name(&from);
        let why = if now.timed_out.contains(&from) {
            format!("{who}'s time ran out by its clock")
        } else if now.expelled.contains(&from) {
            format!("the chain expelled {who}")
        } else if now.convicted.contains(&from) {
            format!("it counts {who} as convicted")
        } else {
            format!("{who} aggregates no more")
        };
        let part = match now.phase {
            "the roster" => Part::Roster,
            "the key" => Part::CommitteeKey,
            _ => Part::Decryption,
        };
        let told = match now.aggregator == *me {
            true => format!("took over as the aggregator for {}: {why}", now.phase),
            false => format!(
                "moved on to {} as the aggregator for {}: {why}",
                names.name(&now.aggregator),
                now.phase
            ),
        };
        Some(Handover {
            part,
            took_over: now.aggregator == *me,
            words: told,
        })
    });
    moved.collect()
}

/// Where operator `node` is with `e3`, as a place on its card's track, or `None` once it holds no
/// state for it.
pub fn progress(node: &Node, e3: &E3Id) -> Option<Progress> {
    place(node, e3).map(|place| place.progress)
}

/// Where operator `node` is with `e3`, or `None` once it holds no state for it.
fn place(node: &Node, e3: &E3Id) -> Option<Place> {
    Some(place_at(node.e3(e3)?, None))
}

/// Reuse the inspector's E3 tree when present. A lane card needs only the current phase.
fn place_at(state: &E3, snapshot: Option<&Tree>) -> Place {
    let mut rounds = Vec::new();
    let at = |step, part, label: &str| Progress {
        step,
        part,
        label: label.into(),
        failed: false,
    };
    let stopped = |step, part, label: String| Progress {
        step,
        part,
        label,
        failed: true,
    };
    let progress = if let Some(decryption) = &state.decryption {
        let tree = match snapshot {
            Some(tree) => tree.get("decryption"),
            None => &Tree::of(decryption),
        };
        if tree.get("aggregation").variant() != "Submitted" {
            rounds.extend(round(
                "the plaintext",
                tree.get("failover"),
                tree.get("expelled"),
            ));
        }
        let ciphertext = tree.get("ciphertext");
        // The chain's publication of the ciphertext comes first, and its bytes once fetched. A
        // member without a usable key share makes no share, and collects the others'.
        let waiting = match (
            ciphertext.is_unit(),
            ciphertext.get("blob").is_unit(),
            tree.get("key").is_unit(),
        ) {
            (true, _, _) => "key published · waiting for the ciphertext",
            (false, true, _) => "decryption · fetching the ciphertext",
            (false, false, true) => "decryption · no secret key share: it collects shares",
            (false, false, false) => "decryption · ciphertext fetched",
        };
        let own = tree.get("own").variant();
        match (decryption.failure(), tree.get("aggregation").variant(), own) {
            (Some(failure), _, _) => stopped(
                5,
                "decryption",
                format!("decryption stopped: {}", words::decryption_failure(failure)),
            ),
            (None, "Checking", _) => at(5, "decryption", "decryption · checking the shares"),
            (None, "Combining", _) => at(5, "decryption", "decryption · combining the plaintext"),
            (None, "Submitted", _) => at(
                5,
                "decryption",
                "decryption · waiting for the chain to confirm the plaintext",
            ),
            (None, _, "Waiting") => at(5, "decryption", waiting),
            (None, _, "Making") => at(5, "decryption", "decryption · making its share"),
            (None, _, "Signing") => at(5, "decryption", "decryption · signing its share"),
            (None, _, _) => at(5, "decryption", "decryption · share sent"),
        }
    } else if let Some(dkg) = &state.dkg {
        let tree = match snapshot {
            Some(tree) => tree.get("dkg"),
            None => &Tree::of(dkg),
        };
        let rosters = tree.get("rosters");
        // The takeover and acceptance of a stored roster can happen in the same step.
        rounds.extend(round(
            "the roster",
            rosters.get("failover"),
            tree.get("expelled"),
        ));
        let aggregation = tree.get("aggregation");
        rounds.extend(round(
            "the key",
            aggregation.get("failover"),
            tree.get("expelled"),
        ));
        let work = aggregation.get("work").variant();
        let fold = tree.get("fold").variant();
        match (dkg.failure(), work, fold, tree.get("phase").variant()) {
            (Some(failure), ..) => stopped(
                1,
                "dkg",
                format!("DKG stopped: {}", words::dkg_failure(failure)),
            ),
            // Work on one's own contribution, its fold and the committee key can overlap.
            (_, "Submitted", ..) => at(
                4,
                "dkg",
                "DKG 8 · waiting for the chain to confirm the committee key",
            ),
            (_, "Aggregating", ..) => at(
                4,
                "dkg",
                "DKG 8 · adding up the committee key and proving it",
            ),
            (_, "Building", ..) => at(
                4,
                "dkg",
                "DKG 8 · checking shares of the public key and folding the roster's proofs",
            ),
            (_, _, "Folding", _) => at(4, "dkg", "DKG 7 · folding its own proofs into one"),
            (_, _, "Signing", _) => at(4, "dkg", "DKG 7 · signing its fold attestation"),
            (.., "MakingKey") => at(1, "dkg", "DKG 1 · making its encryption key"),
            (.., "SigningKey") => at(1, "dkg", "DKG 1 · signing its encryption key proof"),
            (.., "CollectingKeys") => at(1, "dkg", "DKG 1 · collecting the others' keys"),
            (.., "MakingShares") => at(2, "dkg", "DKG 2 · making its shares"),
            (.., "SigningShares") => at(2, "dkg", "DKG 2 · signing its dealer proofs"),
            (.., "Dealt") => at(3, "dkg", "DKG 3 · shares sent, waiting for a usable roster"),
            (.., "MakingDecryptionKey") => at(4, "dkg", "DKG 5 · adding up its secret key share"),
            (.., "SigningDecryptionKey") => {
                at(4, "dkg", "DKG 5 · signing its secret key share proofs")
            }
            (.., "DecryptionKeySent") => at(
                4,
                "dkg",
                "DKG 6 · waiting for checks of the other members' secret key share proofs",
            ),
            (.., "KeyshareSent") => at(
                4,
                "dkg",
                "DKG 6 · sent its share of the public key; waiting for the committee key",
            ),
            (.., "Observing") => at(
                4,
                "dkg",
                "outside the roster · checking proofs and waiting for the committee key",
            ),
            _ => at(1, "dkg", "key generation"),
        }
    } else {
        let tree = match snapshot {
            Some(tree) => tree,
            None => &Tree::of(state),
        };
        match tree.get("selection").variant() {
            "Unseeded" => at(0, "selection", "waiting for the seed"),
            "Seeded" => at(0, "selection", "has the seed, and no ticket"),
            "Reading" => at(0, "selection", "asking who is eligible"),
            "Ticketed" => at(0, "selection", "ticket submitted"),
            _ => at(0, "selection", "selection"),
        }
    };
    let progress = match state.stage {
        Stage::Complete => at(6, "end", "complete"),
        Stage::Failed => Progress {
            failed: true,
            label: "the E3 failed".into(),
            ..progress
        },
        _ => progress,
    };
    Place { progress, rounds }
}

/// The step of an E3's protocol that a row belongs to, in the book's order. A row belongs to the
/// step of what it delivered: a member's shares to step 2, the chain's log of the key to step 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Part {
    #[serde(rename = "selection")]
    Selection,
    #[serde(rename = "dkg-1")]
    EncryptionKey,
    #[serde(rename = "dkg-2")]
    Shares,
    #[serde(rename = "dkg-3")]
    Ready,
    #[serde(rename = "dkg-4")]
    Roster,
    #[serde(rename = "dkg-5")]
    DecryptionKey,
    #[serde(rename = "dkg-6")]
    Keyshare,
    #[serde(rename = "dkg-7")]
    NodeFold,
    #[serde(rename = "dkg-8")]
    CommitteeKey,
    #[serde(rename = "decryption")]
    Decryption,
    #[serde(rename = "accusation")]
    Accusation,
    #[serde(rename = "end")]
    End,
}

fn kind_part(kind: Kind) -> Part {
    match kind {
        Kind::EncryptionKey => Part::EncryptionKey,
        Kind::Shares => Part::Shares,
        Kind::Ready => Part::Ready,
        Kind::Roster => Part::Roster,
        Kind::DecryptionKey => Part::DecryptionKey,
        Kind::Keyshare => Part::Keyshare,
        Kind::NodeFold => Part::NodeFold,
        Kind::DecryptionShares => Part::Decryption,
        Kind::Accusation | Kind::Vote => Part::Accusation,
    }
}

/// The step a chain fact belongs to. The registry's facts belong to none.
pub fn fact_part(fact: &ChainFact) -> Option<Part> {
    Some(match fact {
        ChainFact::E3Requested { .. }
        | ChainFact::SeedReady { .. }
        | ChainFact::CommitteeFinalized { .. } => Part::Selection,
        ChainFact::KeyPublished { .. } => Part::CommitteeKey,
        ChainFact::CiphertextReady { .. } => Part::Decryption,
        ChainFact::StageChanged { .. }
        | ChainFact::FailureSettled { .. }
        | ChainFact::DependenciesReleased { .. }
        | ChainFact::Failed { .. } => Part::End,
        ChainFact::MemberExpelled { .. } => Part::Accusation,
        ChainFact::VoteValidity { .. }
        | ChainFact::RandomnessProvider { .. }
        | ChainFact::SlashingManager { .. }
        | ChainFact::OperatorActive { .. }
        | ChainFact::TicketBalance { .. }
        | ChainFact::BondOwner { .. }
        | ChainFact::EligibilityReset
        | ChainFact::OperatorEnabled { .. } => return None,
    })
}

/// The step an operator's call belongs to.
pub fn transaction_part(transaction: &Transaction) -> Part {
    match transaction {
        Transaction::SubmitTicket { .. } | Transaction::FinalizeCommittee => Part::Selection,
        Transaction::PublishCommittee(_) => Part::CommitteeKey,
        Transaction::PublishPlaintext(_) => Part::Decryption,
        Transaction::MarkFailed | Transaction::SettleFailure => Part::End,
        Transaction::ProposeSlash { .. } => Part::Accusation,
    }
}

fn purpose_part(purpose: &Purpose) -> Part {
    match purpose {
        Purpose::Dkg(DkgSignature::EncryptionKeyProof) => Part::EncryptionKey,
        Purpose::Dkg(DkgSignature::DealerProofs) => Part::Shares,
        Purpose::Dkg(DkgSignature::DecryptionKeyProofs) => Part::DecryptionKey,
        Purpose::Dkg(DkgSignature::FoldAttestation) => Part::NodeFold,
        Purpose::Decryption(_) => Part::Decryption,
        Purpose::Accusation(_) => Part::Accusation,
    }
}

/// The aggregator checks the shares of the public key, and folds the roster's folds, as its part
/// of step 8.
fn work_part(work: &Work) -> Part {
    match work {
        Work::Dkg(work) => match work {
            DkgWork::MakeEncryptionKey | DkgWork::CheckEncryptionKey { .. } => Part::EncryptionKey,
            DkgWork::MakeShares { .. } | DkgWork::CheckShares { .. } => Part::Shares,
            DkgWork::MakeDecryptionKey { .. } | DkgWork::CheckDecryptionKey { .. } => {
                Part::DecryptionKey
            }
            DkgWork::FoldProofs { .. } => Part::NodeFold,
            DkgWork::CheckKeyshare { .. }
            | DkgWork::FoldRoster { .. }
            | DkgWork::AggregateKey { .. } => Part::CommitteeKey,
        },
        Work::Decryption(_) => Part::Decryption,
        Work::Accusation(_) => Part::Accusation,
    }
}

fn result_part(result: &WorkResult) -> Part {
    match result {
        WorkResult::Dkg(result) => {
            match result {
                DkgWorkResult::EncryptionKeyMade(_)
                | DkgWorkResult::EncryptionKeyChecked { .. } => Part::EncryptionKey,
                DkgWorkResult::SharesMade(_) | DkgWorkResult::SharesChecked { .. } => Part::Shares,
                DkgWorkResult::DecryptionKeyMade(_)
                | DkgWorkResult::DecryptionKeyChecked { .. } => Part::DecryptionKey,
                DkgWorkResult::ProofsFolded(_) => Part::NodeFold,
                DkgWorkResult::KeyshareChecked { .. }
                | DkgWorkResult::RosterFolded { .. }
                | DkgWorkResult::KeyAggregated(_) => Part::CommitteeKey,
            }
        }
        WorkResult::Decryption(_) => Part::Decryption,
        WorkResult::Accusation(_) => Part::Accusation,
    }
}

/// The step an input belongs to. A timer and the operator's own setting belong to none.
pub fn input_part(input: &Input) -> Option<Part> {
    Some(match input {
        Input::Chain(event) => return fact_part(&event.fact),
        Input::Announced(message) | Input::Peer(message) => kind_part(message.body.kind()),
        Input::FetchFailed(failed) => kind_part(failed.kind),
        Input::Job(done) => result_part(&done.result),
        Input::Signed(signed) => purpose_part(&signed.purpose),
        Input::Fetched(_) => Part::Decryption,
        Input::Eligibility(_) => Part::Selection,
        Input::Tick | Input::Drain(_) => return None,
    })
}

fn effect_part(effect: &Effect) -> Option<Part> {
    Some(match effect {
        Effect::Run(job) => work_part(&job.work),
        Effect::Sign(signing) => purpose_part(&signing.purpose),
        Effect::Gossip(message) => kind_part(message.body.kind()),
        Effect::Submit(submission) => transaction_part(&submission.transaction),
        Effect::Fetch(_) => Part::Decryption,
        Effect::FetchBlobs(fetch) => kind_part(fetch.message.body.kind()),
        Effect::ReadEligibility(_) => Part::Selection,
        Effect::Note(note) => match note.event {
            Noted::Ready { .. } => Part::Ready,
            Noted::RosterAccepted { .. } => Part::Roster,
            Noted::ProofFailed { .. } => Part::Accusation,
            Noted::DkgFailed {
                failure: DkgFailure::TooFewKeys,
                ..
            } => Part::EncryptionKey,
            Noted::DkgFailed { .. } => return None,
        },
    })
}

/// The step a node's step belongs to: that of what it took in, or, for a timer, of the first
/// thing it made the node do.
pub fn step_part(input: &Input, effects: &[Effect]) -> Option<Part> {
    input_part(input).or_else(|| effects.iter().find_map(effect_part))
}
