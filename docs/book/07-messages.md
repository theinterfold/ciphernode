# 7. Messages between members

> **Part III · The life of an E3.** A peer message is small and signed, and the node judges it
> before writing it to the journal. The large parts follow only once the E3 admits the message.

## What a message is

A [`PeerMessage`] names its E3, its sender (an operator address) and a body. There are ten kinds
([`Kind`]):

| Kind               | Sent by                           | Names blobs                                              | Chapter |
| ------------------ | --------------------------------- | -------------------------------------------------------- | ------- |
| `EncryptionKey`    | every member                      | the key, its C0 proof                                    | 8       |
| `Shares`           | every dealer, one per recipient   | encrypted shares, the public-key share, C2 and C3 proofs | 8       |
| `Ready`            | every member                      | none                                                     | 8       |
| `Roster`           | the roster aggregator             | none                                                     | 8       |
| `DecryptionKey`    | every roster member               | C4 proofs                                                | 8       |
| `Keyshare`         | every roster member               | the public-key share, its C1 proof                       | 8       |
| `NodeFold`         | every roster member               | the fold proof                                           | 8       |
| `DecryptionShares` | every roster member               | decryption shares, C6 proofs                             | 9       |
| `Accusation`       | a member that found a proof fails | the accused proof                                        | 10      |
| `Vote`             | a member that agrees              | none                                                     | 10      |

On the wire a message travels in an [`Envelope`]: the message, the time it was sent, and the
sender's signature over both. [`Envelope::open`] recovers the signer and requires it to be the
sender. So a relay can change no field, and a receiver knows who wrote a message without trusting
the peer that passed it on.

A message carries only hashes of its large parts ([`BlobRef`]s) and the public inputs of its proofs.
Gossip spreads the small envelope to everyone. The blobs are fetched on request, from the peers that
sent the message.

## One rule decides what happens to a message

[`Node::classify`] gives one of five answers ([`Classified`]). It only reads the state, so the
runtime calls it before the journal:

```text
 a message arrives
   │
   ├─ its E3 ended here, or it is for another node, or it names more than 128 blobs ─▶ Drop
   │
   ├─ the node does not know the E3, or the E3 has no handler for this kind yet
   │     ├─ the same message already waits in the hold ─────────────────────────────▶ Drop
   │     ├─ the hold has room for it ───────────────────────────────────────────────▶ Hold
   │     └─ it has none ────────────────────────────────────────────────────────────▶ Full
   │
   └─ the E3 has the handler
         ├─ the handler does not admit the message ─────────────────────────────────▶ Drop
         ├─ the message names no blob ──────────────────────────────────────────────▶ Deliver
         ├─ the fetch slot for this sender and kind is empty ───────────────────────▶ Fetch
         ├─ the last fetch of this same message failed ─────────────────────────────▶ Fetch
         └─ otherwise the slot is occupied ─────────────────────────────────────────▶ Drop
```

`Drop` and `Full` cost nothing more: the message is not journaled. The other three are journaled as
an `Announced` input, and the machine then holds, fetches or takes the message.

A message is "for another node" only in one case: a `Shares` message, which matters to its recipient
alone ([`PeerMessage::is_for`]).

## Admission: who may say what

[`E3::admits`] delegates to the handler for the kind. An encryption key is the simplest example:
while key collection is open, a node takes another committee member's first key with a correctly
signed C0 ([`Dkg::admits_key`]). [`SignedProof::is_signed_by`] can check the signature before the
download because the signed payload binds the hash of the proof bytes. The proof itself is checked
after the download.

Three differences matter:

- A node can receive a `DecryptionKey`, `Keyshare` or `NodeFold` from another committee member
  **before it knows the roster**. It keeps early contributions; only the roster's contributions
  count once it accepts the roster. A `NodeFold` carries a signed attestation to the member's two
  commitments for its slot, rather than a signature on the fold proof bytes ([`Dkg::attests`]).
- A member's Ready report can grow, and a proposer can replace an unusable roster until this node
  accepts one. A decryption share must come from the already-published roster.
