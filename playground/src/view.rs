// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! What the browser shows of the protocol's values: a short name and a line of detail for each
//! input, effect and chain fact, with operators by number, and the book's section about it.

use alloy_primitives::Address;
use e3_protocol::{
    accusation::{AccusationMessage, AccusationWork, AccusationWorkResult, Verdict},
    decryption::{DecryptionWork, DecryptionWorkResult},
    dkg::{DkgMessage, DkgWork, DkgWorkResult},
    node::{
        Body, ChainFact, Effect, Input, Kind, Node, Noted, PeerMessage, Purpose, Transaction, Work,
        WorkResult,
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

pub const STEP: Option<Link> = link("03-the-machine", "one-step", "3 · One step");
pub const SIGNING: Option<Link> = link("03-the-machine", "make-sign-send", "3 · Make, sign, send");
pub const FETCHING: Option<Link> = link(
    "07-messages",
    "fetching-the-blobs",
    "7 · Fetching the blobs",
);
const REGISTRY: Option<Link> = link(
    "06-selection",
    "the-nodes-copy-of-the-registry",
    "6 · The node's copy of the registry",
);
const TICKETS: Option<Link> = link(
    "06-selection",
    "from-request-to-ticket",
    "6 · From request to ticket",
);
const FINALIZE: Option<Link> = link(
    "06-selection",
    "after-the-ticket-deadline",
    "6 · After the ticket deadline",
);
const DKG_SHAPE: Option<Link> = link("08-dkg", "the-shape", "8 · The DKG");
const DKG_KEY: Option<Link> = link("08-dkg", "1-encryption-key", "8.1 · Encryption key");
const DKG_SHARES: Option<Link> = link("08-dkg", "2-shares", "8.2 · Shares");
const DKG_READY: Option<Link> = link("08-dkg", "3-ready", "8.3 · Ready");
const DKG_ROSTER: Option<Link> = link("08-dkg", "4-the-roster", "8.4 · The roster");
const DKG_DECRYPTION_KEY: Option<Link> = link("08-dkg", "5-decryption-key", "8.5 · Decryption key");
const DKG_KEYSHARE: Option<Link> = link("08-dkg", "6-keyshare", "8.6 · Keyshare");
const DKG_FOLD: Option<Link> = link("08-dkg", "7-node-fold", "8.7 · Node fold");
const DKG_COMMITTEE_KEY: Option<Link> =
    link("08-dkg", "8-the-committee-key", "8.8 · The committee key");
const DKG_STOPS: Option<Link> = link(
    "08-dkg",
    "when-a-dkg-stops-here",
    "8 · When a DKG stops here",
);
const AUTHORITY: Option<Link> = link(
    "09-decryption",
    "authority-comes-from-the-chain",
    "9 · Authority comes from the chain",
);
const CIPHERTEXT: Option<Link> = link(
    "09-decryption",
    "the-ciphertext-is-fetched-not-read-from-a-log",
    "9 · The ciphertext is fetched",
);
const DECRYPTION_SHARES: Option<Link> = link("09-decryption", "shares", "9 · Shares");
const PLAINTEXT: Option<Link> = link("09-decryption", "the-plaintext", "9 · The plaintext");
const FAULT: Option<Link> = link(
    "10-accusations",
    "what-counts-as-a-fault",
    "10 · What counts as a fault",
);
const ACCUSER: Option<Link> = link("10-accusations", "the-accuser", "10 · The accuser");
const VOTERS: Option<Link> = link("10-accusations", "the-voters", "10 · The voters");
const QUORUM: Option<Link> = link("10-accusations", "quorum", "10 · Quorum");
const EXPULSION: Option<Link> = link("10-accusations", "expulsion", "10 · Expulsion");
const FROZE: Option<Link> = link(
    "10-accusations",
    "what-the-request-froze",
    "10 · What the request froze",
);
const TURNS: Option<Link> = link("11-endings", "duties-and-turns", "11 · Duties and turns");
const COMPLETES: Option<Link> = link(
    "11-endings",
    "when-the-chain-completes-an-e3",
    "11 · When the chain completes an E3",
);
const FAILS: Option<Link> = link(
    "11-endings",
    "when-the-chain-fails-an-e3",
    "11 · When the chain fails an E3",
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

/// The variant that `Debug` prints after the first `field: ` in `printed`.
pub fn field_variant<'a>(printed: &'a str, field: &str) -> Option<&'a str> {
    let start = printed.find(&format!("{field}: "))? + field.len() + 2;
    let rest = &printed[start..];
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    Some(&rest[..end])
}

pub fn e3_number(e3: &E3Id) -> u64 {
    e3.number.saturating_to()
}

/// What the browser shows of one input, effect or fact.
#[derive(Clone, Debug, Serialize)]
pub struct Label {
    pub kind: &'static str,
    pub name: String,
    /// The operator it came from, if one did.
    pub from: Option<u64>,
    pub detail: String,
    pub link: Option<Link>,
}

pub fn input(input: &Input, names: &Names) -> Label {
    match input {
        Input::Chain(event) => {
            let (name, detail, link) = fact(&event.fact, names);
            Label {
                kind: "chain",
                name,
                from: None,
                detail,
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
            link: FETCHING,
        },
        Input::Job(done) => {
            let (name, detail, link) = job_result(&done.result, names);
            Label {
                kind: "job",
                name,
                from: None,
                detail,
                link,
            }
        }
        Input::Signed(signed) => Label {
            kind: "signed",
            name: purpose(&signed.purpose),
            from: None,
            detail: format!(
                "{} signatures from the operator key",
                signed.signatures.len()
            ),
            link: SIGNING,
        },
        Input::Fetched(_) => Label {
            kind: "fetched",
            name: "Ciphertext".into(),
            from: None,
            detail: "the ciphertext's bytes are in the blob store".into(),
            link: CIPHERTEXT,
        },
        Input::Tick => Label {
            kind: "tick",
            name: "Tick".into(),
            from: None,
            detail: "the time the machine asked to be woken at".into(),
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
            link: TICKETS,
        },
        Input::Drain(draining) => Label {
            kind: "drain",
            name: "Drain".into(),
            from: None,
            detail: format!("take new E3s: {}", !draining),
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
        }) => format!("{}'s {proof_type:?} fails", names.name(accused)),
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

/// A check's verdict in a few words.
fn verdict(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Valid => "valid".into(),
        Verdict::Invalid => "invalid".into(),
        Verdict::Fails(fault) => format!("its {:?} proof fails", fault.proof_type),
    }
}

fn job_result(result: &WorkResult, names: &Names) -> (String, String, Option<Link>) {
    let checked = |who: &Address, what: &str, found: &Verdict| {
        format!("{}'s {what}: {}", names.name(who), verdict(found))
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
                    "summed the roster's shares, with C4".into(),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWorkResult::DecryptionKeyChecked { member, verdict } => (
                    checked(member, "decryption key", verdict),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWorkResult::ProofsFolded(_) => ("folded this node's C0–C4".into(), DKG_FOLD),
                DkgWorkResult::KeyshareChecked { member, verdict } => {
                    (checked(member, "keyshare", verdict), DKG_KEYSHARE)
                }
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
                DecryptionWorkResult::SharesChecked { member, verdict } => (
                    checked(member, "decryption share", verdict),
                    DECRYPTION_SHARES,
                ),
                DecryptionWorkResult::PlaintextMade(_) => {
                    ("combined T + 1 shares, with C7".into(), PLAINTEXT)
                }
            };
            (name, detail, link)
        }
        WorkResult::Accusation(AccusationWorkResult::Verified {
            proof_type, fails, ..
        }) => (
            "Verified".into(),
            format!("{proof_type:?} {}", if *fails { "fails" } else { "holds" }),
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
                    "sum the roster's shares into a decryption key".into(),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWork::CheckDecryptionKey { member, .. } => (
                    format!("check {} decryption key", about(member)),
                    DKG_DECRYPTION_KEY,
                ),
                DkgWork::FoldProofs { .. } => ("fold this node's proofs".into(), DKG_FOLD),
                DkgWork::CheckKeyshare { member, .. } => {
                    (format!("check {} keyshare", about(member)), DKG_KEYSHARE)
                }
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
                    DECRYPTION_SHARES,
                ),
                DecryptionWork::AggregatePlaintext { .. } => {
                    ("combine T + 1 shares into the plaintext".into(), PLAINTEXT)
                }
            };
            (name, detail, link)
        }
        Work::Accusation(AccusationWork::Verify { proof_type, .. }) => (
            "Verify".into(),
            format!("check the accused {proof_type:?} proof"),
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
        Transaction::PublishPlaintext(_) => ("plaintext and proof".into(), PLAINTEXT),
        Transaction::MarkFailed => ("the stage stalled past its deadline".into(), TURNS),
        Transaction::SettleFailure => ("refund the requester, pay honest members".into(), TURNS),
        Transaction::ProposeSlash {
            accused,
            proof_type,
            votes,
            ..
        } => (
            format!(
                "{}'s {proof_type:?}, with {} votes",
                names.name(accused),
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
        ChainFact::SeedReady { seed, .. } => (format!("tickets until {}", seed.deadline), TICKETS),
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
            format!("{} hashes for the operator key", signing.hashes.len()),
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
        link,
    }
}

/// Where operator `node` is with `e3`, in a few words, or `None` once it holds no state for it.
pub fn phase(node: &Node, e3: &E3Id) -> Option<String> {
    let state = node.e3(e3)?;
    let summary = if let Some(decryption) = &state.decryption {
        let printed = format!("{decryption:?}");
        let own = field_variant(&printed, "own").unwrap_or("?");
        let aggregation = field_variant(&printed, "aggregation").unwrap_or("Idle");
        let failure = decryption.failure();
        match (failure, aggregation) {
            (Some(failure), _) => format!("decryption · failed: {failure:?}"),
            (None, "Idle") => format!("decryption · share {own}"),
            (None, aggregation) => format!("decryption · share {own} · aggregating: {aggregation}"),
        }
    } else if let Some(dkg) = &state.dkg {
        let printed = format!("{dkg:?}");
        match field_variant(&printed, "phase") {
            Some("Failed") => match dkg.failure() {
                Some(failure) => format!("DKG · failed: {failure:?}"),
                None => "DKG · failed".into(),
            },
            Some(phase) => format!("DKG · {phase}"),
            None => "DKG".into(),
        }
    } else {
        let printed = format!("{state:?}");
        match field_variant(&printed, "selection") {
            Some("Ticketed") => match field_variant(&printed, "rank") {
                Some(rank) => format!("selection · ticket in, rank {rank}"),
                None => "selection · ticket in".into(),
            },
            Some(selection) => format!("selection · {selection}"),
            None => "selection".into(),
        }
    };
    Some(match state.stage {
        e3_protocol::node::Stage::Complete => format!("complete · {summary}"),
        e3_protocol::node::Stage::Failed => format!("failed · {summary}"),
        _ => summary,
    })
}

/// "a", "a and b", "a, b and c".
pub fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Phrases of a sentence, where those that differ only in whom they name read as one: "started
/// checking the keys of op 1 and op 3".
#[derive(Default)]
struct Phrases(Vec<Phrase>);

enum Phrase {
    Fixed(String),
    /// `one` and `many` hold `{}` where the names go.
    Named {
        one: String,
        many: String,
        names: Vec<String>,
    },
}

impl Phrases {
    fn fixed(&mut self, text: impl Into<String>) {
        let text = text.into();
        let seen = self
            .0
            .iter()
            .any(|phrase| matches!(phrase, Phrase::Fixed(seen) if *seen == text));
        if !seen {
            self.0.push(Phrase::Fixed(text));
        }
    }

    fn named(&mut self, one: impl Into<String>, many: impl Into<String>, name: String) {
        let one = one.into();
        for phrase in &mut self.0 {
            if let Phrase::Named {
                one: seen, names, ..
            } = phrase
            {
                if *seen == one {
                    if !names.contains(&name) {
                        names.push(name);
                    }
                    return;
                }
            }
        }
        self.0.push(Phrase::Named {
            one,
            many: many.into(),
            names: vec![name],
        });
    }

    fn texts(&self) -> Vec<String> {
        self.0
            .iter()
            .map(|phrase| match phrase {
                Phrase::Fixed(text) => text.clone(),
                Phrase::Named { one, names, .. } if names.len() == 1 => {
                    one.replace("{}", &names[0])
                }
                Phrase::Named { many, names, .. } => many.replace("{}", &list(names)),
            })
            .collect()
    }
}

fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::EncryptionKey => "encryption key",
        Kind::Shares => "shares",
        Kind::Ready => "Ready report",
        Kind::Roster => "roster",
        Kind::DecryptionKey => "decryption key proofs",
        Kind::Keyshare => "keyshare",
        Kind::NodeFold => "proof fold",
        Kind::DecryptionShares => "decryption share",
        Kind::Accusation => "accusation",
        Kind::Vote => "vote",
    }
}

