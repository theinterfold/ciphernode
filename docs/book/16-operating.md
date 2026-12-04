# 16. Starting, stopping, operating

> **Part IV · The shell.** A node starts only from a configuration that the chain, the prover and
> the host have confirmed. Its folder says whose it is. And the node explains what it does.

## Two ways in, one node

Two programs start the same node, through [`launch`]:

- **`interfold start`**, the operator's CLI. It lives upstream
  ([`crates/cli/src/start.rs`](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/crates/cli/src/start.rs))
  and uses [`node_v2::config`] to map **one enabled chain**, its availability service and the
  operator and network keys stored by `interfold wallet set` into a [`Config`]. `start --bootstrap`
  takes a separate, network-only path.
- **`e3-node <config.json>`**, this repository's test binary ([`bin/node.rs`]). It is built only
  with `--features testing`, and may use placeholder proofs.

`launch` is three calls: verify the configuration, build the node from the result, run it.

## Verify, then start

[`preflight::verify`] returns a [`Verified`], and a node can be built from nothing else. So no code
path starts a node on an unchecked configuration. It checks, in this order:

1. **The configuration itself**: positive poll interval, startup timeout and log range; for a
   prover, a positive `bb` timeout and proof count ([`positive`]).
2. **The chain**: the RPC node answers, and it serves the chain the node is set up for, which must
   be one this release runs on ([`SUPPORTED_CHAINS`]).
3. **The wiring**: the Interfold contract really uses the configured bonding registry and ciphernode
   registry, and the registry has a randomness provider.
4. **The release**: the chain accepts this node's protocol version and node generation
   ([`standing`]).
5. **The folder**: there is no existing node state, or its manifest matches this layout and identity
   ([`NodeDir::open`]).
6. **The prover and the host**: the production path sizes proof concurrency from detectable memory,
   ensures the prover is installed and checks its status. The test binary can use an existing
   installation or skip the prover for placeholders ([`proofs`]).

A chain node that does not answer yet is asked again until the startup deadline ([`retry_until`]). A
chain that says the configuration is wrong ends the start at once ([`Refused`]).

[`start`] then builds the parts in a fixed order. One step is worth knowing. The registries count an
operator as active only once it has acknowledged a release the chain accepts. So if the chain does
not hold the operator's acknowledgement of this release, or holds it and still counts the registered
operator as inactive, the node sends `acknowledgeNodeRelease` and waits for it before anything else
runs.

## The data directory

```text
<data dir>/
├── manifest.json     the layout's versions, and whose data this is
├── journal.redb      the journal, the snapshot and the outbox           chapter 4
├── blobs/            per E3: public, sealed and kept                    chapter 5
├── unmined.json      transactions sent and not mined yet                chapter 13
├── notes/            the node's notes for its operator
├── ingestion/        the chain reader's heartbeat
├── proving/          the prover's working files, emptied on a circuit-backed start
└── listening         the addresses peers can dial this node at
```

The **manifest** names two layout versions (one for the journal and snapshots, one for the blob
folders and the wallet file) and the identity the data belongs to: chain, Interfold contract and
operator ([`Manifest`]). [`NodeDir::state`] reads it and gives one of six answers ([`State`]):

| State        | Meaning                                                   | A start…          |
| ------------ | --------------------------------------------------------- | ----------------- |
| `Absent`     | Nothing of a node is here                                 | writes a manifest |
| `Current`    | This binary's layout, this node's data                    | goes on           |
| `Older`      | Written by an earlier release, in a layout it cannot read | is refused        |
| `Newer`      | Written by a later release: this is a rollback            | is refused        |
| `Foreign`    | Another chain, deployment or operator                     | is refused        |
| `Unreadable` | Node files with no readable manifest                      | is refused        |

So an update never misreads an old journal, a rollback never resets newer data, and a node never
deletes another node's blobs as leftovers. The versions count released layouts, and both are 1.
There are no migrations before the first release: a layout change means an empty directory.

The program that launches the node also holds a lock on the folder for as long as the node runs, so
two nodes never share one.

## Upgrades

- **A clean stop** leaves one snapshot and the outbox (chapter 4).
- **Draining.** `interfold start --drain` sets [`Config::drain`]. The node stops submitting tickets
  for new work. It still reads requests and serves the E3s it took on. The log says when none it
  takes part in still runs ([`Node::drained`]). A start without the flag takes E3s again after the
  first catch-up. Draining many nodes at once can leave requests without a committee.
- **A retired profile.** If a held E3 is live or still has protocol work under a BFV profile this
  release no longer runs, the start is refused before the first new input is applied. Settlement
  alone needs no BFV profile ([`retired_profile`]). The message says what to do: run the release
  that runs the profile until the E3 ends, then upgrade.

## What the node tells its operator

- **Notes.** When a transition is worth explaining, the machine emits a typed note ([`Noted`]): why
  a DKG failed and which members it waited for, each Ready report with the committee's progress, the
  accepted roster, a member's failing proof. A note goes to the log and to a bounded feed on disk
  ([`NoteFeed`]), which `interfold node events` reads. Only admitted steps make notes, so a flood of
  refused messages writes nothing.
- **A status page.** With a status port set, the node serves a read-only page on `127.0.0.1`
  ([`status::serve`]): `/` for people, `/status.json` for tools. It shows the chain head and how far
  the node has read, the peer count, the operator's standing, and each E3 the node holds with what
  would be lost if its state were deleted ([`E3::owes`]).
- **A heartbeat.** Every successful poll updates a small file ([`Heartbeat`]) with the last read
  time and the last time either the chain head or the reader's position changed. A health check can
  distinguish an unresponsive RPC from a reader catching up to a stationary head.