- An accusation carries the **accused's** proof signature and the **accuser's** vote. Later votes
  have their own ballot and membership checks (chapter 10).

## The hold: waiting for the chain

A committee exists for a node only when the node has read `CommitteeFinalized` from the chain. But
chain readers lag by different amounts, so a fast member's key can arrive before a slow member knows
the committee. Until then nothing can say whether the sender may speak.

Such a message waits in the [`Hold`], and is judged when the chain fact arrives: DKG and accusation
messages at `CommitteeFinalized`, decryption shares at `KeyPublished` ([`Node::release_held`]).

The hold is bounded so that it cannot be used against the node:

| Share      | Messages | Bytes   |
| ---------- | -------- | ------- |
| per sender | 64       | 128 MiB |
| per E3     | 512      | 128 MiB |
| in total   | 1,024    | 256 MiB |

A message's bytes include the blobs it would bring. A message that does not fit is refused, never
exchanged for an older one, so no sender can push out another's messages. A held message expires
after 10 minutes ([`HOLD_FOR`]). A later re-send can give it another chance. Only an operator that a
registry's logs named can reach the hold at all: the network passes on no one else's messages
(chapter 14).

## Fetching the blobs

When the answer is `Fetch`, the machine emits a `FetchBlobs` effect and marks the place for this
sender and kind as taken ([`E3::start_fetch`]). The network brings the blobs into the store and
answers:

- `Peer(message)`: the blobs are here. The place is freed and the message goes to its sub-machine
  ([`E3::receive`]).
- `FetchFailed`: the blobs did not come. The place stays with this message, and only a new copy of
  the same message, from the sender's re-send, starts the next try ([`E3::fetch_failed`]).

Within an E3, only one fetch for a sender and kind can run at a time. This bounds concurrent
downloads; it does not limit that sender to one download over the life of the E3.

## Sending again

Gossip can lose a message, and a node can be down when a message passes. There is one answer for
every kind of message ([`Resend`]): the node keeps its latest message per outgoing [`Slot`]. Shares
have one slot **per recipient**; accusations and votes share one slot **per ballot**. A larger Ready
report replaces the older report. Each stored message goes again after 30 seconds, then at doubling
intervals up to 5 minutes, for at most 8 hours and only while its work or ballot is open.

Each re-send is a fresh signed envelope around the same message. A receiver that already used it
ignores the duplicate; one whose fetch failed can try again. There is **no history sync**: the chain
reader can replay confirmed logs, but a node that misses the last useful re-send has no equivalent
source of old gossip.

## Five protocol signatures, one operator key

The following signatures use the operator key. The libp2p transport has its own identity key
(chapter 14).

| Signed thing       | Scheme                                                                            | Checked by                                                              |
| ------------------ | --------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| An envelope        | A hash of a domain string, the message and the send time                          | Every node, once, at the network edge                                   |
| A peer proof       | A hash of a domain string and a libp2p peer ID ([`PeerProof`])                    | A node that is asked for a blob (chapter 14)                            |
| A proof payload    | EIP-191 over the proof's payload ([`ZkProof::payload_signing_hash`])              | Members admitting contributions or checking who signed an accused proof |
| A fold attestation | EIP-712, domain `InterfoldDkgFoldAttestation` ([`FoldAttestation::signing_hash`]) | Members at admission; the fold verifier on chain                        |
| A vote             | EIP-712, domain `InterfoldSlashing` ([`Vote::signing_hash`])                      | Members when they count votes; `SlashingManager`                        |

The first two exist only between nodes. Tests pin the proof payload, fold attestation and vote
encodings to reference vectors (chapter 17). The slash proposal in chapter 10 carries the voters'
signatures and the disputed proof bytes.

## Why it is this way

- Messages wait in a bounded hold until the chain fact that lets the node judge them (D10).
- One re-send rule for every message (D19), and no history sync (D21).
- Blobs travel from their publisher, and only once the E3 admits the message (D22).
- Admission is one read-only rule before the journal (D44).

## Read the code

