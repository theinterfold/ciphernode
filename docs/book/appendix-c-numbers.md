# Appendix C. Numbers

The node's main time limits and bounds. Each links to the code that sets it, at the commit this book
describes.

## Protocol: time

| What                                            | Value                              | Constant                                           |
| ----------------------------------------------- | ---------------------------------- | -------------------------------------------------- |
| Key cutoff                                      | 10% into the DKG window            | [`DkgTiming::key_cutoff`]                          |
| Share checkpoint                                | 75% into the DKG window            | [`DkgTiming::share_checkpoint`]                    |
| Roster aggregator's budget                      | 10 min                             | [`ROSTER_BUDGET`]                                  |
| Key aggregator's budget                         | 40 min                             | [`PUBLIC_KEY_BUDGET`]                              |
| Plaintext aggregator's budget                   | 10 min                             | [`PLAINTEXT_BUDGET`]                               |
| Re-send: first wait, longest wait, for at most  | 30 s, 5 min, 8 h                   | [`FIRST_INTERVAL`], [`MAX_INTERVAL`], [`MAX_SPAN`] |
| Turns: apart, and how many                      | 30 s, 20                           | [`TURN`], [`TURNS`]                                |
| A turn is "long past" after                     | 30 s                               | [`LONG_PAST`]                                      |
| Eligibility read; time kept for the ticket      | 20 s; 20 s                         | [`ELIGIBILITY_READ`], [`TICKET_RESERVE`]           |
| Slash: submitters, and their turns apart        | 3, 30 s                            | [`SUBMITTERS`], [`SUBMIT_TURN`]                    |
| A vote's window may start ahead of the clock by | 30 s                               | [`CLOCK_SKEW`]                                     |
| A slashable failure keeps its E3 for            | 24 h 5 min, plus the vote validity | [`SLASHABLE_FAILURE_GRACE`]                        |

## Protocol: bounds

| What                                               | Value                   | Constant                                                |
| -------------------------------------------------- | ----------------------- | ------------------------------------------------------- |
| Blobs one message may name                         | 128                     | [`MAX_MESSAGE_BLOBS`]                                   |
| Hold, per sender                                   | 64 messages, 128 MiB    | [`HOLD_PER_SENDER_MESSAGES`], [`HOLD_PER_SENDER_BYTES`] |
| Hold, per E3                                       | 512 messages, 128 MiB   | [`HOLD_PER_E3_MESSAGES`], [`HOLD_PER_E3_BYTES`]         |
| Hold, in total                                     | 1,024 messages, 256 MiB | [`HOLD_TOTAL_MESSAGES`], [`HOLD_TOTAL_BYTES`]           |
| A held message waits at most                       | 10 min                  | [`HOLD_FOR`]                                            |
| Votes of one member that wait for their accusation | 8                       | [`EARLY_VOTES_PER_MEMBER`]                              |
| Ended E3s remembered                               | 1,024                   | [`ENDED_MEMORY`]                                        |

## Runtime

| What                                         | Value                    | Constant                               |
| -------------------------------------------- | ------------------------ | -------------------------------------- |
| A snapshot every                             | 100 steps                | [`snapshot_every`]                     |
| A failed job runs again after                | 5 s, doubling to 60 s    | [`Backoff::JOB`]                       |
| A submission is built again after            | 30 s, doubling to 10 min | [`Backoff::SUBMISSION`]                |
| A ciphertext fetch runs again after          | 30 s, doubling to 60 s   | [`Backoff::CIPHERTEXT`]                |
| A stop waits for cancelled jobs for          | 5 s                      | [`JOB_STOP_LIMIT`]                     |
| The account looks for abandoned nonces every | 60 s                     | [`FREE_NONCES_EVERY`]                  |
| Operator refresh: after a start; window      | 10 min; 30 days          | [`FIRST_REFRESH`], [`CAPACITY_WINDOW`] |
| Memory: per prover; kept for the node        | 13 GiB; 4 GiB            | [`PROVER_BYTES`], [`RESERVE_BYTES`]    |

## Chain

| What                                                   | Value                    | Constant                           |
| ------------------------------------------------------ | ------------------------ | ---------------------------------- |
| Longest wait for the next poll after a successful read | 60 s                     | [`LONGEST_WAIT`]                   |
| The reader waits for one answer for                    | 30 s                     | [`LONGEST_ANSWER`]                 |
| A call is tried again after                            | 30 s, doubling to 10 min | [`FIRST_RETRY`], [`LONGEST_RETRY`] |
| A send waits for its receipt for                       | 5 min                    | [`RECEIPT_TIMEOUT`]                |

