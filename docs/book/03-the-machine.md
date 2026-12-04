# 3. The machine

> **Part II · The core.** `Node` is the whole protocol as data and one function. This chapter is the
> vocabulary for the rest of the book: state, step, input, effect.

## State

[`Node`] is one struct. It holds every E3 the node knows of, and a few things that belong to no
single E3:

```text
Node
├─ registries   per chain: every operator's activity, tickets and bond owner, over time   ch. 6
├─ held         peer messages that wait for a chain fact                                  ch. 7
├─ e3s ── E3 ─┬─ selection     where this node is in the lottery                          ch. 6
│             ├─ dkg           from CommitteeFinalized, if this node is a member          ch. 8
│             ├─ decryption    from KeyPublished                                          ch. 9
│             ├─ accusations   from CommitteeFinalized, if the request has a slashing manager  ch. 10
│             ├─ resend        this node's own messages, to send again                    ch. 7
│             └─ deadlines, calls, end     what the node owes the chain                   ch. 11
├─ ended        the last 1,024 E3s that ended here, to drop late messages for them
├─ applied      the last chain log applied, per chain
├─ providers, managers, slashing, vote_validity   contracts to follow and terms for new requests
└─ draining     the operator's choice to take no new E3
```

An [`E3`] is a plain struct inside the map. Its three sub-machines are `Option`s that chain facts
create: nothing can start a DKG except the chain's finalized committee, and nothing can start a
decryption except the chain's published key. A peer message never creates an E3.

## One step

[`Node::step`] does the same four things for every input:

1. **The drain setting**, if that is the input, so that the deadlines below already obey it.
2. **Every deadline that has passed** by `now` ([`Node::pass_deadlines`]): calls the node owes the
   chain, DKG cutoffs, aggregator budgets, accusation windows, re-sends, eligibility reads left
   without an answer, held messages that waited too long, and E3s whose last reason to stay has
   lapsed.
3. **The input itself.**
4. It returns the effects of steps 2 and 3, in that order.

Step 2 comes before step 3 for a reason. The runtime supplies an [`Input::Tick`] at the machine's
[`Node::next_deadline`], but a timer can fire late. If deadlines were applied only by ticks, a late
tick would let an input through that should have been too late. Because every input first applies
the deadlines, a late tick cannot extend a cutoff. It can delay an action: a re-send, for example,
waits until some input wakes the machine. A peer's key whose check finishes at or after the cutoff
does not count, whether or not the cutoff's tick came first ([`Dkg::key_checked`] finds key
collection already closed).

## Inputs

Everything that can happen to a node is one of ten things ([`Input`]):

| Input         | Produced by                     | Meaning                                                    |
| ------------- | ------------------------------- | ---------------------------------------------------------- |
| `Chain`       | the chain reader                | One confirmed contract log, as a fact, with its block time |
| `Announced`   | the network                     | A peer's signed message. Its blobs may not be here yet     |
| `Peer`        | the answer to `FetchBlobs`      | The same message, now with its blobs in the store          |
| `FetchFailed` | the answer to `FetchBlobs`      | The blobs did not come                                     |
| `Job`         | the answer to `Run`             | The result of a computation                                |
| `Signed`      | the answer to `Sign`            | The operator key's signatures                              |
| `Fetched`     | the answer to `Fetch`           | The ciphertext's bytes are in the store                    |
| `Eligibility` | the answer to `ReadEligibility` | Which operators the bonding registry finds eligible        |
| `Tick`        | the timer                       | The time the machine asked for has come                    |
| `Drain`       | the operator's setting          | Take no new E3, or take them again                         |

## Effects

The protocol can ask the runtime to do eight things ([`Effect`]):

| Effect            | Carried out by            | Comes back as                                                                    |
| ----------------- | ------------------------- | -------------------------------------------------------------------------------- |
| `Run`             | the job runner            | `Job`                                                                            |
| `Sign`            | the operator key          | `Signed`                                                                         |
| `FetchBlobs`      | the network               | `Peer`, or `FetchFailed`                                                         |
| `Fetch`           | the availability reader   | `Fetched`                                                                        |
| `ReadEligibility` | a chain read              | `Eligibility`                                                                    |
| `Gossip`          | the network               | nothing: the publish attempt ends, even on failure                               |
| `Submit`          | the chain writer          | nothing: the calls have landed, are already applied or are obsolete (chapter 13) |
| `Note`            | the log and the note feed | nothing                                                                          |

The first five have an **answer**: an input that the machine waits for. The last three only
**finish**. A writer acknowledgement does not advance the E3. The machine learns of an on-chain
stage change through the reader, even if another node made the call.

## Make, sign, send

The machine holds no signing key and draws no randomness. A new signed contribution usually takes
three steps:

