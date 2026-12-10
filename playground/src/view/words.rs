// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! The protocol's values in plain words, in the book's vocabulary: what a node took in, what it
//! did about it, and the story the inspector tells when a delivery is selected.

use super::{e3_number, Handover, Names, OtherE3};
use alloy_primitives::{Address, B256};
use e3_protocol::{
    accusation::{AccusationMessage, AccusationWork, AccusationWorkResult, Verdict},
    decryption::{DecryptionFailure, DecryptionWork, DecryptionWorkResult},
    dkg::{DkgFailure, DkgMessage, DkgSignature, DkgWork, DkgWorkResult},
    node::{
        Body, ChainFact, Effect, FailureReason, Input, Kind, Noted, PeerMessage, Purpose, Stage,
        Transaction, Work, WorkResult,
    },
    proof::ProofType,
};
use std::collections::BTreeSet;

/// "a", "a and b", "a, b and c".
pub fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What a node did, one thing after another: "a", "a, and b", "a, b, and c". Each part can hold a
/// list of its own, so the last one always takes a comma.
fn series(acts: &[String]) -> String {
    match acts {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// The same with a capital first letter, to start a sentence.
pub fn capital(text: &str) -> String {
    let mut letters = text.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => String::new(),
    }
}

/// Phrases of a sentence, where those that differ only in whom they name read as one: "started
/// checking the encryption keys of op 1 and op 3".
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

/// A member's message after its sender's name. `DecryptionKey` carries proofs of the secret key
/// share; `Keyshare` carries the member's share of the public key.
pub fn kind_words(kind: Kind) -> &'static str {
    match kind {
        Kind::EncryptionKey => "encryption key",
        Kind::Shares => "shares",
        Kind::Ready => "Ready report",
        Kind::Roster => "roster",
        Kind::DecryptionKey => "secret key share proofs",
        Kind::Keyshare => "share of the public key",
        Kind::NodeFold => "node fold",
        Kind::DecryptionShares => "decryption share",
        Kind::Accusation => "accusation",
        Kind::Vote => "vote",
    }
}

const KINDS: [Kind; 10] = [
    Kind::EncryptionKey,
    Kind::Shares,
    Kind::Ready,
    Kind::Roster,
    Kind::DecryptionKey,
    Kind::Keyshare,
    Kind::NodeFold,
    Kind::DecryptionShares,
    Kind::Accusation,
    Kind::Vote,
];

/// The same from a kind's name in the code, as the node's state holds it.
pub fn kind_name(name: &str) -> &'static str {
    let kind = KINDS.into_iter().find(|kind| format!("{kind:?}") == name);
    kind.map_or("message", kind_words)
}

/// A proof by the book's short name: "C2a".
pub fn proof_name(proof_type: ProofType) -> &'static str {
    match proof_type {
        ProofType::C0PkBfv => "C0",
        ProofType::C1PkGeneration => "C1",
        ProofType::C2aSkShareComputation => "C2a",
        ProofType::C2bESmShareComputation => "C2b",
        ProofType::C3aSkShareEncryption => "C3a",
        ProofType::C3bESmShareEncryption => "C3b",
        ProofType::C4aSkShareDecryption => "C4a",
        ProofType::C4bESmShareDecryption => "C4b",
        ProofType::C5PkAggregation => "C5",
        ProofType::C6ThresholdShareDecryption => "C6",
        ProofType::C7DecryptedSharesAggregation => "C7",
    }
}

const PROOFS: [ProofType; 11] = [
    ProofType::C0PkBfv,
    ProofType::C1PkGeneration,
    ProofType::C2aSkShareComputation,
    ProofType::C2bESmShareComputation,
    ProofType::C3aSkShareEncryption,
    ProofType::C3bESmShareEncryption,
    ProofType::C4aSkShareDecryption,
    ProofType::C4bESmShareDecryption,
    ProofType::C5PkAggregation,
    ProofType::C6ThresholdShareDecryption,
    ProofType::C7DecryptedSharesAggregation,
];

/// The same from a proof type's name in the code.
pub fn proof_words(name: &str) -> &'static str {
    let proof = PROOFS
        .into_iter()
        .find(|proof| format!("{proof:?}") == name);
    proof.map_or("signed", proof_name)
}

/// The names of some members, or how many when they are too many to read in a row.
fn some(names: &Names, members: &[Address], what: &str) -> String {
    match members.len() {
        count if count > 5 => format!("{count} {what}"),
        _ => {
            let named: Vec<String> = members.iter().map(|member| names.name(member)).collect();
            list(&named)
        }
    }
}

