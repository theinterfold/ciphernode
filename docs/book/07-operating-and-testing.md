# 7. Operating and testing

> **Part III · Running it.** What it takes to start a node, to upgrade it and to know what it is
> doing, and what gives confidence that the design does what the earlier chapters say.

## Starting

A node with a wrong RPC URL, a wrong contract address or the wrong release does not crash. It runs
and does nothing, or it does the wrong thing, which is worse. So a node cannot be built from a
configuration that nobody checked. The check returns a value, and that value is the only thing that
a node can be made from (D38).

The check goes through six things, in order:

1. the configuration's own numbers, such as a polling interval that is above zero;
2. that the RPC endpoint answers, and serves a chain that this release runs on;
3. that the Interfold contract really uses the configured registries, and that the registry has a
   randomness provider;
4. that the chain accepts this node's protocol version and generation;
5. that the data directory is empty, or holds this node's own data in this release's layout;
6. that the prover is installed, and that the machine has the memory for it.

An endpoint that does not answer yet is asked again until a startup deadline. A chain that says that
the configuration is wrong ends the start at once.

Then the node is put together, in a fixed order. One step of that is worth knowing. The registries
count an operator as active only once it has acknowledged a release that the chain accepts, so when
that acknowledgement is missing, the node sends it and waits for it before anything else runs.

The start is over when the chain reader has caught up for the first time. At that moment, and only
once, the node checks that it read the whole registry (chapter 5), runs the recovered work that it
still owes (chapter 2), and lifts an old drain setting if this start did not ask for one. Until then
the node is strict: if the reader gets nothing from the endpoint for as long as the startup
deadline, the process ends. After it, the node waits out an outage of any length.

In production the node is started by `interfold start`, the operator's CLI, which lives in the main
repository and turns the operator's configuration and keys into the node's (D29). The binary of this
repository, `e3-node`, exists for tests.

## The data directory

```text
<data dir>/
├── manifest.json     the layout's versions, and whose data this is
├── journal.redb      the journal, the snapshot and the outbox           chapter 2
├── blobs/            for each E3: public, sealed and kept               chapter 2
├── unmined.json      transactions sent and not mined yet                chapter 5
├── notes/            the node's notes for its operator
├── ingestion/        the heartbeat of the chain reader
├── proving/          the prover's working files
└── listening         the addresses at which peers can dial this node
```

An update must not misread an old journal, a rollback must not reset newer data, and no node may
delete another node's blobs as leftovers. So the folder says what it is. Its **manifest** names two
layout versions, one for the journal and the snapshots and one for the blob folders and the wallet's
file, and it names whose data this is: the chain, the Interfold contract and the operator (D26).
When a node looks at a folder, it sees one of six things.

| The folder is | Meaning                                                    | A start…          |
| ------------- | ---------------------------------------------------------- | ----------------- |
| absent        | Nothing of a node is here                                  | writes a manifest |
| current       | This release's layout, and this node's data                | goes on           |
| older         | Written by an earlier release, in a layout it cannot read  | is refused        |
| newer         | Written by a later release, which means this is a rollback | is refused        |
| foreign       | Another chain, another deployment or another operator      | is refused        |
| unreadable    | Files of a node, with no manifest that can be read         | is refused        |

Both versions count released layouts, and both are 1. The program that launches the node holds a
lock on the folder for as long as the node runs, so two nodes never share one. And the maintenance
commands that delete a node's data never delete its keys, because a key may be the only one that can
claim a bond (D56).

## Upgrades

Chapter 2 explained why an upgrade is delicate: the data on disk belongs to the release that wrote
it. The procedure that follows from that has two parts.

The first is to stop cleanly. A clean stop leaves one snapshot and the outbox, with no journal after
them, so the new release has nothing to replay (D61).

The second is to let the node's E3s end first, and that is what **draining** is for. The operator
restarts the node with `interfold start --drain`. From then on the node takes no new E3: it submits
no ticket and asks for no eligibility, while the E3s that it already holds go on to their end. The
setting is an input like any other, so a replay ranks exactly as the first run did. The log says
when no E3 that the node takes part in is still running, and that is the moment to stop it. When a
later start does not ask to drain, the setting is lifted after the first catch-up, and the node
ranks again in the requests that are still open.

