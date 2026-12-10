# 2. The architecture

> **Part I · The design.** The node is one function that decides, one record of what it was told and
> what it owes, and a shell that acts. This chapter builds that design one decision at a time, and
> says what each decision costs.

## The design in one picture

Chapter 1 described a member that forgot a promise: it announced a key, crashed, and came back with
a different one. Most of this chapter is about making that impossible. The whole design fits in one
sentence: the part of the node that decides never acts, and the part that acts never decides what
the protocol does.

There are three parts.

- The **machine** holds every rule of the protocol. It is told what happened, and it answers with
  what it wants done. It does no I/O at all.
- The **engine** sits around the machine. It writes down everything the machine is told and
  everything the machine asks for, before any of it is carried out.
- The **shell** carries it out. It reads the chain, talks to peers and runs the cryptography, and it
  brings each result back to the machine as one more thing that happened.

```text
 chain reader ─────── chain facts ──────────┐
 network ──────────── peer messages ────────┤
 timer ────────────── ticks ────────────────┤
 operator ─────────── the drain setting ────┤
 answers to effects ────────────────────────┤
                                            ▼
              ENGINE    1. the MACHINE decides:   step(now, input) ─▶ effects
                        2. one transaction records the input and the effects
                                            │
                                            ▼   only after the commit
  SHELL    job runner · operator key · network · chain writer · availability reader
               └──────────── their answers come back as inputs ────────────┘
```

The sections below take these in the order in which each one makes the next possible, and each ends
with what it costs. Decisions of the decision log are cited by number, as in D11. A cost with no
number beside it is this book's own reading of the code, not something the log states.

## A machine that only decides

A node hears from every direction at once. A contract log arrives while a proof that started an hour
ago is finishing. A peer's message comes in at the moment a timer fires. In most programs, the code
that hears about each of these also acts on it: it signs, it sends, it writes to disk. What the node
does then depends on which of those activities happened to run first, and the rules of the protocol
end up scattered across all of them. The earlier node was built like that, as actors on an event
bus, and how it behaved depended on the order in which its actors had been registered.

This node puts the rules in one place. All of the protocol's logic is a single state machine: a
value, which is the state, and one function.

```text
 step(state, now, input)  ─▶  new state, effects
```

An **input** is one thing that happened. An **effect** is one thing the node wants done. The
function takes what happened and says what should happen next, and that is all it does. It never
reads a clock, because the time is handed to it as `now`. It draws no random numbers, holds no keys
and performs no I/O.

That restriction goes further than it first sounds, because even a signature becomes a conversation.
Here is a member announcing its encryption key, which is the first thing it does in a DKG:

```text
 machine ── Run: make a key ──────────▶ job runner
 machine ◀─ Job: the key is made ────── job runner    references only: the secret is sealed on disk
 machine ── Sign: this hash ──────────▶ operator key
 machine ◀─ Signed ──────────────────── operator key
 machine ── Gossip: the key ──────────▶ network
```

The machine asks for a key and waits. When the key comes back, it asks for a signature and waits
again. Only then does it ask for the message to be sent. Between those steps it is free to deal with
anything else that arrives.

There are eight effects in all. Five of them have an answer, which comes back as an input, and three
only finish.

| The machine asks for                              | Done by                 | The answer, as an input                             |
| ------------------------------------------------- | ----------------------- | --------------------------------------------------- |
| `Run`: a job, which is cryptography or a proof    | the job runner          | `Job`: the result                                   |
| `Sign`: some hashes                               | the operator key        | `Signed`: the signatures                            |
| `FetchBlobs`: the large parts of a peer's message | the network             | `Peer`: the message, now complete, or `FetchFailed` |
| `Fetch`: the ciphertext                           | the availability reader | `Fetched`                                           |
| `ReadEligibility`: a question to a contract       | a chain read            | `Eligibility`                                       |
| `Gossip`: a message for the other members         | the network             | none                                                |
| `Submit`: a transaction                           | the chain writer        | none                                                |
| `Note`: a line for the operator                   | the log                 | none                                                |