/// A check's verdict in a few words.
pub fn verdict(verdict: &Verdict) -> String {
    match verdict {
        Verdict::Valid => "valid".into(),
        Verdict::Invalid => "its bytes do not match its proof".into(),
        Verdict::Fails(fault) => format!("its {} proof fails", proof_name(fault.proof_type)),
    }
}

/// What a chain fact says, as the object of "read" or "logged".
pub fn fact_phrase(fact: &ChainFact, names: &Names) -> String {
    match fact {
        ChainFact::E3Requested { e3, .. } => format!("the request for E3 {}", e3_number(e3)),
        ChainFact::SeedReady { .. } => "the seed".into(),
        ChainFact::CommitteeFinalized { members, .. } => {
            format!("the committee: {}", some(names, members, "members"))
        }
        ChainFact::KeyPublished { roster, .. } => {
            format!(
                "the committee key, with its roster: {}",
                some(names, roster, "dealers")
            )
        }
        ChainFact::CiphertextReady { .. } => "that the ciphertext is published".into(),
        ChainFact::StageChanged { stage, .. } => match stage {
            Stage::Complete => "that the E3 is complete".into(),
            stage => format!("the E3's move to {stage:?}"),
        },
        ChainFact::FailureSettled { .. } => "that the failure is settled".into(),
        ChainFact::DependenciesReleased { .. } => "that the E3 is released".into(),
        ChainFact::Failed { reason, .. } => format!("that the E3 failed: {}", failure(*reason)),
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

pub fn failure(reason: FailureReason) -> &'static str {
    match reason {
        FailureReason::None => "no reason was given",
        FailureReason::CommitteeFormationTimeout => "the committee did not form in time",
        FailureReason::InsufficientCommitteeMembers => "too few members joined",
        FailureReason::DkgTimeout => "no committee key was published in time",
        FailureReason::DkgInvalidShares => "the key generation shares were invalid",
        FailureReason::NoInputsReceived => "no inputs arrived",
        FailureReason::ComputeTimeout => "no ciphertext was published in time",
        FailureReason::ComputeProviderExpired => "the computation provider expired",
        FailureReason::ComputeProviderFailed => "the computation provider failed",
        FailureReason::RequesterCancelled => "the requester cancelled it",
        FailureReason::DecryptionTimeout => "no plaintext was published in time",
        FailureReason::DecryptionInvalidShares => "the decryption shares were invalid",
        FailureReason::VerificationFailed => "verification failed",
    }
}

pub fn dkg_failure(why: DkgFailure) -> &'static str {
    match why {
        DkgFailure::StartedAfterKeyCutoff => "it read the committee after the key cutoff",
        DkgFailure::TooFewKeys => "too few usable encryption keys at the cutoff",
        DkgFailure::Expelled => "the chain expelled it",
        DkgFailure::RosterMemberExpelled => "the chain expelled a roster member",
        DkgFailure::TooFewValidDecryptionKeys => {
            "too few roster members have valid secret key shares"
        }
        DkgFailure::DeadlinePassed => "the key generation deadline passed",
    }
}

pub fn decryption_failure(why: DecryptionFailure) -> &'static str {
    match why {
        DecryptionFailure::TooFewShares => "too few usable decryption shares",
        DecryptionFailure::DeadlinePassed => "the decryption deadline passed",
    }
}

/// The work of a job, as what the node is doing while it runs: "checking op 3's shares".
fn job_doing(result: &WorkResult, names: &Names) -> String {
    let checking = |who: &Address, what: &str| format!("checking {}'s {what}", names.name(who));
    match result {
        WorkResult::Dkg(result) => match result {
            DkgWorkResult::EncryptionKeyMade(_) => "making its encryption key".into(),
            DkgWorkResult::EncryptionKeyChecked { sender, .. } => {
                checking(sender, "encryption key")
            }
            DkgWorkResult::SharesMade(_) => "making its shares".into(),
            DkgWorkResult::SharesChecked { dealer, .. } => checking(dealer, "shares"),
            DkgWorkResult::DecryptionKeyMade(_) => "adding up its secret key share".into(),
            DkgWorkResult::DecryptionKeyChecked { member, .. } => {
                checking(member, "secret key share proofs")
            }
            DkgWorkResult::ProofsFolded(_) => "folding its own proofs into one".into(),
            DkgWorkResult::KeyshareChecked { member, .. } => {
                checking(member, "share of the public key")
            }
            DkgWorkResult::RosterFolded { slot, .. } => {
                format!("folding in the node fold of roster slot {slot}")
            }
            DkgWorkResult::KeyAggregated(_) => "adding up the committee key".into(),
        },
        WorkResult::Decryption(result) => match result {
            DecryptionWorkResult::SharesMade(_) => "making its decryption share".into(),
            DecryptionWorkResult::SharesChecked { member, .. } => {
                checking(member, "decryption share")
            }
            DecryptionWorkResult::PlaintextMade(_) => "combining the plaintext".into(),
        },
        WorkResult::Accusation(AccusationWorkResult::Verified { proof_type, .. }) => format!(
            "checking the accused {} proof itself",
            proof_name(*proof_type)
        ),
    }
}

