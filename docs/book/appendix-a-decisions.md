# Appendix A. Decisions

The [decision log](../architecture/node-v2-decisions.md) is the authority on why the node is the way
it is. This index gives each decision in one line, and the chapters that explain it. To read a
decision in full, search the log for its number, for example `**D44.`

| #   | Decision                                                                                  | Chapters                                                              |
| --- | ----------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| D1  | A rewrite beside the earlier node                                                         | [2](02-one-machine.md)                                                |
| D2  | One embedded transactional store (redb)                                                   | [4](04-durability.md)                                                 |
| D3  | tokio tasks and bounded channels; no actix                                                | [12](12-runtime.md)                                                   |
| D4  | Time is an input                                                                          | [3](03-the-machine.md)                                                |
| D5  | Randomness is an input                                                                    | [3](03-the-machine.md), [15](15-jobs.md)                              |
| D6  | Identity by source, not by clock                                                          | [3](03-the-machine.md)                                                |
| D7  | Contract-verified bytes are locked by golden tests first                                  | [17](17-testing.md)                                                   |
| D8  | One pure `Node` machine, one journal                                                      | [2](02-one-machine.md), [3](03-the-machine.md), [4](04-durability.md) |
| D9  | Machines are deterministic                                                                | [3](03-the-machine.md)                                                |
| D10 | Peer messages wait in the bounded hold until the chain fact that lets the node judge them | [7](07-messages.md)                                                   |
| D11 | Every input first applies the deadlines that have passed                                  | [3](03-the-machine.md)                                                |
| D12 | Ready reports only grow                                                                   | [8](08-dkg.md)                                                        |
| D13 | One verification job per dealer                                                           | [8](08-dkg.md)                                                        |
| D14 | Signatures are requested in batches                                                       | [8](08-dkg.md)                                                        |
| D15 | Only roster members make a decryption key (C4) and send a keyshare                        | [8](08-dkg.md), [9](09-decryption.md)                                 |
| D16 | Accepting a roster fixes it                                                               | [8](08-dkg.md)                                                        |
| D17 | Proof bytes are blobs                                                                     | [5](05-blobs.md)                                                      |
| D18 | Decryption takes its authority from the chain                                             | [9](09-decryption.md)                                                 |
| D19 | One re-send rule for every message a node sends                                           | [7](07-messages.md)                                                   |
| D20 | Selection reads the node's own registry history                                           | [6](06-selection.md)                                                  |
| D21 | No history sync                                                                           | [7](07-messages.md)                                                   |
| D22 | Blobs travel from their publisher, not through DHT records                                | [5](05-blobs.md), [7](07-messages.md), [14](14-network.md)            |
| D23 | A ciphertext is fetched, not read from the log                                            | [9](09-decryption.md)                                                 |
| D24 | Nodes fail stalled E3s and settle failed ones, in turns                                   | [11](11-endings.md)                                                   |
| D25 | The node refreshes its operator in each owner capacity window                             | [16](16-operating.md)                                                 |
| D26 | A data directory says what it is                                                          | [4](04-durability.md), [16](16-operating.md)                          |
| D27 | Jobs prove with the circuits directly, and a check binds what it received to the proof    | [9](09-decryption.md), [10](10-accusations.md), [15](15-jobs.md)      |
| D28 | An accusation carries the failing proof; H votes are the quorum for a slash proposal      | [10](10-accusations.md)                                               |
| D29 | `interfold start` runs this node, from the operator's configuration and keys              | [16](16-operating.md)                                                 |
| D30 | The reader waits for the RPC node to announce logs, and the wallet sends over HTTP        | [13](13-chain.md)                                                     |
| D31 | H votes against a member move aggregation off it before the chain does                    | [8](08-dkg.md), [10](10-accusations.md)                               |
| D32 | A completed E3 ends unless a pending check, accusation fetch or open window needs it      | [11](11-endings.md)                                                   |
| D33 | The network keeps the earlier node's admission limits; delivery stays best effort         | [14](14-network.md)                                                   |
| D34 | Writer retries do not jitter                                                              | [13](13-chain.md)                                                     |
| D35 | A losing key's chunks still go out                                                        | [13](13-chain.md)                                                     |
| D36 | A dealer signs the C3 proofs of the shares it sends, not its placeholders                 | [8](08-dkg.md)                                                        |
| D37 | The reader keeps the facts the machine acts on                                            | [13](13-chain.md)                                                     |
| D38 | A node starts only from a verified configuration                                          | [16](16-operating.md)                                                 |
| D39 | The chain says when a call is finished                                                    | [13](13-chain.md)                                                     |
| D40 | One builder for chain connections, and a provider's limit is learned once                 | [13](13-chain.md)                                                     |
| D41 | An effect says how long it is owed                                                        | [11](11-endings.md), [12](12-runtime.md), [15](15-jobs.md)            |
| D42 | A blob store has three spaces                                                             | [5](05-blobs.md)                                                      |
| D43 | Folding follows arrivals                                                                  | [8](08-dkg.md)                                                        |
| D44 | Admission is one read-only rule, before the journal                                       | [7](07-messages.md), [12](12-runtime.md)                              |
| D45 | Fetching is fair and bounded                                                              | [14](14-network.md)                                                   |
| D46 | One owner decides who to dial                                                             | [14](14-network.md)                                                   |
| D47 | A vote is a vote, and a check verifies before it compares                                 | [10](10-accusations.md), [15](15-jobs.md)                             |
| D48 | A convicted member is left out of the roster a node chooses                               | [8](08-dkg.md)                                                        |
| D49 | The node explains itself                                                                  | [16](16-operating.md)                                                 |
| D50 | An accusation window must have a reason to stay open                                      | [10](10-accusations.md), [11](11-endings.md)                          |
| D51 | Who carried a message does not matter; who signed it does                                 | [14](14-network.md)                                                   |
| D52 | The deployment's name is the Interfold address alone                                      | [14](14-network.md)                                                   |
| D53 | The operator's RPC is inside the node's trust boundary                                    | [13](13-chain.md)                                                     |
| D54 | Recovered work waits for the chain                                                        | [4](04-durability.md), [12](12-runtime.md)                            |
| D55 | A blob goes only to its E3's committee, in the order asked                                | [14](14-network.md)                                                   |
| D56 | Purge deletes data, never keys                                                            | [16](16-operating.md)                                                 |
| D57 | Whether a call goes out follows the reader; its gas follows where it will run             | [13](13-chain.md)                                                     |
| D58 | A call that only writes a log is finished when its log says so                            | [13](13-chain.md)                                                     |
| D59 | A node shows that it read the whole registry                                              | [12](12-runtime.md)                                                   |
| D60 | The account frees a nonce that no call drives                                             | [13](13-chain.md)                                                     |
| D61 | A clean stop leaves a snapshot, and a node can drain                                      | [4](04-durability.md), [6](06-selection.md), [16](16-operating.md)    |
| D62 | The machine reads no availability layer's coordinates                                     | [9](09-decryption.md)                                                 |
| D63 | A request names its BFV profile by its configuration ID                                   | [15](15-jobs.md), [16](16-operating.md)                               |

## Two limits the log records

Two decisions accept a known cost. Know them before you rely on the node for something they do not
give.

- **D32.** If the node has no outstanding evidence work or open accusation when it reads completion,
  it drops the E3 and its key share. It cannot vote on an accusation that reaches it afterwards.
- **D53.** The node believes its one RPC endpoint. A second, independent endpoint to check it
  against is a known design that is not built.

---

Previous: [17. Testing](17-testing.md) · [Contents](README.md) · Next:
[Appendix B. Glossary](appendix-b-glossary.md)
