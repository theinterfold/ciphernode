# 10. Accusations

> **Part III · The life of an E3.** A signed proof that fails is evidence. The member that finds it
> shows it to the others. H votes move aggregation away from the accused. Expulsion is a separate
> decision the node learns from the chain.

## What counts as a fault

Every job that checks a member's message returns a [`Verdict`]:

| Verdict   | Meaning                                                                              | Consequence                             |
| --------- | ------------------------------------------------------------------------------------ | --------------------------------------- |
| `Valid`   | The proofs verify, and the bytes are the ones the proofs commit to                   | The message counts                      |
| `Invalid` | The proofs verify, but the bytes do not decode, or are not what the proofs commit to | The sender is left out                  |
| `Fails`   | A proof that the member signed does not verify                                       | Evidence for an accusation when enabled |

Only `Fails` leads to an accusation, because only then does evidence exist that a third party can
check: a proof, the member's signature on it, and a verifier that rejects it. Wrong bytes beside a
valid proof prove nothing to anyone else.

Two rules protect this distinction:

- **A check verifies before it compares.** The job verifies every signed proof first, and compares
  bytes only when all of them hold ([`settle`]). A mismatch cannot hide a failing signed proof.
- **A job that cannot run is not a verdict.** A verifier that crashes or a full disk is an error,
  and the job runs again. A node never accuses a peer for its own trouble.

Five checks can find a fault ([`fault_of`]): of a key (C0), of a dealer's shares (C2, C3), of a
decryption key (C4), of a keyshare (C1), and of decryption shares (C6).

## From a fault to a slash

```text
 a check finds a signed proof that fails
   │
   ▼
 the accuser opens a window and signs its vote
   │   Gossip: Accuse { accused, proof type, the signed proof, the vote }
   ▼
 another voter fetches the proof and verifies the same bytes
   │   it fails, with the same evidence hash?   no ─▶ no vote
   │   yes: sign a vote for the same window.    Gossip: Vote
   ▼
 H votes in one window
    ├─▶ local conviction: skip the accused when choosing an aggregator
    └─▶ matching evidence here, and this voter has a turn? Submit(ProposeSlash)
           └─▶ if the executed policy expels: chain MemberExpelled
```

### The accuser

[`E3::accuse`] finds the signed proof among what the member sent, and [`Accusations::accuse`] opens
a window. A window is a [`Ballot`], and every vote in it signs the same four values:

- the **accusation ID**, a hash of the chain, the E3, the accused and the proof type
  ([`accusation_id`]), which is how the slashing contract matches votes to an accusation,
- the **evidence hash**, the hash of the bytes a slash would carry,
- the time the window **starts** (now), and its **deadline** (now plus the vote validity that the
  request froze).

The accuser's [`Vote`] also names the E3 and the voter. The accuser signs it and gossips it inside
an `Accuse` message together with the signed proof, so another member can check the same bytes.

### The voters

A member checks that the accused is a live committee member, the accused signed the proof, and the
accuser's vote counts. It also checks whether that voter can open or join the window
([`Accusations::admits`]). If the evidence is still in question, a voter reuses its verdict for that
proof or waits for a verification job, starting one if needed.

If the proof fails, and its evidence hash is the window's, the member signs a vote for the same
window and gossips it ([`Accusations::verified`]). If the proof holds, the member casts no vote for
it. A member never votes on another member's word, and a failure found in one proof never votes
against another proof. The accused does not vote.

A vote counts ([`Accusations::counts`]) when a member that is not expelled signed it for this E3,
its window is no longer than the vote validity and has not passed, and the window does not start
more than 30 seconds in the node's future ([`CLOCK_SKEW`]). The contract allows the same skew
against the chain's time, so a node's clock has to stay close to the chain's.

### Quorum

When a window holds H distinct votes, [`Accusations::reached`] records the accused as **convicted**
here, even if this node's evidence check is still running. Aggregator selection can pass over the
accused immediately ([`E3::hand_over_from_convicted`]); it need not wait for a transaction or for a
40-minute key-aggregation budget.

**Submitting needs more.** This node must have found a failing proof that matches the ballot's
evidence hash and be among the first three voters by address in its local count. Their turns are 0,
30 and 60 seconds from when each qualifies, while the ballot is live. The call carries the disputed
proof bytes and public inputs plus the voters' signatures. The accused's proof signature was checked
by the members; `proposeSlash` checks the attestations and their shared evidence hash.

