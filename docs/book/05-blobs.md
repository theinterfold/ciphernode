# 5. Blobs

> **Part II · The core.** Keys, shares and proofs are large. They live in files named by their hash,
> one folder per E3. The machine holds references rather than the payloads.

## Why

A Small committee's DKG handles hundreds of proofs. Inline, they would put megabytes into every
snapshot. The machine can check a member's proof signature without reading the proof bytes: the
signed payload binds their Keccak-256 hash, the public inputs, the chain, the E3 and the proof type.
The verifier still needs the actual bytes.

So a large payload is a [`BlobRef`]: the Keccak-256 hash of the bytes and their length. A proof in
the machine's state is a [`ZkProof`]: a `BlobRef` to the proof bytes, plus the public inputs. Only
the jobs, the network and the chain writer ever read the bytes.

## Three spaces

One store, [`BlobStore`], has three spaces ([`Space`]) that do not mix:

| Space      | Holds                                                                                                  | Who can read it                                         |
| ---------- | ------------------------------------------------------------------------------------------------------ | ------------------------------------------------------- |
| **public** | Public keys, encrypted shares, proofs, decryption shares, the fetched ciphertext and the plaintext     | Jobs, the chain writer, and peers on the E3's committee |
| **sealed** | This node's secrets, encrypted with its cipher: its BFV secret key, its own shares, its decryption key | Jobs only                                               |
| **kept**   | A job's sealed seed and cached references to finished C0–C4 and C6 proofs                              | Jobs only                                               |

A sealed secret has its own reference type, [`SealedRef`]. It has the same two fields as a
`BlobRef`, and it is a different type on purpose: no peer message has a field of that type, so no
message can name a secret, and the only way out of the store for the network, [`BlobStore::serve`],
reads the public space alone.

## One copy per E3

Every method takes the E3 the bytes belong to. On disk ([`FileBlobs`]):

```text
<data dir>/blobs/
└── <chain id>-<E3 number>/
    ├── public/<hash>
    ├── sealed/<hash>
    └── kept/<key>
```

If two E3s have the same bytes, each keeps its own copy. This costs disk and buys a simple rule:
when the node no longer needs that E3's work, its folder can go independently.

## When a reference means the bytes are here

[`FileBlobs::write`] writes a partial file, syncs it, renames it and syncs the folder. A job returns
its result only after its blobs are written. A peer announcement has the opposite order: the node
can journal `Announced` with a reference it has never downloaded. `Peer` is the input that says the
blobs are here; `Fetched` does the same for the ciphertext from the availability layer.

A public or sealed read checks the bytes against their hash ([`FileBlobs::read_named`]). On a
mismatch the store removes the file and reports corruption; the next read reports it missing.

## Closing an E3

[`BlobStore::close`] ends an E3's storage in three steps: it waits for the writes under way, deletes
the folder, and refuses every later write for that E3 for as long as the process runs ([`Closing`]).
The refusal matters because a job or a fetch can still finish after its E3 ended, and its bytes must
not come back.

The runtime closes an E3 right after the step in which its work ended ([`Node::working`] no longer
lists it). At a start it deletes what is left of E3s the machine no longer works on ([`sweep`]).
Deleting the folder removes the node's stored key share: it is a sealed blob of that E3.

## Who uses the store

| User             | What it does                                                                                         |
| ---------------- | ---------------------------------------------------------------------------------------------------- |
| Jobs             | Read inputs, write results, seal secrets, keep seeds and proofs, through one E3's view ([`E3Blobs`]) |
| The network      | Serves public blobs to committee members; stores the blobs it fetches                                |
| The chain writer | Reads proof bytes, the committee key and the plaintext to build calldata                             |
| The runtime      | Stores the fetched ciphertext; closes and sweeps                                                     |

There are two implementations: [`FileBlobs`] for a node, and [`MemoryBlobs`] for tests, the
simulator and bootstrap nodes.

## Why it is this way

- Proof bytes are blobs (D17).
- Of the three spaces, only public blobs can be served (D42). The network also checks that the
  requester belongs to the E3's committee (chapter 14).
- Each E3 keeps its own blobs, and the node closes them when the E3's work ends (D22).

## Read the code

1. [`BlobRef`] and [`SealedRef`]: two types with the same fields, and the comment that says why.
2. [`BlobStore`]: read the comments on `serve` and `close`.
3. [`FileBlobs::write`] and [`FileBlobs::read_named`].
4. [`Closing`]: how a close waits for writers and then refuses them.

## See it run

- [`a_sealed_secret_cannot_be_served_even_by_its_hash`]
- [`a_blob_whose_file_changed_reads_as_corrupt_then_missing_until_put_again`]
- [`closing_waits_for_a_write_under_way`]
- [`an_ended_e3_s_blobs_go_and_another_e3_keeps_the_same_bytes`]

---

Previous: [4. Durability](04-durability.md) · [Contents](README.md) · Next:
[6. Selection](06-selection.md)

[`BlobRef`]: ../../crates/protocol/src/ids.rs#L27
[`SealedRef`]: ../../crates/protocol/src/ids.rs#L44
[`ZkProof`]: ../../crates/protocol/src/proof.rs#L38
[`BlobStore`]: ../../crates/state/blobs/src/lib.rs#L39
[`BlobStore::serve`]: ../../crates/state/blobs/src/lib.rs#L45
[`BlobStore::close`]: ../../crates/state/blobs/src/lib.rs#L54
[`E3Blobs`]: ../../crates/state/blobs/src/lib.rs#L78
[`Closing`]: ../../crates/state/blobs/src/lib.rs#L116
[`Space`]: ../../crates/state/blobs/src/lib.rs#L181
[`MemoryBlobs`]: ../../crates/state/blobs/src/lib.rs#L201
[`FileBlobs`]: ../../crates/state/blobs/src/lib.rs#L288
[`FileBlobs::write`]: ../../crates/state/blobs/src/lib.rs#L327
[`FileBlobs::read_named`]: ../../crates/state/blobs/src/lib.rs#L347
[`Node::working`]: ../../crates/protocol/src/node.rs#L817
[`sweep`]: ../../crates/ciphernode/node/src/runtime.rs#L457
[`a_sealed_secret_cannot_be_served_even_by_its_hash`]: ../../crates/state/blobs/src/lib.rs#L493
[`a_blob_whose_file_changed_reads_as_corrupt_then_missing_until_put_again`]:
  ../../crates/state/blobs/src/lib.rs#L561
[`closing_waits_for_a_write_under_way`]: ../../crates/state/blobs/src/lib.rs#L619
[`an_ended_e3_s_blobs_go_and_another_e3_keeps_the_same_bytes`]:
  ../../crates/state/blobs/src/lib.rs#L653
