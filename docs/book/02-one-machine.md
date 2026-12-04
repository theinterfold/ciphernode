# 2. One machine, many adapters

> **Part I · Orientation.** The whole protocol is one deterministic function,
> `step(now, input) → effects`. Everything else carries inputs in and effects out.

## The idea

The node's protocol state is one value, and one trait describes all it can do ([`Machine`]):

```rust
pub trait Machine: Serialize + DeserializeOwned {
    type Input: Serialize + DeserializeOwned + From<Tick>;
    type Effect: Serialize + DeserializeOwned;

    fn step(&mut self, now: UnixSecs, input: Self::Input) -> Vec<Self::Effect>;

    /// When the machine next needs a [`Tick`], if ever.
    fn next_deadline(&self) -> Option<UnixSecs>;
}
```

The machine reads no clock, draws no randomness, holds no key and does no I/O. Time arrives as the
`now` of each step. A signature, a random value, a chain log, a peer message and the result of a
computation all arrive as inputs. Whatever the machine wants done in the world, it returns as an
effect, which is plain data. [`Node`] implements the trait for the production protocol.

Three things follow from this, and they are the reasons for the design:

1. **Recovery is replay.** If every input is written down with its time, the same inputs give the
   same state again after a crash.
2. **Tests need no world.** A test feeds inputs and compares effects. A whole committee runs in one
   process with a made-up clock.
3. **Side effects are visible.** A protocol request to write to the chain, send a message or sign
   something is an effect that can be stored, repeated and stopped.

## The loop

```text
 chain reader ───┐                                             ┌──▶ job runner ─────┐
 peer inbox ─────┤  Input   ┌──────────────────────────┐ Effect├──▶ operator key ───┤
 timer (Tick) ───┼────────▶ │ Engine: one transaction  │───────┼──▶ network ────────┤
 effect results ─┘          │ journal + state + outbox │       ├──▶ chain writer    │
        ▲                   └──────────────────────────┘       └──▶ availability ───┤
        └──────────────────── results come back as inputs ──────────────────────────┘
```

The [`Engine`] wraps the machine. For each input it writes the input, the new effects and (now and
then) a snapshot of the state in one store transaction, and only then lets the effects run (chapter
4). The loop itself is [`runtime::run`] (chapter 12).

## The crates

| Crate         | Path                       | Role                                                   | I/O              |
| ------------- | -------------------------- | ------------------------------------------------------ | ---------------- |
| `e3-protocol` | `crates/protocol`          | The machine: every protocol rule, wire type and hash   | none             |
| `e3-engine`   | `crates/ciphernode/engine` | Runs a machine durably, against a `Store` trait        | none             |
| `e3-journal`  | `crates/state/journal`     | The `Store` on disk: one redb file                     | disk             |
| `e3-blobs`    | `crates/state/blobs`       | Large payloads, per E3, by hash                        | disk             |
| `e3-chain`    | `crates/ciphernode/chain`  | Contract logs in as facts, transactions out            | RPC              |
| `e3-p2p`      | `crates/ciphernode/p2p`    | Signed messages and blobs between nodes                | libp2p           |
| `e3-jobs`     | `crates/ciphernode/jobs`   | The cryptography and the proofs                        | CPU, `bb`        |
| `e3-node`     | `crates/ciphernode/node`   | The composition root: the loop, the effects, the start | all of the above |
| `e3-sim`      | `crates/testing/sim`       | Whole committees in one process, with faults           | none             |

Dependencies point to what changes less:

```text
                 e3-protocol                 pure rules
                ▲     ▲     ▲
        e3-engine     │     e3-blobs
            ▲         │       ▲
       e3-journal     ├── e3-chain, e3-p2p, e3-jobs      one kind of I/O each
            ▲         │       ▲
            └─────── e3-node ─┘                           the only crate that knows them all
```

The three adapters depend on `e3-protocol` (for its types) and on `e3-blobs`, never on each other
and never on the engine. `e3-sim` uses the protocol, the engine and the jobs, and replaces the chain
and the network with code of its own. The workspace's [`Cargo.toml`](../../Cargo.toml) lists the
members; Appendix D maps the dependencies to their roles.