## Network

| What                                                  | Value               | Constant                                                      |
| ----------------------------------------------------- | ------------------- | ------------------------------------------------------------- |
| Largest envelope                                      | 4 MiB               | [`MAX_ENVELOPE_BYTES`]                                        |
| Largest blob                                          | 32 MiB              | [`MAX_BLOB_BYTES`]                                            |
| A blob request may take                               | 120 s               | [`BLOB_REQUEST_TIMEOUT`]                                      |
| A copy counts if sent at most … ago, or … ahead       | 10 min; 2 min       | [`MAX_COPY_AGE`], [`MAX_CLOCK_AHEAD`]                         |
| Inbox, in total                                       | 64 MiB              | [`MAX_TOTAL_BYTES`]                                           |
| Inbox, per sender                                     | 128 messages, 8 MiB | [`MAX_SENDER_MESSAGES`], [`MAX_SENDER_BYTES`]                 |
| Blob reads at once; with one peer; bytes on their way | 8; 2; 256 MiB       | [`MAX_ACTIVE`], [`MAX_ACTIVE_PER_PEER`], [`MAX_ACTIVE_BYTES`] |
| A fetch waits in the queue for at most                | 10 min              | [`LONGEST_FETCH`]                                             |
| Blobs served at once                                  | 8                   | [`MAX_SERVING`]                                               |
| Inbound connections per address group                 | 8                   | [`MAX_INBOUND_PER_ADDRESS_GROUP`]                             |
| Inbound connections that wait for Identify            | 16                  | [`MAX_WAITING_FOR_IDENTIFY`]                                  |
| A peer must identify within                           | 30 s                | [`IDENTIFY_LIMIT`]                                            |
| A peer may stay without the topic for                 | 30 s                | [`SUBSCRIPTION_GRACE`]                                        |
| Redial of a configured peer: first, longest wait      | 15 s, 5 min         | [`FIRST_REDIAL`], [`LONGEST_REDIAL`]                          |

---

Previous: [Appendix B. Glossary](appendix-b-glossary.md) · [Contents](README.md) · Next:
[Appendix D. Dependencies](appendix-d-dependencies.md)