Two warnings belong here. Draining many nodes at once can leave requests without a committee,
because a committee needs many candidates. And a start refuses to go on while the node holds a live
E3 under a BFV profile that the new release no longer runs. The operator then has to run the old
release until that E3 ends (D63).

### What it costs

The limits of this procedure are the ones that chapter 2 listed. There are no migrations yet, so a
change of the format on disk means an empty directory. And nothing detects a journal that another
release wrote, so a node that crashed has to be stopped cleanly by its old release before the new
one starts.

## Stopping

A stop first ends the tasks that produce new work, so that nothing new starts. Then it stops every
running effect and cancels the jobs, and waits up to 5 seconds for them. The network tells its peers
that it is leaving, and on a clean stop the engine writes its last snapshot. Whatever did not finish
stays in the outbox, and the next start runs the part of it that is still owed.

## What the node tells its operator

An operator cannot read the journal, so the machine explains itself. When a step is worth
explaining, it emits a **note**, which is one of the eight effects of chapter 2: why a DKG failed
and which members it was waiting for, each Ready report with the committee's progress, the roster
that was accepted, a member's failing proof (D49). A note goes to the log and to a small feed on
disk, which the CLI can show. Only steps that the node admitted make notes, so a flood of refused
messages writes nothing.

With a status port set, the node also serves a read-only status page on the local machine. It shows
the head of the chain and how far the node has read, the number of peers, the operator's standing,
and every E3 that the node holds, each with what would be lost if its state were deleted.

And every successful read of the chain updates a **heartbeat** file with two times: the last read,
and the last time that anything moved. A health check can then tell an endpoint that does not answer
from a reader that has caught up with a quiet chain.

## How the design is tested

Chapter 2 claimed that a machine which only decides can be tested without the world. This section
shows what that looks like, layer by layer.

| Layer            | What is real                                               | What stands in                                       |
| ---------------- | ---------------------------------------------------------- | ---------------------------------------------------- |
| The machine      | The protocol's rules, and operators' signatures            | Job results and chain facts, written by hand         |
| Durability       | The engine, and redb in a temporary folder                 | A toy machine                                        |
| Blobs            | Files in a temporary folder                                | nothing                                              |
| The chain        | The reader and the writer, and the wallet against `anvil`  | The chain node, behind two small interfaces          |
| The network      | Real libp2p nodes on one machine, with real file stores    | A committee built by hand                            |
| The jobs         | Real threshold BFV, and real sealing                       | Placeholder proofs                                   |
| The shell        | The loop, the effects, the start-up checks, a real journal | The chain, the account, the network and availability |
| Whole committees | A machine and an engine for each operator                  | The contracts, the network, storage and time         |

### A test of the machine

A test of the machine builds a node, steps it with inputs at times that the test chooses, and looks
at the effects that come back. This is the whole body of one test, with two comments added. It
checks the load limit of chapter 3.

```rust
let mut node = node();
registered(&mut node, &[1, 2, ME], 1);              // three operators, one ticket each
node.step(1, requested(1, e3(1)));
node.step(1, requested(2, e3(2)));
assert_eq!(
    submissions(&node.step(5, seed_ready(5, e3(1), 42, 100))).len(),
    1                                                // a ticket for the first request
);
assert!(submissions(&node.step(5, seed_ready(6, e3(2), 42, 100))).is_empty());
```

The first argument of `step` is the time. There is no clock, no chain and no network anywhere in it.
The tests are also named as sentences, such as
`a_key_still_being_checked_at_the_cutoff_does_not_count`, so the list of a module's tests reads as
its specification. Where this book and a test disagree, the test is right.

### Bytes that must agree

The rewrite had to keep the contracts' encodings and the members' signing rules exactly as they
were. So before any code was ported, reference vectors were taken from the earlier node, and the new
code has to reproduce them (D7). They cover the payload under a proof's signature, a verifier's
calldata, a fold attestation, the hash of a committee, the decryption domain, the score of a ticket,
a vote, the evidence of a slash, and the bundle of attestations. A vector changes only when a
contract does.

