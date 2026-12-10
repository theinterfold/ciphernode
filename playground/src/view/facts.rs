// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! What a node holds, as short facts in plain words: where it is with an E3, whose keys and shares
//! it has, the roster, its timers. Each fact is read from the node's state and says nothing the
//! state does not hold: who is in a set and who is not, never why.

use super::{list, place_at, proof_words, Names, Tree};
use alloy_primitives::Address;
use e3_protocol::{
    decryption::DecryptionFailure,
    dkg::{DkgFailure, DkgTiming},
    node::{Node, Stage},
    E3Id, Machine,
};
use serde::Serialize;

/// One thing the node holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Fact {
    /// The part of the card it belongs to: `where`, `selection`, `dkg`, `decryption`,
    /// `accusations`, `keeps` or `node`.
    pub group: &'static str,
    pub name: String,
    pub value: String,
    /// What it was before the step, if the step changed it: empty when the fact is new.
    pub was: Option<String>,
}

struct Facts<'a> {
    names: &'a Names,
    me: Address,
    facts: Vec<Fact>,
}

impl Facts<'_> {
    fn add(&mut self, group: &'static str, name: impl Into<String>, value: impl Into<String>) {
        self.facts.push(Fact {
            group,
            name: name.into(),
            value: value.into(),
            was: None,
        });
    }

    /// An operator by its name, and whether it is this node.
    fn name(&self, address: &Address) -> String {
        match *address == self.me {
            true => format!("{} (itself)", self.names.name(address)),
            false => self.names.name(address),
        }
    }

    /// "op 4 (itself), op 3 and op 1".
    fn all(&self, addresses: &[Address]) -> String {
        let named: Vec<String> = addresses.iter().map(|a| self.name(a)).collect();
        list(&named)
    }

    /// "op 4, op 3 and op 1", where which of them is this node does not matter.
    fn plain(&self, addresses: &[Address]) -> String {
        let named: Vec<String> = addresses.iter().map(|a| self.names.name(a)).collect();
        list(&named)
    }
}

/// The facts of `after` with what each was in `before`: a fact whose value changed says its old
/// one, and a new fact says it had none.
pub fn changed(mut before: Vec<Fact>, mut after: Vec<Fact>) -> (Vec<Fact>, Vec<Fact>) {
    for fact in &mut after {
        let old = before
            .iter()
            .position(|old| old.group == fact.group && old.name == fact.name)
            .map(|index| before.remove(index));
        fact.was = match old {
            Some(old) if old.value == fact.value => None,
            Some(old) => Some(old.value),
            None => Some(String::new()),
        };
    }
    (after, before)
}

/// What `node` holds for `e3`, or of itself when no E3 is named.
pub fn facts(node: &Node, e3: Option<&E3Id>, me: Address, names: &Names) -> Vec<Fact> {
    let mut out = Facts {
        names,
        me,
        facts: Vec::new(),
    };
    match e3 {
        Some(id) => match node.e3(id) {
            Some(state) => {
                let tree = Tree::of(state);
                let label = place_at(state, Some(&tree)).progress.label;
                let size = state.params.committee_size.values();
                let state = E3State {
                    tree,
                    stage: state.stage,
                    dkg_failure: state.dkg.as_ref().and_then(|dkg| dkg.failure()),
                    decryption_failure: state.decryption.as_ref().and_then(|d| d.failure()),
                    threshold: size.threshold,
                    label,
                };
                state.tell(&mut out);
            }
            None => out.add(
                "where",
                "This node",
                format!("holds nothing for E3 {}", super::e3_number(id)),
            ),
        },
        None => of_node(node, &mut out),
    }
    let wakes = match node.next_deadline() {
        Some(at) => format!("at {at} s, unless an input comes first"),
        None => "at no set time: it waits for an input".into(),
    };
    out.add("node", "It wakes up", wakes);
    let held = node.held_messages();
    if held > 0 {
        let messages = match held {
            1 => "1 message waits".to_owned(),
            held => format!("{held} messages wait"),
        };
        out.add(
            "node",
            "In the hold",
            format!("{messages} for the chain fact that lets the node judge it"),
        );
    }
    out.facts
}