The remaining inputs answer nothing. `Chain` is a contract log that enough blocks have confirmed,
which this book calls a **chain fact**. `Announced` is a signed message from a peer as it first
arrives, before its large parts have been fetched. `Tick` tells the machine that a time it asked to
be woken at has come. `Drain` is the operator telling the node to take on no new E3.

One row of the table is worth a second look: `Submit` has no answer. You might expect the machine to
be told when its transaction lands. It never is. It learns what happened from the chain fact, as
every other node does, and it makes no difference whose transaction put the fact there. The member
that published a key and the members that only watched all move on for the same reason: the chain
said so.

The state is a single value too, for the whole node. It contains every E3 the node knows about,
along with the few things that belong to no single E3, such as the node's own copy of the operator
registry. And only the chain creates state. The finalized committee starts a DKG, and the published
key starts a decryption. A message from a peer never brings an E3 into existence.

This way of building a protocol has names: a _sans-I/O_ core, or a functional core with an
imperative shell. If you have used `quinn-proto`, the QUIC library, you have seen it. It was chosen
here (D8, D9) for three things it makes possible. Every decision becomes a function of data that can
be written down, and the next two sections build crash recovery on exactly that. The rules live in
one crate that links no I/O library, so they can be read like a specification and tested with no
chain, no network and no clock. And every side effect is a value, which can be stored, repeated,
stopped, and shown to the operator.

It also clears up a confusion in the earlier node, where one type with 99 variants served as the log
record, the bus message, the gossip payload and the job call all at once. Here inputs, effects and
the messages between nodes are three separate things.

### What it costs

The price is paid in the protocol's code. Anything asynchronous turns into a round trip: an effect,
a state that means "waiting for the answer", and an input that brings it. Announcing one key took
three steps above, where a script would have taken three lines. So the protocol reads as a state
machine, and it is longer than the same logic written straight through.

The second cost is discipline. The machine is only useful if the same inputs always give the same
result, and nothing in the language guarantees that. The state has to use ordered maps, because a
hash map iterates in a different order on every run. No code in the crate may read a clock, draw
randomness or touch a file. One slip, and a node recovers into a slightly different state from the
one it crashed in. A simulator exists to catch exactly that, and chapter 7 describes it.

## Write it down, then act

Go back to the member from chapter 1. It announced its key, crashed, and made another one, and what
it was missing was a record. It is tempting to think that saving the key would have been enough. It
would not. Suppose the member had saved "my key is K" and then crashed just before sending K. It
would come back certain that its key had been announced, and nobody would ever receive it.

So the node needs two things at once. A decision has to be on disk before anything acts on it. And
the disk has to say what is still left to do.

That is the engine's job. For every input it does three things, always in this order:

1. It runs `step`, in memory.
2. It commits one database transaction, which holds the input with its time, the effects the step
   returned and, every 100 steps, a copy of the whole state.
3. Only then does it hand the effects to the shell.

The three parts of that transaction have names that the rest of the book uses. The recorded inputs
are the **journal**. The effects that have not finished are the **outbox**. A copy of the state is a
**snapshot**. Each new snapshot replaces the previous one and deletes the journal entries it covers,
so the journal never grows long.

Here is the same key announcement, seen from the store. Each row is one transaction:

```text
 step   the input, to the journal      effects, to the outbox     effect ended
 ────   ────────────────────────────   ────────────────────────   ───────────────
 n      Chain: committee finalized     Run: make a key
 n+1    Job: the key is made           Sign: this hash            Run: make a key
 n+2    Signed                         Gossip: the key            Sign: this hash
```

Notice the last column. When the answer to an effect arrives, the step that applies the answer also
removes the effect, in the same transaction. There is no moment at which an effect has been answered
and is still waiting to run.

An effect can also leave the outbox without an answer. A gossip attempt, a finished transaction and
a note for the operator have nothing to report back, so the shell marks them done. And some work
stops mattering. Each effect says how long the node owes it: while the DKG runs, while the E3 is
live, or for as long as the node keeps the E3 at all (D41). After every step the shell stops
whatever is no longer owed, even a prover in the middle of a proof, and marks that done too.

