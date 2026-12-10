// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! The contracts, as the playground models them: the registry ranks tickets and takes the first
//! key, the Interfold contract takes the first plaintext and fails a stalled stage, and the
//! slashing manager expels a member that H members vote against, while their votes' window lasts
//! and until governance releases the E3. Like the simulator's model, it does not validate
//! Solidity, proofs or signatures.

use crate::settings::Terms;
use alloy_primitives::{Address, U256};
use e3_committee::CiphernodesCommitteeSize;
use e3_protocol::{
    dkg::{DkgTiming, KeyAnchor},
    node::{
        ChainFact, CommitteeRequest, CommitteeSeed, CryptoParams, DataRef, FailureReason, Stage,
        Transaction,
    },
    selection::ticket_score,
    testing::{params, ATTESTATION, INTERFOLD, REQUEST},
    BlobRef, E3Id, UnixSecs,
};
use std::collections::{BTreeMap, BTreeSet};

/// Governance releases a settled failure's slashing dependencies this long after the settlement.
pub const RELEASE_DELAY: UnixSecs = 60;

/// What the contracts keep for one E3.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Request {
    pub e3: E3Id,
    pub params: CryptoParams,
    pub requested_at: UnixSecs,
    pub committee_deadline: UnixSecs,
    pub seed: Option<U256>,
    /// Each submitter's ticket and its score; the lowest scores win.
    pub tickets: BTreeMap<Address, (u64, U256)>,
    /// Ascending by address: a party's ID is its index.
    pub committee: Option<Vec<Address>>,
    pub dkg_deadline: Option<UnixSecs>,
    pub key: Option<Published>,
    pub plaintext: Option<Published>,
    pub stage: Stage,
    /// When each stage was reached.
    pub stages: Vec<(Stage, UnixSecs)>,
    /// When the stage the E3 is in times out, and why.
    pub timeout: (UnixSecs, FailureReason),
    pub failed: Option<FailureReason>,
    pub settled: bool,
    pub released: bool,
    pub expelled: BTreeSet<Address>,
    /// What the request fixed for its windows and its computation.
    pub terms: Terms,
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Published {
    pub by: Address,
    /// The roster, for a key.
    pub roster: Vec<Address>,
    pub blob: BlobRef,
}

impl Request {
    pub fn size(&self) -> CiphernodesCommitteeSize {
        self.params.committee_size
    }

    /// How long the requester computes after the key's publication, if it ever publishes.
    pub fn compute(&self) -> Option<UnixSecs> {
        self.terms.compute
    }

    fn reach(&mut self, stage: Stage, now: UnixSecs) {
        self.stage = stage;
        self.stages.push((stage, now));
    }

    pub(crate) fn ended(&self) -> bool {
        self.failed.is_some() || self.stage == Stage::Complete
    }

