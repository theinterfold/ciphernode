# 15. The jobs

> **Part IV · The shell.** A job opens the member's sealed secrets, runs the threshold cryptography
> and makes or checks proofs. A retry must reproduce the key material the member has already
> committed to.

## What a job is

A [`Job`] is an E3, the cryptographic parameters its request fixed, and one piece of [`Work`].
[`JobRunner::run`] turns it into a result. Both sides of a job are small: inputs and results are
references into the blob store (chapter 5), and the job reads and writes the bytes itself.

Each run gets a view of its world ([`Jobs`]): the blobs of its E3, the node's cipher, the prover,
and the hash of the job. That hash is the same for every attempt and after a restart, and the next
two properties depend on it.

## Three properties

### A job that runs again has the same inputs

A crash can make a job run twice (chapter 4), and a DKG must not end up with two different keys from
one member. The job draws the randomness for its BFV keys, shares and encryptions from one saved
seed ([`Jobs::rng`]):

1. The first time, the seed is drawn from the operating system, sealed, and saved under the job's
   hash, **before** any of it is used.
2. Every later run finds the saved seed.
3. Each use ("encryption key", "shares", …) derives its own ChaCha20 stream from it.

This reproduces the cryptographic inputs. It does not promise a byte-identical result: sealing the
same secret uses a fresh [AES-GCM nonce], and proving the same statement again can produce different
proof bytes.

### Finished single-statement proofs are kept

Some jobs make many proofs, and one proof can take very long. [`Jobs::prove`] looks for the proof
under the job's hash and a name before it proves, and saves each proof it finishes. A job that was
stopped after its tenth proof starts again at the eleventh. Because of the first property, those ten
proofs are still proofs of the right statements.

This covers the proofs of single statements: C0 to C4 and C6. The recursive folds, C5 and C7 are
proved again when their job runs again. Kept values are scoped to the node's operator and release,
so a proof made by a release with other circuits is not taken.

### A check verifies, then binds

A valid proof says nothing about bytes that merely travel beside it. A circuit-backed check of a
member's contribution has two parts ([`Jobs::checked`]):

1. **Verify** every signed proof. The first one that fails is the verdict, `Fails`, and leads to an
   accusation when accusations are enabled (chapter 10). A verifier error is a job error, not
   evidence against the member.
2. **Bind**: compare what was received with what the proofs commit to in their public inputs. A
   mismatch is `Invalid`: the member is left out, with no accusation.

| Check              | What must match                                                                                                            |
| ------------------ | -------------------------------------------------------------------------------------------------------------------------- |
| A key              | The key's bytes, and the key commitment in its C0                                                                          |
| A dealer's shares  | The shares this node decrypted, and the dealer's C2 rows for this node's slot; each C3, and this node's key and those rows |
| A decryption key   | A member's C4, and the roster dealers' C2 rows for that member's slot                                                      |
| A keyshare         | The public-key share's bytes, and the commitment in its C1                                                                 |
| A decryption share | The share, the ciphertext and the domain, and the C6; the C6's key commitments, and the member's anchors                   |

The second row has a detail worth knowing. BFV decryption under the wrong key does not fail, it
gives noise. So "the shares decrypt" proves nothing, and the check compares commitments of what was
decrypted with what the dealer committed to ([`dealt_as_committed`]).

## The work

| Work                       | Function                    | In short                                                                          |
| -------------------------- | --------------------------- | --------------------------------------------------------------------------------- |
| `MakeEncryptionKey`        | [`make_encryption_key`]     | A BFV key pair; C0. The secret key is sealed                                      |
| `CheckEncryptionKey`       | [`check_encryption_key`]    | Verify C0; bind the key                                                           |
| `MakeShares`               | [`make_shares`]             | The dealer's public-key share and Shamir shares, encrypted per member; C1, C2, C3 |
| `CheckShares`              | [`check_shares`]            | Verify C2 and C3; decrypt; bind                                                   |
| `MakeDecryptionKey`        | [`make_decryption_key`]     | Decrypt and sum the roster's shares; seal the key; C4                             |
| `CheckDecryptionKey`       | [`check_decryption_key`]    | Verify C4; bind it to the roster's C2 rows                                        |
| `FoldProofs`               | [`fold_proofs`]             | One recursive proof of the member's C0 to C4, and its anchors                     |
| `CheckKeyshare`            | [`check_keyshare`]          | Verify C1; bind the public-key share                                              |
| `FoldRoster`               | [`fold_roster`]             | One step of the fold over the roster's node folds                                 |
| `AggregateKey`             | [`aggregate_key`]           | Sum the public-key shares; C5; the proof `publishCommittee` verifies              |
| `MakeShares` (decryption)  | [`decryption_shares`]       | A decryption share from the sealed key; C6                                        |
| `CheckShares` (decryption) | [`check_decryption_shares`] | Verify C6; bind share, ciphertext, domain and anchors                             |
| `AggregatePlaintext`       | [`plaintext`]               | Combine T + 1 shares; C7; the proof `publishPlaintextOutput` verifies             |
| `Verify` (accusation)      | [`run_accusation`]          | Does this proof fail? And the hash of its evidence                                |