/// The node itself, for a step that is about no E3.
fn of_node(node: &Node, out: &mut Facts) {
    let held: Vec<String> = node
        .held()
        .map(|e3| format!("E3 {}", super::e3_number(e3)))
        .collect();
    let holds = match held.is_empty() {
        true => "none".to_owned(),
        false => list(&held),
    };
    let work = if node.draining() {
        "draining: it finishes the E3s it holds and takes no new request"
    } else if held.is_empty() {
        "waiting for a request"
    } else {
        "following the chain and the E3s it holds"
    };
    out.add("where", "This node", work);
    out.add("node", "E3s it holds", holds);
    for (chain, operators) in node.registry_sizes() {
        let (active, listed) = node.standing(chain);
        let standing = match (active, listed) {
            (true, true) => "this operator is active and listed",
            (true, false) => "this operator is active, and not listed",
            (false, true) => "this operator is listed, and not active",
            (false, false) => "this operator is neither active nor listed",
        };
        let listed = match operators {
            1 => "1 operator".to_owned(),
            operators => format!("{operators} operators"),
        };
        out.add(
            "node",
            "Its copy of the registry",
            format!("{listed}; {standing}"),
        );
        if let Some(position) = node.applied(chain) {
            out.add(
                "node",
                "The chain's log, read up to",
                format!("block {}, log {}", position.block, position.log_index),
            );
        }
    }
}

struct E3State {
    tree: Tree,
    stage: Stage,
    dkg_failure: Option<DkgFailure>,
    decryption_failure: Option<DecryptionFailure>,
    /// T: one share more decrypts.
    threshold: usize,
    label: String,
}

impl E3State {
    fn tell(&self, out: &mut Facts) {
        let stage = match self.stage {
            Stage::Requested => "requested: it has no committee yet",
            Stage::CommitteeFinalized => "the committee is finalized, and its DKG runs",
            Stage::KeyPublished => "the key is published; the ciphertext is due next",
            Stage::CiphertextReady => "the ciphertext is published, and the committee decrypts",
            Stage::Complete => "complete",
            Stage::Failed => "failed",
        };
        out.add("where", "The E3 on chain, as it read it", stage);
        out.add("where", "This node", &self.label);
        let deadline = self
            .tree
            .get("deadlines")
            .entries()
            .iter()
            .find_map(|(stage, at)| {
                (stage.variant() == super::variant(&self.stage))
                    .then(|| at.number())
                    .flatten()
            });
        if let Some(at) = deadline {
            out.add(
                "where",
                "The stage's deadline",
                format!("after {at} s, if the E3 is still here, the nodes can ask the chain to mark it failed in their turns"),
            );
        }
        self.selection(out);
        if !self.tree.get("dkg").is_unit() {
            self.dkg(out);
        }
        if !self.tree.get("decryption").is_unit() {
            self.decryption(out);
        }
        self.accusations(out);
        self.keeps(out);
    }

    fn selection(&self, out: &mut Facts) {
        let selection = self.tree.get("selection");
        let ticket = match selection.variant() {
            "Unseeded" => "none: the seed has not come".to_owned(),
            "Seeded" => "none: it has the seed, and submitted no ticket".to_owned(),
            "Reading" => {
                let by = selection.get("by").number().unwrap_or_default();
                format!("none yet: it asked the registry who is eligible, and waits until {by} s")
            }
            "Ticketed" => {
                let number = selection.get("number").number().unwrap_or_default();
                let rank = selection.get("rank").number().unwrap_or_default() + 1;
                let deadline = selection.get("deadline").number().unwrap_or_default();
                format!(
                    "ticket {number}, submitted: place {rank} in the ranking it worked out; \
                     tickets close at {deadline} s"
                )
            }
            _ => return,
        };
        out.add("selection", "Its ticket", ticket);
        let members = self.tree.get("dkg").get("members").addresses();
        if members.is_empty() {
            return;
        }
        let parties: Vec<String> = members
            .iter()
            .enumerate()
            .map(|(party, member)| format!("{} as party {party}", out.name(member)))
            .collect();
        out.add("selection", "The committee", list(&parties));
    }