```text
 machine                       job runner           operator key          network
    │── Run(MakeEncryptionKey) ───▶│
    │◀── Job(EncryptionKeyMade) ───│   references to the public key, sealed secret and proof
    │── Sign([hash]) ──────────────────────────────────▶│
    │◀── Signed([signature]) ───────────────────────────│
    │── Gossip(EncryptionKey) ───────────────────────────────────────────────▶│
```

Read [`Dkg::key_made`] and [`Dkg::key_signed`]. The job keeps its sealed seed in the blob store; the
journal records the result's references before the key can be announced. Replay rebuilds the same
state without sending anything. If the outbox still owes the announcement, it carries that same
public key.

## How things are told apart

The source identifies an input; a later copy may arrive at a different time. Replay itself uses the
original recorded time.

| Thing          | Identified by                                       | So that                                                                         |
| -------------- | --------------------------------------------------- | ------------------------------------------------------------------------------- |
| A chain fact   | [`LogPosition`]: chain, block, log index            | A log read twice is applied once ([`Node::apply_chain`])                        |
| A peer message | its content and the admission rule for its kind     | A duplicate key is ignored; a larger Ready report can count (chapter 7)         |
| A job result   | what it answers: the member, slot or proof it names | A job that ran twice is taken once: the phase that waited has moved on          |
| An effect      | [`EffectKey`]: the step that made it, and index     | The outbox knows which entry to remove on answer or acknowledgement (chapter 4) |

## What keeps it deterministic

- The machine uses ordered maps and sets (`BTreeMap`, `BTreeSet`) where iteration order matters.
- The crate reads no clock and has no source of randomness. It does not link tokio, libp2p or redb.
- Secrets are not in the state. The machine holds a reference to a sealed secret, never the secret
  (chapter 5).

The simulator checks this all the time: every simulated node runs beside a copy of its machine that
never crashes, and the two must return the same effects for every input (chapter 17).

## Why it is this way

- Time is an input (D4), randomness is an input (D5), identity comes from the source (D6).
- One pure `Node`, one journal (D8). Machines are deterministic, and signatures are effects (D9).
- Every input first applies the deadlines that have passed (D11).

## Read the code

1. [`Node::step`]: the four parts above, in 40 lines.
2. [`Input`] and [`Effect`]: the two enums, with their comments.
3. [`Node::apply_chain`]: one `match` arm per chain fact. This is the table of contents of the
   protocol.
4. [`E3`]: read the fields and their comments.

## See it run

- [`a_chain_fact_read_again_changes_nothing`]
- [`a_key_still_being_checked_at_the_cutoff_does_not_count`]: deadlines come first.
- [`a_repeated_key_job_never_replaces_the_first_key`]: a job result is taken once.
- [`draining_holds_for_the_deadlines_of_its_own_step`]

Run one with `cargo test -p e3-protocol a_chain_fact_read_again`.

---

Previous: [2. One machine, many adapters](02-one-machine.md) · [Contents](README.md) · Next:
[4. Durability](04-durability.md)

[`Node`]: ../../crates/protocol/src/node.rs#L750
[`E3`]: ../../crates/protocol/src/e3.rs#L27
[`Node::step`]: ../../crates/protocol/src/node.rs#L1310
[`Node::pass_deadlines`]: ../../crates/protocol/src/node.rs#L1254
[`Node::next_deadline`]: ../../crates/protocol/src/node.rs#L1352
[`Node::apply_chain`]: ../../crates/protocol/src/node.rs#L867
[`Input`]: ../../crates/protocol/src/node.rs#L512
[`Input::Tick`]: ../../crates/protocol/src/node.rs#L524
[`Effect`]: ../../crates/protocol/src/node.rs#L646
[`LogPosition`]: ../../crates/protocol/src/node.rs#L44
[`EffectKey`]: ../../crates/ciphernode/engine/src/lib.rs#L22
[`Dkg::key_made`]: ../../crates/protocol/src/dkg/keys.rs#L48
[`Dkg::key_signed`]: ../../crates/protocol/src/dkg/keys.rs#L58
[`Dkg::key_checked`]: ../../crates/protocol/src/dkg/keys.rs#L76
[`a_chain_fact_read_again_changes_nothing`]: ../../crates/protocol/src/node.rs#L2437
[`draining_holds_for_the_deadlines_of_its_own_step`]: ../../crates/protocol/src/node.rs#L1900
[`a_key_still_being_checked_at_the_cutoff_does_not_count`]:
  ../../crates/protocol/src/dkg/tests/keys.rs#L131
[`a_repeated_key_job_never_replaces_the_first_key`]:
  ../../crates/protocol/src/dkg/tests/keys.rs#L168