The one thing the engine does not try to survive is a commit that fails. At that point the machine
in memory has already taken the step and the disk has not. The engine makes no attempt to reconcile
the two. The node stops, and the next start reads the store.

Two well-known patterns are at work here, a write-ahead log and a transactional outbox, and putting
them in one transaction is what gives both halves of the requirement. Nothing runs before the step
that asked for it is on disk. And nothing is on disk without the work it owes. The earlier node kept
its state and its pending work in separate places, in 11 kinds of records, and left each actor to
keep them consistent. The store itself is redb, an embedded transactional database that lives in one
file (D2). The engine asks only four things of it, so replacing it would be a small job.

### What it costs

Every input pays for one transaction, synced to disk, before any of its effects can begin, and
inputs are applied one at a time. That sets a ceiling on how many inputs a node can take in per
second. The decision log does not record anyone measuring it. What the design does instead is keep
the number of inputs low: a message from a peer is judged before it is journaled, and one that the
node refuses writes nothing at all (chapter 6).

Because a snapshot is a copy of the whole state, the state has to stay small, which is why large
data is kept elsewhere, as a later section explains. And because the journal and the snapshot are
the machine's own inputs and state in encoded form, any change to either one is a change to the
format on disk. The next section comes back to what that means for upgrades.

## Recovery is replay

After a crash, the node has to be exactly where it was: partway through every E3 it takes part in,
with the same keys, the same half-collected shares and the same votes. The earlier node shows what
happens when each component looks after its own recovery. Recovery becomes a second way through the
code, one that runs only after a crash, and that is where the two bugs of chapter 1 were.

Here there is no second way. When the node starts, it loads the latest snapshot, or begins from an
empty state if there is none. It then gives the machine every input that was journaled since that
snapshot, each with the time recorded for it the first time. The effects that come out are thrown
away, because they were already stored when those steps first committed. Finally it reads the
outbox, which is exactly the work the node still owes.

Since the machine is deterministic, the same inputs at the same times rebuild the same state. The
node runs the same `step` that it runs all day, and no part of the protocol has to know that it is
being replayed, because a replay sends nothing. If you know event sourcing, this is it, with
snapshots.

There is one refinement. The node does not run the recovered work straight away. It first lets its
chain reader catch up, because an E3 may have moved on while the node was down, and work that was
urgent before the crash may now be pointless. Once it has caught up, it asks the machine which of
the recovered effects it still owes, runs those, and drops the rest (D54).

To see what this buys, take the key announcement one last time and stop the node at four different
moments.

| The node dies…                                    | The store holds                  | After the restart                                           |
| ------------------------------------------------- | -------------------------------- | ----------------------------------------------------------- |
| while the job runs                                | step n, with `Run` in the outbox | The job runs again, and makes the same key (next section)   |
| after the job answered, before step n+1 committed | the same                         | The job runs again, and makes the lost answer a second time |
| after step n+2 committed, before the message left | `Gossip` in the outbox           | The message goes out, with the key that was recorded        |
| after the message left, before that was recorded  | the same                         | The message goes out a second time                          |

In none of these does the node forget its key or announce a second one. The four rows are also
examples of the only three things that a crash can do:

- An input that was not committed yet is lost. That is acceptable because its source will deliver it
  again, and every source can. The chain reader resumes from the last log the machine applied. An
  effect without its answer is still in the outbox, so it is answered again. Peers keep re-sending a
  message for as long as the work it feeds is running (chapter 6). A tick is worked out again from
  the state.
- A step that committed, but whose effects never ran, loses nothing. They are in the outbox, and the
  outbox runs them.
- An effect that ran, but whose end was never recorded, runs a second time. That deserves a section
  of its own, and it is the next one.

A clean stop is tidier than a crash. The engine writes one last snapshot, so what remains on disk is
a snapshot and the outbox, with no journal at all (D61).

What makes this trustworthy is that the recovery path is not special. Every step the node takes
exercises it. It can also be tested directly: the simulator stops nodes at random moments and
compares each one, input by input, with a copy of its machine that was never stopped (chapter 7).

### What it costs