    fn dkg(&self, out: &mut Facts) {
        let dkg = self.tree.get("dkg");
        let members = dkg.get("members").addresses();
        let others: Vec<Address> = members.iter().copied().filter(|m| *m != out.me).collect();
        if let Some(failure) = self.dkg_failure {
            let why = match failure {
                DkgFailure::StartedAfterKeyCutoff => {
                    "it read the finalized committee at or after the key cutoff"
                }
                DkgFailure::TooFewKeys => {
                    "at the key cutoff, fewer than H keys were valid, or its own was not sent"
                }
                DkgFailure::Expelled => "the chain expelled it",
                DkgFailure::RosterMemberExpelled => {
                    "the chain expelled a roster member before the key was published"
                }
                DkgFailure::TooFewValidDecryptionKeys => {
                    "T or fewer roster members have a valid secret key share"
                }
                DkgFailure::DeadlinePassed => "the DKG deadline passed",
            };
            out.add("dkg", "Its DKG stopped", why);
        }

        // Step 1: the first key each member signed, and those that passed their check.
        let keys = dkg.get("keys");
        let valid = keys.get("valid").addresses();
        let received = keys.get("received").addresses();
        let unsettled: Vec<Address> = without(&received, &valid);
        let missing: Vec<Address> = without(&without(&others, &valid), &received);
        let mut told = Vec::new();
        if !valid.is_empty() {
            told.push(format!("valid: {}", out.all(&valid)));
        }
        if !unsettled.is_empty() {
            told.push(format!(
                "received, and not valid so far: {}",
                out.all(&unsettled)
            ));
        }
        if !missing.is_empty() {
            told.push(format!("none from {}", out.all(&missing)));
        }
        out.add("dkg", "1 · Encryption keys", sentence(told, "none yet"));

        // Step 2: the first shares each dealer sent this node, and each one's verdict.
        let shares = dkg.get("shares");
        let dealt = shares.get("received").addresses();
        let judged = verdicts(shares.get("checked"));
        let mut told = settled(out, &dealt, &judged, "verified");
        let missing = without(&others, &dealt);
        if !missing.is_empty() {
            told.push(format!("none from {}", out.all(&missing)));
        }
        if shares.get("checkpoint_passed").flag() {
            told.push("the share checkpoint has passed".into());
        }
        out.add("dkg", "2 · Shares dealt to it", sentence(told, "none yet"));

        // Step 3: the latest Ready report of each member.
        let ready = dkg.get("ready").entries();
        let reports = ready
            .iter()
            .filter_map(|(reporter, dealers)| {
                let members = dealer_members(dealers);
                Some((out.name(&reporter.address()?), out.plain(&members)))
            })
            .collect::<Vec<_>>();
        if members.len() > 6 && !reports.is_empty() {
            out.add(
                "dkg",
                "3 · Ready reports",
                format!("from {} of the {} members", reports.len(), members.len()),
            );
            for (reporter, dealers) in reports {
                out.add(
                    "dkg",
                    format!("3 · Ready report from {reporter}"),
                    format!("verified {dealers}"),
                );
            }
        } else {
            let reports = reports
                .into_iter()
                .map(|(who, dealers)| format!("{who} verified {dealers}"))
                .collect();
            out.add("dkg", "3 · Ready reports", sentence(reports, "none yet"));
        }

        // Step 4: the roster this node accepted, or who proposed one so far.
        let rosters = dkg.get("rosters");
        let accepted = rosters.get("accepted");
        let roster = dealer_members(accepted.get("dealers"));
        let proposers = rosters.get("proposed").addresses();
        let told = match (accepted.get("proposer").address(), proposers.is_empty()) {
            (Some(proposer), _) => format!(
                "{}: proposed by {}, and accepted by this node",
                out.all(&roster),
                out.name(&proposer)
            ),
            (None, false) => format!("none accepted yet; proposed by {}", out.all(&proposers)),
            (None, true) => "none yet".to_owned(),
        };
        out.add("dkg", "4 · The roster", told);
        if accepted.is_unit() {
            if let Some(round) = round(out, rosters.get("failover"), true) {
                out.add("dkg", "Who proposes the roster", round);
            }
        }

        // Step 5: this node's key share, and the others' proofs of theirs.
        let in_roster = roster.contains(&out.me);
        let key = if !dkg.get("sealed_key").is_unit() {
            "made: the roster's shares added up, and sealed in the blob store"
        } else if dkg.get("phase").variant() == "SigningDecryptionKey" {
            "made; its proofs are being signed"
        } else if accepted.is_unit() {
            "none yet: there is no roster to add up"
        } else if in_roster {
            "not made yet"
        } else {
            "none: this node is outside the roster"
        };
        out.add("dkg", "5 · Its secret key share", key);
        let proofs = dkg.get("decryption_keys");
        let proved = proofs.get("received").addresses();
        let checked = verdicts(proofs.get("checked"));
        if !proved.is_empty() || !accepted.is_unit() {
            // Acceptance dispatches checks of the stored roster members' proofs. Earlier
            // arrivals are just kept until the roster tells the node whose proofs to check.
            let told = if accepted.is_unit() {
                vec![format!(
                    "received from {}; waiting for the roster",
                    out.all(&proved)
                )]
            } else {
                settled(out, &proved, &checked, "valid")
            };
            out.add(
                "dkg",
                "5 · The others' proofs of their secret key shares",
                sentence(told, "none yet"),
            );
        }

        // Steps 6 and 7: what the roster members send for the aggregator, which every member keeps.
        let aggregation = dkg.get("aggregation");
        let keyshares = aggregation.get("keyshares").addresses();
        let folds = aggregation.get("folds").addresses();
        if !keyshares.is_empty() || !accepted.is_unit() {
            let held = match keyshares.is_empty() {
                true => "none yet".to_owned(),
                false => format!("from {}", out.all(&keyshares)),
            };
            out.add("dkg", "6 · Shares of the public key", held);
        }
        let own_fold = match dkg.get("fold").variant() {
            "Folding" => "its own is being made",
            "Signing" => "its own is made; the operator key is signing the fold attestation",
            "Sent" => "its own is sent",
            _ => "",
        };
        if !folds.is_empty() || !own_fold.is_empty() {
            let mut told = Vec::new();
            if !folds.is_empty() {
                told.push(format!("from {}", out.all(&folds)));
            }
            if !own_fold.is_empty() {
                told.push(own_fold.to_owned());
            }
            out.add("dkg", "7 · Node folds", sentence(told, "none yet"));
        }

        // Step 8: the aggregator's own work, and whose turn it is.
        let work = aggregation.get("work");
        let aggregating = match work.variant() {
            "Building" => {
                let checked = verdicts(work.get("verdicts"));
                let good: Vec<Address> = checked
                    .iter()
                    .filter(|(_, ok)| *ok)
                    .map(|(a, _)| *a)
                    .collect();
                let filled = work.get("filled").number().unwrap_or_default();
                let mut told = vec!["this node aggregates".to_owned()];
                if !good.is_empty() {
                    told.push(format!(
                        "shares of the public key found valid: {}",
                        out.all(&good)
                    ));
                }
                told.push(format!(
                    "{filled} of the roster's {} folds folded together",
                    roster.len()
                ));
                Some(told.join("; "))
            }
            "Aggregating" => Some("this node adds up the committee key, and proves it".to_owned()),
            "Submitted" => {
                Some("this node asked its writer to publish the committee key".to_owned())
            }
            _ => None,
        };
        if dkg.get("published").flag() {
            out.add("dkg", "8 · The committee key", "published on chain");
        } else if let Some(told) = aggregating {
            out.add("dkg", "8 · The committee key", told);
        }
        if !dkg.get("published").flag() {
            if let Some(round) = round(out, aggregation.get("failover"), true) {
                out.add("dkg", "Who publishes the key", round);
            }
        }
        let expelled = dkg.get("expelled").addresses();
        if !expelled.is_empty() {
            out.add("dkg", "Expelled by the chain", out.all(&expelled));
        }
        let timing = dkg.get("timing");
        let numbers = (
            timing.get("deadline").number(),
            timing.get("window").number(),
        );
        if let (Some(deadline), Some(window)) = numbers {
            let timing = DkgTiming {
                deadline,
                window,
                finalized_block: 0,
            };
            out.add(
                "dkg",
                "The DKG's clock",
                format!(
                    "a key counts until {} s; from {} s nobody waits for a missing dealer; the \
                     deadline is {deadline} s",
                    timing.key_cutoff(),
                    timing.share_checkpoint()
                ),
            );
        }
    }