The node's own format on disk has the same kind of guard. A test fingerprints a sample of what the
node persists, so a change to its shape cannot go unnoticed.

### The simulator

Tests of the machine show that each rule holds. They cannot show that many nodes, each following the
rules, get anywhere together. That is the simulator's job, and it runs whole committees in one
process.

Its time is virtual. Deliveries wait in a queue ordered by time, and the simulator jumps from one to
the next, so a protocol window of hours takes no real time.

It injects faults. Before a node applies an input, and again before it acts on the effects, the node
may crash and restart from its store. A message between peers is delayed, may arrive twice, and may
never arrive. The shared scenario gives a 10% chance of a crash at each of those points, loses 10%
of the messages, duplicates 20% of them, and has one node that reads the chain 30 seconds late.

And every node has a **shadow**, a second copy of its machine that never crashes and never touches a
store. Both are given every input, and both must return the same effects. This is the check that
chapter 2 relied on. It exercises snapshots, replay and the outbox, and it is what would catch a
machine that is not deterministic.

These are the properties that the simulator checks.

| Property                                                                       | Test                                                                            |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------------------- |
| A node that crashes at random ends where a node that never crashed ends        | [`a_node_that_crashes_at_random_steps_ends_where_an_uncrashed_node_ends`]       |
| Members that accept a roster accept the same one                               | [`members_that_accept_a_roster_accept_the_same_one`]                            |
| No member sends two different keys or shares                                   | [`no_member_sends_two_different_keys_or_shares`]                                |
| The committee publishes one key                                                | [`the_committee_publishes_one_key_and_every_member_sees_the_dkg_end`]           |
| The committee publishes one plaintext, and every node lets the E3 go           | [`the_committee_decrypts_one_plaintext_and_every_node_sees_the_e3_complete`]    |
| With real cryptography, the plaintext is the requester's message               | [`with_real_threshold_bfv_the_committee_decrypts_the_requester_s_message`]      |
| A stalled E3 is failed, settled and forgotten                                  | [`a_stalled_e3_is_failed_and_settled_and_every_node_lets_it_go`]                |
| A dealer with a failing proof is slashed, and the others still publish the key | [`a_dealer_whose_signed_proof_fails_is_slashed_and_the_others_publish_the_key`] |

### The playground

The [playground](../../playground/README.md) runs the same machine and the same engine for each
operator, in the browser, with the simulator's mock jobs and its own model of the contracts and the
network. Where the simulator draws its faults at random, the playground delivers one thing at a
time, shows what caused it, and lets you choose the faults. Open a scenario from **Menu → Scenarios**
or a "See it run" link in the book. In **Watch**, expand **Scenario checklist** to go from an observation
to the delivery that demonstrates it. In the stalled-writer scenario, the first aggregator's call stays in
its outbox; a later chain row shows whose key was accepted. Select either row to see the evidence.

### What it costs

The tests say less than their number suggests in three places, and it is better to know them.

The contracts are a model. The simulator does not run Solidity, and its model differs from the
contracts in one known way: it expels a member at T votes, where the protocol and the contracts need
H.

Almost every test uses placeholder proofs. Real circuits and a real prover run only in an end-to-end
script in the main repository, which starts node processes against contracts on a local chain. Even
there, real proofs are an option and not the default. That script is not part of this workspace's
tests.

And nothing measures load. No test says how many inputs per second a node can take, which is the
ceiling that chapter 2 described.

### Running the tests

```sh
cargo test --workspace --locked   # everything in the workspace
cargo test -p e3-protocol dkg::   # one part of the machine
cargo test -p e3-sim              # whole committees
cargo test -p e3-playground       # the playground's world
```

The build needs `protoc`, and the wallet's tests need Foundry's `anvil` on the path. CI runs the
formatter, the linter with warnings as errors, and the tests
([`ci.yml`](../../.github/workflows/ci.yml)). It also runs `docs/explorer/generate.py --check`,
which fails when a link in this book no longer names the code, the page, the section or the scenario
that it points at.

