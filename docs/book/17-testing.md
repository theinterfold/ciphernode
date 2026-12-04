# 17. Testing

> **Part V · Confidence.** Because the protocol is a pure function, most of the node is tested
> without a chain, a network or a clock. The tests are also the most exact description of the rules.

## Tests are the rules, written down

One rule for v2 code is about tests: a test checks behavior at its owner's boundary, and must fail
when the rule it protects is reverted. The result is that test names read as sentences:

```text
a_key_still_being_checked_at_the_cutoff_does_not_count
a_member_s_other_message_of_a_kind_waits_until_the_first_is_taken
a_turn_found_long_past_counts_from_when_it_was_found
```

So the list of a module's tests is its specification. To read it:

```sh
cargo test -p e3-protocol -- --list
```

When this book and a test disagree, the test is right.

## The layers

| Layer            | Crate                     | What is real                                              | What stands in                                           |
| ---------------- | ------------------------- | --------------------------------------------------------- | -------------------------------------------------------- |
| The machine      | `e3-protocol`             | Protocol transitions and operator signatures              | Job results and chain facts are written by hand          |
| Durability       | `e3-engine`, `e3-journal` | The engine, and redb in a temporary folder                | A toy machine                                            |
| Storage          | `e3-blobs`                | Files in a temporary folder                               | nothing                                                  |
| Chain            | `e3-chain`                | Decoder, reader and writer; the wallet against `anvil`    | The chain node, behind the `Rpc` and `Account` traits    |
| Network          | `e3-p2p`                  | Real libp2p nodes over loopback QUIC, real file stores    | Hand-built membership; some tests replace blob responses |
| Jobs             | `e3-jobs`                 | Real threshold BFV and sealing                            | Placeholder proofs                                       |
| Runtime          | `e3-node`                 | The loop, the effects, preflight, a real journal          | Chain, account, network and availability, in memory      |
| Whole committees | `e3-sim`                  | A machine and engine for each operator; optional real BFV | Contracts, network, storage and time are in memory       |

At this revision, `cargo test --workspace --locked` passed all 408 tests, including 190 in
`e3-protocol` and 10 in `e3-sim`.

**Real prover coverage is separate.** The pinned upstream [end-to-end script] runs node processes
against contracts on Anvil and a mock availability service. By default it uses placeholder proofs
and mock verifiers. `V2_NOIR_DIR` selects real committee and decryption proofs; `V2_CLI=true`
exercises the operator CLI, and `V2_RESTART=true` restarts the aggregator between key publication
and decryption. The script checks the recovered plaintext and blob cleanup. That script, including
its real-prover mode, is outside the workspace test run reported here.

## A machine test

A machine test builds a `Node`, steps it with inputs at chosen times, and looks at the effects. This
is the body of a whole test, with two comments added
([`a_node_takes_at_most_as_many_e3s_at_once_as_it_has_tickets`]):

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

The first argument of `step` is the time. No clock, no chain and no network are involved. The shared
builders (`requested`, `finalized`, `key_from`, …) and the operators' signing keys are in
[`testing.rs`], which other crates use through the `testing` feature. A test module adds a few
helpers of its own beside them.

## Bytes that must agree across implementations

The rewrite had to keep the contracts' encodings and the members' signing rules. Equivalent inputs
must yield the expected digest or calldata; randomized proof bytes need not be identical. These
reference vectors cover the boundary (D7):

| Bytes                        | Test                                                                             |
| ---------------------------- | -------------------------------------------------------------------------------- |
| A proof's signed payload     | [`proof::tests::a_signature_from_the_current_node_recovers_to_its_signer`]       |
| A verifier's calldata        | [`calldata_matches_the_current_node`]                                            |
| A fold attestation (EIP-712) | [`attestation::tests::a_signature_from_the_current_node_recovers_to_its_signer`] |
| The committee hash           | [`the_committee_hash_matches_the_cross_language_vector`]                         |
| The decryption domain        | [`the_decryption_domain_hashes_the_solidity_abi_layout`]                         |
| A ticket's score             | [`the_ticket_score_matches_the_registry`]                                        |
| A vote (EIP-712)             | [`vote_hash_matches_the_independent_eip712_vector`]                              |
| The evidence of a slash      | [`slash_evidence_matches_the_current_node`]                                      |
| The attestation bundle       | [`the_attestation_bundle_matches_the_mainnet_encoder`]                           |

