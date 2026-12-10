# Appendix B. Glossary

The words that this book and the code use with a fixed meaning. The number is the chapter that
explains the word.

**Accusation.** A member's claim, with the evidence, that a proof which another member signed fails.
(3)

**Adapter.** The part of the shell that does one kind of I/O, such as the chain reader, the network
or the job runner. (2)

**Admission.** Two related things. For a message: the rule that decides whether the node drops it,
holds it, fetches its blobs or takes it. For the network: the operators whose messages it passes on,
and the committee of each E3, as the machine last told it. (6)

**Aggregator.** The one member that acts for the committee in a phase: it proposes the roster,
publishes the key, or publishes the plaintext. (3)

**Anchors.** A roster member's two commitments to its key share. The key proof carries them, the
registry stores them, and the member's decryption shares are checked against them. (3, 4)

**Availability layer.** Where the bytes of a ciphertext are kept, outside the chain. (1, 3)

**Ballot.** See _window_.

**Blob.** Bytes stored once for each E3 and named by their Keccak-256 hash. (2)

**Bootstrap node.** A node that only answers peer lookups. It takes no messages and serves no blobs.
(6)

**Budget.** How long an aggregator has before the next member takes over. (3)

**Candidate.** In selection: an operator that should submit a ticket. In an accusation: a proof
brought for a window that this node has not checked yet. (3)

**Chain fact.** What the reader makes of a confirmed log, with any contract reads that are needed to
complete it. (2, 5)

**Committee.** The N members that the lottery picked for an E3. (1, 3)

**Confirmed head.** The newest block that has its confirmations. The reader reads up to it, and the
writer decides against it. (5)

**Convicted.** This node counted H distinct votes on the same ballot. It skips that member when it
chooses an aggregator. Compare _expelled_. (3)

**Dealer.** A member in its role of splitting its secret into shares for the others. (1, 3)

**Decryption key.** The code's name for a _key share_. (3)

**Decryption share.** What a roster member gets by applying its key share to the ciphertext. T + 1
of them give the plaintext. (1, 3)

**Draining.** Taking no new E3 while the existing ones finish, before an upgrade. (2, 7)

**Duty.** A contract call that many nodes could make and one must: finalize the committee, mark an
E3 failed, settle a failure. (3)

**E3.** One request: an encrypted execution environment. (1)

**Effect.** A value that the machine returns to say what it wants done. (2)

**Engine.** The part of the node that records each input and its effects in one transaction, before
anything acts. (2)

**Envelope.** A peer message with its send time and its sender's signature over both. (6)

**Expelled.** Removed from a committee by the chain, after a slash. Every node reads the same fact.
Compare _convicted_. (3)

**Failover.** The rule that names the aggregator of a phase and moves on when it stalls. (3)

**Hold.** Where a peer message waits for the chain fact that lets the node judge it. (6)

**Inbox.** Where a peer message waits for the node's loop to be ready. (6)

**Input.** One thing that happened to the node, as the machine is told it. (2)

**Job.** A computation that the machine asks for: cryptography and proofs. (2, 4)

**Journal.** The inputs that the engine recorded since the last snapshot, each with its time. (2)

**Key share (secret key share).** A roster member's piece of the committee's secret key: the sum of
the shares that the roster's dealers sent it. `DecryptionKey` carries proofs of the share. The share
itself stays sealed at the node. (1, 3, 4)

**Keyshare.** The message that carries a roster member's share of the public key, with its proof.
(3)

**Machine.** The part of the node that holds the protocol's rules and decides. It does no I/O. (2)

**N, H, T.** The committee's size, the roster's size and the threshold. T + 1 shares decrypt. (1, 4)

**Node fold.** One recursive proof of all of a roster member's own DKG proofs. (3, 4)

**Note.** A typed explanation of a step, for the operator. (7)

**Operator.** The account that a node acts for: an address, and the key that signs for it. (1)

**Outbox.** The effects that are not finished yet, kept in the store. (2)

**Party ID.** A member's index in the committee sorted by address. (3)

**Peer proof.** An operator's signature over a network identity, shown with every request for a
blob. (6)

**Place.** A node's position in the line for a duty, or one of the positions for serving a blob or
for running a job. (2, 3, 6)

**Placeholder.** A stand-in for a proof, in test builds only. (4)

**Profile.** A named BFV configuration. A request names one by its crypto configuration ID. (4)

**Prover.** The program that makes and verifies proofs. (1, 4)

**Ready report.** The dealers whose shares a member verified. It only grows. (3)

**Replay.** Rebuilding the state after a restart, by giving the machine its journaled inputs again.
(2)

**Roster.** The H dealers whose shares make the key, and so the members that can decrypt. (1, 3)

**Scope.** How long an effect is owed: while the DKG runs, while the E3 is live, or while the node
holds the E3. (2, 3)

**Sealed.** Encrypted with the node's cipher. Secrets are stored only sealed. (2, 4)

**Shadow.** In the simulator, a second copy of a node's machine that never crashes, and that must
agree with the first. (7)

**Shell.** The part of the node that does the I/O, and brings each result back as an input. (2)

**Snapshot.** A copy of the machine's whole state, which replaces the journal entries before it. (2)

**Stage.** Where the chain says an E3 is. (1)

**Standing.** Whether this node's operator is active and listed now. At a start, also where the
operator stands with the release that the chain requires. (3, 7)

**Step.** One input applied to the machine, with the effects that it returns. (2)

**Tick.** The input that wakes the machine at a time it asked for. (2)

**Ticket.** An operator's entry in the lottery for a committee. (1, 3)

**Turn.** A node's moment to make a call that others could make too. (3)

**Verdict.** The outcome of checking a member's contribution: valid, invalid, or a proof fails.
(3, 4)

**Window.** One accusation's ballot: the accusation, the hash of the evidence, and the span of time
that every vote for it signs. (3)

---

Previous: [Appendix A. Decisions](appendix-a-decisions.md) · [Contents](README.md) · Next:
[Appendix C. Numbers](appendix-c-numbers.md)
