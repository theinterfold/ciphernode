# 11. Endings

> **Part III · The life of an E3.** An E3 leaves a node when the node owes it nothing more. Until
> then the node watches the chain's deadlines, takes its turn at the calls that anyone could make,
> and keeps what a late accusation might need.

## Deadlines come from the chain

The contract fails an E3 whose stage outlasts its deadline, but only when someone calls it. So the
node records, for each stage, the deadline that the chain fact for that stage gave ([`E3::reach`]):

| Stage                    | The deadline the node watches                        |
| ------------------------ | ---------------------------------------------------- |
| `Requested`, no seed yet | the randomness deadline                              |
| `Requested`, seeded      | the ticket deadline plus the DKG window              |
| `CommitteeFinalized`     | the DKG deadline                                     |
| `KeyPublished`           | the compute deadline, by which the ciphertext is due |
| `CiphertextReady`        | the decryption deadline                              |

The second row is longer than you might expect. After the ticket deadline, ticket holders finalize
the committee. Finalization can fail a short committee immediately after that deadline. The separate
`MarkFailed` watch allows the DKG window too, so it also covers a full committee nobody finalized
([`E3::seeded`]).

## Duties and turns

Three calls can be made by many nodes, and one transaction is enough ([`Duty`]):

| Duty         | Call                | The node owes it when                                   | Its place in the line                              |
| ------------ | ------------------- | ------------------------------------------------------- | -------------------------------------------------- |
| `Finalize`   | `finalizeCommittee` | it holds a ticket and the E3 is still `Requested`       | its rank among the candidates                      |
| `MarkFailed` | `markE3Failed`      | the E3's stage has a deadline, and the node has a place | its party ID; before a committee exists, see below |
| `Settle`     | `processE3Failure`  | the chain failed the E3 and has not settled it yet      | the same                                           |

Before a committee exists there are no party IDs, so the place is the node's position among the
operators that were eligible for the request, in address order ([`request_slot`]).

If every node called at the deadline, all but one transaction would be wasted. If each waited a
random time, the machine would need randomness. So the nodes take **turns** ([`turn`]):

```text
turn = deadline + 1 s + 30 s × place          places past the 20th share the 20th turn
```

The first node in line calls one second after the deadline, the next 30 seconds later, and so on.
Before a node sends, its chain writer asks the chain (chapter 13). If another node's call has
already been confirmed and satisfies the duty, the later node need not send. Unconfirmed calls can
still overlap.

Two details make this robust:

- **A call is remembered with what it was for** ([`Call`]): the stage and the deadline. A later
  stage, or a deadline that moved, owes the call again.
- **A turn found long past counts from when it was found** ([`Late`]). A node that was down when its
  turn came would call the moment it starts, and so would every node that restarted with it.
  Instead, a node that finds its turn more than 30 seconds past counts the turns again from that
  moment.

## When the chain completes an E3

[`E3::complete`] lets the E3 go at once, with its blobs and its key share, unless accusation work is
open:

- an accusation window is open: the E3 stays until the last window closes;
- evidence is still on its way: a check of a member's proof is outstanding, or an accusation fetch
  is running or waiting for a re-send after failure. With accusations enabled, this reason keeps the
  E3 for at most one vote-validity period from local completion.

Letting go at once is a choice with a cost, and the decision log records it (D32). A member that has
already released the E3 when an accusation reaches it can no longer vote. The alternative, keeping
every completed E3 for a whole vote window, would keep every member's key share that long.

## When the chain fails an E3

[`E3::failed`] stops the DKG and decryption work. The node then keeps the E3 for as long as it has a
reason to ([`Keep`]):

| Reason       | The node keeps the E3 until                                                                  | When it applies                      |
| ------------ | -------------------------------------------------------------------------------------------- | ------------------------------------ |
| `Settlement` | the chain logs that the failure was settled                                                  | the node has a place in the line     |
| `Release`    | a slashing manager logs that the E3's dependencies are released                              | the node holds work of the committee |
| `Accusable`  | for slashable reasons: failure time + 24 h 5 min + vote validity; otherwise the failure time | every failure                        |

The last row uses the registry vote validity the node knows **at the failure**. For the reasons
listed in [`FailureReason::ends_without_slashing`], such as `DkgTimeout` or `RequesterCancelled`,
that time-based reason lapses at the failure itself. It does not cancel a separate settlement or
release obligation.

`Release` exists because accusations that expel no one can still come, and be appealed, after
settlement, until governance closes the E3 in the slashing manager. They can need the committee's
proofs. A failed E3 that governance never closes keeps its committee's work at the node.

## Leaving

The E3 leaves when its last reason lapses ([`E3::ends_at`]). [`Node::end`] then removes it, drops
the messages held for it, and remembers its ID among the last 1,024 ended E3s, so that a late
message for it is dropped at admission and costs nothing. The runtime deletes its blobs (chapter 5).

## How long an effect is owed

The same question, "does the node still owe this?", applies to work that is already running: a proof
that takes an hour, a transaction that keeps retrying. Every effect has a [`Scope`]
([`Effect::scope`]):