/// What a chain fact says, as the object of "read" or "logged".
pub fn fact_phrase(fact: &ChainFact, names: &Names) -> String {
    let named = |addresses: &[Address]| {
        let names: Vec<String> = addresses.iter().map(|a| names.name(a)).collect();
        list(&names)
    };
    match fact {
        ChainFact::E3Requested { e3, .. } => format!("the request for E3 {}", e3_number(e3)),
        ChainFact::SeedReady { .. } => "the committee seed".into(),
        ChainFact::CommitteeFinalized { members, .. } => {
            format!("the committee: {}", named(members))
        }
        ChainFact::KeyPublished { roster, .. } => {
            format!("the committee key, with roster {}", named(roster))
        }
        ChainFact::CiphertextReady { .. } => "where the ciphertext is".into(),
        ChainFact::StageChanged { stage, .. } => match stage {
            e3_protocol::node::Stage::Complete => "the E3's completion".into(),
            stage => format!("the E3's move to {stage:?}"),
        },
        ChainFact::FailureSettled { .. } => "the failure's settlement".into(),
        ChainFact::DependenciesReleased { .. } => "governance's release of the E3".into(),
        ChainFact::Failed { reason, .. } => format!("the E3's failure ({reason:?})"),
        ChainFact::MemberExpelled { member, .. } => format!("{}'s expulsion", names.name(member)),
        ChainFact::VoteValidity { secs } => format!("how long votes last ({secs} s)"),
        ChainFact::RandomnessProvider { .. } => "a randomness provider".into(),
        ChainFact::SlashingManager { .. } => "the slashing manager".into(),
        ChainFact::OperatorActive { operator, active } => format!(
            "that {} is {}",
            names.name(operator),
            if *active { "active" } else { "inactive" }
        ),
        ChainFact::TicketBalance { operator, balance } => {
            format!("{}'s balance of {balance} tickets", names.name(operator))
        }
        ChainFact::BondOwner { operator, .. } => format!("{}'s bond owner", names.name(operator)),
        ChainFact::EligibilityReset => "that every operator must refresh".into(),
        ChainFact::OperatorEnabled { operator, enabled } => format!(
            "that {} is {}",
            names.name(operator),
            if *enabled { "listed" } else { "unlisted" }
        ),
    }
}

