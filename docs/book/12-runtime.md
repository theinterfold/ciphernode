# 12. The runtime

> **Part IV · The shell.** One loop applies inputs one at a time. Everything slow runs in a task of
> its own and reports back to the loop.

## The loop

[`runtime::run`] owns the engine. It drains its local queue first, then waits for a channel event, a
deadline or an inbox message. The four kinds of [`Event`] are:

| Event             | Comes from                                                     | The loop calls                                                 |
| ----------------- | -------------------------------------------------------------- | -------------------------------------------------------------- |
| `Input(input)`    | a chain fact, admitted announcement, due tick or drain setting | `engine.apply`                                                 |
| `Result(key, in)` | an effect that has an answer                                   | `engine.answer`: the answer and the effect's end in one commit |
| `Done(key)`       | an effect that only finishes                                   | `engine.acknowledge`                                           |
| `CaughtUp`        | the chain reader, once after each start                        | see "The first catch-up" below                                 |

```text
 chain reader ── Input(Chain), CaughtUp ──┐
 effect tasks ── Result, Done ────────────┴──▶ bounded channel ───┐
 timer at the machine's next deadline ──────▶ Input(Tick) ────────┤
 network inbox ── classify ─────────────────▶ Input(Announced) ───┼──▶ loop
 immediate effects (Sign, Note) and drain ──▶ local queue ────────┘
```

The timer does not send on the channel: [`next_event`] waits for either a channel event or the
deadline and constructs the tick locally.

After every input it applied, the loop does four things, in this order:

1. If the step changed who the network should deal with, it tells the network first ([`Admission`]).
   A step can announce a blob, and a peer may ask for that blob at once.
2. It starts the step's effects ([`Effects::dispatch`]).
3. It stops the running work that the machine no longer owes ([`Effects::stop_ended`]).
4. It deletes the blobs and proving files of E3s whose work ended in this step.

The loop timestamps each committed step with [`runtime::now`]. Recovery passes that recorded time
back to the machine.

## Peer messages wait until the loop is ready

Peer messages do not use the channel. They wait in the network's [`Inbox`], which is bounded per
sender (chapter 14). The loop takes one message at a time, when it is ready for one, and classifies
it against the state as it is now ([`Node::classify`]). A message that classifies as `Drop` or
`Full` ends there: no journal entry, and at most one log line a minute for each of those outcomes.

The swarm can keep processing traffic while the loop is busy; a full inbox can refuse a delivery.

## Carrying out effects

| Effect            | How it runs                                            | If it fails                                                   |
| ----------------- | ------------------------------------------------------ | ------------------------------------------------------------- |
| `Sign`            | at once, with the operator key                         | it cannot                                                     |
| `Note`            | at once: one log line, one line in the note feed       | the node goes on without the line                             |
| `Gossip`          | sign an envelope, then publish it in a task            | the attempt is done; the machine can schedule a later re-send |
| `Run`             | a task that waits for a place, then a blocking thread  | again after 5 s, doubling to 60 s                             |
| `Submit`          | a task around the chain writer (chapter 13)            | again after 30 s, doubling to 10 min                          |
| `Fetch`           | a task: read the bytes, check the hash, store the blob | again after 30 s, doubling to 60 s                            |
| `FetchBlobs`      | a task around the network's fetch                      | it answers `FetchFailed`                                      |
| `ReadEligibility` | a task with the read's own time limit                  | it answers "not known"                                        |

Retries here are not patches for unknown faults. Each loop retries one named thing (a job, the
chain, the availability layer) for as long as the machine owes the effect, and step 3 above ends it.

Every started task is remembered under its E3, with its scope, a handle to abort it and, for a job,
a cancel flag that reaches the blocking work ([`Task`]). Aborting a tokio task does not stop a
blocking thread or a child process, so the flag is what stops a prover.

### Places for jobs

Jobs are the heavy work, and two limits keep them in check ([`Slots`]):

- **Jobs that make proofs** have their own places. A proof under the secure parameters can run for
  hours and hold gigabytes.
- **Checks** use a separate set of places. A job that both computes shares and makes their proofs
  uses a proof place.

The split exists because deadlines wait on checks: a key check must finish before the key cutoff,
and does not queue for a proof place ([`Work::proves`]). A job keeps its place until its blocking
work has really ended, so a cancelled job still counts and a stop can wait for it.

## The first catch-up

After a restart the outbox holds effects from the last run. The loop keeps them aside until the
chain reader has read every confirmed block and sends [`Event::CaughtUp`]. Then, once:

1. **It checks that it read the whole registry.** Operators come from logs, and nothing else tells a
   node that it missed some. So the reader also reads the registry's operator count at the same
   block. If the reader has reached at least the journal's position and the counts differ, the node
   stops and says how to repair it. A provider behind the journal cannot support that comparison.
