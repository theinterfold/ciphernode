# 1. What a ciphernode does

> **Part I · Orientation.** A ciphernode is one member of a committee that makes a shared encryption
> key and later decrypts one result with it. No member ever holds the whole secret key.

## The service

Interfold runs **E3s** (encrypted execution environments). A requester pays for one computation over
encrypted inputs. For each request:

1. **Selection.** A lottery on chain picks a committee of N ciphernodes.
2. **Key generation (DKG).** The committee makes one BFV public key together and publishes it. Each
   roster member derives its own share of the decryption key.
3. **Computation.** Inputs are encrypted under that key and a program computes on the ciphertexts.
   This happens outside the ciphernode.
4. **Decryption.** Members contribute decryption shares. An aggregator publishes the result's
   plaintext with a proof.

So a ciphernode has two cryptographic jobs: the DKG and threshold decryption. Most of the code
exists to make those two jobs survive crashes, lost messages, faulty members and a slow chain.

## The chain coordinates

There is no permanent coordinator. Contracts tell nodes which E3 exists, who is on its committee and
which stage it has reached. Members exchange keys, shares, proofs and votes off chain. One member
takes the lead on proposing the roster or publishing a result. Another can take over if it stalls.

| Contract              | The node reads from it                                                         | The node calls                                                                       |
| --------------------- | ------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------ |
| `Interfold`           | requests, stage changes, the ciphertext's reference, failures, settlements     | `publishPlaintextOutput`, `markE3Failed`, `processE3Failure`                         |
| `CiphernodeRegistry`  | listed operators, the finalized committee, the published key, expulsions       | `submitTicket`, `finalizeCommittee`, `publishCommittee`, `publishCommitteePublicKey` |
| `BondingRegistry`     | each operator's activity, ticket balance and bond owner                        | `refreshOperatorStatus`                                                              |
| `SlashingManager`     | the release of an E3 (no more accusations about it)                            | `proposeSlash`                                                                       |
| randomness provider   | fulfillment of randomness; the reader gets the accepted seed from the registry | none                                                                                 |
| `NodeReleaseRegistry` | the node release the chain requires                                            | `acknowledgeNodeRelease`                                                             |

The reader turns logs and the contract reads that complete them into values of [`ChainFact`]. The
protocol requests writes with [`Transaction`]; it can also ask for an eligibility read (chapter 6).
Two housekeeping writes live outside the protocol: the release acknowledgement and the operator
refresh (chapter 16).

## The stages of an E3

The `Interfold` contract moves each E3 through stages ([`Stage`]):

```text
Requested ──▶ CommitteeFinalized ──▶ KeyPublished ──▶ CiphertextReady ──▶ Complete
    │                 │                   │                  │
    └─────────────────┴───────────────────┴──────────────────┴─────────▶ Failed
```

| Stage                | What this node does in it                                                                                                            | Chapter |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------ | ------- |
| `Requested`          | Ranks itself in the lottery. Submits a ticket if it is a candidate. Calls `finalizeCommittee` in its turn after the ticket deadline. | 6       |
| `CommitteeFinalized` | If it is on the committee: runs the DKG. If not: forgets the E3.                                                                     | 8       |
| `KeyPublished`       | Sets up decryption for the published roster and waits for the ciphertext. The computation runs elsewhere.                            | 9       |
| `CiphertextReady`    | Fetches the ciphertext and takes part in decryption.                                                                                 | 9       |
| `Complete`           | Lets the E3 go unless a pending check, accusation fetch or open window still needs it.                                               | 11      |
| `Failed`             | Settles the failed E3's payment in its turn. Keeps its evidence while a slash is still possible.                                     | 11      |

Every stage before `Complete` has a deadline. When a stage stalls past its deadline, the nodes call
`markE3Failed` in turns ([`FailureReason`] lists why the contract fails an E3).

## Three numbers: N, H and T

Every committee size fixes three numbers
([`CiphernodesCommitteeSize`](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/crates/committee/src/lib.rs)):