/// What a job did, after "finished": its work, and the verdict of a check.
fn job_phrase(result: &WorkResult, names: &Names) -> String {
    let doing = job_doing(result, names);
    let found = match result {
        WorkResult::Dkg(
            DkgWorkResult::EncryptionKeyChecked { verdict, .. }
            | DkgWorkResult::SharesChecked { verdict, .. }
            | DkgWorkResult::DecryptionKeyChecked { verdict, .. }
            | DkgWorkResult::KeyshareChecked { verdict, .. },
        )
        | WorkResult::Decryption(DecryptionWorkResult::SharesChecked { verdict, .. }) => {
            Some(self::verdict(verdict))
        }
        WorkResult::Accusation(AccusationWorkResult::Verified { fails, .. }) => {
            Some(if *fails { "it fails" } else { "it holds" }.to_owned())
        }
        _ => None,
    };
    match found {
        Some(found) => format!("{doing}: {found}"),
        None => doing,
    }
}

/// A peer's message as a thing: "op 3's shares".
fn message_noun(message: &PeerMessage, names: &Names) -> String {
    let sender = names.name(&message.sender);
    match &message.body {
        Body::Accusation(AccusationMessage::Accuse {
            accused,
            proof_type,
            ..
        }) => format!(
            "{sender}'s accusation of {} ({} proof)",
            names.name(accused),
            proof_name(*proof_type)
        ),
        body => format!("{sender}'s {}", kind_words(body.kind())),
    }
}

/// What came in, as a thing: "the seed", "op 3's shares", "its signatures".
pub fn input_noun(input: &Input, names: &Names) -> String {
    match input {
        Input::Chain(event) => fact_phrase(&event.fact, names),
        Input::Announced(message) => message_noun(message, names),
        Input::Peer(message) => format!("the blobs of {}", message_noun(message, names)),
        Input::FetchFailed(failed) => format!(
            "a failed fetch of the blobs of {}'s {}",
            names.name(&failed.sender),
            kind_words(failed.kind)
        ),
        Input::Job(done) => format!("the result of {}", job_phrase(&done.result, names)),
        Input::Signed(signed) => match signed.signatures.len() {
            1 => "its signature from the operator key".into(),
            count => format!("its {count} signatures from the operator key"),
        },
        Input::Fetched(_) => "the ciphertext's bytes".into(),
        Input::Tick => "the time it asked to be woken at".into(),
        Input::Eligibility(answer) => match answer.eligible {
            Some(_) => "the registry's answer on who is eligible".into(),
            None => "no answer from the registry on who is eligible".into(),
        },
        Input::Drain(true) => "its operator's setting: take no new E3".into(),
        Input::Drain(false) => "its operator's setting: take new E3s again".into(),
    }
}

/// The same while it is still on its way, where a job's result is the work that runs.
pub fn flight_noun(input: &Input, names: &Names) -> String {
    match input {
        Input::Job(done) => job_doing(&done.result, names),
        Input::Signed(_) => "its signatures".into(),
        Input::Tick => "its timer".into(),
        Input::Eligibility(_) => "who is eligible".into(),
        Input::Drain(_) => "its drain setting".into(),
        input => input_noun(input, names),
    }
}

/// Whether a job's result is a check that found a proof failing.
fn failing(result: &WorkResult) -> bool {
    match result {
        WorkResult::Dkg(
            DkgWorkResult::EncryptionKeyChecked { verdict, .. }
            | DkgWorkResult::SharesChecked { verdict, .. }
            | DkgWorkResult::DecryptionKeyChecked { verdict, .. }
            | DkgWorkResult::KeyshareChecked { verdict, .. },
        )
        | WorkResult::Decryption(DecryptionWorkResult::SharesChecked { verdict, .. }) => {
            matches!(verdict, Verdict::Fails(_))
        }
        _ => false,
    }
}