The node's own disk format has the same kind of guard:
[`the_persisted_encoding_is_the_one_its_version_names`] fingerprints a sample of the persisted
inputs, effects and state (chapter 4).

## The simulator

[`Sim`] runs whole committees in one process. It is the test of everything the machine tests cannot
show: that many nodes, each following the rules, get somewhere together.

- **Virtual time.** Deliveries wait in a queue ordered by time ([`Sim::run_until`]). Each node gets
  a tick at its machine's next deadline. The simulator jumps to the next delivery; an hours-long
  protocol window requires no real-time wait.
- **Faults** ([`Faults`]). Before it applies an input, and again before it acts on the effects, a
  node may crash and restart from its store. A peer message is delayed, may arrive twice, and may
  never arrive. The shared fault scenario uses a 10% crash chance at each crash point, 10% loss and
  20% duplicates among delivered gossip messages, with one node that reads the chain 30 seconds late
  ([`FAULTS`], [`committee_with`]).
- **Simulated contracts** ([`Sim::submit`]). The model ranks tickets, takes the first key and
  plaintext, and handles failure and settlement. It models a slash as expulsion at T votes. The
  protocol waits for H; the pinned contracts also require H and apply the configured policy
  ([chapter 10](10-accusations.md)). The simulator does not validate Solidity.
- **The shadow** ([`SimNode::apply`]). Every node also feeds a second copy of its machine, which
  never crashes and never touches a store. The real node must return the same effects as its shadow
  for every input. Restart and scenario checks also compare restored state with the shadow. This
  exercises snapshots, replay and the outbox against an in-memory store; `e3-journal` tests redb.
- **Jobs.** [`MockJobs`] answers at once with made-up results, and can make one dealer's proof fail.
  [`RealJobs`] runs the real job runner with **placeholder proofs**. Its test encrypts
  `[3, 1, 4, 1, 5]` under the committee key and checks that the published plaintext starts with
  those coefficients. [Appendix E](appendix-e-one-e3.md) instead traces `MockJobs`.

The simulation seed reproduces scheduling and injected faults. `RealJobs` draws fresh cryptographic
seeds, so its key and ciphertext bytes need not repeat.

| Property                                                                       | Test                                                                            |
| ------------------------------------------------------------------------------ | ------------------------------------------------------------------------------- |
| Members that accept a roster accept the same one                               | [`members_that_accept_a_roster_accept_the_same_one`]                            |
| No member sends two different keys or shares                                   | [`no_member_sends_two_different_keys_or_shares`]                                |
| The committee publishes one key                                                | [`the_committee_publishes_one_key_and_every_member_sees_the_dkg_end`]           |
| The committee publishes one plaintext, and every node lets the E3 go           | [`the_committee_decrypts_one_plaintext_and_every_node_sees_the_e3_complete`]    |
| With real cryptography, the plaintext is the requester's message               | [`with_real_threshold_bfv_the_committee_decrypts_the_requester_s_message`]      |
| A stalled E3 is failed, settled and forgotten                                  | [`a_stalled_e3_is_failed_and_settled_and_every_node_lets_it_go`]                |
| A dealer with a failing proof is slashed, and the others still publish the key | [`a_dealer_whose_signed_proof_fails_is_slashed_and_the_others_publish_the_key`] |

## Running the tests