2. **It runs the recovered effects that the machine still owes**, and acknowledges the others. An E3
   may have completed or failed while the node was away.
3. **It lifts an old drain setting**, if this start did not ask to drain.
4. **It starts the nonce keeper**, which frees transactions that no call drives any more (chapter
   13).

## Essential tasks

Some tasks must run for as long as the node does: the chain reader ([`read_chain`]), the operator
refresh ([`refresh_each_window`]) and the nonce keeper. They are supervised together. If one of them
ends or panics, or the network's inbox closes, the loop returns an error and the process ends. A
process supervisor can restart a node. Nothing can repair a node that runs on without its chain
reader.

The reader is strict only at a start. Until the first catch-up, a chain node that gives nothing for
the startup timeout ends the process, because this RPC node may never serve what the node needs.
After it, the reader waits out any outage ([`Startup`]).

## Stopping

A stop runs in a fixed order:

1. The essential tasks are aborted. They produce inputs, and nothing new should start.
2. Every effect task is stopped, and jobs are cancelled.
3. The loop waits up to 5 seconds for cancelled jobs. If one still holds its place, shutdown logs
   that and continues.
4. The network says goodbye to its peers.
5. On a clean stop, the engine writes its checkpoint (chapter 4).

Unfinished effects remain in the outbox; the next start runs those still owed after catch-up.

## Why it is this way

- tokio tasks and bounded channels, no actix; no task waits for another in a cycle (D3).
- An effect says how long it is owed, and essential tasks are supervised (D41).
- Admission is one read-only rule before the journal (D44).
- Recovered work waits for the chain (D54). A node shows that it read the whole registry (D59).

## Read the code

1. [`runtime::run`]: read the `loop` first, then the setup above it.
2. [`Effects::dispatch`]: one arm per effect.
3. [`Effects::run`]: a job's whole life, with its place, its retries and its cancel flag.
4. [`read_chain`] and [`Startup`]: the reader task and its three startup states.

## See it run

- [`recovered_work_waits_for_the_first_catch_up`]
- [`a_node_that_read_fewer_operators_than_the_registry_lists_ends`]
- [`a_reader_that_panics_ends_the_node`] and [`a_network_that_stops_ends_the_node`]
- [`an_outage_after_the_first_catch_up_does_not_end_the_node`]
- [`the_drain_setting_reaches_the_machine`]
- [`slots_are_idle_once_every_job_has_let_go`]

---

Previous: [11. Endings](11-endings.md) · [Contents](README.md) · Next:
[13. The chain adapter](13-chain.md)

[`runtime::run`]: ../../crates/ciphernode/node/src/runtime.rs#L156
[`next_event`]: ../../crates/ciphernode/node/src/runtime.rs#L474
[`Event`]: ../../crates/ciphernode/node/src/runtime.rs#L143
[`Event::CaughtUp`]: ../../crates/ciphernode/node/src/runtime.rs#L151
[`refresh_each_window`]: ../../crates/ciphernode/node/src/runtime.rs#L433
[`runtime::now`]: ../../crates/ciphernode/node/src/runtime.rs#L502
[`Startup`]: ../../crates/ciphernode/node/src/runtime.rs#L511
[`read_chain`]: ../../crates/ciphernode/node/src/runtime.rs#L535
[`Slots`]: ../../crates/ciphernode/node/src/effects.rs#L82
[`Task`]: ../../crates/ciphernode/node/src/effects.rs#L103
[`Effects::dispatch`]: ../../crates/ciphernode/node/src/effects.rs#L179
[`Effects::stop_ended`]: ../../crates/ciphernode/node/src/effects.rs#L217
[`Effects::run`]: ../../crates/ciphernode/node/src/effects.rs#L276
[`Admission`]: ../../crates/protocol/src/node.rs#L741
[`Work::proves`]: ../../crates/protocol/src/node.rs#L358
[`Node::classify`]: ../../crates/protocol/src/node.rs#L1177
[`Inbox`]: ../../crates/ciphernode/p2p/src/inbox.rs#L57
[`recovered_work_waits_for_the_first_catch_up`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L232
[`the_drain_setting_reaches_the_machine`]: ../../crates/ciphernode/node/src/runtime/tests.rs#L350
[`a_reader_that_panics_ends_the_node`]: ../../crates/ciphernode/node/src/runtime/tests.rs#L395
[`a_network_that_stops_ends_the_node`]: ../../crates/ciphernode/node/src/runtime/tests.rs#L407
[`a_node_that_read_fewer_operators_than_the_registry_lists_ends`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L429
[`an_outage_after_the_first_catch_up_does_not_end_the_node`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L566
[`slots_are_idle_once_every_job_has_let_go`]: ../../crates/ciphernode/node/src/effects.rs#L465