    fn decryption(&self, out: &mut Facts) {
        let decryption = self.tree.get("decryption");
        if let Some(failure) = self.decryption_failure {
            let why = match failure {
                DecryptionFailure::TooFewShares => {
                    "fewer than T + 1 roster members can still give a valid share"
                }
                DecryptionFailure::DeadlinePassed => "the decryption deadline passed",
            };
            out.add("decryption", "Its decryption stopped", why);
        }
        let roster = decryption.get("roster").addresses();
        out.add("decryption", "The roster, from the chain", out.all(&roster));
        let key = match decryption.get("key").is_unit() {
            false => "usable: it was added up over the roster the chain published",
            true => "none for this roster: it sends no decryption share",
        };
        out.add("decryption", "Its secret key share", key);
        let ciphertext = decryption.get("ciphertext");
        let deadline = ciphertext.get("deadline").number().unwrap_or_default();
        let told = match (ciphertext.is_unit(), ciphertext.get("blob").is_unit()) {
            (true, _) => "not published yet".to_owned(),
            (false, true) => {
                format!("published, and its bytes are on their way; the plaintext is due by {deadline} s")
            }
            (false, false) => format!(
                "fetched, and checked against the chain's hash; the plaintext is due by {deadline} s"
            ),
        };
        out.add("decryption", "The ciphertext", told);
        let own = match decryption.get("own").variant() {
            "Making" => "being made",
            "Signing" => "made; the operator key is signing the decryption share proofs",
            "Sent" => "sent",
            _ => "not made",
        };
        out.add("decryption", "Its decryption share", own);
        let shares = decryption.get("shares").addresses();
        let needed = self.threshold + 1;
        let held = match shares.is_empty() {
            true => format!("none yet; {needed} are needed to decrypt"),
            false => format!("from {}; {needed} are needed to decrypt", out.all(&shares)),
        };
        out.add("decryption", "Decryption shares it holds", held);
        let work = decryption.get("aggregation");
        let aggregating = match work.variant() {
            "Checking" => {
                let checking = work.get("dispatched").addresses();
                let checked = verdicts(work.get("verdicts"));
                let mut told = settled(out, &checking, &checked, "valid");
                told.insert(0, "this node aggregates".to_owned());
                Some(told.join("; "))
            }
            "Combining" => Some(format!(
                "this node combines {needed} checked shares into the plaintext"
            )),
            "Submitted" => Some("this node asked its writer to publish the plaintext".to_owned()),
            _ => None,
        };
        if let Some(told) = aggregating {
            out.add("decryption", "The plaintext", told);
        }
        if work.variant() != "Submitted" {
            let timed = work.variant() == "Idle" && self.decryption_failure.is_none();
            if let Some(round) = round(out, decryption.get("failover"), timed) {
                out.add("decryption", "Who publishes the plaintext", round);
            }
        }
    }