## Calls the node makes for itself

Beside the release acknowledgement, the node sends one more call outside the protocol. Under a
required identity policy, a bond owner's capacity reads zero from the start of each 30-day window
until its operators refresh. The chain offers no view of that policy, so the node refreshes its
operator in every window, whatever the policy ([`refresh_each_window`]).

## Maintenance

The maintenance commands (`interfold node reset-data`, `nodes purge`) live upstream with the CLI.
They
[inspect the folder](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/crates/cli/src/node_state.rs#L33)
through the same [`NodeDir`] as the node, so they agree about what a folder holds. One rule of
theirs is a design decision: purge deletes data, never keys. A key may be the only one that can
claim a bond.

For a read-only look at a stopped node, [`Journal::read_existing`] reads the store without writing,
and [`restore`] rebuilds the machine from it.

## Why it is this way

- A node starts only from a verified configuration (D38).
- A data directory says what it is (D26). Purge deletes data, never keys (D56).
- `interfold start` runs this node, from the operator's configuration and keys (D29).
- A clean stop leaves a snapshot, and a node can drain (D61). A start refuses a held E3 under a
  retired profile (D63).
- The node explains itself (D49). It refreshes its operator in each owner capacity window (D25).

## Read the code

1. [`launch`] and [`start`]: the composition of a node, top to bottom.
2. [`preflight::verify`]: the six checks.
3. [`State`] and [`NodeDir::open`], with the error messages below them: each tells the operator what
   to do.
4. [`Noted`]: what the node thinks is worth telling.

## See it run

- [`a_chain_that_fits_is_verified`]
- [`another_chain_behind_the_rpc_url_is_refused`]
- [`addresses_interfold_does_not_use_are_refused`]
- [`layouts_compare_by_number`]
- [`state_of_another_chain_deployment_or_operator_is_refused`]
- [`a_held_e3_under_a_profile_this_release_does_not_run_stops_the_start`]
- [`a_machine_too_small_for_one_prover_is_refused`]

---

Previous: [15. The jobs](15-jobs.md) · [Contents](README.md) · Next: [17. Testing](17-testing.md)

[`Config`]: ../../crates/ciphernode/node/src/launch.rs#L35
[`node_v2::config`]:
  https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/crates/cli/src/node_v2.rs#L21
[`Config::drain`]: ../../crates/ciphernode/node/src/launch.rs#L69
[`launch`]: ../../crates/ciphernode/node/src/launch.rs#L138
[`start`]: ../../crates/ciphernode/node/src/launch.rs#L149
[`bin/node.rs`]: ../../crates/ciphernode/node/src/bin/node.rs
[`SUPPORTED_CHAINS`]: ../../crates/ciphernode/node/src/preflight.rs#L29
[`Verified`]: ../../crates/ciphernode/node/src/preflight.rs#L35
[`Refused`]: ../../crates/ciphernode/node/src/preflight.rs#L49
[`preflight::verify`]: ../../crates/ciphernode/node/src/preflight.rs#L75
[`positive`]: ../../crates/ciphernode/node/src/preflight.rs#L135
[`proofs`]: ../../crates/ciphernode/node/src/preflight.rs#L213
[`retry_until`]: ../../crates/ciphernode/node/src/preflight.rs#L261
[`Manifest`]: ../../crates/ciphernode/node/src/dir.rs#L38
[`State`]: ../../crates/ciphernode/node/src/dir.rs#L57
[`NodeDir`]: ../../crates/ciphernode/node/src/dir.rs#L73
[`NodeDir::state`]: ../../crates/ciphernode/node/src/dir.rs#L100
[`NodeDir::open`]: ../../crates/ciphernode/node/src/dir.rs#L134
[`standing`]: ../../crates/ciphernode/chain/src/release.rs#L48
[`retired_profile`]: ../../crates/ciphernode/node/src/runtime.rs#L392
[`refresh_each_window`]: ../../crates/ciphernode/node/src/runtime.rs#L433
[`NoteFeed`]: ../../crates/ciphernode/node/src/notes.rs#L33
[`status::serve`]: ../../crates/ciphernode/node/src/status.rs#L139
[`Heartbeat`]: ../../crates/ciphernode/node/src/heartbeat.rs#L21
[`Noted`]: ../../crates/protocol/src/node.rs#L580
[`Node::drained`]: ../../crates/protocol/src/node.rs#L841
[`E3::owes`]: ../../crates/protocol/src/e3.rs#L328
[`restore`]: ../../crates/ciphernode/engine/src/lib.rs#L76
[`Journal::read_existing`]: ../../crates/state/journal/src/lib.rs#L42
[`a_chain_that_fits_is_verified`]: ../../crates/ciphernode/node/src/preflight/tests.rs#L221
[`another_chain_behind_the_rpc_url_is_refused`]:
  ../../crates/ciphernode/node/src/preflight/tests.rs#L276
[`addresses_interfold_does_not_use_are_refused`]:
  ../../crates/ciphernode/node/src/preflight/tests.rs#L311
[`layouts_compare_by_number`]: ../../crates/ciphernode/node/src/dir.rs#L243
[`state_of_another_chain_deployment_or_operator_is_refused`]:
  ../../crates/ciphernode/node/src/dir.rs#L261
[`a_held_e3_under_a_profile_this_release_does_not_run_stops_the_start`]:
  ../../crates/ciphernode/node/src/runtime/tests.rs#L258
[`a_machine_too_small_for_one_prover_is_refused`]: ../../crates/ciphernode/node/src/memory.rs#L167
