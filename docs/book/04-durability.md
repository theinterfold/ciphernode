# 4. Durability

> **Part II · The core.** One step is one store transaction: the input, the effects it caused and,
> now and then, a snapshot. A restart replays the inputs and runs the unfinished effects again.

## One step, one transaction

The [`Engine`] wraps a machine and a [`Store`]. For every input, [`Engine::step`] does this:

1. It encodes the input with its time.
2. It steps the machine, in memory.
3. It gives each returned effect a key: the step's number and the effect's index ([`EffectKey`]).
4. If a snapshot is due, it encodes the whole machine. The node asks for one every 100 steps
   ([`snapshot_every`]).
5. It commits all of this at once, as one [`Step`]:

   ```rust
   pub struct Step {
       pub seq: u64,
       pub entry: Vec<u8>,                     // the input and its time
       pub effects: Vec<(EffectKey, Vec<u8>)>, // what the step asked for
       pub snapshot: Option<Vec<u8>>,          // the whole state, when due
       pub answers: Option<EffectKey>,         // the effect this input answers, which ends here
   }
   ```

6. Only then does it hand the effects to the runtime.

So no effect runs before the step that asked for it is on disk, and no state exists on disk without
the effects it owes.

The store is [`Journal`]: one redb file with three tables, the journal, the snapshot and the outbox.
[`Journal::commit_step`] is one redb write transaction. A new snapshot replaces the old one and
deletes the journal entries it covers ([`keep_snapshot`]), so the file holds one snapshot and the
short journal after it.

## The outbox

An effect stays in the outbox until it ends, in one of three ways:

- **It is answered.** The runtime applies the answer with [`Engine::answer`], which removes the
  effect in the same transaction that journals the answer. A crash cannot leave an answered effect
  to run again.
- **It finishes without an answer.** The runtime calls [`Engine::acknowledge`] after a gossip
  attempt (even if publication failed), a submission the writer considers finished, or a note.
- **The node no longer owes it.** The E3 moved on, and the runtime stops the work and acknowledges
  it (chapters 11 and 12).

## A restart

[`Engine::open`] rebuilds the node from the store ([`recover`]):

1. It decodes the snapshot, or starts from an empty `Node` when there is none.
2. It steps the machine through every journal entry after the snapshot, with the time each entry
   recorded, and throws the returned effects away. They were committed with their steps.
3. It returns the outbox: the effects still pending.

The runtime does not run those pending effects at once. It first lets the chain reader catch up,
because an E3 may have moved on while the node was away. Then it asks the machine which effects it
still owes ([`Node::owes`]), runs those, and acknowledges the rest.

## What a crash costs

| The node stops…                                                     | The store holds                 | After the restart                                                            |
| ------------------------------------------------------------------- | ------------------------------- | ---------------------------------------------------------------------------- |
| before a step commits                                               | the step before                 | Recovery has no record of this input; another delivery depends on its source |
| after the commit, before its effects ran                            | the step and its effects        | Still-owed effects run from the outbox                                       |
| after an effect ran, before its answer or acknowledgement committed | the effect, still in the outbox | It can run a second time if still owed                                       |

**Recovery depends on the source.** The chain reader starts at the block of the last log the machine
applied and skips already-applied positions in the machine. A pending job can run again and supply
another answer. Peer gossip has no durable delivery receipt: a missed announcement gets another
chance only if a copy reaches this node while it can still use it (chapter 7).

**What a retry can repeat.**

| Effect                | What happens on a second run                                                                                                                  |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| `Run`                 | The job reuses its cryptographic inputs and cached single-statement proofs (chapter 15). The machine accepts the result for its current phase |
| `Sign`                | The machine takes the signatures once                                                                                                         |
| `Gossip`              | Receivers apply the same admission rule to each copy                                                                                          |
| `Submit`              | The writer checks contract state, or logs for a key chunk. A repeated chunk can cost gas (chapter 13)                                         |
| `Fetch`, `FetchBlobs` | The bytes are stored by their hash; a second copy changes nothing                                                                             |
| `ReadEligibility`     | It is a read                                                                                                                                  |
| `Note`                | At worst, a note is written twice                                                                                                             |

The outbox makes an unfinished effect retryable across crashes. It does not promise exactly one
external action, or that a peer received any particular gossip attempt.

## A failed commit ends the engine

[`Engine::apply`] takes the engine by value. If the commit fails, the machine in memory has already
stepped, so it may be ahead of the store. The engine is gone with the error, the node stops, and the
next start reads the store. There is no code path that continues on a state the disk does not hold.

## A clean stop

On a clean stop the runtime calls [`Engine::checkpoint`], which snapshots the state after the last
step. The store then holds one snapshot and the outbox, and no journal. This matters for upgrades: a
later release that changes the encoding has to convert two things, not replay old inputs. No such
conversion exists yet. After a crash the binary must understand the journal's encoding as well.

## What is not in the journal