Replay ties the data on disk to the code that wrote it, and that makes upgrades the delicate part of
this design.

A journal holds the machine's inputs in the encoding of one release. A release that changes the
encoding cannot read it, and no conversion exists yet. A node refuses a data directory written in
another version of the format, and until the first release a change of format means starting from an
empty directory (D26, D61).

The harder case is a release that keeps the encoding but changes a rule. If the node crashed, that
release replays the old journal under its new rules, and it can arrive at a state the node never
had. Nothing detects this today. The data directory records the version of the format and whose data
it is, not which release wrote the journal.

For both reasons an upgrade is a procedure, not a restart. The operator tells the node to **drain**,
which means that it takes no new E3 and finishes the ones it has. Then the operator stops it
cleanly, which leaves a snapshot and no journal for the new release to misread (chapter 7).

Finally, peer messages have no history to recover from (D21). A node that was down gets a missed
message only if its sender sends it again, and senders give up after 8 hours.

## An effect can run twice

The last row of that table hides the one promise this design cannot make. The message left the node,
the node died before it could record that, and after the restart the message went out again.

The shell has no way to avoid this. From the inside, "sent it, then crashed" and "crashed just
before sending it" look the same after a restart. No design can make something happen in the outside
world exactly once across a crash, unless the receiver helps. The real choice is between "perhaps
never" and "perhaps twice".

The outbox chooses "perhaps twice". A node in this protocol has deadlines to meet and penalties to
avoid, and when it drops a duty without noticing, the other members are left waiting for something
that will never come. So the node never loses a duty, and in exchange everything it does is built so
that doing it twice is harmless. Each kind of work gets there in its own way:

| What repeats                 | Why the second time changes nothing                                                                                                 |
| ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------- |
| A job                        | It draws its randomness from a seed that it saved before first use, so it makes the same key again. It keeps the proofs it finished |
| A job's result, a signature  | The machine takes one answer for the step that waited. A second answer finds nothing waiting                                        |
| A message to the other nodes | A receiver that already used a message ignores its copy                                                                             |
| A transaction                | The chain writer first asks the chain whether the call is already done (chapter 5)                                                  |
| A fetch                      | The bytes are stored under their hash                                                                                               |

The same thinking applies to what comes in. Things are recognized by where they come from, never by
when they arrive (D6). A chain fact is identified by its position in the chain's log, so a log that
is read twice is applied once. A job's result is identified by what it answers.

"Perhaps twice" must not turn into "for ever", though, and that is why two details from earlier
matter: every effect says how long it is owed, and recovered work waits for the chain before it
runs.

Compare this with the earlier node, where a job request was a durable event. A replay published it
again, and a 1,288-line gate existed only to remove the copies. Here nothing removes copies, because
a copy does no harm.

### What it costs

This is a rule that everything added to the node from now on has to respect. A new effect that is
not safe to repeat breaks crash safety without any sign of it, and the only thing that reveals the
break is a crash at exactly the wrong moment.

Some repeats also cost gas. Two members can both send the same call, when each of them checked the
chain before the other's transaction landed. And a chunk of the committee's public key changes no
contract state, so the chain has no way to refuse a second copy. The node looks for its own copy in
the chain's logs before it sends one, and sends when it cannot tell (D58).

## Time is an input

The protocol is full of deadlines, and a contribution that arrives after its cutoff must not count.
Three ordinary things make that harder than it sounds. If the code read the clock whenever it needed
the time, a replay would see different times from the first run and could decide differently. Timers
fire late, because the node was busy with something else. And no two nodes have quite the same
clock.

The design answers with three rules.

1. Time arrives with every input, as `now`, and is journaled with it. The shell reads the clock
   once, at the moment it applies the input. The machine never reads it.
2. The machine says when it next needs to be woken, and the shell sends it a tick at that time.
3. Every input, not only a tick, first applies all the deadlines that have passed by its `now`. Only
   then is the input itself applied (D11).

The first two rules make replay exact (D4). The third is the subtle one, and an example shows why it
is needed. The DKG has a key cutoff: after it, a member's encryption key no longer counts. Call that
time T. Suppose the DKG needs two valid keys, this node so far has only its own, and a job is still
checking the key of member 1.

