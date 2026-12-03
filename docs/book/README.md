# The Ciphernode v2 Book

A guided path through the v2 ciphernode: what it does, how it is built, and where each rule lives in
the code.

The [decision log](../architecture/node-v2-decisions.md) records what was decided, one decision at a
time. This book teaches the design those decisions add up to, in an order you can learn it in. It is
for an engineer who knows distributed systems and threshold cryptography, and is new to this
codebase.

## How to read it

Read Part I and Part II in order: they are short, and everything else builds on them. After that,
Part III and Part IV do not depend on each other.

```text
 1 ─▶ 2 ─▶ 3 ─▶ 4 ─▶ 5 ─┬─▶ 6 ─▶ 7 ─▶ 8 ─▶ 9 ─▶ 10 ─▶ 11      Part III: what the node decides
                        └─▶ 12 ─▶ 13 ─▶ 14 ─▶ 15 ─▶ 16       Part IV: how it touches the world
```

| If you want                                    | Read                                      |
| ---------------------------------------------- | ----------------------------------------- |
| The architecture, in one sitting               | Chapters 1 to 4                           |
| The protocol: what a node decides, and why     | Chapters 6 to 11                          |
| One E3 from ticket to plaintext                | [Appendix E](appendix-e-one-e3.md)        |
| The node as a program: I/O, startup, operation | Chapters 12 to 16                         |
| To change the code                             | Chapter 17, then the chapter of your area |
| One fact                                       | The appendices                            |

The chapters share one shape: the idea, how it works, why it is this way (with the decisions behind
it), a short list of code to read in order, and tests that show the rules at work. The reading lists
matter. The code has good comments, and the book is a map to them, not a replacement.

## Contents

**Part I · Orientation**

1. [What a ciphernode does](01-what-a-ciphernode-does.md). The service, the contracts, the stages of
   an E3, the numbers N, H and T, and the proofs C0 to C7.
2. [One machine, many adapters](02-one-machine.md). The design in one chapter: a pure state machine,
   an engine around it, and one crate per kind of I/O.

**Part II · The core**

3. [The machine](03-the-machine.md). State, step, inputs and effects. Why time and randomness are
   inputs.
4. [Durability](04-durability.md). One transaction per step, the outbox, replay, and what a crash
   costs.
5. [Blobs](05-blobs.md). Where the large bytes and the secrets live.

**Part III · The life of an E3**

6. [Selection](06-selection.md). From a request to a committee, without one peer message.
7. [Messages between members](07-messages.md). Envelopes, admission, the hold, fetching and
   re-sending.
8. [The DKG](08-dkg.md). Eight steps from a committee to a published key.
9. [Decryption](09-decryption.md). From a ciphertext to a published plaintext.
10. [Accusations](10-accusations.md). From a failing proof to a slash proposal.
11. [Endings](11-endings.md). Deadlines, turns, and when an E3 leaves a node.

**Part IV · The shell**

12. [The runtime](12-runtime.md). The loop, the effects, and how the node starts and stops work.
13. [The chain adapter](13-chain.md). Logs in as facts, transactions out, and the operator's
    account.
14. [The network adapter](14-network.md). Gossip, blobs, and the bounds on both.
15. [The jobs](15-jobs.md). The cryptography and the proofs.
16. [Starting, stopping, operating](16-operating.md). Preflight, the data directory, upgrades, and
    what the node tells its operator.

**Part V · Confidence**

17. [Testing](17-testing.md). The test layers, the pinned bytes and the simulator.

**Appendices**

- [A. Decisions](appendix-a-decisions.md). Every decision of the log, with its chapters.
- [B. Glossary](appendix-b-glossary.md).
- [C. Numbers](appendix-c-numbers.md). The main time limits and bounds, with their sources.
- [D. Dependencies](appendix-d-dependencies.md). The crates, inside and outside.
- [E. One E3, step by step](appendix-e-one-e3.md). A recorded simulator run, seen by the aggregator,
  a member outside the roster and an operator that didn't get a seat.

## Conventions

- **Links into the code** look like [`Node::step`] and go to the line where that name is defined.
  Line numbers are those of commit `bb6bd0e`. If the code has moved since, search for the name.
- **`D44`** means decision 44 of the decision log. Appendix A lists them all.
- **N, H and T** are a committee's size, its roster's size and its threshold (chapter 1).
- **"The chain"** in a protocol chapter means the confirmed logs this node has read, in order,
  together with the contract reads that complete them.
- **"This node"** is the one whose code you are reading. **"A member"** is any node on the E3's
  committee, this one included.

## What this book is not

It does not restate the circuits' statements, the contracts or the CLI. Those live in
[`theinterfold/interfold`](https://github.com/theinterfold/interfold/tree/31cd408ea5131de7e700ae3438aecea9000b45bf),
and the book links to them where they matter. And it is not the authority: where the book and the
code disagree, the code is right, and a test probably says so.

[`Node::step`]: ../../crates/protocol/src/node.rs#L1310