The threshold cryptography itself (sharing, summing, decryption shares, combining) is in the shared
crate `e3-trbfv`, on top of the BFV library `fhe.rs`. The jobs call it, and add the proofs and the
bindings.

## Parameters and profiles

Two sets of BFV parameters are in play, and it helps to keep them apart:

- the **threshold** parameters, for the committee's key and the ciphertext ([`threshold_params`]),
- the **DKG** parameters, for the members' C0 keys, under which they encrypt shares to each other
  ([`dkg_params`]).

Both come from the request's **profile**. A request names its profile by its crypto configuration
ID, not by its parameter set, because two profiles can share a parameter set ([`profile`]). The set
of configurations a build admits ([`crypto_configs`]) is also what the chain decoder uses to skip
requests it cannot serve (chapter 13).

## Proving

A node makes its proofs in one of two ways ([`Proofs`]):

- **Circuits.** The circuits are written in Noir. The shared crate `e3-zk-prover` computes each
  witness and runs `bb`, the Barretenberg binary, as a child process to prove and to verify.
- **Placeholders**, in test builds only. Test jobs use simple commitments and stand-in input
  layouts. A mismatch can make a contribution invalid, but there is no circuit verification and no
  failing-proof verdict. Only the mock verifiers of a test deployment accept these proofs
  ([`placeholder.rs`]).

Proving is bounded in three ways:

- **Threads.** Every job runs on one pool, sized to the machine's cores less those kept for the
  node's own loops.
- **Memory.** Proofs run on a second, smaller pool: as many at once as the operator asked for and
  the machine's memory holds, at 13 GiB per prover with 4 GiB kept for the node ([`capacity`]). A
  known memory limit too small for one prover stops startup; with no detectable limit the requested
  count is used. After a failed attempt, `bb` runs in a slower mode with a smaller memory peak
  ([`Circuits::for_attempt`]).
- **Time owed.** When the machine no longer owes a job, the runtime sets its cancel flag. The prover
  wrapper checks it and can stop a running `bb` child (chapter 12).

## Secrets

A job seals a secret with the node's cipher before it stores it ([`Jobs::seal`]): AES-256-GCM, under
a key derived with Argon2id (the shared crate `e3-crypto`). The C0 secret key, the dealer's own
share rows and the decryption key are stored as sealed blobs. The machine and journal hold a
[`SealedRef`] for each; none is served to peers. A job's seed is also sealed, but stays in the
store's private `kept` area.

## Why it is this way

- Randomness is an input: the seed is kept in the blob store, and the job result's references are
  journaled before a dependent announcement goes out (D5).
- Jobs prove with the circuits directly, and a check binds what it received to the proof (D27). A
  check verifies before it compares (D47).
- A repeated job has the same cryptographic inputs and can reuse its kept C0–C4 and C6 proofs (D41).
- A request names its BFV profile by its configuration ID (D63).

## Read the code

1. [`JobRunner::run`] and [`Jobs`]: the frame around every job.
2. [`Jobs::rng`]: the seed rule, in 20 lines.
3. [`Jobs::prove`], [`Jobs::checked`] and [`settle`]: keep, verify, bind.
4. [`make_encryption_key`] and [`check_encryption_key`]: the smallest make and check pair.
5. [`dealt_as_committed`] and [`c3_names_this_node`]: what "binding" means for real data.

## See it run

The committee test uses real threshold BFV with placeholder proofs. The other tests isolate
individual rules:

- [`a_repeated_job_has_the_same_random_inputs`]
- [`a_committee_s_jobs_decrypt_what_its_key_encrypts`]: every job of a three-member committee, from
  the keys to the plaintext.