1. [`Envelope::open`]: ten lines, and the reason a relay cannot forge.
2. [`Node::classify`], then [`E3::classify`]: the diagram above.
3. [`Hold`], with the constants above it.
4. [`E3::start_fetch`], [`E3::fetch_failed`] and [`E3::receive`]: the life of one place.
5. [`Resend::due`]: the whole re-send rule.

## See it run

- [`keys_announced_before_the_committee_is_known_are_fetched_once_it_is`]
- [`a_message_from_outside_the_committee_is_never_fetched`]
- [`a_member_s_other_message_of_a_kind_waits_until_the_first_is_taken`]
- [`a_failed_fetch_lets_the_next_copy_try_again`]
- [`a_sender_over_its_share_of_the_hold_is_refused`]
- [`decryption_shares_wait_in_the_hold_until_the_key_is_published`]
- [`a_message_goes_again_at_doubling_intervals_up_to_five_minutes_for_eight_hours`]

---

Previous: [6. Selection](06-selection.md) · [Contents](README.md) · Next: [8. The DKG](08-dkg.md)

[`PeerMessage`]: ../../crates/protocol/src/node.rs#L258
[`Kind`]: ../../crates/protocol/src/node.rs#L273
[`PeerMessage::is_for`]: ../../crates/protocol/src/node.rs#L309
[`Classified`]: ../../crates/protocol/src/node.rs#L725
[`Node::classify`]: ../../crates/protocol/src/node.rs#L1177
[`Node::release_held`]: ../../crates/protocol/src/node.rs#L1220
[`Hold`]: ../../crates/protocol/src/node.rs#L1363
[`HOLD_FOR`]: ../../crates/protocol/src/node.rs#L1373
[`BlobRef`]: ../../crates/protocol/src/ids.rs#L27
[`Envelope`]: ../../crates/protocol/src/wire.rs#L50
[`Envelope::open`]: ../../crates/protocol/src/wire.rs#L67
[`PeerProof`]: ../../crates/protocol/src/wire.rs#L25
[`E3::admits`]: ../../crates/protocol/src/e3.rs#L548
[`E3::classify`]: ../../crates/protocol/src/e3.rs#L567
[`E3::start_fetch`]: ../../crates/protocol/src/e3.rs#L583
[`E3::fetch_failed`]: ../../crates/protocol/src/e3.rs#L601
[`E3::receive`]: ../../crates/protocol/src/e3.rs#L611
[`Dkg::admits_key`]: ../../crates/protocol/src/dkg/keys.rs#L28
[`Dkg::attests`]: ../../crates/protocol/src/dkg/fold.rs#L64
[`SignedProof::is_signed_by`]: ../../crates/protocol/src/proof.rs#L85
[`ZkProof::payload_signing_hash`]: ../../crates/protocol/src/proof.rs#L53
[`FoldAttestation::signing_hash`]: ../../crates/protocol/src/dkg/attestation.rs#L46
[`Vote::signing_hash`]: ../../crates/protocol/src/accusation/mod.rs#L159
[`Resend`]: ../../crates/protocol/src/resend.rs#L71
[`Slot`]: ../../crates/protocol/src/resend.rs#L30
[`Resend::due`]: ../../crates/protocol/src/resend.rs#L88
[`keys_announced_before_the_committee_is_known_are_fetched_once_it_is`]:
  ../../crates/protocol/src/node.rs#L2131
[`a_message_from_outside_the_committee_is_never_fetched`]: ../../crates/protocol/src/node.rs#L2172
[`a_member_s_other_message_of_a_kind_waits_until_the_first_is_taken`]:
  ../../crates/protocol/src/node.rs#L2155
[`a_failed_fetch_lets_the_next_copy_try_again`]: ../../crates/protocol/src/node.rs#L2274
[`a_sender_over_its_share_of_the_hold_is_refused`]: ../../crates/protocol/src/node.rs#L2219
[`decryption_shares_wait_in_the_hold_until_the_key_is_published`]:
  ../../crates/protocol/src/node.rs#L2733
[`a_message_goes_again_at_doubling_intervals_up_to_five_minutes_for_eight_hours`]:
  ../../crates/protocol/src/resend.rs#L117