```sh
cargo test --workspace --locked   # the workspace suite
cargo test -p e3-protocol         # the machine
cargo test -p e3-protocol dkg::   # one capability
cargo test -p e3-sim              # whole committees
```

The build needs `protoc`, and the wallet's tests need Foundry's `anvil` on the path. CI runs
`cargo fmt --check`, `cargo clippy` with warnings as errors, and the tests
([`ci.yml`](../../.github/workflows/ci.yml)).

## If you change something

- **A rule of the machine.** Add or change a machine test in that capability's tests. If the rule is
  about several nodes agreeing, it needs a simulator property too.
- **Bytes a contract verifies.** The vector must keep passing. A vector changes only when the
  contract changes.
- **The shape of an input, an effect or the state.** Check the encoding fingerprint and its
  coverage. Read chapter 4 on versions before you update it.
- **An adapter.** Test it at its trait: `Rpc`, `Account`, `Network`, `BlobStore`.

## Read the code

1. [`testing.rs`]: the builders. Skim the names.
2. [`dkg/tests/keys.rs`]: a short test file, to see the style.
3. [`SimNode::apply`] and [`Sim::deliver`]: the shadow check and the fault injection, in 40 lines.
4. [`committee_with`]: how a scenario is set up from chain facts.

---

Previous: [16. Starting, stopping, operating](16-operating.md) · [Contents](README.md) · Next:
[Appendix A. Decisions](appendix-a-decisions.md)

[`testing.rs`]: ../../crates/protocol/src/testing.rs
[end-to-end script]:
  https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/tests/integration/v2.sh
[`dkg/tests/keys.rs`]: ../../crates/protocol/src/dkg/tests/keys.rs
[`a_node_takes_at_most_as_many_e3s_at_once_as_it_has_tickets`]:
  ../../crates/protocol/src/node.rs#L1718
[`the_persisted_encoding_is_the_one_its_version_names`]: ../../crates/protocol/src/node.rs#L2330
[`proof::tests::a_signature_from_the_current_node_recovers_to_its_signer`]:
  ../../crates/protocol/src/proof.rs#L118
[`calldata_matches_the_current_node`]: ../../crates/protocol/src/proof.rs#L129
[`attestation::tests::a_signature_from_the_current_node_recovers_to_its_signer`]:
  ../../crates/protocol/src/dkg/attestation.rs#L68
[`the_committee_hash_matches_the_cross_language_vector`]:
  ../../crates/protocol/src/decryption/domain.rs#L50
[`the_decryption_domain_hashes_the_solidity_abi_layout`]:
  ../../crates/protocol/src/decryption/domain.rs#L64
[`the_ticket_score_matches_the_registry`]: ../../crates/protocol/src/selection.rs#L118
[`vote_hash_matches_the_independent_eip712_vector`]:
  ../../crates/protocol/src/accusation/tests.rs#L21
[`slash_evidence_matches_the_current_node`]: ../../crates/protocol/src/accusation/tests.rs#L64
[`the_attestation_bundle_matches_the_mainnet_encoder`]:
  ../../crates/ciphernode/chain/src/writer/tests.rs#L684
[`Sim`]: ../../crates/testing/sim/src/lib.rs#L115
[`SimNode::apply`]: ../../crates/testing/sim/src/lib.rs#L56
[`Faults`]: ../../crates/testing/sim/src/lib.rs#L101
[`Sim::run_until`]: ../../crates/testing/sim/src/lib.rs#L215
[`Sim::deliver`]: ../../crates/testing/sim/src/lib.rs#L280
[`Sim::submit`]: ../../crates/testing/sim/src/lib.rs#L368
[`MockJobs`]: ../../crates/testing/sim/src/jobs.rs#L32
[`RealJobs`]: ../../crates/testing/sim/src/real_jobs.rs#L18
[`FAULTS`]: ../../crates/testing/sim/src/tests/mod.rs#L24
[`committee_with`]: ../../crates/testing/sim/src/tests/mod.rs#L39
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