    pub(crate) fn accepts_ciphertext(&self, now: UnixSecs) -> Result<(), Refusal> {
        if self.ended() {
            return Err("the E3 has ended");
        }
        if self.stage != Stage::KeyPublished {
            return Err("no key to compute under");
        }
        if now > self.timeout.0 {
            return Err("after the compute deadline");
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Contracts {
    pub requests: BTreeMap<E3Id, Request>,
}

/// Why the contracts took a call without a fact the nodes read.
pub type Refusal = &'static str;

impl Contracts {
    /// The requester's `request` call: the E3, on `terms`.
    pub fn request(&mut self, e3: E3Id, terms: Terms, now: UnixSecs) -> ChainFact {
        let committee_deadline = now + terms.tickets;
        let params = params(terms.size.committee());
        let request = CommitteeRequest {
            time: now,
            dkg_window: terms.dkg,
            ..REQUEST
        };
        self.requests.insert(
            e3,
            Request {
                e3,
                params,
                requested_at: now,
                committee_deadline,
                seed: None,
                tickets: BTreeMap::new(),
                committee: None,
                dkg_deadline: None,
                key: None,
                plaintext: None,
                stage: Stage::Requested,
                stages: vec![(Stage::Requested, now)],
                timeout: (committee_deadline, FailureReason::CommitteeFormationTimeout),
                failed: None,
                settled: false,
                released: false,
                expelled: BTreeSet::new(),
                terms,
            },
        );
        ChainFact::E3Requested {
            e3,
            params,
            interfold: INTERFOLD,
            attestation: ATTESTATION,
            request,
            committee_deadline,
            seed: None,
        }
    }

    /// The randomness provider's fulfillment: the registry accepts the seed.
    pub fn seed(&mut self, e3: E3Id, seed: U256) -> Result<ChainFact, Refusal> {
        let request = self.requests.get_mut(&e3).ok_or("no such request")?;
        if request.seed.is_some() {
            return Err("the seed is set");
        }
        request.seed = Some(seed);
        Ok(ChainFact::SeedReady {
            e3,
            seed: CommitteeSeed {
                seed,
                deadline: request.committee_deadline,
            },
        })
    }

    /// The requester publishes the computation's output under the committee key.
    pub fn ciphertext(
        &mut self,
        e3: E3Id,
        ciphertext: BlobRef,
        now: UnixSecs,
    ) -> Result<ChainFact, Refusal> {
        let request = self.requests.get_mut(&e3).ok_or("no such request")?;
        request.accepts_ciphertext(now)?;
        let deadline = now + request.terms.decryption_window;
        request.reach(Stage::CiphertextReady, now);
        request.timeout = (deadline, FailureReason::DecryptionTimeout);
        Ok(ChainFact::CiphertextReady {
            e3,
            ciphertext: DataRef {
                hash: ciphertext.hash,
                locator: Default::default(),
            },
            deadline,
        })
    }

    /// Governance closes a settled failure in its slashing manager.
    pub fn release(&mut self, e3: E3Id) -> Result<ChainFact, Refusal> {
        let request = self.requests.get_mut(&e3).ok_or("no such request")?;
        if std::mem::replace(&mut request.released, true) {
            return Err("already released");
        }
        Ok(ChainFact::DependenciesReleased { e3 })
    }

    /// An operator's call. `Ok` holds the facts the call logs, which may be none.
    pub fn execute(
        &mut self,
        sender: Address,
        e3: E3Id,
        transaction: &Transaction,
        now: UnixSecs,
    ) -> Result<Vec<ChainFact>, Refusal> {
        let request = self.requests.get_mut(&e3).ok_or("no such request")?;
        Self::execute_on(request, sender, transaction, now)
    }

    /// Also used on a copy when checking whether a pending call can still log a fact.
    pub(crate) fn execute_on(
        request: &mut Request,
        sender: Address,
        transaction: &Transaction,
        now: UnixSecs,
    ) -> Result<Vec<ChainFact>, Refusal> {
        let e3 = request.e3;
        let fact = match transaction {
            Transaction::SubmitTicket { ticket } => {
                let seed = request.seed.ok_or("no seed yet")?;
                if request.ended() || request.committee.is_some() {
                    return Err("selection is over");
                }
                if now > request.committee_deadline {
                    return Err("after the ticket deadline");
                }
                let score = ticket_score(sender, *ticket, e3, seed);
                request.tickets.insert(sender, (*ticket, score));
                // With N tickets in, the committee can form until the DKG window ends: the
                // contract fails the request for its formation only after that.
                if request.tickets.len() >= request.size().values().n {
                    let deadline = request.committee_deadline + request.terms.dkg;
                    request.timeout = (deadline, FailureReason::CommitteeFormationTimeout);
                }
                return Ok(Vec::new());
            }
            Transaction::FinalizeCommittee => {
                if request.ended() {
                    return Err("the E3 has ended");
                }
                if request.committee.is_some() {
                    return Err("already finalized");
                }
                if now <= request.committee_deadline {
                    return Err("before the ticket deadline");
                }
                let n = request.size().values().n;
                let mut ranked: Vec<(U256, Address)> = request
                    .tickets
                    .iter()
                    .map(|(operator, (_, score))| (*score, *operator))
                    .collect();
                ranked.sort();
                if ranked.len() < n {
                    request.reach(Stage::Failed, now);
                    request.failed = Some(FailureReason::InsufficientCommitteeMembers);
                    return Ok(vec![ChainFact::Failed {
                        e3,
                        reason: FailureReason::InsufficientCommitteeMembers,
                    }]);
                }
                if now > request.committee_deadline + request.terms.dkg {
                    return Err("after the DKG deadline");
                }
                let mut members: Vec<Address> = ranked[..n].iter().map(|(_, a)| *a).collect();
                members.sort();
                let window = request.terms.dkg;
                // The DKG deadline is the committee deadline plus the request's DKG window.
                let dkg = DkgTiming {
                    deadline: request.committee_deadline + window,
                    window,
                    finalized_block: now,
                };
                request.committee = Some(members.clone());
                request.dkg_deadline = Some(dkg.deadline);
                request.reach(Stage::CommitteeFinalized, now);
                request.timeout = (dkg.deadline, FailureReason::DkgTimeout);
                ChainFact::CommitteeFinalized { e3, members, dkg }
            }
            Transaction::PublishCommittee(publication) => {
                if request.ended() {
                    return Err("the E3 has ended");
                }
                if request.key.is_some() {
                    return Err("the key is already published");
                }
                let committee = request.committee.clone().ok_or("no committee")?;
                if now > request.timeout.0 {
                    return Err("after the DKG deadline");
                }
                let anchors: BTreeMap<Address, KeyAnchor> = publication
                    .attestations
                    .iter()
                    .filter_map(|attestation| {
                        let member = committee.get(attestation.party_id as usize)?;
                        let anchor = KeyAnchor {
                            sk_agg_commit: attestation.sk_agg_commit,
                            esm_agg_commit: attestation.esm_agg_commit,
                        };
                        Some((*member, anchor))
                    })
                    .collect();
                let roster: Vec<Address> = anchors.keys().copied().collect();
                let compute_deadline = now + request.terms.compute_window;
                request.key = Some(Published {
                    by: sender,
                    roster: roster.clone(),
                    blob: publication.public_key,
                });
                request.reach(Stage::KeyPublished, now);
                request.timeout = (compute_deadline, FailureReason::ComputeTimeout);
                ChainFact::KeyPublished {
                    e3,
                    committee,
                    roster,
                    commitment: publication.commitment,
                    compute_deadline,
                    anchors,
                }
            }
            Transaction::PublishPlaintext(publication) => {
                if request.ended() {
                    return Err("the E3 has ended");
                }
                if request.stage != Stage::CiphertextReady {
                    return Err("no ciphertext to decrypt");
                }
                if now > request.timeout.0 {
                    return Err("after the decryption deadline");
                }
                request.plaintext = Some(Published {
                    by: sender,
                    roster: Vec::new(),
                    blob: publication.plaintext,
                });
                request.reach(Stage::Complete, now);
                ChainFact::StageChanged {
                    e3,
                    stage: Stage::Complete,
                }
            }
            Transaction::MarkFailed => {
                if request.ended() {
                    return Err("the E3 has ended");
                }
                let (deadline, reason) = request.timeout;
                if now <= deadline {
                    return Err("the stage's deadline has not passed");
                }
                request.failed = Some(reason);
                request.reach(Stage::Failed, now);
                ChainFact::Failed { e3, reason }
            }
            Transaction::SettleFailure => {
                if request.failed.is_none() {
                    return Err("the E3 has not failed");
                }
                if std::mem::replace(&mut request.settled, true) {
                    return Err("already settled");
                }
                ChainFact::FailureSettled { e3 }
            }
            Transaction::ProposeSlash { accused, votes, .. } => {
                // Governance's release deletes the E3 from the slashing manager.
                if request.released {
                    return Err("already released");
                }
                // The votes sign one window, which the contract checks as the call lands.
                if votes.iter().any(|signed| now > signed.vote.deadline) {
                    return Err("after the votes' deadline");
                }
                let quorum = request.size().values().h;
                if votes.len() < quorum {
                    return Err("fewer than H votes");
                }
                if !request.expelled.insert(*accused) {
                    return Err("already expelled");
                }
                ChainFact::MemberExpelled {
                    e3,
                    member: *accused,
                }
            }
        };
        Ok(vec![fact])
    }
}