| Scope  | Owed while                                              | Effects                                                                                                                |
| ------ | ------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| `Dkg`  | the DKG runs here: no key on chain yet, no failure here | DKG jobs that make something, DKG signatures, DKG messages and their blob fetches                                      |
| `Live` | the chain has neither completed nor failed the E3       | decryption work; tickets, finalizing, publishing the key and the plaintext; the ciphertext fetch; the eligibility read |
| `Held` | the node holds the E3                                   | checks of members' proofs; accusation work; `markE3Failed`, settlement, slashes; notes                                 |

After every step the runtime asks [`Node::owes`] for each running task and stops the ones that are
no longer owed, down to killing a running prover (chapter 12).

Two entries in the table are deliberate:

- A **check of a member's proof** is `Held`, though it is DKG work. A bad proof is still an
  accusation after the key is published.
- **Publishing the key** is `Live`, not `Dkg`. The DKG is over when the chain logs the key, but the
  key's chunks are sent after that log.

## Why it is this way

- Nodes fail stalled E3s and settle failed ones, in turns (D24).
- A completed E3 can go as soon as the node has no pending evidence work or open accusation (D32).
- An effect says how long it is owed (D41).
- An accusation window must have a reason to stay open (D50).

## Read the code

1. [`E3::owed`] and [`E3::due`]: the three duties in one `match`.
2. [`turn`], with the three constants above it.
3. [`E3::keeps`]: every reason to keep an E3, in 20 lines.
4. [`Effect::scope`], then [`Node::owes`].

## See it run

- [`a_stalled_stage_is_marked_failed_once_in_this_node_s_turn`]
- [`a_seeded_request_nobody_finalizes_is_marked_failed_after_the_dkg_window`]
- [`a_turn_found_long_past_counts_from_when_it_was_found`]
- [`a_member_settles_a_failed_e3_in_its_turn_and_keeps_it_until_the_chain_has`]
- [`a_failed_committee_keeps_its_work_until_governance_releases_the_e3`]
- [`a_completed_e3_stays_until_its_accusations_close`]
- [`a_key_s_publication_is_owed_after_the_chain_logs_it_and_dkg_jobs_are_not`]
- In the simulator: [`a_stalled_e3_is_failed_and_settled_and_every_node_lets_it_go`].

---

Previous: [10. Accusations](10-accusations.md) · [Contents](README.md) · Next:
[12. The runtime](12-runtime.md)

[`E3::reach`]: ../../crates/protocol/src/e3.rs#L256
[`E3::seeded`]: ../../crates/protocol/src/e3.rs#L242
[`Duty`]: ../../crates/protocol/src/e3.rs#L149
[`Call`]: ../../crates/protocol/src/e3.rs#L169
[`Late`]: ../../crates/protocol/src/e3.rs#L182
[`turn`]: ../../crates/protocol/src/e3.rs#L197
[`Keep`]: ../../crates/protocol/src/e3.rs#L101
[`E3::failed`]: ../../crates/protocol/src/e3.rs#L261
[`E3::complete`]: ../../crates/protocol/src/e3.rs#L287
[`E3::keeps`]: ../../crates/protocol/src/e3.rs#L296
[`E3::ends_at`]: ../../crates/protocol/src/e3.rs#L321
[`E3::owed`]: ../../crates/protocol/src/e3.rs#L826
[`E3::due`]: ../../crates/protocol/src/e3.rs#L850
[`FailureReason::ends_without_slashing`]: ../../crates/protocol/src/node.rs#L81
[`Effect::scope`]: ../../crates/protocol/src/node.rs#L674
[`Scope`]: ../../crates/protocol/src/node.rs#L714
[`Node::owes`]: ../../crates/protocol/src/node.rs#L854
[`Node::end`]: ../../crates/protocol/src/node.rs#L1161
[`request_slot`]: ../../crates/protocol/src/node.rs#L1289
[`a_stalled_stage_is_marked_failed_once_in_this_node_s_turn`]:
  ../../crates/protocol/src/node.rs#L2482
[`a_seeded_request_nobody_finalizes_is_marked_failed_after_the_dkg_window`]:
  ../../crates/protocol/src/node.rs#L2538
[`a_turn_found_long_past_counts_from_when_it_was_found`]: ../../crates/protocol/src/node.rs#L2018
[`a_member_settles_a_failed_e3_in_its_turn_and_keeps_it_until_the_chain_has`]:
  ../../crates/protocol/src/node.rs#L2457
[`a_failed_committee_keeps_its_work_until_governance_releases_the_e3`]:
  ../../crates/protocol/src/node.rs#L2552
[`a_key_s_publication_is_owed_after_the_chain_logs_it_and_dkg_jobs_are_not`]:
  ../../crates/protocol/src/node.rs#L2670
[`a_completed_e3_stays_until_its_accusations_close`]:
  ../../crates/protocol/src/accusation/tests.rs#L351
[`a_stalled_e3_is_failed_and_settled_and_every_node_lets_it_go`]:
  ../../crates/testing/sim/src/tests/decryption.rs#L19