## Read the code

1. [`launch`] and [`start`]: how a node is put together, from top to bottom.
2. [`preflight::verify`]: the six checks.
3. [`State`] and [`NodeDir::open`], with the error messages below them. Each one tells the operator
   what to do.
4. [`Noted`]: what the node thinks is worth telling.
5. [`testing.rs`]: the builders that the tests of the machine share. Skim the names.
6. [`SimNode::apply`] and [`Sim::deliver`]: the shadow check and the injected faults, in 40 lines.

## See it run

In the playground:

- [An operator drains](https://theinterfold.github.io/ciphernode/playground/#scenario/operator-drains):
  one operator drains before the seed arrives, so it submits no ticket, and another operator gets
  its seat.
- [A lossy network and a Micro committee](https://theinterfold.github.io/ciphernode/playground/#scenario/lossy-micro):
  messages are lost and duplicated at the rates of the simulator's faults.

In the tests:

- [`a_chain_that_fits_is_verified`]
- [`state_of_another_chain_deployment_or_operator_is_refused`]
- [`a_held_e3_under_a_profile_this_release_does_not_run_stops_the_start`]
- [`a_machine_too_small_for_one_prover_is_refused`]
- [`a_node_takes_at_most_as_many_e3s_at_once_as_it_has_tickets`], the test shown above.

---

Previous: [6. The network](06-the-network.md) · [Contents](README.md) · Next:
[8. Deciding](08-deciding.md)

[`launch`]: ../../crates/ciphernode/node/src/launch.rs#L138
[`start`]: ../../crates/ciphernode/node/src/launch.rs#L149
[`preflight::verify`]: ../../crates/ciphernode/node/src/preflight.rs#L75
[`State`]: ../../crates/ciphernode/node/src/dir.rs#L57
[`NodeDir::open`]: ../../crates/ciphernode/node/src/dir.rs#L134
[`Noted`]: ../../crates/protocol/src/node.rs#L580
[`testing.rs`]: ../../crates/protocol/src/testing.rs
[`SimNode::apply`]: ../../crates/testing/sim/src/lib.rs#L58
[`Sim::deliver`]: ../../crates/testing/sim/src/lib.rs#L282
[`a_node_that_crashes_at_random_steps_ends_where_an_uncrashed_node_ends`]:
  ../../crates/testing/sim/src/tests/crashes.rs#L75
[`members_that_accept_a_roster_accept_the_same_one`]: ../../crates/testing/sim/src/tests/dkg.rs#L73
[`no_member_sends_two_different_keys_or_shares`]: ../../crates/testing/sim/src/tests/dkg.rs#L167
[`the_committee_publishes_one_key_and_every_member_sees_the_dkg_end`]:
  ../../crates/testing/sim/src/tests/dkg.rs#L140
[`the_committee_decrypts_one_plaintext_and_every_node_sees_the_e3_complete`]:
  ../../crates/testing/sim/src/tests/decryption.rs#L47
[`with_real_threshold_bfv_the_committee_decrypts_the_requester_s_message`]:
  ../../crates/testing/sim/src/tests/decryption.rs#L79
[`a_stalled_e3_is_failed_and_settled_and_every_node_lets_it_go`]:
  ../../crates/testing/sim/src/tests/decryption.rs#L19
[`a_dealer_whose_signed_proof_fails_is_slashed_and_the_others_publish_the_key`]:
  ../../crates/testing/sim/src/tests/accusations.rs#L13
[`a_chain_that_fits_is_verified`]: ../../crates/ciphernode/node/src/preflight/tests.rs#L221
[`state_of_another_chain_deployment_or_operator_is_refused`]:
  ../../crates/ciphernode/node/src/dir.rs#L261
[`a_held_e3_under_a_profile_this_release_does_not_run_stops_the_start`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L258
[`a_machine_too_small_for_one_prover_is_refused`]: ../../crates/ciphernode/node/src/memory.rs#L167
[`a_node_takes_at_most_as_many_e3s_at_once_as_it_has_tickets`]:
  ../../crates/protocol/src/node.rs#L1730