/// What a job did, after "finished".
fn job_phrase(result: &WorkResult, names: &Names) -> String {
    let checked = |who: &Address, what: &str, found: &Verdict| {
        format!("checking {}'s {what}: {}", names.name(who), verdict(found))
    };
    match result {
        WorkResult::Dkg(result) => match result {
            DkgWorkResult::EncryptionKeyMade(_) => "making its encryption key".into(),
            DkgWorkResult::EncryptionKeyChecked { sender, verdict } => {
                checked(sender, "key", verdict)
            }
            DkgWorkResult::SharesMade(_) => "dealing its shares".into(),
            DkgWorkResult::SharesChecked { dealer, verdict } => checked(dealer, "shares", verdict),
            DkgWorkResult::DecryptionKeyMade(_) => "summing its decryption key".into(),
            DkgWorkResult::DecryptionKeyChecked { member, verdict } => {
                checked(member, "decryption key", verdict)
            }
            DkgWorkResult::ProofsFolded(_) => "folding its proofs".into(),
            DkgWorkResult::KeyshareChecked { member, verdict } => {
                checked(member, "keyshare", verdict)
            }
            DkgWorkResult::RosterFolded { slot, .. } => format!("folding roster slot {slot}"),
            DkgWorkResult::KeyAggregated(_) => "aggregating the committee key".into(),
        },
        WorkResult::Decryption(result) => match result {
            DecryptionWorkResult::SharesMade(_) => "making its decryption share".into(),
            DecryptionWorkResult::SharesChecked { member, verdict } => {
                checked(member, "decryption share", verdict)
            }
            DecryptionWorkResult::PlaintextMade(_) => "combining the plaintext".into(),
        },
        WorkResult::Accusation(AccusationWorkResult::Verified {
            proof_type, fails, ..
        }) => format!(
            "verifying the accused {proof_type:?} proof: it {}",
            if *fails { "fails" } else { "holds" }
        ),
    }
}