```text
 T      the cutoff. The tick is due, but the node is busy and the tick comes late
 T+1    the job answers: the key of member 1 is valid
 T+2    the tick arrives
```

If deadlines were applied only by ticks, the key would be counted at T+1, since key collection would
still look open. The tick at T+2 would then find two keys and carry on, and a key that arrived after
the cutoff would have got in. With the third rule, the step at T+1 begins by closing key collection.
One key is not enough, so the DKG fails at this node, and the job's answer arrives to find
collection closed and changes nothing.

The result is that a cutoff depends only on the times recorded with the inputs. A late tick can
delay something the node does, such as re-sending a message. It can never let in something that came
too late. A useful side effect is that the node needs no precise timers at all.

Randomness gets the same treatment as time (D5). The machine never draws any. A random value is
produced by a job, comes back as an input, and is journaled before anything uses it.

### What it costs

Every deadline is judged by the node's own clock, at the moment the node applies an input. A node
that is busy, or whose clock runs slow, cuts off later than its peers. For a while the members can
therefore disagree, for example about which of them is the aggregator. The protocol is designed so
that this disagreement is safe, which chapter 3 explains. It is not designed so that the
disagreement cannot happen.

It follows that an operator has to keep the node's clock close to the chain's. A vote whose window
starts more than 30 seconds ahead of a node's clock is not counted by that node (D28), and a message
from a peer counts only if it was sent close to the receiver's time (D33).

There is also an odd consequence for a node that is catching up on old chain history, because it
judges that history by today's clock. It sees stages that are long past their deadlines, and wants
to fail E3s that ended long ago. Those calls do no damage, since each one is stopped by the chain
writer's check before it is sent (D24), but the node does attempt them.

## Large data and secrets stay out of the state

Two things do not belong in the machine's state, for different reasons.

The first is anything large. A snapshot is a copy of the whole state, and the journal keeps every
input. The DKG of a 19-member committee handles hundreds of proofs, and if they were stored inline
they would add megabytes to every snapshot (D17). The second is anything secret. A member's key
share should not sit in a structure that is copied, replayed, and read by tools.

So large data lives in files. A **blob** is a file named by the hash of its bytes, and the state
holds only a reference to it: the hash and the length. That turns out to be all the machine needs.
When a member signs a proof, the signature covers the hash of the proof's bytes, so the machine can
tell who signed what, and count contributions, without ever looking at the bytes. The only parts of
the node that read them are the jobs, the network and the chain writer.

The blob store is divided into three spaces that never mix (D42).

| Space      | Holds                                                                                                | Who can read it                                         |
| ---------- | ---------------------------------------------------------------------------------------------------- | ------------------------------------------------------- |
| **public** | What messages name: keys, encrypted shares, proofs, decryption shares, the ciphertext, the plaintext | Jobs, the chain writer, and peers on the E3's committee |
| **sealed** | The node's secrets, encrypted with a key of its own. Its key share is one of them                    | Jobs only                                               |
| **kept**   | What a job saved to resume from: its seed and the proofs it finished                                 | Jobs only                                               |

Secrets are protected by more than a rule about who reads which space. A reference to a sealed
secret is a different kind of value from a reference to a public blob, and no message between nodes
has a field that could hold one. A message cannot even name a secret, let alone ask for it.

Each E3 gets a folder of its own. When the node's work on an E3 is over, the folder is deleted in a
single operation, and the key share goes with it.

One subtlety remains. The journal and the blob store do not share a transaction, so what keeps them
consistent is the order in which things are written, and that order is deliberately different in the
two directions. For data the node produces, the bytes come first: a job writes its blobs before it
returns its result, so any reference that reaches the journal already has its bytes on disk. For
data a peer sends, the reference comes first. The small signed message is journaled as soon as it is
announced, its blobs are fetched only after the E3 has accepted the message, and a second input
reports that they have arrived. The result is that a sender whose message the node would refuse
cannot make it download anything (D22).

### What it costs

Two stores without a common transaction mean that correctness depends on that ordering being
respected everywhere, and nothing enforces it. Deleting by folder has a small price too: the same
bytes in two E3s are stored twice.