- [`a_secret_is_stored_sealed_and_a_key_that_does_not_decode_fails_its_check`]
- [`c3_proofs_must_name_this_node_s_key_and_its_rows`]
- [`a_node_runs_at_most_its_limit_of_proofs_at_once`]
- [`a_cancelled_job_does_not_run`]

---

Previous: [14. The network adapter](14-network.md) · [Contents](README.md) · Next:
[16. Starting, stopping, operating](16-operating.md)

[`Job`]: ../../crates/protocol/src/node.rs#L342
[`Work`]: ../../crates/protocol/src/node.rs#L349
[`SealedRef`]: ../../crates/protocol/src/ids.rs#L44
[`JobRunner::run`]: ../../crates/ciphernode/jobs/src/lib.rs#L146
[`Jobs`]: ../../crates/ciphernode/jobs/src/lib.rs#L186
[`Jobs::seal`]: ../../crates/ciphernode/jobs/src/lib.rs#L197
[`Jobs::rng`]: ../../crates/ciphernode/jobs/src/lib.rs#L221
[AES-GCM nonce]:
  https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/crates/crypto/src/cipher.rs#L59
[`Proofs`]: ../../crates/ciphernode/jobs/src/proofs.rs#L26
[`Circuits::for_attempt`]: ../../crates/ciphernode/jobs/src/proofs.rs#L56
[`settle`]: ../../crates/ciphernode/jobs/src/proofs.rs#L117
[`Jobs::prove`]: ../../crates/ciphernode/jobs/src/proofs.rs#L142
[`Jobs::checked`]: ../../crates/ciphernode/jobs/src/proofs.rs#L198
[`placeholder.rs`]: ../../crates/ciphernode/jobs/src/placeholder.rs
[`crypto_configs`]: ../../crates/ciphernode/jobs/src/trbfv.rs#L27
[`profile`]: ../../crates/ciphernode/jobs/src/trbfv.rs#L42
[`threshold_params`]: ../../crates/ciphernode/jobs/src/trbfv.rs#L53
[`dkg_params`]: ../../crates/ciphernode/jobs/src/trbfv.rs#L57
[`make_encryption_key`]: ../../crates/ciphernode/jobs/src/dkg.rs#L159
[`check_encryption_key`]: ../../crates/ciphernode/jobs/src/dkg.rs#L189
[`make_shares`]: ../../crates/ciphernode/jobs/src/dkg.rs#L219
[`check_shares`]: ../../crates/ciphernode/jobs/src/dkg.rs#L507
[`dealt_as_committed`]: ../../crates/ciphernode/jobs/src/dkg.rs#L558
[`make_decryption_key`]: ../../crates/ciphernode/jobs/src/dkg.rs#L597
[`fold_proofs`]: ../../crates/ciphernode/jobs/src/dkg.rs#L755
[`check_decryption_key`]: ../../crates/ciphernode/jobs/src/dkg.rs#L823
[`check_keyshare`]: ../../crates/ciphernode/jobs/src/dkg.rs#L873
[`fold_roster`]: ../../crates/ciphernode/jobs/src/dkg.rs#L898
[`aggregate_key`]: ../../crates/ciphernode/jobs/src/dkg.rs#L944
[`c3_names_this_node`]: ../../crates/ciphernode/jobs/src/dkg.rs#L1063
[`decryption_shares`]: ../../crates/ciphernode/jobs/src/decryption.rs#L91
[`check_decryption_shares`]: ../../crates/ciphernode/jobs/src/decryption.rs#L199
[`plaintext`]: ../../crates/ciphernode/jobs/src/decryption.rs#L290
[`run_accusation`]: ../../crates/ciphernode/jobs/src/accusation.rs#L16
[`capacity`]: ../../crates/ciphernode/node/src/memory.rs#L45
[`a_repeated_job_has_the_same_random_inputs`]: ../../crates/ciphernode/jobs/src/tests.rs#L89
[`a_cancelled_job_does_not_run`]: ../../crates/ciphernode/jobs/src/tests.rs#L137
[`a_committee_s_jobs_decrypt_what_its_key_encrypts`]: ../../crates/ciphernode/jobs/src/tests.rs#L147
[`a_secret_is_stored_sealed_and_a_key_that_does_not_decode_fails_its_check`]:
  ../../crates/ciphernode/jobs/src/tests.rs#L394
[`a_node_runs_at_most_its_limit_of_proofs_at_once`]: ../../crates/ciphernode/jobs/src/tests.rs#L442
[`c3_proofs_must_name_this_node_s_key_and_its_rows`]: ../../crates/ciphernode/jobs/src/tests.rs#L481
