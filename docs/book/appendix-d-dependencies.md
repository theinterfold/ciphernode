# Appendix D. Dependencies

What the workspace is built from, and which crate uses what. The manifests are the authority:
[`Cargo.toml`](../../Cargo.toml) for versions, and each crate's own `Cargo.toml` for its edges.

## To build and test

| You need                 | Why                                                                   |
| ------------------------ | --------------------------------------------------------------------- |
| Rust 1.91.1              | Pinned in [`rust-toolchain.toml`](../../rust-toolchain.toml)          |
| `protoc`                 | `fhe.rs` compiles its protobuf definitions at build time              |
| Foundry's `anvil`        | Needed for the wallet tests, which send transactions to a local chain |
| Network, on a cold cache | Cargo fetches the shared crates, `fhe.rs` and registry dependencies   |

[`.cargo/config.toml`](../../.cargo/config.toml) sets `E3_ZK_PROVER_SKIP_FIXTURE_BUILD=1`, so the
prover's build script does not compile its test fixtures with `nargo` and `bb`. The dev profile
optimizes the curve and hash crates, because the tests sign and recover many operator signatures.

## Inside the workspace

These are direct, normal dependencies on other workspace members.

| Crate         | Depends on, in this workspace         |
| ------------- | ------------------------------------- |
| `e3-protocol` | nothing                               |
| `e3-engine`   | `e3-protocol`                         |
| `e3-journal`  | `e3-engine`                           |
| `e3-blobs`    | `e3-protocol`                         |
| `e3-chain`    | `e3-protocol`, `e3-blobs`             |
| `e3-p2p`      | `e3-protocol`, `e3-blobs`             |
| `e3-jobs`     | `e3-protocol`, `e3-blobs`             |
| `e3-node`     | all of the above                      |
| `e3-sim`      | `e3-protocol`, `e3-engine`, `e3-jobs` |

## Shared crates

These come from `theinterfold/interfold`, all at the one commit that `Cargo.toml` pins. To move to
another commit, change `rev` on every line together.

| Crate                                | Used by                          | For                                                                      |
| ------------------------------------ | -------------------------------- | ------------------------------------------------------------------------ |
| `e3-committee`                       | protocol, chain, jobs; sim tests | The committee sizes and their N, H and T                                 |
| `e3-evm-contracts`                   | chain, node                      | Solidity ABI bindings: the contracts' functions, events and errors       |
| `e3-evm`                             | chain                            | The window of blocks for a log request; decoding a revert into words     |
| `e3-evm-transactions`                | chain                            | Choosing a nonce; telling a refused broadcast from a failed one          |
| `e3-data-availability`               | chain, node                      | The Avail and HTTP readers, the Avail locator, the key's chunk layout    |
| `e3-fhe-params`                      | jobs                             | BFV presets and profiles, and their crypto configuration IDs             |
| `e3-trbfv`                           | jobs                             | Threshold BFV: sharing, the decryption key, decryption shares, combining |
| `e3-bfv-client`                      | jobs                             | A ciphertext's commitment; decoding a plaintext                          |
| `e3-polynomial`, `e3-polynomial-fhe` | jobs                             | Integer polynomials for witnesses, converted from `fhe.rs` polynomials   |
| `e3-zk-config`                       | jobs                             | Circuit names, their configuration and the layout of their public inputs |
| `e3-zk-witness`                      | jobs                             | The witness of each circuit, and the commitments the checks compare      |
| `e3-zk-prover`                       | jobs, node                       | Runs `bb` to prove, verify and fold; installs the prover                 |
| `e3-committee-hash`                  | jobs                             | Splits the decryption domain into the two limbs a C6 proof carries       |
| `e3-crypto`                          | jobs, node, sim                  | The node's cipher, which seals secrets                                   |
| `e3-utils`                           | p2p, jobs, node                  | Small shared types, such as the limiter for log lines that could repeat  |
| `e3-ciphernode-config`               | node                             | The node release this build is: its ID, protocol version and generation  |
| `e3-entrypoint`                      | node                             | The lock that keeps two processes out of one data directory              |

## Outside crates

The table highlights the main external dependencies. The root manifest uses exact versions for
registry crates and tag `v0.6.0` for `fhe.rs`. Individual manifests can use a range (for example the
chain tests' `tokio-tungstenite = "0.26"`); [`Cargo.lock`](../../Cargo.lock) fixes the resolution.

| Crate                                 | Used by                           | For                                                                  |
| ------------------------------------- | --------------------------------- | -------------------------------------------------------------------- |
| `alloy`                               | chain, node                       | The JSON-RPC provider, WebSocket subscriptions, sending transactions |
| `alloy-primitives`, `alloy-sol-types` | protocol and most others          | Addresses and hashes; ABI and EIP-712 encoding                       |
| `alloy-signer`, `alloy-signer-local`  | node, and tests                   | The operator key                                                     |
| `bincode`, `serde`                    | protocol, engine, jobs            | The encoding of state, inputs, effects and envelopes                 |
| `redb`                                | journal                           | The store                                                            |
| `libp2p`                              | p2p                               | gossipsub, Identify, Kademlia, request-response, QUIC, DNS           |
| `tokio`                               | chain, p2p, node, sim; jobs tests | Tasks, channels and timers                                           |
| `futures`                             | chain, p2p; node tests            | Streams and asynchronous helpers                                     |
| `rayon`                               | jobs                              | The pools that jobs and proofs run on                                |
| `fhe`, `fhe-traits`                   | jobs                              | BFV, from `gnosisguild/fhe.rs`                                       |
| `rand`, `rand_chacha`, `rand_core`    | jobs, sim                         | Seeded ChaCha streams; the operating system's randomness             |
| `zeroize`                             | jobs                              | Wiping seeds from memory                                             |
| `ndarray`, `num-bigint`               | jobs                              | Witness data                                                         |
| `sha2`                                | p2p                               | The ID of a gossip message                                           |
| `tracing`, `tracing-subscriber`       | chain, p2p, node                  | Logs                                                                 |
| `thiserror`, `anyhow`                 | most                              | Errors                                                               |

The protocol's default build needs no async runtime, network stack or database. Inspect its actual
graph with `cargo tree -p e3-protocol --edges normal --locked`; `--depth 1` shows just its six
direct dependencies. The optional `testing` feature adds the signers used by test fixtures.

---

Previous: [Appendix C. Numbers](appendix-c-numbers.md) · [Contents](README.md) · Next:
[Appendix E. One E3, step by step](appendix-e-one-e3.md)
