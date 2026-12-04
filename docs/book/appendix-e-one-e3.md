# Appendix E. One E3, step by step

This is one E3 as seen by three operators: the aggregator, a committee member outside the roster and
an operator that didn't get a seat. The table covers every input and effect of the aggregator,
grouping repeated inputs at the same time.

The trace was recorded from the simulator (chapter 17) at the commit this book describes: a Minimum
committee (N = 3, H = 2, T = 1), seed `7`, four operators, no faults or chain lag, and `MockJobs`.
Operators **4, 3 and 1** became parties **0, 1 and 2**, respectively, in committee address order.
Operator 2 was not selected. Party 0 aggregated every phase; parties 0 and 1 formed the roster.
Times are virtual seconds. Gossip, fetches and job answers take one second in this run; `Signed`
comes back in the same second as `Sign`.

## Party 0: a roster member, and the aggregator

| Time              | Input                                                                                     | Effects returned                                                                    | See      |
| ----------------- | ----------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- | -------- |
| 0                 | 18 chain facts: the slashing manager, the vote validity, and four facts for each operator | none: the registry's history is built                                               | 6        |
| 1                 | `Chain` E3Requested                                                                       | none: the E3 exists, without a seed                                                 | 6        |
| 5                 | `Chain` SeedReady                                                                         | `Submit` SubmitTicket                                                               | 6        |
| 101               | `Tick`                                                                                    | `Submit` FinalizeCommittee: the ticket deadline was 100, and this node ranked first | 6, 11    |
| 102               | `Chain` CommitteeFinalized                                                                | `Run` MakeEncryptionKey                                                             | 8.1      |
| 103               | `Job` EncryptionKeyMade                                                                   | `Sign`, 1 hash                                                                      | 8.1      |
| 103               | `Signed`                                                                                  | `Gossip` EncryptionKey                                                              | 8.1      |
| 104               | `Announced` EncryptionKey, from each peer                                                 | `FetchBlobs`, for each                                                              | 7        |
| 105               | `Peer` EncryptionKey, from each peer                                                      | `Run` CheckEncryptionKey, for each                                                  | 8.1      |
| 106               | `Job` EncryptionKeyChecked, twice                                                         | after the second, every key is valid: `Run` MakeShares                              | 8.2      |
| 107               | `Job` SharesMade                                                                          | `Sign`, 15 hashes: C1, C2a, C2b, and six C3 proofs for each of two recipients       | 8.2      |
| 107               | `Signed`                                                                                  | `Gossip` Shares, twice: one message per recipient                                   | 8.2      |
| 108               | Four `Announced` Shares: two from each peer                                               | `FetchBlobs` for the two addressed to party 0; none for the other two               | 7        |
| 109               | `Peer` Shares, from each peer                                                             | `Run` CheckShares, for each                                                         | 8.2      |
| 110               | `Job` SharesChecked, twice                                                                | after the second: `Gossip` Ready, `Note` Ready                                      | 8.3      |
| 111               | `Announced` Ready, from party 1                                                           | `Note` Ready, `Gossip` Roster, `Run` MakeDecryptionKey, `Note` RosterAccepted       | 8.4, 8.5 |
| 111               | `Announced` Ready, from party 2                                                           | `Note` Ready                                                                        | 8.3      |
| 112               | `Job` DecryptionKeyMade                                                                   | `Sign`, 2 hashes: C4a and C4b                                                       | 8.5      |
| 112               | `Signed`                                                                                  | `Gossip` DecryptionKey, `Run` FoldProofs                                            | 8.5, 8.7 |
| 113               | `Job` ProofsFolded                                                                        | `Sign`, 1 hash: the fold attestation                                                | 8.7      |
| 113               | `Signed`                                                                                  | `Gossip` NodeFold                                                                   | 8.7      |
| 114               | `Announced` DecryptionKey, from party 1                                                   | `FetchBlobs`                                                                        | 7        |
| 115               | `Peer` DecryptionKey                                                                      | `Run` CheckDecryptionKey                                                            | 8.5      |
| 115               | `Announced` NodeFold, from party 1                                                        | `FetchBlobs`                                                                        | 7        |
| 116               | `Announced` Keyshare, from party 1                                                        | `FetchBlobs`                                                                        | 7        |
| 116               | `Job` DecryptionKeyChecked                                                                | `Gossip` Keyshare: every other roster member's C4 has its verdict                   | 8.6      |
| 116               | `Peer` NodeFold                                                                           | none: the fold is kept                                                              | 8.8      |
| 117               | `Peer` Keyshare                                                                           | every roster keyshare is here: `Run` CheckKeyshare, twice; `Run` FoldRoster         | 8.8      |
| 118               | `Job` KeyshareChecked, twice                                                              | none                                                                                | 8.8      |
| 118               | `Job` RosterFolded                                                                        | `Run` FoldRoster: the second roster member's fold                                   | 8.8      |
| 119               | `Job` RosterFolded                                                                        | `Run` AggregateKey                                                                  | 8.8      |
| 120               | `Job` KeyAggregated                                                                       | `Submit` PublishCommittee                                                           | 8.8, 13  |
| 121               | `Chain` KeyPublished                                                                      | none: the DKG is over, and decryption is set up                                     | 9        |
| 133, 10101, 91000 | `Tick`, once at each time                                                                 | none: the E3 is already waiting for ciphertext                                      | 3, 9     |
| 100500            | `Chain` CiphertextReady                                                                   | `Fetch`                                                                             | 9        |
| 100501            | `Fetched`                                                                                 | `Run` MakeShares (decryption)                                                       | 9        |
| 100502            | `Job` SharesMade                                                                          | `Sign`, 1 hash: C6                                                                  | 9        |
| 100502            | `Signed`                                                                                  | `Gossip` DecryptionShares                                                           | 9        |
| 100503            | `Announced` DecryptionShares, from party 1                                                | `FetchBlobs`                                                                        | 7        |
| 100504            | `Peer` DecryptionShares                                                                   | T + 1 shares are here: `Run` CheckShares, twice                                     | 9        |
| 100505            | `Job` SharesChecked, twice                                                                | after the second: `Run` AggregatePlaintext                                          | 9        |
| 100506            | `Job` PlaintextMade                                                                       | `Submit` PublishPlaintext                                                           | 9, 13    |
| 100507            | `Chain` StageChanged to Complete                                                          | none: the E3 leaves the node                                                        | 11       |
| 100532, 150001    | `Tick`, once at each time                                                                 | none: the E3 is no longer held                                                      | 3, 11    |