The pinned contracts require **H votes** too:
[`SlashingEvidenceLib`](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/packages/interfold-contracts/contracts/lib/SlashingEvidenceLib.sol#L68)
reads the registry's
[`thresholdM`](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/packages/interfold-contracts/contracts/registry/CiphernodeRegistryOwnable.sol#L1253),
the first entry of the
[validated threshold pair](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/packages/interfold-contracts/contracts/lib/ActiveCryptoConfig.sol#L142),
`[H, N]`. For a Small committee that means **14 votes** for a slash proposal, but **10 shares**
(T + 1) to decrypt. The older T-vote description in D28 matches the simulator, not the pinned
contracts (chapter 17).

### Expulsion

The
[slashing manager](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/packages/interfold-contracts/contracts/slashing/SlashingManager.sol#L616)
accepts one attestation proposal per chain, E3, accused and proof type. Execution is immediate only
for a zero appeal window. If the executed policy affects the committee, the registry logs the
expulsion and the fact reaches the node ([`E3::expel`]). In the accusations it ends the cases
against the member and removes the member's votes. A window that loses a vote this way is sent again
when H votes are left, because the contract rejects a slash that names an expelled voter
([`Accusations::expel`]).

## Why windows must have a reason to stay open

An open window keeps the E3 at the node, with its blobs and its key share. A faulty member must not
be able to keep them there for ever. So:

- A member opens **one** window per accusation in the whole life of an E3.
- Accusations made in the same second combine only when the accusation ID, evidence hash and
  deadline also match. Each distinct voter counts once.
- While a window still needs evidence, distinct proofs brought for it can be checked as
  **candidates**. A copy of a ballot with another proof cannot keep the real evidence out.
- A window with no candidate left and no evidence found ends. Votes that wait for an accusation that
  never comes keep nothing open.

## What the request froze

Votes sign under the EIP-712 domain of one slashing manager, for at most one validity period. Both
are frozen when the request is made ([`Slashing`]): the manager the Interfold used then, and the
registry's vote validity then. A validity of zero turns accusations off for that E3.

A node that runs without a prover, which only test deployments allow, never accuses: its placeholder
proofs prove nothing ([`run_accusation`]).

## Why it is this way

- A check binds what it received to the proof, and a member whose bytes do not match a valid proof
  is left out but not accused (D27).
- An accusation carries the failing proof. H votes are the quorum for a slash proposal (D28).
- H votes move aggregation off a member before the chain does (D31).
- A vote is a vote, and a check verifies before it compares (D47).
- An accusation window must have a reason to stay open (D50).

## Read the code

1. [`Verdict`]: the three outcomes and their comments.
2. [`fault_of`] and [`E3::accuse`]: from a job result to an accusation.
3. [`Accusations::admits`]: its comment is the admission rule in full.
4. [`Accusations::verified`] and [`Accusations::found`]: when a node votes.
5. [`Accusations::reached`]: conviction and the turn to submit.
6. [`slash_evidence`]: the bytes `proposeSlash` decodes.

## See it run

- [`a_member_whose_signed_proof_fails_is_accused_with_the_proof_and_the_accuser_s_vote`]
- [`a_member_votes_for_an_accusation_once_its_own_check_of_the_proof_fails`]
- [`a_failure_found_in_one_proof_gives_no_vote_against_another`]
- [`h_votes_in_one_window_go_to_the_slashing_manager_from_the_first_voters_in_turn`]
- [`members_that_accuse_in_the_same_second_count_each_other_s_votes`]
- [`a_copied_ballot_does_not_take_the_place_of_the_real_evidence`]
- [`a_failing_proof_is_the_verdict_whatever_the_bytes_say`], in the jobs.
- In the simulator: [`a_dealer_whose_signed_proof_fails_is_slashed_and_the_others_publish_the_key`].

---

Previous: [9. Decryption](09-decryption.md) · [Contents](README.md) · Next:
[11. Endings](11-endings.md)

[`Verdict`]: ../../crates/protocol/src/accusation/mod.rs#L33
[`Slashing`]: ../../crates/protocol/src/accusation/mod.rs#L26
[`Ballot`]: ../../crates/protocol/src/accusation/mod.rs#L102
[`accusation_id`]: ../../crates/protocol/src/accusation/mod.rs#L134
[`Vote`]: ../../crates/protocol/src/accusation/mod.rs#L148
[`slash_evidence`]: ../../crates/protocol/src/accusation/mod.rs#L201
[`CLOCK_SKEW`]: ../../crates/protocol/src/accusation/cases.rs#L31
[`Accusations::accuse`]: ../../crates/protocol/src/accusation/cases.rs#L148
[`Accusations::admits`]: ../../crates/protocol/src/accusation/cases.rs#L187
[`Accusations::counts`]: ../../crates/protocol/src/accusation/cases.rs#L274
[`Accusations::verified`]: ../../crates/protocol/src/accusation/cases.rs#L346
[`Accusations::found`]: ../../crates/protocol/src/accusation/cases.rs#L382
[`Accusations::reached`]: ../../crates/protocol/src/accusation/cases.rs#L452
[`Accusations::expel`]: ../../crates/protocol/src/accusation/cases.rs#L523
[`E3::accuse`]: ../../crates/protocol/src/e3.rs#L672
[`E3::hand_over_from_convicted`]: ../../crates/protocol/src/e3.rs#L715
[`E3::expel`]: ../../crates/protocol/src/e3.rs#L732
[`fault_of`]: ../../crates/protocol/src/e3.rs#L923
[`settle`]: ../../crates/ciphernode/jobs/src/proofs.rs#L117
[`run_accusation`]: ../../crates/ciphernode/jobs/src/accusation.rs#L16
[`a_member_whose_signed_proof_fails_is_accused_with_the_proof_and_the_accuser_s_vote`]:
  ../../crates/protocol/src/accusation/tests.rs#L265
[`a_member_votes_for_an_accusation_once_its_own_check_of_the_proof_fails`]:
  ../../crates/protocol/src/accusation/tests.rs#L288
[`a_failure_found_in_one_proof_gives_no_vote_against_another`]:
  ../../crates/protocol/src/accusation/tests.rs#L373
[`h_votes_in_one_window_go_to_the_slashing_manager_from_the_first_voters_in_turn`]:
  ../../crates/protocol/src/accusation/tests.rs#L318
[`members_that_accuse_in_the_same_second_count_each_other_s_votes`]:
  ../../crates/protocol/src/accusation/tests.rs#L441
[`a_copied_ballot_does_not_take_the_place_of_the_real_evidence`]:
  ../../crates/protocol/src/accusation/tests.rs#L620
[`a_failing_proof_is_the_verdict_whatever_the_bytes_say`]:
  ../../crates/ciphernode/jobs/src/proofs.rs#L313
[`a_dealer_whose_signed_proof_fails_is_slashed_and_the_others_publish_the_key`]:
  ../../crates/testing/sim/src/tests/accusations.rs#L13