## What it replaced

The earlier node was a set of actix actors on an event bus. The decision log ends with the problems
that led to the rewrite; these are the main ones.

| Earlier node                                                                                     | v2                                                                                           |
| ------------------------------------------------------------------------------------------------ | -------------------------------------------------------------------------------------------- |
| One enum of 99 variants was the log record, the bus message, the gossip payload and the job call | Separate inputs, effects and wire messages                                                   |
| Many recovery records beside actor snapshots; a flag told each actor not to act during replay    | One transaction per step; replay only rebuilds the state                                     |
| A job request was a durable event, and a large gate removed the duplicates replay made           | A job is an effect in the outbox; its result is an input                                     |
| The bus waited up to 30 s for a slow consumer, then dropped the event                            | Bounded queues; durable effects, best-effort gossip with re-sends                            |
| Actors in a map keyed by strings; their order of registration mattered                           | One struct per E3 with typed phases                                                          |
| Each consumer checked the sender of a peer message itself                                        | The network checks the envelope signer; each handler checks the signatures its message needs |

## Rules that shape the code

The decision log opens with eight rules for v2 code. Three of them explain what you will see when
you open a file:

- **Colocate by capability.** A machine, its wire messages, its rules and its tests are in one
  module. To learn the DKG you read `dkg/`, not five layers.
- **Explicit over implicit.** A phase is an enum with an exhaustive `match`. You will not find
  string keys or flags that must be set in the right order.
- **Comments state facts outside the code.** A comment tells you what the chain, a contract or
  libp2p does. It does not repeat the code. Read the comments: they are the specification.

## Where each capability lives

| Capability             | Rules, in `e3-protocol`           | Work, in `e3-jobs`     | I/O it needs                               |
| ---------------------- | --------------------------------- | ---------------------- | ------------------------------------------ |
| Selection              | [`selection.rs`], [`registry.rs`] | none                   | chain reader, chain writer                 |
| DKG                    | [`dkg/`]                          | [`jobs/dkg.rs`]        | network, chain writer                      |
| Decryption             | [`decryption/`]                   | [`jobs/decryption.rs`] | availability reader, network, chain writer |
| Accusations            | [`accusation/`]                   | [`jobs/accusation.rs`] | network, chain writer                      |
| Deadlines and failures | [`e3.rs`]                         | none                   | chain writer                               |

## Why it is this way

- The node was rewritten beside the earlier one, with no compatibility layer between them (D1).
- The node's whole protocol state is one deterministic machine with one journal (D8).

## Read the code

1. [`Machine`]: 26 lines, and the contract of the whole design.
2. The module list at the top of [`protocol/src/lib.rs`]: the capabilities, one module each.
3. The module comment of [`node/src/lib.rs`]: what the composition root wires together.

---

Previous: [1. What a ciphernode does](01-what-a-ciphernode-does.md) · [Contents](README.md) · Next:
[3. The machine](03-the-machine.md)

[`Machine`]: ../../crates/protocol/src/machine.rs#L18
[`Node`]: ../../crates/protocol/src/node.rs#L750
[`Engine`]: ../../crates/ciphernode/engine/src/lib.rs#L140
[`runtime::run`]: ../../crates/ciphernode/node/src/runtime.rs#L156
[`selection.rs`]: ../../crates/protocol/src/selection.rs
[`registry.rs`]: ../../crates/protocol/src/registry.rs
[`dkg/`]: ../../crates/protocol/src/dkg/
[`decryption/`]: ../../crates/protocol/src/decryption/
[`accusation/`]: ../../crates/protocol/src/accusation/
[`e3.rs`]: ../../crates/protocol/src/e3.rs
[`jobs/dkg.rs`]: ../../crates/ciphernode/jobs/src/dkg.rs
[`jobs/decryption.rs`]: ../../crates/ciphernode/jobs/src/decryption.rs
[`jobs/accusation.rs`]: ../../crates/ciphernode/jobs/src/accusation.rs
[`protocol/src/lib.rs`]: ../../crates/protocol/src/lib.rs
[`node/src/lib.rs`]: ../../crates/ciphernode/node/src/lib.rs