"8.4" means step 4 of chapter 8.

Things to notice:

- **Make, sign, send** (chapter 3) appears five times: for the key, the shares, the decryption key,
  the fold and the decryption shares.
- **One step can do several things.** At 111 one Ready report was all the aggregator needed: in that
  single step it proposed the roster, accepted it and started its decryption key.
- **Waiting need not mean silence.** The computation runs elsewhere. Three ticks reached party 0
  between key publication and ciphertext and two more after completion. None produced an effect. The
  simulator's [`Sim::schedule_tick`] can leave an earlier wake-up in its queue after the machine's
  next deadline has changed.

## Party 2: a member outside the roster

Operator 1 submitted a ticket at 5. Its turn to finalize was at 131; by then it had already read
`CommitteeFinalized` at 102. It never submitted `FinalizeCommittee`. Its DKG followed the same
make-and-check steps through `Ready` at 110. After that:

- At 112 the roster arrived from party 0. The node accepted it (`Note` RosterAccepted) and started
  no decryption key: it is not in the roster.
- It fetched both roster members' `DecryptionKey` messages and ran `CheckDecryptionKey` on each.
- It fetched both members' `NodeFold` and `Keyshare` messages. Their `Peer` inputs returned no
  effects: it kept them in case it had to take over as key aggregator. It would not need its own
  decryption key to do that.
- At `CiphertextReady` it fetched the ciphertext. `Fetched` had no effect, because the node holds no
  decryption key. It then fetched and kept both roster members' `DecryptionShares`.

## The operator that was not selected

Operator 2 built the same registry, received the same request and seed, and submitted its ticket
at 5. At 102 it read `CommitteeFinalized` without its address, and the E3 ended there for it. Every
later announcement and chain fact for that E3 produced no effect. At the end of the run none of the
four operators held the E3.

## What a real node does differently

- Here the simulator hands each gossip message to **every other** node. In production the network
  filters shares addressed to someone else before the inbox, and the loop classifies announcements
  before journaling them. That is why the two no-effect inputs at 108 appear only in the simulator
  (chapters 7 and 12).
- The jobs here are mocks that return results of the right shape. With a prover, `MakeShares` alone
  can run for a long time, and the checks of chapter 15 really verify.
- The chain here is the simulator's. A real `Submit` goes through the writer; its acknowledgement
  ends the outbox entry. The protocol learns the outcome separately, when the reader supplies a
  confirmed fact (chapter 13).

For the delivery rules behind the trace, read [`Sim::act`] and [`Sim::submit`].

---

Previous: [Appendix D. Dependencies](appendix-d-dependencies.md) · [Contents](README.md)

[`Sim::act`]: ../../crates/testing/sim/src/lib.rs#L308
[`Sim::submit`]: ../../crates/testing/sim/src/lib.rs#L368
[`Sim::schedule_tick`]: ../../crates/testing/sim/src/lib.rs#L473