| Size    | N   | H   | T   |
| ------- | --- | --- | --- |
| Minimum | 3   | 2   | 1   |
| Micro   | 9   | 5   | 4   |
| Small   | 19  | 14  | 9   |

- **N** is the committee: the members the lottery picked.
- **H** is the size of the **roster**: the dealers whose shares make the key. The DKG needs H
  mutually ready dealers from the finalized N; it need not include the other N − H. H is also the
  number of votes that convict a member (chapter 10).
- **T** is the threshold: T + 1 decryption shares from roster members give the plaintext.

## The proofs

Every step of the cryptography comes with a zero-knowledge proof, numbered C0 to C7 ([`ProofType`]).
You will meet these names in every chapter of Part III.

| Proof    | Made by                             | What it says                                                                                       |
| -------- | ----------------------------------- | -------------------------------------------------------------------------------------------------- |
| C0       | every member                        | This is the BFV key I receive shares under, and its coefficients are in range.                     |
| C1       | every dealer                        | My public-key share comes from my secret key, and my smudging noise is in bound.                   |
| C2a, C2b | every dealer                        | My Shamir shares split that secret key (a) and that smudging noise (b).                            |
| C3a, C3b | every dealer, per recipient and row | This ciphertext encrypts that share row to the recipient's C0 key.                                 |
| C4a, C4b | every roster member                 | My H received shares open the dealers' commitments and sum to my secret-key and noise commitments. |
| C5       | the key aggregator                  | The committee key is the sum of the roster's public-key shares.                                    |
| C6       | every roster member                 | My decryption share comes from my decryption key and this ciphertext, for this E3.                 |
| C7       | the plaintext aggregator            | These T + 1 shares give this plaintext.                                                            |

Recursive proofs tie these statements together. Each roster member folds its own C0 to C4 proofs
into one **node fold**. The key aggregator folds C5 with the roster's node folds into the proof that
`publishCommittee` verifies. In the same way, the proof that `publishPlaintextOutput` verifies folds
C7 with the T + 1 members' C6 proofs.

A member signs the C0–C4 and C6 proof payloads it sends. A failing signed proof gives other members
evidence to check and vote on (chapter 10). The node fold uses a different signature: the member
attests to its key commitments for its committee slot (chapter 8).

The exact statements, bounds and packing rules of the circuits are in the upstream
[proof statements](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/docs/architecture/proof-statements.md).
The node uses the contracts and circuits at that pinned revision.

## What can go wrong, and where it is handled

| Problem                             | Answer                                                                                            | Chapter |
| ----------------------------------- | ------------------------------------------------------------------------------------------------- | ------- |
| The node crashes                    | Replay the journal, run the outbox again                                                          | 4       |
| A peer message is lost              | Its sender periodically re-sends it while it is still useful, for up to 8 hours                   | 7       |
| A stranger floods the node          | Admission before any durable write; bounded queues                                                | 7, 14   |
| A member sends a proof that fails   | Members can vote on the evidence and submit a slash proposal                                      | 10      |
| The member that must publish stalls | The next member takes over after a budget                                                         | 8       |
| A stage stalls                      | Mark the E3 failed and settle it, in turns                                                        | 11      |
| Recent blocks are replaced          | The reader waits for the configured confirmations; it has no rollback for a deeper reorganization | 13      |

## Read the code

1. [`Stage`] and [`ChainFact`]: read the comment on each variant. This is the chain's side of the
   protocol.
2. [`Transaction`]: the seven things the protocol can ask the chain to do.
3. [`ProofType`]: the proof numbering that the slashing contract uses.

---

[Contents](README.md) · Next: [2. One machine, many adapters](02-one-machine.md)

[`Stage`]: ../../crates/protocol/src/node.rs#L51
[`FailureReason`]: ../../crates/protocol/src/node.rs#L62
[`ChainFact`]: ../../crates/protocol/src/node.rs#L132
[`Transaction`]: ../../crates/protocol/src/node.rs#L546
[`ProofType`]: ../../crates/protocol/src/proof.rs#L15