The larger cost is to the protocol, and the decision log records it as a known limit (D32). When
slashing is configured, an open accusation window keeps a completed E3 available for voting.
Evidence still on its way can also keep the E3 for up to one vote window. Otherwise the member lets
the E3 go at completion and cannot vote on an accusation that arrives later. The log considered
keeping every completed E3 for one vote window, 30 minutes by default, and decided against it,
because every member's secret key share would then stay on disk for that long.

Deletion can fail. When it does, the node logs a warning and carries on. It tries again at startup;
the sealed key share stays on disk if that attempt fails too.

## The shell

Everything so far has kept away from the real world, and something has to deal with it: read the
chain, talk to peers, run a prover for an hour, hold the operator's key. That is the shell. It has
to hand its results to the machine in a single order, it must not let slow work hold the node up,
and it must not carry on when part of it has died.

At its center is one loop, which owns the engine and applies one input at a time. Anything slow runs
in a task of its own and reports back through a bounded queue. Around the loop are the **adapters**,
one for each kind of I/O:

| Adapter                 | What it does                                                                                 |
| ----------------------- | -------------------------------------------------------------------------------------------- |
| The chain reader        | Turns confirmed contract logs into chain facts                                               |
| The chain writer        | Turns a `Submit` into transactions, and tries until the chain says that the call is finished |
| The network             | Sends each `Gossip` to the peers, takes their messages in, and fetches and serves blobs      |
| The job runner          | Runs each `Run`: cryptography and proofs, on threads of their own                            |
| The operator key        | Signs for each `Sign`                                                                        |
| The availability reader | Fetches the ciphertext for a `Fetch`                                                         |

Chapters 4 to 6 go through them. Each one sits behind a small interface, and none depends on
another. A different availability layer, for example, needs a new reader and its configuration, and
nothing in the machine changes (D62).

Three habits of the loop are part of the design itself, and are worth knowing now.

A peer's message is judged before it is recorded. The loop asks the machine what to do with it, and
the question only reads the state. The answer is to drop the message, to keep it until the chain
says who is allowed to send it, to fetch its blobs, or to take it. A message that is dropped, or
that finds no room, leaves nothing on disk (D44). This is what stops a stranger from filling the
journal.

Checks never queue behind proofs. A job that makes a proof can run for hours, so those jobs have
places of their own. A job that checks a peer's key has a cutoff to meet, and must not be left
waiting behind one of them.

And when a part of the node dies, the whole node stops. If the chain reader ends, or a commit fails,
the process exits and leaves it to whatever supervises it to start it again. This is less drastic
than it sounds. Recovery is the path the node takes every time it starts, so there is no separate
degraded mode to design or to test.

The shell is deliberately plain: ordinary tasks and bounded queues, with no task waiting on another
in a cycle (D3). The earlier node's event bus would wait up to 30 seconds for a slow consumer and
then drop the event. Here a full queue refuses a message at the edge of the node, where its sender
is still able to send it again.

### What it costs

A bounded queue refuses work under load. A refused message is not an error, and it comes back only
if its sender sends it again. A node that stops on failure needs something outside it, a supervisor,
to start it again. And a single loop is a choice with a consequence: the ceiling of the engine, from
earlier in this chapter, is the ceiling of the whole node.

## The crates

The three parts are also how the code is split.

| Part        | Crate         | What it holds                                                                 | I/O             |
| ----------- | ------------- | ----------------------------------------------------------------------------- | --------------- |
| The machine | `e3-protocol` | Every protocol rule, message type and hash                                    | none            |
| The engine  | `e3-engine`   | Step, commit and replay, against a store interface                            | none            |
|             | `e3-journal`  | That store on disk: one redb file                                             | disk            |
| The shell   | `e3-node`     | The loop, the effects and the start. The only crate that knows all the others | all             |
|             | `e3-chain`    | Contract logs in as chain facts, transactions out                             | RPC             |
|             | `e3-p2p`      | Signed messages and blobs between nodes                                       | libp2p          |
|             | `e3-jobs`     | The cryptography and the proofs                                               | CPU, the prover |
|             | `e3-blobs`    | Large data and sealed secrets, for each E3                                    | disk            |
| Testing     | `e3-sim`      | Whole committees in one process, with faults                                  | none            |