/// What the node took in, after its name: "heard op 3 announce its Ready report".
pub fn input_phrase(input: &Input, names: &Names) -> String {
    match input {
        Input::Chain(event) => format!("read {}", fact_phrase(&event.fact, names)),
        Input::Announced(message) => {
            let sender = names.name(&message.sender);
            match &message.body {
                Body::Dkg(DkgMessage::Shares(_)) => {
                    format!("heard {sender} announce shares for it")
                }
                Body::Dkg(DkgMessage::Roster(dealers)) => {
                    let dealers: Vec<Address> = dealers.iter().map(|d| d.member).collect();
                    format!(
                        "heard {sender} propose the roster: {}",
                        some(names, &dealers, "dealers")
                    )
                }
                Body::Accusation(AccusationMessage::Accuse {
                    accused,
                    proof_type,
                    ..
                }) => format!(
                    "heard {sender} accuse {} of a failing {} proof",
                    names.name(accused),
                    proof_name(*proof_type)
                ),
                Body::Accusation(AccusationMessage::Vote(_)) => {
                    format!("heard {sender} vote that an accused proof fails")
                }
                body => format!("heard {sender} announce its {}", kind_words(body.kind())),
            }
        }
        Input::Peer(message) => format!("got the blobs of {}", message_noun(message, names)),
        Input::FetchFailed(failed) => format!(
            "could not fetch the blobs of {}'s {}",
            names.name(&failed.sender),
            kind_words(failed.kind)
        ),
        Input::Job(done) => format!("finished {}", job_phrase(&done.result, names)),
        Input::Signed(signed) => match signed.signatures.len() {
            1 => "got its signature from the operator key".into(),
            count => format!("got its {count} signatures from the operator key"),
        },
        Input::Fetched(_) => "got the ciphertext's bytes".into(),
        Input::Tick => "woke up when its timer fired".into(),
        Input::Eligibility(answer) => match answer.eligible {
            Some(_) => "learned which operators are eligible".into(),
            None => "got no answer on who is eligible".into(),
        },
        Input::Drain(true) => "was told to take no new E3".into(),
        Input::Drain(false) => "was told to take new E3s again".into(),
    }
}

/// What a step took in, for the words about what it asked for: an effect about the very thing
/// that came in says "it".
#[derive(Default)]
struct About<'a> {
    /// The message the step heard announced.
    announced: Option<&'a PeerMessage>,
    /// The message whose blobs the step got, when it started one check and no more.
    checked: Option<&'a PeerMessage>,
    /// The roster the step heard proposed, or proposed itself, is the one it accepted.
    roster: bool,
    /// The step took in a check that found a proof failing.
    failed: bool,
    /// The messages of this step that the node had sent before, by their ID.
    again: Option<&'a BTreeSet<B256>>,
}

/// A message the node sends once more, as it does while the message is still of use.
pub fn sent_again(message: &PeerMessage, names: &Names) -> String {
    match &message.body {
        Body::Dkg(DkgMessage::Shares(shares)) => {
            format!("sent its shares to {} again", names.name(&shares.recipient))
        }
        Body::Dkg(DkgMessage::Roster(_)) => "proposed its roster again".into(),
        Body::Accusation(AccusationMessage::Accuse { accused, .. }) => {
            format!("sent its accusation of {} again", names.name(accused))
        }
        body => format!("sent its {} again", kind_words(body.kind())),
    }
}

impl About<'_> {
    /// Whether a check of `member`'s message of `kind` is the check of what came in.
    fn checks(&self, member: &Address, kind: Kind) -> bool {
        let same =
            |message: &&PeerMessage| message.sender == *member && message.body.kind() == kind;
        self.checked.filter(same).is_some()
    }
}

/// "it", or "them" for what a message carries several of.
fn pronoun(kind: Kind) -> (&'static str, &'static str) {
    match kind {
        Kind::Shares | Kind::DecryptionKey => ("them", "their"),
        _ => ("it", "its"),
    }
}

/// What the node asked for, in the past tense. Effects that differ only in whom they name read
/// as one phrase.
pub fn effect_phrases(effects: &[Effect], names: &Names) -> Vec<String> {
    phrases(effects.iter(), names, &About::default())
}