/// What the node took in, after its name: "heard op 3 announce its Ready report".
pub fn input_phrase(input: &Input, names: &Names) -> String {
    match input {
        Input::Chain(event) => format!("read {}", fact_phrase(&event.fact, names)),
        Input::Announced(message) => match message.body.kind() {
            Kind::Shares => format!(
                "heard {} announce shares for it",
                names.name(&message.sender)
            ),
            kind => format!(
                "heard {} announce its {}",
                names.name(&message.sender),
                kind_words(kind)
            ),
        },
        Input::Peer(message) => format!(
            "has {}'s {}, blobs and all",
            names.name(&message.sender),
            kind_words(message.body.kind())
        ),
        Input::FetchFailed(failed) => format!(
            "could not fetch the blobs of {}'s {}",
            names.name(&failed.sender),
            kind_words(failed.kind)
        ),
        Input::Job(done) => format!("finished {}", job_phrase(&done.result, names)),
        Input::Signed(_) => "got its signatures from the operator key".into(),
        Input::Fetched(_) => "got the ciphertext's bytes".into(),
        Input::Tick => "woke up at a deadline it had set".into(),
        Input::Eligibility(_) => "learned which operators are eligible".into(),
        Input::Drain(true) => "was told to take no new E3".into(),
        Input::Drain(false) => "was told to take new E3s again".into(),
    }
}