[`DkgTiming::key_cutoff`]: ../../crates/protocol/src/dkg/timing.rs#L23
[`DkgTiming::share_checkpoint`]: ../../crates/protocol/src/dkg/timing.rs#L28
[`ROSTER_BUDGET`]: ../../crates/protocol/src/dkg/roster.rs#L23
[`PUBLIC_KEY_BUDGET`]: ../../crates/protocol/src/dkg/aggregation.rs#L29
[`PLAINTEXT_BUDGET`]: ../../crates/protocol/src/decryption/mod.rs#L36
[`FIRST_INTERVAL`]: ../../crates/protocol/src/resend.rs#L23
[`MAX_INTERVAL`]: ../../crates/protocol/src/resend.rs#L24
[`MAX_SPAN`]: ../../crates/protocol/src/resend.rs#L25
[`TURN`]: ../../crates/protocol/src/e3.rs#L190
[`TURNS`]: ../../crates/protocol/src/e3.rs#L191
[`LONG_PAST`]: ../../crates/protocol/src/e3.rs#L195
[`ELIGIBILITY_READ`]: ../../crates/protocol/src/node.rs#L1284
[`TICKET_RESERVE`]: ../../crates/protocol/src/node.rs#L1285
[`SUBMITTERS`]: ../../crates/protocol/src/accusation/cases.rs#L28
[`SUBMIT_TURN`]: ../../crates/protocol/src/accusation/cases.rs#L29
[`CLOCK_SKEW`]: ../../crates/protocol/src/accusation/cases.rs#L31
[`EARLY_VOTES_PER_MEMBER`]: ../../crates/protocol/src/accusation/cases.rs#L34
[`SLASHABLE_FAILURE_GRACE`]: ../../crates/protocol/src/node.rs#L37
[`ENDED_MEMORY`]: ../../crates/protocol/src/node.rs#L40
[`MAX_MESSAGE_BLOBS`]: ../../crates/protocol/src/node.rs#L305
[`HOLD_FOR`]: ../../crates/protocol/src/node.rs#L1373
[`HOLD_PER_SENDER_MESSAGES`]: ../../crates/protocol/src/node.rs#L1374
[`HOLD_PER_SENDER_BYTES`]: ../../crates/protocol/src/node.rs#L1375
[`HOLD_PER_E3_MESSAGES`]: ../../crates/protocol/src/node.rs#L1376
[`HOLD_PER_E3_BYTES`]: ../../crates/protocol/src/node.rs#L1377
[`HOLD_TOTAL_MESSAGES`]: ../../crates/protocol/src/node.rs#L1378
[`HOLD_TOTAL_BYTES`]: ../../crates/protocol/src/node.rs#L1379
[`snapshot_every`]: ../../crates/ciphernode/node/src/launch.rs#L238
[`Backoff::JOB`]: ../../crates/ciphernode/node/src/effects.rs#L55
[`Backoff::SUBMISSION`]: ../../crates/ciphernode/node/src/effects.rs#L56
[`Backoff::CIPHERTEXT`]: ../../crates/ciphernode/node/src/effects.rs#L58
[`CAPACITY_WINDOW`]: ../../crates/ciphernode/node/src/runtime.rs#L42
[`FIRST_REFRESH`]: ../../crates/ciphernode/node/src/runtime.rs#L45
[`JOB_STOP_LIMIT`]: ../../crates/ciphernode/node/src/runtime.rs#L55
[`FREE_NONCES_EVERY`]: ../../crates/ciphernode/node/src/runtime.rs#L57
[`PROVER_BYTES`]: ../../crates/ciphernode/node/src/memory.rs#L19
[`RESERVE_BYTES`]: ../../crates/ciphernode/node/src/memory.rs#L20
[`LONGEST_WAIT`]: ../../crates/ciphernode/chain/src/reader.rs#L26
[`LONGEST_ANSWER`]: ../../crates/ciphernode/chain/src/reader.rs#L30
[`FIRST_RETRY`]: ../../crates/ciphernode/chain/src/writer.rs#L53
[`LONGEST_RETRY`]: ../../crates/ciphernode/chain/src/writer.rs#L54
[`RECEIPT_TIMEOUT`]: ../../crates/ciphernode/chain/src/wallet.rs#L32
[`MAX_ENVELOPE_BYTES`]: ../../crates/ciphernode/p2p/src/behaviour.rs#L26
[`MAX_BLOB_BYTES`]: ../../crates/ciphernode/p2p/src/behaviour.rs#L28
[`BLOB_REQUEST_TIMEOUT`]: ../../crates/ciphernode/p2p/src/behaviour.rs#L36
[`MAX_COPY_AGE`]: ../../crates/ciphernode/p2p/src/driver.rs#L67
[`MAX_CLOCK_AHEAD`]: ../../crates/ciphernode/p2p/src/driver.rs#L68
[`MAX_TOTAL_BYTES`]: ../../crates/ciphernode/p2p/src/inbox.rs#L20
[`MAX_SENDER_BYTES`]: ../../crates/ciphernode/p2p/src/inbox.rs#L21
[`MAX_SENDER_MESSAGES`]: ../../crates/ciphernode/p2p/src/inbox.rs#L22
[`MAX_ACTIVE`]: ../../crates/ciphernode/p2p/src/fetcher.rs#L26
[`MAX_ACTIVE_PER_PEER`]: ../../crates/ciphernode/p2p/src/fetcher.rs#L28
[`MAX_ACTIVE_BYTES`]: ../../crates/ciphernode/p2p/src/fetcher.rs#L29
[`LONGEST_FETCH`]: ../../crates/ciphernode/p2p/src/fetcher.rs#L35
[`MAX_SERVING`]: ../../crates/ciphernode/p2p/src/serving.rs#L26
[`MAX_INBOUND_PER_ADDRESS_GROUP`]: ../../crates/ciphernode/p2p/src/inbound_ip_limits.rs#L39
[`MAX_WAITING_FOR_IDENTIFY`]: ../../crates/ciphernode/p2p/src/inbound_ip_limits.rs#L43
[`IDENTIFY_LIMIT`]: ../../crates/ciphernode/p2p/src/peers.rs#L47
[`SUBSCRIPTION_GRACE`]: ../../crates/ciphernode/p2p/src/peers.rs#L55
[`FIRST_REDIAL`]: ../../crates/ciphernode/p2p/src/peers.rs#L38
[`LONGEST_REDIAL`]: ../../crates/ciphernode/p2p/src/peers.rs#L40