fn phrases<'a>(
    effects: impl IntoIterator<Item = &'a Effect>,
    names: &Names,
    about: &About,
) -> Vec<String> {
    let mut phrases = Phrases::default();
    let check =
        |phrases: &mut Phrases, member: &Address, kind: Kind, one: &str, many: &str| match about
            .checks(member, kind)
        {
            true => phrases.fixed(format!("started checking {}", pronoun(kind).0)),
            false => phrases.named(one, many, names.name(member)),
        };
    for effect in effects {
        match effect {
            Effect::Run(job) => match &job.work {
                Work::Dkg(work) => match work {
                    DkgWork::MakeEncryptionKey => {
                        phrases.fixed("started making its encryption key")
                    }
                    DkgWork::CheckEncryptionKey { sender, .. } => check(
                        &mut phrases,
                        sender,
                        Kind::EncryptionKey,
                        "started checking {}'s encryption key",
                        "started checking the encryption keys from {}",
                    ),
                    DkgWork::MakeShares { .. } => phrases.fixed("started making its shares"),
                    DkgWork::CheckShares { dealer, .. } => check(
                        &mut phrases,
                        dealer,
                        Kind::Shares,
                        "started checking {}'s shares",
                        "started checking the shares from {}",
                    ),
                    DkgWork::MakeDecryptionKey { .. } => {
                        phrases.fixed("started adding up its secret key share")
                    }
                    DkgWork::CheckDecryptionKey { member, .. } => check(
                        &mut phrases,
                        member,
                        Kind::DecryptionKey,
                        "started checking {}'s secret key share proofs",
                        "started checking the secret key share proofs from {}",
                    ),
                    DkgWork::FoldProofs { .. } => {
                        phrases.fixed("started folding its own proofs into one")
                    }
                    DkgWork::CheckKeyshare { member, .. } => check(
                        &mut phrases,
                        member,
                        Kind::Keyshare,
                        "started checking {}'s share of the public key",
                        "started checking the shares of the public key from {}",
                    ),
                    DkgWork::FoldRoster { slot, .. } => phrases.named(
                        "started folding in the node fold of roster slot {}",
                        "started folding in the node folds of roster slots {}",
                        slot.to_string(),
                    ),
                    DkgWork::AggregateKey { .. } => {
                        phrases.fixed("started adding up the committee key")
                    }
                },
                Work::Decryption(work) => match work {
                    DecryptionWork::MakeShares { .. } => {
                        phrases.fixed("started making its decryption share")
                    }
                    DecryptionWork::CheckShares { member, .. } => check(
                        &mut phrases,
                        member,
                        Kind::DecryptionShares,
                        "started checking {}'s decryption share",
                        "started checking the decryption shares from {}",
                    ),
                    DecryptionWork::AggregatePlaintext { shares, .. } => phrases.fixed(format!(
                        "started combining {} checked decryption shares into the plaintext",
                        shares.len()
                    )),
                },
                Work::Accusation(AccusationWork::Verify { proof_type, .. }) => {
                    phrases.fixed(format!(
                        "started checking the accused {} proof itself",
                        proof_name(*proof_type)
                    ))
                }
            },
            Effect::Sign(signing) => {
                // One signature for each proof the node vouches for, or one for its vote.
                let proofs = |of: &str| match signing.hashes.len() {
                    1 => format!("the proof of {of}"),
                    count => format!("the {count} proofs of {of}"),
                };
                let what = match signing.purpose {
                    Purpose::Dkg(DkgSignature::EncryptionKeyProof) => proofs("its encryption key"),
                    Purpose::Dkg(DkgSignature::DealerProofs) => proofs("its shares"),
                    Purpose::Dkg(DkgSignature::DecryptionKeyProofs) => {
                        proofs("its secret key share")
                    }
                    Purpose::Dkg(DkgSignature::FoldAttestation) => {
                        "its fold attestation".to_owned()
                    }
                    Purpose::Decryption(_) => proofs("its decryption share"),
                    Purpose::Accusation(_) => "its vote that the proof fails".to_owned(),
                };
                phrases.fixed(format!("asked the operator key to sign {what}"))
            }
            Effect::Gossip(message)
                if about
                    .again
                    .is_some_and(|again| again.contains(&message.id())) =>
            {
                match &message.body {
                    Body::Dkg(DkgMessage::Shares(shares)) => phrases.named(
                        "sent its shares to {} again",
                        "sent its shares to {} again",
                        names.name(&shares.recipient),
                    ),
                    _ => phrases.fixed(sent_again(message, names)),
                }
            }
            Effect::Gossip(message) => match &message.body {
                Body::Dkg(DkgMessage::Shares(shares)) => phrases.named(
                    "sent its shares to {}",
                    "sent its shares to {}",
                    names.name(&shares.recipient),
                ),
                Body::Dkg(DkgMessage::Ready(dealers)) => {
                    let dealers: Vec<Address> = dealers.iter().map(|d| d.member).collect();
                    phrases.fixed(format!(
                        "announced its Ready report: it verified {}",
                        some(names, &dealers, "dealers")
                    ))
                }
                Body::Dkg(DkgMessage::Roster(dealers)) => {
                    let dealers: Vec<Address> = dealers.iter().map(|d| d.member).collect();
                    phrases.fixed(format!(
                        "proposed the roster: {}",
                        some(names, &dealers, "dealers")
                    ))
                }
                Body::Accusation(AccusationMessage::Accuse {
                    accused,
                    proof_type,
                    ..
                }) => phrases.fixed(format!(
                    "accused {} of a failing {} proof",
                    names.name(accused),
                    proof_name(*proof_type)
                )),
                Body::Accusation(AccusationMessage::Vote(_)) => {
                    phrases.fixed("voted that the accused proof fails")
                }
                body => phrases.fixed(format!("announced its {}", kind_words(body.kind()))),
            },
            Effect::Submit(submission) => phrases.fixed(match &submission.transaction {
                Transaction::SubmitTicket { .. } => {
                    "asked its writer to submit its ticket".to_owned()
                }
                Transaction::FinalizeCommittee => {
                    "asked its writer to finalize the committee".into()
                }
                Transaction::PublishCommittee(_) => {
                    "asked its writer to publish the committee key".into()
                }
                Transaction::PublishPlaintext(_) => {
                    "asked its writer to publish the plaintext".into()
                }
                Transaction::MarkFailed => "asked its writer to mark the E3 failed".into(),
                Transaction::SettleFailure => "asked its writer to settle the failure".into(),
                Transaction::ProposeSlash { accused, .. } => {
                    format!(
                        "asked its writer to propose slashing {}",
                        names.name(accused)
                    )
                }
            }),
            Effect::Fetch(_) => phrases.fixed("asked the availability layer for the ciphertext"),
            Effect::FetchBlobs(fetch) => {
                let kind = fetch.message.body.kind();
                let asked = match fetch.attempt {
                    0 => "asked",
                    _ => "asked again",
                };
                if about.announced == Some(&fetch.message) {
                    phrases.fixed(format!("{asked} for {} blobs", pronoun(kind).1));
                } else {
                    let kind = kind_words(kind);
                    phrases.named(
                        format!("{asked} for the blobs of {{}}'s {kind}"),
                        format!("{asked} for the blobs of the {kind} of {{}}"),
                        names.name(&fetch.message.sender),
                    )
                }
            }
            Effect::ReadEligibility(_) => phrases.fixed("asked the registry who is eligible"),
            // The check's own verdict said so already.
            Effect::Note(note)
                if about.failed && matches!(note.event, Noted::ProofFailed { .. }) => {}
            Effect::Note(note) => phrases.fixed(match &note.event {
                Noted::Ready {
                    reports, committee, ..
                } => match reports {
                    1 => format!("noted that 1 of the {committee} members has reported Ready"),
                    reports => format!(
                        "noted that {reports} of the {committee} members have reported Ready"
                    ),
                },
                Noted::RosterAccepted { .. } if about.roster => "accepted it".to_owned(),
                Noted::RosterAccepted { proposer, dealers } => format!(
                    "accepted {}'s roster: {}",
                    names.name(proposer),
                    some(names, dealers, "dealers")
                ),
                Noted::ProofFailed { member, proof_type } => format!(
                    "found {}'s {} proof failing",
                    names.name(member),
                    proof_name(*proof_type)
                ),
                Noted::DkgFailed { failure, .. } => {
                    format!("stopped its DKG: {}", dkg_failure(*failure))
                }
            }),
        }
    }
    phrases.texts()
}

