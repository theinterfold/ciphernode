# Appendix E. One E3, step by step

This is one E3 as seen by three operators: the aggregator, a committee member outside the roster and
an operator that didn't get a seat. The table covers every input and effect of the aggregator,
grouping repeated inputs at the same time.

The trace was recorded from the simulator (chapter 7) at the commit this book describes: a Minimum
committee (N = 3, H = 2, T = 1), seed `7`, four operators, no faults or chain lag, and `MockJobs`.
Operators **4, 3 and 1** became parties **0, 1 and 2**, respectively, in committee address order.
Operator 2 was not selected. Party 0 aggregated every phase; parties 0 and 1 formed the roster.
Times are virtual seconds. Gossip, fetches and job answers take one second in this run; `Signed`
comes back in the same second as `Sign`.

To step through this run yourself, open
[A quiet E3](https://theinterfold.github.io/ciphernode/playground/#scenario/quiet) in the
playground. It starts this same world, and a playground test checks that its aggregator applies the
inputs of this table at the same seconds, up to the key's publication, with one difference: the
playground's network, like a real one, hands a share only to its recipient, so at 108 party 0
receives two `Announced` Shares, not four. After the key the times differ: the playground's
requester publishes the ciphertext 300 seconds after the key, at 421, not at 100500.

Press **Step** for one delivery or **Run E3** to reach the result; you can inspect earlier rows
either way. The board shows the chain first, then ops 1, 2, 3 and 4. When the committee is finalized, op 4
gets the `P0` badge and stays in the rightmost lane. Select op 4's `SeedReady` at 5 s for the
committee seed (`7`) and ticket deadline (`100 s`). Open **Step details** for the state and
`SubmitTicket` effect at that entry, even after the run has finished. At 107 s, open the
triangle beside op 4's `SharesMade`. Its branches show C1, C2a, C2b and each recipient's three
C3a and three C3b proofs feeding one `Sign` request. The proofs are outputs of one local job;
they share a delivery time. Select a proof for its blob, public inputs and signing hash, or
follow the signing effect to the `Signed` input. To share the first C3a for op 3, select
**C3a · op 3 · encrypt secret row 1** and choose **Menu → Save or share → Copy link**. The link
opens `SharesMade` with that proof unfolded. In **Watch**, expand **Scenario checklist** for
links to the `SeedReady` and `SharesMade` rows.

The board’s **Time** column shows the virtual clock. Click the item marked **Next** beneath its
lane to inspect it in **Queue** without advancing time. Expand **All queued deliveries** for the
rest in order.
Folding a DKG step keeps the other rows in time order, including steps 5, 6 and 7 where the
work overlaps.

## Party 0: a roster member, and the aggregator

| Time              | Input                                                                                     | Effects returned                                                                    | See          |
| ----------------- | ----------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- | ------------ |
| 0                 | 18 chain facts: the slashing manager, the vote validity, and four facts for each operator | none: the registry's history is built                                               | 3            |
| 1                 | `Chain` E3Requested                                                                       | none: the E3 exists, without a seed                                                 | 3            |
| 5                 | `Chain` SeedReady                                                                         | `Submit` SubmitTicket                                                               | 3            |
| 101               | `Tick`                                                                                    | `Submit` FinalizeCommittee: the ticket deadline was 100, and this node ranked first | 3            |
| 102               | `Chain` CommitteeFinalized                                                                | `Run` MakeEncryptionKey                                                             | DKG 1        |
| 103               | `Job` EncryptionKeyMade                                                                   | `Sign`, 1 hash                                                                      | DKG 1        |
| 103               | `Signed`                                                                                  | `Gossip` EncryptionKey                                                              | DKG 1        |
| 104               | `Announced` EncryptionKey, from each peer                                                 | `FetchBlobs`, for each                                                              | 6            |
| 105               | `Peer` EncryptionKey, from each peer                                                      | `Run` CheckEncryptionKey, for each                                                  | DKG 1        |
| 106               | `Job` EncryptionKeyChecked, twice                                                         | after the second, every key is valid: `Run` MakeShares                              | DKG 2        |
| 107               | `Job` SharesMade                                                                          | `Sign`, 15 hashes: C1, C2a, C2b, and six C3 proofs for each of two recipients       | DKG 2        |
| 107               | `Signed`                                                                                  | `Gossip` Shares, twice: one message per recipient                                   | DKG 2        |
| 108               | Four `Announced` Shares: two from each peer                                               | `FetchBlobs` for the two addressed to party 0; none for the other two               | 6            |
| 109               | `Peer` Shares, from each peer                                                             | `Run` CheckShares, for each                                                         | DKG 2        |
| 110               | `Job` SharesChecked, twice                                                                | after the second: `Gossip` Ready, `Note` Ready                                      | DKG 3        |
| 111               | `Announced` Ready, from party 1                                                           | `Note` Ready, `Gossip` Roster, `Run` MakeDecryptionKey, `Note` RosterAccepted       | DKG 4, DKG 5 |
| 111               | `Announced` Ready, from party 2                                                           | `Note` Ready                                                                        | DKG 3        |
| 112               | `Job` DecryptionKeyMade                                                                   | `Sign`, 2 hashes: C4a and C4b                                                       | DKG 5        |
| 112               | `Signed`                                                                                  | `Gossip` DecryptionKey, `Run` FoldProofs                                            | DKG 5, DKG 7 |
| 113               | `Job` ProofsFolded                                                                        | `Sign`, 1 hash: the fold attestation                                                | DKG 7        |
| 113               | `Signed`                                                                                  | `Gossip` NodeFold                                                                   | DKG 7        |
| 114               | `Announced` DecryptionKey, from party 1                                                   | `FetchBlobs`                                                                        | 6            |
| 115               | `Peer` DecryptionKey                                                                      | `Run` CheckDecryptionKey                                                            | DKG 5        |
| 115               | `Announced` NodeFold, from party 1                                                        | `FetchBlobs`                                                                        | 6            |
| 116               | `Announced` Keyshare, from party 1                                                        | `FetchBlobs`                                                                        | 6            |
| 116               | `Job` DecryptionKeyChecked                                                                | `Gossip` Keyshare: every other roster member's C4 has its verdict                   | DKG 6        |
| 116               | `Peer` NodeFold                                                                           | none: the fold is kept                                                              | DKG 8        |
| 117               | `Peer` Keyshare                                                                           | all shares of the public key are here: `Run` CheckKeyshare, twice; `Run` FoldRoster | DKG 8        |
| 118               | `Job` KeyshareChecked, twice                                                              | none                                                                                | DKG 8        |
| 118               | `Job` RosterFolded                                                                        | `Run` FoldRoster: the second roster member's fold                                   | DKG 8        |
| 119               | `Job` RosterFolded                                                                        | `Run` AggregateKey                                                                  | DKG 8        |
| 120               | `Job` KeyAggregated                                                                       | `Submit` PublishCommittee                                                           | DKG 8, 5     |
| 121               | `Chain` KeyPublished                                                                      | none: the DKG is over, and decryption is set up                                     | 3            |
| 133, 10101, 91000 | `Tick`, once at each time                                                                 | none: the E3 is already waiting for ciphertext                                      | 2, 3         |
| 100500            | `Chain` CiphertextReady                                                                   | `Fetch`                                                                             | 3            |
| 100501            | `Fetched`                                                                                 | `Run` MakeShares (decryption)                                                       | 3            |
| 100502            | `Job` SharesMade                                                                          | `Sign`, 1 hash: C6                                                                  | 3            |
| 100502            | `Signed`                                                                                  | `Gossip` DecryptionShares                                                           | 3            |
| 100503            | `Announced` DecryptionShares, from party 1                                                | `FetchBlobs`                                                                        | 6            |
| 100504            | `Peer` DecryptionShares                                                                   | T + 1 shares are here: `Run` CheckShares, twice                                     | 3            |
| 100505            | `Job` SharesChecked, twice                                                                | after the second: `Run` AggregatePlaintext                                          | 3            |
| 100506            | `Job` PlaintextMade                                                                       | `Submit` PublishPlaintext                                                           | 3, 5         |
| 100507            | `Chain` StageChanged to Complete                                                          | none: the E3 leaves the node                                                        | 3            |
| 100532, 150001    | `Tick`, once at each time                                                                 | none: the E3 is no longer held                                                      | 2, 3         |

"DKG 4" means step 4 of the DKG, in chapter 3. A plain number is a chapter.

Things to notice:

- **Make, sign, send** (chapter 2) appears five times: for the encryption key, the dealt shares,
  the secret key share's proofs, the fold attestation and the decryption shares.
- **One step can do several things.** At 111 one Ready report was all the aggregator needed: in that
  single step it proposed the roster, accepted it and started making its secret key share.
- **Waiting need not mean silence.** The computation runs elsewhere. Three ticks reached party 0
  between key publication and ciphertext and two more after completion. None produced an effect. The
  simulator's [`Sim::schedule_tick`] can leave an earlier wake-up in its queue after the machine's
  next deadline has changed.

## Party 2: a member outside the roster

Operator 1 submitted a ticket at 5. Its turn to finalize was at 131; by then it had already read
`CommitteeFinalized` at 102. It never submitted `FinalizeCommittee`. Its DKG followed the same
make-and-check steps through `Ready` at 110. After that:

- At 112 the roster arrived from party 0. The node accepted it (`Note` RosterAccepted) and started
  no job to make a secret key share: it is not in the roster.
- It fetched both roster members' `DecryptionKey` messages and ran `CheckDecryptionKey` on each.
- It fetched both members' `NodeFold` and `Keyshare` messages. Their `Peer` inputs returned no
  effects: it kept them in case it had to take over as key aggregator. It would not need its own
  secret key share to do that.
- At `CiphertextReady` it fetched the ciphertext. `Fetched` had no effect, because the node holds no
  secret key share. It then fetched and kept both roster members' `DecryptionShares`.

## The operator that was not selected

Operator 2 built the same registry, received the same request and seed, and submitted its ticket
at 5. At 102 it read `CommitteeFinalized` without its address, and the E3 ended there for it. Every
later announcement and chain fact for that E3 produced no effect. At the end of the run none of the
four operators held the E3.

## What a real node does differently

- Here the simulator hands each gossip message to **every other** node. In production the network
  filters shares addressed to someone else before the inbox, and the loop classifies announcements
  before journaling them. That is why the two no-effect inputs at 108 appear only in the simulator
  (chapters 2 and 6).
- The jobs here are mocks that return results of the right shape. With a prover, `MakeShares` alone
  can run for a long time, and the checks of chapter 4 really verify.
- The chain here is the simulator's. A real `Submit` goes through the writer; its acknowledgement
  ends the outbox entry. The protocol learns the outcome separately, when the reader supplies a
  confirmed fact (chapter 5).

For the delivery rules behind the trace, read [`Sim::act`] and [`Sim::submit`].

---

Previous: [Appendix D. Dependencies](appendix-d-dependencies.md) · [Contents](README.md)

[`Sim::act`]: ../../crates/testing/sim/src/lib.rs#L310
[`Sim::submit`]: ../../crates/testing/sim/src/lib.rs#L370
[`Sim::schedule_tick`]: ../../crates/testing/sim/src/lib.rs#L475