    fn accusations(&self, out: &mut Facts) {
        let accusations = self.tree.get("accusations");
        let quorum = accusations.get("quorum").number().unwrap_or_default();
        for (_, case) in accusations.get("cases").entries() {
            let Some(accused) = case.get("accused").address() else {
                continue;
            };
            let proof = proof_words(case.get("proof_type").variant());
            let voters = case.get("votes").addresses();
            let mut told = match voters.is_empty() {
                true => format!("no vote yet; {quorum} convict"),
                false => format!(
                    "{} of the {quorum} votes that convict, from {}",
                    voters.len(),
                    out.all(&voters)
                ),
            };
            let evidence = case.get("evidence");
            if evidence.variant() == "Found" {
                let slash = evidence.get("slash");
                told.push_str(match slash.variant() {
                    "Sent" => {
                        "; this node found the proof failing and asked its writer to propose the slash"
                    }
                    "Due" => "; this node found the proof failing, and sends the slash in its turn",
                    _ => "; this node found the proof failing itself",
                });
            }
            out.add(
                "accusations",
                format!("Against {}, for its {proof} proof", out.name(&accused)),
                told,
            );
        }
        let convicted = accusations.get("convicted").addresses();
        if !convicted.is_empty() {
            out.add(
                "accusations",
                "Convicted here",
                format!(
                    "{}: this node skips it when it names an aggregator",
                    out.all(&convicted)
                ),
            );
        }
        let expelled = accusations.get("expelled").addresses();
        if !expelled.is_empty() {
            out.add("accusations", "Expelled by the chain", out.all(&expelled));
        }
    }