/// One effect in the past tense: "started checking op 3's shares".
pub fn effect_phrase(effect: &Effect, names: &Names) -> String {
    let phrases = effect_phrases(std::slice::from_ref(effect), names);
    phrases.into_iter().next().unwrap_or_default()
}

/// What became of the node's part in the E3 with a step, beside what the step asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    /// It is somewhere else on its track, and asked for nothing.
    Moved(String),
    /// It holds the E3 no more.
    LetGo,
    /// The committee was finalized without it, so it holds the E3 no more.
    NotSelected,
}

/// One step of an operator's node, for the words about it.
pub struct Turn<'a> {
    pub lane: u64,
    pub e3: Option<u64>,
    pub input: &'a Input,
    /// What admission decided, for an announcement.
    pub admission: Option<&'a str>,
    /// What the deadlines that had passed made it ask for, which every step applies first.
    pub deadlines: &'a [Effect],
    pub effects: &'a [Effect],
    /// How many of its calls a stalled writer holds back.
    pub held: usize,
    /// The messages of this step that the node had sent before, by their ID.
    pub again: &'a BTreeSet<B256>,
    /// What the step changed in whom the node takes for an aggregator, as `handovers` tells it.
    pub handovers: &'a [Handover],
    pub other_e3s: &'a [OtherE3],
    pub after: After,
}

