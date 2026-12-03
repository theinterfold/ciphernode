# Appendix B. Glossary

The words this book and the code use with a fixed meaning. The number is the chapter that explains
the word.

**Accusation.** A member's claim, with the evidence, that a proof another member signed fails. (10)

**Admission.** Two related things. For a message: the rule that decides whether the node drops,
holds, fetches or takes it (7). For the network: the set of operators whose messages it passes on,
and each E3's committee, as the machine last told it (14).

**Aggregator.** The one member that acts for the committee in a phase: it proposes the roster,
publishes the key, or publishes the plaintext. (8)

**Anchor.** A roster member's two key commitments. The key proof carries them, the registry stores
them, and the member's decryption shares are checked against them. (8, 9)

**Ballot.** See _window_.

**Blob.** Bytes stored once per E3 and named by their Keccak-256 hash. (5)

**Bootstrap node.** A node that only answers peer lookups. It takes no messages and serves no blobs.
(14)

**Budget.** How long an aggregator has before the next member takes over. (8)

**Candidate.** In selection: an operator that should submit a ticket (6). In an accusation: a proof
brought for a window that this node has not checked yet (10).

**Chain fact.** What the reader derives from a confirmed log, with any contract reads needed to
complete it. (3, 13)

**Committee.** The N members the lottery picked for an E3. (1, 6)

**Confirmed head.** The newest block that has its confirmations. The reader reads up to it, and the
writer decides against it. (13)

**Convicted.** This node counted H distinct votes on the same ballot. It skips that member when
choosing an aggregator. Compare _expelled_. (10)

**Dealer.** A member in its role of splitting its secret into shares for the others. (8)

**Decryption key.** A roster member's share of the committee's secret key: the sum of the roster
dealers' shares for that member. (8)

**Draining.** Submitting no new tickets while existing work finishes before an upgrade. (6, 16)

**Duty.** A contract call that many nodes could make and one must: finalize the committee, mark an
E3 failed, settle a failure. (11)

**E3.** One request: an encrypted execution environment. (1)

**Effect.** A value the machine returns to say what it wants done. (3)

**Envelope.** A peer message with its send time and its sender's signature over both. (7)

**Expelled.** Removed from a committee by the chain, after a slash. Every node reads the same fact.
Compare _convicted_. (10)

**Failover.** The rule that names the aggregator of a phase and moves on when it stalls. (8)

**Hold.** Where a peer message waits for the chain fact that lets the node judge it. (7)

**Inbox.** Where a peer message waits for the node's loop to be ready. (12, 14)

**Input.** Anything that can happen to the machine. (3)

**Job.** A computation the machine asks for: cryptography and proofs. (15)

**Keyshare.** A roster member's public-key share with its C1 proof, for the key aggregator. (8)

**N, H, T.** The committee's size, the roster's size and the threshold. T + 1 shares decrypt. (1)

**Node fold.** One recursive proof of all of a roster member's own DKG proofs. (8)

**Note.** A typed explanation of a step, for the operator. (16)

**Operator.** The account a node acts as: an address, and the key that signs for it. (1)

**Outbox.** The effects that are not finished yet, kept in the store. (4)

**Party ID.** A member's index in the committee sorted by address. (8)

**Peer proof.** An operator's signature over a libp2p peer ID, shown with every blob request. (14)

**Place.** A node's position in the line for a duty, or one of the positions for serving a blob or
running a job. (11, 12, 14)

**Placeholder.** A stand-in for a proof, in test builds only. (15)

**Profile.** A named BFV configuration. A request names one by its crypto configuration ID. (15)

**Ready report.** The dealers whose shares a member verified. It only grows. (8)

**Roster.** The H dealers whose shares make the key, and so the members that can decrypt. (8)

**Scope.** How long an effect is owed: while the DKG runs, while the E3 is live, or while the node
holds the E3. (11)

**Sealed.** Encrypted with the node's cipher. Secrets are stored only sealed. (5, 15)

**Stage.** Where the chain says an E3 is. (1)

**Standing.** Whether this node's operator is active and listed now. (6, 16)

**Ticket.** An operator's entry in the lottery for a committee. (6)

**Turn.** A node's moment to make a call that others could make too. (11)

**Verdict.** The outcome of checking a member's message: valid, invalid, or a proof fails. (10)

**Window.** One accusation's ballot: the accusation, the evidence hash, and the span of time that
every vote for it signs. (10)

---

Previous: [Appendix A. Decisions](appendix-a-decisions.md) · [Contents](README.md) · Next:
[Appendix C. Numbers](appendix-c-numbers.md)