    /// What the node keeps going for the E3: re-sends, fetches, its calls, and its end.
    fn keeps(&self, out: &mut Facts) {
        let sent: Vec<String> = self
            .tree
            .get("resend")
            .get("sent")
            .entries()
            .iter()
            .map(|(slot, _)| match slot.variant() {
                "EncryptionKey" => "its encryption key".to_owned(),
                "Shares" => match slot.inside().address() {
                    Some(recipient) => format!("its shares for {}", out.names.name(&recipient)),
                    None => "its shares".to_owned(),
                },
                "Ready" => "its Ready report".to_owned(),
                "Roster" => "its roster".to_owned(),
                "DecryptionKey" => "the proofs of its secret key share".to_owned(),
                "Keyshare" => "its share of the public key".to_owned(),
                "NodeFold" => "its node fold".to_owned(),
                "DecryptionShares" => "its decryption share".to_owned(),
                "Accusation" => "an accusation or a vote".to_owned(),
                other => other.to_owned(),
            })
            .collect();
        if !sent.is_empty() {
            out.add(
                "keeps",
                "It sends again, while each is still of use",
                list(&sent),
            );
        }
        let fetching: Vec<String> = self
            .tree
            .get("fetching")
            .entries()
            .iter()
            .filter_map(|(key, fetch)| {
                let [sender, kind] = key.items() else {
                    return None;
                };
                let sender = out.names.name(&sender.address()?);
                let words = super::kind_name(kind.variant());
                let attempt = fetch.get("attempt").number().unwrap_or_default() + 1;
                let state = match fetch.get("running").flag() {
                    true => format!("try {attempt} runs"),
                    false => format!("try {attempt} failed, and it waits for a re-send"),
                };
                Some(format!("{sender}'s {words} ({state})"))
            })
            .collect();
        if !fetching.is_empty() {
            out.add("keeps", "It fetches the blobs of", list(&fetching));
        }
        let calls: Vec<String> = self
            .tree
            .get("calls")
            .entries()
            .iter()
            .filter(|(_, call)| !call.get("made").is_unit())
            .map(|(duty, _)| {
                match duty.variant() {
                    "Finalize" => "choose the committee",
                    "MarkFailed" => "mark the E3 failed",
                    "Settle" => "settle the failure",
                    other => other,
                }
                .to_owned()
            })
            .collect();
        if !calls.is_empty() {
            out.add("keeps", "Calls it made in its turn", list(&calls));
        }
        let end = self.tree.get("end");
        let told = match end.variant() {
            "Completed" => Some(match end.get("evidence_until").number() {
                Some(until) => format!(
                    "the chain completed the E3; this node keeps it until {until} s at most, for \
                     evidence still on its way"
                ),
                None => "the chain completed the E3".to_owned(),
            }),
            "Failed" => {
                let failure = end.inside();
                let at = failure.get("at").number().unwrap_or_default();
                let until = failure.get("accusable_until").number().unwrap_or_default();
                let settled = match failure.get("settled").flag() {
                    true => "settled",
                    false => "not settled yet",
                };
                let released = match failure.get("released").flag() {
                    true => "released by governance",
                    false => "not released by governance yet",
                };
                Some(format!(
                    "the chain failed the E3 at {at} s; {settled}; {released}; an accusation can \
                     still come until {until} s"
                ))
            }
            _ => None,
        };
        if let Some(told) = told {
            out.add("keeps", "The end", told);
        }
    }
}