/// Two descriptions of an event: `did` follows the name of its lane in one sentence, and `story`
/// tells the same in full for the inspector.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub did: String,
    pub story: String,
}

/// What a step asked for, told with what it took in: the roster's own notes come first, as the
/// decision before the work, and an effect about the very thing that came in says "it".
fn acts(
    input: Option<&Input>,
    effects: &[Effect],
    again: &BTreeSet<B256>,
    names: &Names,
) -> Vec<String> {
    let roster = |effect: &Effect| matches!(effect, Effect::Gossip(message) if message.body.kind() == Kind::Roster);
    let rank = |effect: &&Effect| match effect {
        Effect::Gossip(message) if message.body.kind() == Kind::Ready => 0,
        Effect::Note(note) if matches!(note.event, Noted::Ready { .. }) => 1,
        effect if roster(effect) => 2,
        Effect::Note(note) if matches!(note.event, Noted::RosterAccepted { .. }) => 3,
        _ => 4,
    };
    let mut ordered: Vec<&Effect> = effects.iter().collect();
    ordered.sort_by_key(rank);
    let checks = effects
        .iter()
        .filter(|effect| matches!(effect, Effect::Run(job) if !job.work.proves()));
    let proposed = match input {
        Some(Input::Announced(message)) => message.body.kind() == Kind::Roster,
        _ => false,
    };
    let about = About {
        announced: match input {
            Some(Input::Announced(message)) => Some(message),
            _ => None,
        },
        checked: match input {
            Some(Input::Peer(message)) if checks.count() == 1 => Some(message),
            _ => None,
        },
        roster: proposed || effects.iter().any(roster),
        failed: match input {
            Some(Input::Job(done)) => failing(&done.result),
            _ => false,
        },
        again: Some(again),
    };
    phrases(ordered, names, &about)
}

/// The short description names one outcome. Prefer decisions other nodes rely on (a call, a message, a
/// roster), then work started here. The inspector tells the whole step in order.
fn headline(turn: &Turn, names: &Names, took: &str) -> String {
    match turn.after {
        After::LetGo => return "let the E3 go: it owes nothing more for it".into(),
        After::NotSelected => return "let the E3 go: it is not on the committee".into(),
        _ => {}
    }
    if let Some(handover) = turn.handovers.first() {
        return handover.words.clone();
    }
    if turn.admission == Some("Hold") {
        return format!("held {} for a chain fact", input_noun(turn.input, names));
    }
    if matches!(turn.input, Input::Job(done) if failing(&done.result)) {
        return took.into();
    }
    let effects = turn.effects.iter().chain(turn.deadlines);
    let priority = |effect: &&Effect| match effect {
        Effect::Submit(_) => 0,
        Effect::Gossip(_) => 1,
        Effect::Note(note)
            if matches!(
                note.event,
                Noted::RosterAccepted { .. } | Noted::DkgFailed { .. }
            ) =>
        {
            2
        }
        Effect::Note(_) => 4,
        _ => 3,
    };
    let Some(main) = effects.clone().min_by_key(priority) else {
        return took.into();
    };
    let words = if let Effect::Gossip(message) = main {
        if message.body.kind() == Kind::Shares {
            let resend = turn.again.contains(&message.id());
            let recipients: Vec<_> = effects
                .filter_map(|effect| match effect {
                    Effect::Gossip(other)
                        if other.e3 == message.e3 && turn.again.contains(&other.id()) == resend =>
                    {
                        match &other.body {
                            Body::Dkg(DkgMessage::Shares(shares)) => Some(shares.recipient),
                            _ => None,
                        }
                    }
                    _ => None,
                })
                .collect();
            let to = some(names, &recipients, "members");
            let again = if resend { " again" } else { "" };
            format!("sent its shares to {to}{again}")
        } else if turn.again.contains(&message.id()) {
            sent_again(message, names)
        } else {
            effect_phrase(main, names)
        }
    } else {
        effect_phrase(main, names)
    };
    if turn.held > 0 {
        format!("{words}; its writer is stalled")
    } else {
        words
    }
}

