// SPDX-License-Identifier: LGPL-3.0-only
//
// This file is provided WITHOUT ANY WARRANTY;
// without even the implied warranty of MERCHANTABILITY
// or FITNESS FOR A PARTICULAR PURPOSE.

//! The individual proof outputs inside a journaled job answer. These have one delivery time;
//! the mock runner does not report times for the circuits inside a job.

use super::{proof_name, Names};
use e3_protocol::{
    decryption::DecryptionWorkResult,
    dkg::{DkgSignature, DkgWorkResult},
    node::{Effect, Input, Purpose, WorkResult},
    proof::{ProofType, ZkProof},
};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct ProofOutput {
    pub name: &'static str,
    pub subject: String,
    #[serde(flatten)]
    pub proof: ZkProof,
    /// Index in the Sign effect returned for this input, if the node requested this signature.
    pub sign_index: Option<usize>,
}

pub fn proof_outputs(input: &Input, effects: &[Effect], names: &Names) -> Vec<ProofOutput> {
    let Input::Job(job) = input else {
        return Vec::new();
    };
    let batch = effects.iter().find_map(|effect| match effect {
        Effect::Sign(request) if request.e3 == job.e3 => Some(request),
        _ => None,
    });
    let mut proofs = Vec::new();
    // The node signs in proof order, skipping undeliverable slots. Consume each requested hash
    // just once, even if a job returned identical proofs for two rows.
    let mut hashes = batch.iter().flat_map(|b| &b.hashes).enumerate().peekable();
    let mut member_proof = |kind, subject: String, proof: &ZkProof, deliverable: bool| {
        let sign_index = hashes
            .next_if(|(_, hash)| deliverable && **hash == proof.payload_signing_hash(job.e3, kind))
            .map(|(i, _)| i);
        proofs.push(ProofOutput {
            name: proof_name(kind),
            subject,
            proof: proof.clone(),
            sign_index,
        });
    };
    use ProofType::*;
    let folded = match &job.result {
        WorkResult::Dkg(DkgWorkResult::EncryptionKeyMade(key)) => {
            member_proof(C0PkBfv, "encryption key".into(), &key.proof, true);
            None
        }
        WorkResult::Dkg(DkgWorkResult::SharesMade(shares)) => {
            member_proof(
                C1PkGeneration,
                "make the share of the public key".into(),
                &shares.c1,
                true,
            );
            member_proof(
                C2aSkShareComputation,
                "compute secret shares".into(),
                &shares.c2a,
                true,
            );
            member_proof(
                C2bESmShareComputation,
                "compute smudging-noise shares".into(),
                &shares.c2b,
                true,
            );
            for (who, slot) in &shares.recipients {
                let recipient = names.name(who);
                let usage = if slot.shares.is_none() {
                    " · fold only"
                } else {
                    ""
                };
                for (kind, share, rows) in [
                    (C3aSkShareEncryption, "secret", &slot.c3a),
                    (C3bESmShareEncryption, "noise", &slot.c3b),
                ] {
                    for (i, proof) in rows.iter().enumerate() {
                        member_proof(
                            kind,
                            format!("{recipient} · encrypt {share} row {}{usage}", i + 1),
                            proof,
                            slot.shares.is_some(),
                        );
                    }
                }
            }
            None
        }
        WorkResult::Dkg(DkgWorkResult::DecryptionKeyMade(key)) => {
            member_proof(
                C4aSkShareDecryption,
                "secret key share".into(),
                &key.c4a,
                true,
            );
            for (i, proof) in key.c4b.iter().enumerate() {
                member_proof(
                    C4bESmShareDecryption,
                    format!("smudging-noise set {}", i + 1),
                    proof,
                    true,
                );
            }
            None
        }
        WorkResult::Decryption(DecryptionWorkResult::SharesMade(shares)) => {
            for (i, proof) in shares.c6.iter().enumerate() {
                member_proof(
                    C6ThresholdShareDecryption,
                    format!("decryption share for ciphertext {}", i + 1),
                    proof,
                    true,
                );
            }
            None
        }
        WorkResult::Dkg(DkgWorkResult::ProofsFolded(fold)) => {
            Some(("Node fold", "this member’s C0–C4".into(), &fold.proof))
        }
        WorkResult::Dkg(DkgWorkResult::RosterFolded { slot, accumulator }) => Some((
            "Roster fold",
            format!("through roster slot {slot}"),
            accumulator,
        )),
        // These jobs return the final proof, not a separately addressable C5 or C7.
        WorkResult::Dkg(DkgWorkResult::KeyAggregated(key)) => Some((
            "Final DKG proof",
            "C5 and the roster fold".into(),
            &key.proof,
        )),
        WorkResult::Decryption(DecryptionWorkResult::PlaintextMade(publication)) => Some((
            "Final decryption proof",
            "C7 and the decryption shares’ proofs".into(),
            &publication.proof,
        )),
        _ => None,
    };
    if let Some((name, subject, proof)) = folded {
        proofs.push(ProofOutput {
            name,
            subject,
            proof: proof.clone(),
            // The one signature at this step is over the fold attestation.
            sign_index: batch
                .filter(|b| {
                    b.purpose == Purpose::Dkg(DkgSignature::FoldAttestation) && b.hashes.len() == 1
                })
                .map(|_| 0),
        });
    }
    proofs
}