fn dealer_members(dealers: &Tree) -> Vec<Address> {
    dealers
        .items()
        .iter()
        .filter_map(|dealer| dealer.get("member").address())
        .collect()
}

/// The addresses of `all` that are not in `taken`, in their order.
fn without(all: &[Address], taken: &[Address]) -> Vec<Address> {
    let left = all.iter().filter(|address| !taken.contains(address));
    left.copied().collect()
}

/// Each member's verdict in a map of them.
fn verdicts(map: &Tree) -> Vec<(Address, bool)> {
    let entries = map.entries().iter();
    entries
        .filter_map(|(member, ok)| Some((member.address()?, ok.flag())))
        .collect()
}

/// What became of what each of `from` sent: found `good`, found not to pass its check, or still
/// being checked.
fn settled(out: &Facts, from: &[Address], verdicts: &[(Address, bool)], good: &str) -> Vec<String> {
    let of = |wanted: bool| -> Vec<Address> {
        let found = verdicts.iter().filter(|(_, ok)| *ok == wanted);
        found.map(|(member, _)| *member).collect()
    };
    let judged: Vec<Address> = verdicts.iter().map(|(member, _)| *member).collect();
    let checking = without(from, &judged);
    let mut told = Vec::new();
    if !of(true).is_empty() {
        told.push(format!("{good}: {}", out.all(&of(true))));
    }
    if !of(false).is_empty() {
        told.push(format!("did not pass the check: {}", out.all(&of(false))));
    }
    if !checking.is_empty() {
        told.push(format!("being checked: {}", out.all(&checking)));
    }
    told
}

/// Who aggregates a phase now, by this node's clock, and until when.
fn round(out: &Facts, failover: &Tree, timed: bool) -> Option<String> {
    let round = failover.get("round");
    let aggregator = round.get("aggregator").address()?;
    let mut told = match (timed, round.get("deadline").number()) {
        (false, _) => out.name(&aggregator),
        (true, Some(deadline)) => format!(
            "{}, until {deadline} s by this node's clock; then the next member in party order",
            out.name(&aggregator)
        ),
        (true, None) => format!("{}: no member is left to take over", out.name(&aggregator)),
    };
    let convicted = failover.get("convicted").addresses();
    if !convicted.is_empty() {
        told.push_str(&format!("; never {}, convicted here", out.all(&convicted)));
    }
    Some(told)
}

fn sentence(parts: Vec<String>, empty: &str) -> String {
    match parts.is_empty() {
        true => empty.to_owned(),
        false => parts.join("; "),
    }
}