/// One operator's step: what it took in, and what that made it do.
pub fn told(turn: &Turn, names: &Names) -> Told {
    let took = input_phrase(turn.input, names);
    let hold = turn.admission == Some("Hold");
    let mut passed = Vec::new();
    for group in turn.deadlines.chunk_by(|a, b| a.e3() == b.e3()) {
        let e3 = e3_number(&group[0].e3());
        let actions = acts(None, group, turn.again, names);
        if Some(e3) == turn.e3 {
            passed.extend(actions);
        } else {
            passed.push(format!("{} for E3 {e3}", series(&actions)));
        }
    }
    let asked = acts(Some(turn.input), turn.effects, turn.again, names);
    let stalled = match turn.held {
        0 => None,
        1 => Some("its stalled writer holds the call back"),
        _ => Some("its stalled writer holds the calls back"),
    };

    let did = headline(turn, names, &took);

    let mut story = format!("op {} {took}.", turn.lane);
    if hold {
        story.push_str(" It holds the message until the chain fact that lets it judge it.");
    }
    // A handover can follow an expulsion as well as an expired timer.
    for handover in turn.handovers {
        story.push_str(&format!(" It {}.", handover.words));
    }
    for other in turn.other_e3s {
        for handover in &other.change.handovers {
            story.push_str(&format!(" For E3 {} it {}.", other.e3, handover.words));
        }
        if other.change.before != other.change.after {
            match &other.change.after {
                Some(after) => {
                    story.push_str(&format!(" Its work on E3 {} is now at: {after}.", other.e3))
                }
                None => story.push_str(&format!(
                    " It lets E3 {} go: it owes nothing more for it.",
                    other.e3
                )),
            }
        }
    }
    // A timer brings nothing but the times that have passed: what they ask for is all it does.
    let woke = matches!(turn.input, Input::Tick);
    if !passed.is_empty() && woke {
        story.push_str(&format!(" It {}.", series(&passed)));
    } else if !passed.is_empty() {
        story.push_str(&format!(
            " A time it was waiting for had passed, so first it {}.",
            series(&passed)
        ));
    }
    if !asked.is_empty() {
        let lead = if passed.is_empty() { "It" } else { "Then it" };
        story.push_str(&format!(" {lead} {}.", series(&asked)));
    }
    if turn
        .effects
        .iter()
        .any(|e| matches!(e, Effect::Gossip(m) if m.body.kind() == Kind::Accusation))
    {
        story.push_str(" The accusation carries its signed vote.");
    }
    if let Some(stalled) = stalled {
        story.push_str(&format!(" {}.", capital(stalled)));
    }
    let quiet = passed.is_empty()
        && asked.is_empty()
        && turn.handovers.is_empty()
        && turn.other_e3s.is_empty()
        && !hold;
    match &turn.after {
        After::LetGo => story.push_str(" It lets the E3 go: it owes nothing more for it."),
        After::NotSelected => story.push_str(" It is not on the committee, so it lets the E3 go."),
        After::Moved(label) if quiet => story.push_str(&format!(" It is now at: {label}.")),
        After::Nothing | After::Moved(_) if quiet => story.push_str(match turn.input {
            Input::Tick => " Nothing was due any more.",
            _ => " Nothing follows from it yet.",
        }),
        After::Nothing | After::Moved(_) => {}
    }
    // The node's own name, where a phrase says whose thing it is, or who is accused.
    let me = format!("op {}", turn.lane);
    let own = |text: String| {
        text.replace(&format!("{me}'s"), "its own")
            .replace(&format!("accuse {me} of"), "accuse it of")
            .replace(&format!("accusation of {me} ("), "accusation of it (")
    };
    Told {
        did: own(did),
        story: format!("{me}{}", own(story[me.len()..].to_owned())),
    }
}