fn effect_phrases(effects: &[Effect], names: &Names) -> Vec<String> {
    let mut phrases = Phrases::default();
    for effect in effects {
        match effect {
            Effect::Run(job) => match &job.work {
                Work::Dkg(work) => match work {
                    DkgWork::MakeEncryptionKey => {
                        phrases.fixed("started making its encryption key")
                    }
                    DkgWork::CheckEncryptionKey { sender, .. } => phrases.named(
                        "started checking {}'s key",
                        "started checking the keys of {}",
                        names.name(sender),
                    ),
                    DkgWork::MakeShares { .. } => phrases.fixed("started dealing its shares"),
                    DkgWork::CheckShares { dealer, .. } => phrases.named(
                        "started checking {}'s shares",
                        "started checking the shares of {}",
                        names.name(dealer),
                    ),
                    DkgWork::MakeDecryptionKey { .. } => {
                        phrases.fixed("started summing its decryption key")
                    }
                    DkgWork::CheckDecryptionKey { member, .. } => phrases.named(
                        "started checking {}'s decryption key",
                        "started checking the decryption keys of {}",
                        names.name(member),
                    ),
                    DkgWork::FoldProofs { .. } => phrases.fixed("started folding its proofs"),
                    DkgWork::CheckKeyshare { member, .. } => phrases.named(
                        "started checking {}'s keyshare",
                        "started checking the keyshares of {}",
                        names.name(member),
                    ),
                    DkgWork::FoldRoster { slot, .. } => phrases.named(
                        "started folding roster slot {}",
                        "started folding roster slots {}",
                        slot.to_string(),
                    ),
                    DkgWork::AggregateKey { .. } => {
                        phrases.fixed("started aggregating the committee key")
                    }
                },
                Work::Decryption(work) => match work {
                    DecryptionWork::MakeShares { .. } => {
                        phrases.fixed("started making its decryption share")
                    }
                    DecryptionWork::CheckShares { member, .. } => phrases.named(
                        "started checking {}'s decryption share",
                        "started checking the decryption shares of {}",
                        names.name(member),
                    ),
                    DecryptionWork::AggregatePlaintext { .. } => {
                        phrases.fixed("started combining the plaintext")
                    }
                },
                Work::Accusation(AccusationWork::Verify { proof_type, .. }) => phrases.fixed(
                    format!("started verifying the accused {proof_type:?} proof"),
                ),
            },
            Effect::Sign(signing) => phrases.fixed(match signing.hashes.len() {
                1 => "asked the operator key for a signature".to_owned(),
                n => format!("asked the operator key for {n} signatures"),
            }),
            Effect::Gossip(message) => match &message.body {
                Body::Dkg(DkgMessage::Shares(shares)) => phrases.named(
                    "sent shares to {}",
                    "sent shares to {}",
                    names.name(&shares.recipient),
                ),
                Body::Dkg(DkgMessage::Ready(_)) => {
                    phrases.fixed("reported the dealers it verified (Ready)")
                }
                Body::Dkg(DkgMessage::Roster(_)) => phrases.fixed("proposed the roster"),
                Body::Accusation(AccusationMessage::Accuse {
                    accused,
                    proof_type,
                    ..
                }) => phrases.fixed(format!(
                    "accused {} of a failing {proof_type:?} proof",
                    names.name(accused)
                )),
                Body::Accusation(AccusationMessage::Vote(_)) => {
                    phrases.fixed("voted on an accusation")
                }
                body => phrases.fixed(format!("announced its {}", kind_words(body.kind()))),
            },
            Effect::Submit(submission) => phrases.fixed(match &submission.transaction {
                Transaction::SubmitTicket { .. } => "submitted its ticket".to_owned(),
                Transaction::FinalizeCommittee => "called finalizeCommittee".into(),
                Transaction::PublishCommittee(_) => "sent the committee key to the chain".into(),
                Transaction::PublishPlaintext(_) => "sent the plaintext to the chain".into(),
                Transaction::MarkFailed => "called markE3Failed".into(),
                Transaction::SettleFailure => "called processE3Failure".into(),
                Transaction::ProposeSlash { accused, .. } => {
                    format!("proposed slashing {}", names.name(accused))
                }
            }),
            Effect::Fetch(_) => phrases.fixed("asked the availability layer for the ciphertext"),
            Effect::FetchBlobs(fetch) => {
                let kind = kind_words(fetch.message.body.kind());
                phrases.named(
                    format!("fetched the blobs of {{}}'s {kind}"),
                    format!("fetched the {kind} blobs of {{}}"),
                    names.name(&fetch.message.sender),
                )
            }
            Effect::ReadEligibility(_) => phrases.fixed("asked the registry who is eligible"),
            Effect::Note(note) => phrases.fixed(match &note.event {
                Noted::Ready {
                    reporter,
                    reports,
                    committee,
                    ..
                } => format!(
                    "noted {}'s Ready report ({reports} of {committee} members have reported)",
                    names.name(reporter)
                ),
                Noted::RosterAccepted { proposer, dealers } => {
                    let dealers: Vec<String> = dealers.iter().map(|d| names.name(d)).collect();
                    format!(
                        "accepted {}'s roster: {}",
                        names.name(proposer),
                        list(&dealers)
                    )
                }
                Noted::ProofFailed { member, proof_type } => format!(
                    "found {}'s {proof_type:?} proof failing",
                    names.name(member)
                ),
                Noted::DkgFailed { failure, .. } => {
                    format!("noted that its DKG failed ({failure:?})")
                }
            }),
        }
    }
    phrases.texts()
}

/// One operator's step in a few sentences: what it took in, and what that made it do.
pub fn step_story(
    lane: u64,
    input: &Input,
    admission: Option<&str>,
    deadlines: &[Effect],
    effects: &[Effect],
    names: &Names,
) -> String {
    let mut story = format!("op {lane} {}.", input_phrase(input, names));
    let held = admission == Some("Hold");
    if held {
        story.push_str(" It holds the message until the chain fact that lets it judge it.");
    }
    let passed = effect_phrases(deadlines, names);
    if !passed.is_empty() {
        story.push_str(&format!(
            " A deadline had passed, so first it {}.",
            list(&passed)
        ));
    }
    let asked = effect_phrases(effects, names);
    if !asked.is_empty() {
        let lead = if passed.is_empty() { "It" } else { "Then it" };
        story.push_str(&format!(" {lead} {}.", list(&asked)));
    } else if passed.is_empty() && !held {
        story.push_str(match input {
            Input::Tick => " Nothing was due any more.",
            _ => " Nothing follows from it yet.",
        });
    }
    story
}