- **Messages the node refuses.** Admission is a read-only check before the journal (chapter 7), so a
  flood of useless messages writes nothing.
- **Large bytes.** Keys, shares and proofs are blobs (chapter 5). The state holds their hashes.
- **Secrets.** The state holds references to sealed secrets.

A snapshot is the whole `Node`, encoded with bincode: every E3 the node holds, and each chain's
operator registry. It retains each operator's activity, balance and bond-owner history. Updates at
the same timestamp replace that timestamp's value; older timestamps are not pruned.

## Versions

[`ENCODING_VERSION`] names the encoding of the journal and the snapshots. The data directory's
manifest records it, and a node refuses a directory written in another version (chapter 16). A test
fingerprints a sample of what the node journals and snapshots, guarding the encodings that sample
exercises ([`the_persisted_encoding_is_the_one_its_version_names`]). [`decode`] bounds the decoder
by the stored length and rejects trailing bytes. Data that still decodes is not thereby proved
correct.

## Why it is this way

- One embedded transactional store, redb: pure Rust, ACID, one transaction per step (D2, D8).
- Recovered work waits for the chain (D54).
- A clean stop leaves a snapshot (D61). The versions count released layouts, and there are no
  migrations before the first release (D26).

## Read the code

1. [`Engine::step`]: the six points above.
2. [`recover`] and [`replay`]: a restart in 40 lines.
3. [`Journal::commit_step`] and [`keep_snapshot`]: the transaction itself.
4. [`Event`], and the `match` on it in the run loop: where `apply`, `answer` and `acknowledge` are
   called.

## See it run

- [`a_restart_restores_the_state_and_the_unacknowledged_effects`]
- [`a_failed_commit_leaves_the_store_at_the_previous_step`]
- [`a_checkpoint_leaves_no_journal_past_the_snapshot`]
- [`recovered_work_waits_for_the_first_catch_up`] and
  [`a_clean_stop_leaves_a_snapshot_and_the_outbox`], in the runtime.
- [`a_node_that_crashes_at_random_steps_ends_where_an_uncrashed_node_ends`], in the simulator: a
  node that crashes before random steps of a scripted run ends in the same state as a copy that
  never crashed.

---

Previous: [3. The machine](03-the-machine.md) · [Contents](README.md) · Next:
[5. Blobs](05-blobs.md)

[`Engine`]: ../../crates/ciphernode/engine/src/lib.rs#L140
[`Store`]: ../../crates/ciphernode/engine/src/lib.rs#L54
[`Step`]: ../../crates/ciphernode/engine/src/lib.rs#L34
[`EffectKey`]: ../../crates/ciphernode/engine/src/lib.rs#L22
[`Engine::step`]: ../../crates/ciphernode/engine/src/lib.rs#L180
[`Engine::apply`]: ../../crates/ciphernode/engine/src/lib.rs#L165
[`Engine::answer`]: ../../crates/ciphernode/engine/src/lib.rs#L171
[`Engine::acknowledge`]: ../../crates/ciphernode/engine/src/lib.rs#L224
[`Engine::open`]: ../../crates/ciphernode/engine/src/lib.rs#L151
[`Engine::checkpoint`]: ../../crates/ciphernode/engine/src/lib.rs#L231
[`recover`]: ../../crates/ciphernode/engine/src/lib.rs#L87
[`replay`]: ../../crates/ciphernode/engine/src/lib.rs#L108
[`decode`]: ../../crates/ciphernode/engine/src/lib.rs#L253
[`snapshot_every`]: ../../crates/ciphernode/node/src/launch.rs#L238
[`Journal`]: ../../crates/state/journal/src/lib.rs#L20
[`Journal::commit_step`]: ../../crates/state/journal/src/lib.rs#L53
[`keep_snapshot`]: ../../crates/state/journal/src/lib.rs#L89
[`Node::owes`]: ../../crates/protocol/src/node.rs#L854
[`Event`]: ../../crates/ciphernode/node/src/runtime.rs#L143
[`ENCODING_VERSION`]: ../../crates/protocol/src/lib.rs#L33
[`the_persisted_encoding_is_the_one_its_version_names`]: ../../crates/protocol/src/node.rs#L2330
[`a_restart_restores_the_state_and_the_unacknowledged_effects`]:
  ../../crates/ciphernode/engine/src/lib.rs#L361
[`a_failed_commit_leaves_the_store_at_the_previous_step`]:
  ../../crates/ciphernode/engine/src/lib.rs#L424
[`a_checkpoint_leaves_no_journal_past_the_snapshot`]: ../../crates/ciphernode/engine/src/lib.rs#L340
[`recovered_work_waits_for_the_first_catch_up`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L232
[`a_clean_stop_leaves_a_snapshot_and_the_outbox`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L376
[`a_node_that_crashes_at_random_steps_ends_where_an_uncrashed_node_ends`]:
  ../../crates/testing/sim/src/tests/crashes.rs#L75