Dependencies point to what changes less. The machine depends on no other crate of the node, and the
engine depends only on the machine. The chain, network and job crates depend on the machine's types
and on the blob store, never on each other and never on the engine.

## Read the code

1. [`Machine`]: 26 lines, and the contract of the whole design.
2. [`Node::step`]: the deadlines first, then the input. [`Input`] and [`Effect`] are everything that
   can happen to a node, and everything it can want.
3. [`Engine::step`]: decide, commit, then hand out. [`recover`] and [`replay`] are a restart, and
   [`Store`] is the four things the engine asks of its store.
4. [`runtime::run`]: the loop.
5. [`BlobStore`], with [`BlobRef`] and [`SealedRef`]: the three spaces and the two kinds of
   reference.

## See it run

In the playground:

- [A quiet E3](https://theinterfold.github.io/ciphernode/playground/#scenario/quiet): step, and
  select an operator's row for its outcome. Open **Step details** for the input, the E3 state at
  that entry and its effects. **Explanation & journal** shows whether that entry saved a snapshot
  and what was left in the outbox.
- [Crash the aggregator in the middle of the DKG](https://theinterfold.github.io/ciphernode/playground/#scenario/aggregator-crash):
  a member crashes while it deals its shares. It replays its journal, catches up with the chain, and
  runs its outbox again.
- If you take an operator down, **Step** names each chain read that comes due while it is offline.
  There is no journal entry for that read until the operator starts again and catches up.

In the tests, where each name states its rule:

- [`a_node_that_crashes_at_random_steps_ends_where_an_uncrashed_node_ends`]
- [`a_restart_restores_the_state_and_the_unacknowledged_effects`]
- [`recovered_work_waits_for_the_first_catch_up`]
- [`a_repeated_key_job_never_replaces_the_first_key`]
- [`a_key_still_being_checked_at_the_cutoff_does_not_count`]
- [`a_sealed_secret_cannot_be_served_even_by_its_hash`]

---

Previous: [1. The problem](01-the-problem.md) · [Contents](README.md) · Next:
[3. The protocol](03-the-protocol.md)

[`Machine`]: ../../crates/protocol/src/machine.rs#L18
[`Node::step`]: ../../crates/protocol/src/node.rs#L1322
[`Input`]: ../../crates/protocol/src/node.rs#L512
[`Effect`]: ../../crates/protocol/src/node.rs#L646
[`Engine::step`]: ../../crates/ciphernode/engine/src/lib.rs#L180
[`recover`]: ../../crates/ciphernode/engine/src/lib.rs#L87
[`replay`]: ../../crates/ciphernode/engine/src/lib.rs#L108
[`Store`]: ../../crates/ciphernode/engine/src/lib.rs#L54
[`runtime::run`]: ../../crates/ciphernode/node/src/runtime.rs#L156
[`BlobStore`]: ../../crates/state/blobs/src/lib.rs#L39
[`BlobRef`]: ../../crates/protocol/src/ids.rs#L27
[`SealedRef`]: ../../crates/protocol/src/ids.rs#L44
[`a_node_that_crashes_at_random_steps_ends_where_an_uncrashed_node_ends`]:
  ../../crates/testing/sim/src/tests/crashes.rs#L75
[`a_restart_restores_the_state_and_the_unacknowledged_effects`]:
  ../../crates/ciphernode/engine/src/lib.rs#L361
[`recovered_work_waits_for_the_first_catch_up`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L232
[`a_repeated_key_job_never_replaces_the_first_key`]:
  ../../crates/protocol/src/dkg/tests/keys.rs#L168
[`a_key_still_being_checked_at_the_cutoff_does_not_count`]:
  ../../crates/protocol/src/dkg/tests/keys.rs#L131
[`a_sealed_secret_cannot_be_served_even_by_its_hash`]: ../../crates/state/blobs/src/lib.rs#L493
