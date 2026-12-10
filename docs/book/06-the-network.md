# 6. The network

> **Part II · The mechanisms.** The members reach each other over a network that promises nothing
> and lets anyone in. The node answers with small signed messages, one rule that judges each of them
> before anything is written, large data that is fetched only when it is wanted, and senders that
> repeat themselves.

## What the network has to carry

Keys, shares, proofs and votes go from member to member. There are too many of them, and they are
too large, to go through the chain. So the nodes form a peer-to-peer network, built on libp2p, and
gossip to each other.

Chapter 1 said what such a network does not promise: delivery, order or history. It also has no
door. Anyone can connect, a network identity costs nothing to make, and nothing on the chain says
which identity belongs to which operator. Every part of this chapter is an answer to one of those
facts.

## A message is small, and signed

What travels by gossip is an **envelope**: a message, the time it was sent, and the sender's
signature over both. The message names its E3, its sender, which is an operator's address, and its
content, which is one of ten kinds: the seven messages of the DKG, decryption shares, an accusation
or a vote.

Opening an envelope recovers the signer and requires it to be the sender. So a node that relays a
message cannot change a single field of it, and a receiver knows who wrote a message without
trusting whoever passed it on. Who carried a message does not matter at all. Only who signed it does
(D51).

A message is also small. It carries the hashes of its large parts and the public inputs of its
proofs, and never the large parts themselves. Gossip spreads the small envelope to everyone. The
blobs are fetched afterwards, by those who want them, from the peers that sent the envelope.

## At the edge of the node

The network part of the shell judges an envelope once, at the moment it arrives, with three
questions. Is it fresh, which means sent at most 10 minutes before this node's clock and at most 2
minutes after it? Every re-send is a newly signed copy, so an older copy is a replay. Does it open,
which means that the operator's signature covers the message and its send time? And is its sender an
operator that a registry's logs have named?

| The envelope…                                                             | Answer | What happens                                                    |
| ------------------------------------------------------------------------- | ------ | --------------------------------------------------------------- |
| opens, is fresh, and its sender is known                                  | accept | It is passed on to other peers, and taken in                    |
| opens, but is outside the time window, or from an operator not known here | ignore | It is not passed on, and the peer that relayed it is not blamed |
| does not open                                                             | reject | The peer that relayed it loses score                            |

The middle row is deliberate. A node whose chain reader is ahead may already know an operator that
this node has not read about yet, and a clock may be off. Neither is the fault of the peer that
passed the message along.

An accepted message goes into the **inbox**, where it waits for the loop of chapter 2. The inbox is
bounded, in total and for each sender, and a message that would go over either limit is refused. The
loop takes messages from it one sender at a time, in rotation, so a sender that floods the node
fills only its own share.

## One rule decides what happens to a message

When the loop takes a message from the inbox, it asks the machine one question: what should be done
with this? The rule that answers only reads the state. That is the whole point of it. It can run
before the journal, and a message that it turns away costs no write to disk (D44).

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

A message that ends in `Drop` or `Full` is not journaled, and the other three are. A message is "for
another node" in one case only: a `Shares` message, which matters to its recipient alone.

### Who may say what

Whether an E3 admits a message depends on its kind, and each kind has a rule of its own. An
encryption key is the simplest case. While key collection is open, a node takes another member's
first key whose proof is correctly signed. It can check that signature before it downloads anything,
because the signed payload contains the hash of the proof's bytes (chapter 4). The proof itself is
checked afterwards.

A few kinds bend the rule that the first one wins, each for a reason from chapter 3. A node can
receive proofs of a secret key share, a share of the public key or a node fold before it knows the
roster. It keeps them; once a roster is accepted only its members' messages count. A Ready report
may grow. A proposer may replace a roster that turned out to be unusable until this node accepts
one. And an accusation
carries the accused's signed proof and the accuser's vote, each with checks of its own.

### The hold

A committee exists for a node only once the node has read the chain fact that finalizes it. Chain
readers lag by different amounts, so a quick member's key can easily arrive before this node knows
that there is a committee at all. At that moment nothing can say whether the sender is allowed to
speak.

Dropping such a message would throw away honest work, and accepting it would let anyone in. So the
message waits in the **hold**, and is judged when the chain fact arrives: the finalized committee
for DKG messages and accusations, the published key for decryption shares (D10).

A waiting room like that could be turned against the node, so it is bounded three ways: for each
sender, for each E3, and in total, both in messages and in bytes. A message's bytes include the
blobs that it would bring. A message that does not fit is refused, and is never swapped in for an
older one, so no sender can push another sender's messages out. A held message expires after 10
minutes, and a later re-send gives it another chance. And only operators that a registry's logs have
named reach the hold at all.

### Fetching the blobs

When the answer is to fetch, the machine emits a `FetchBlobs` effect and marks the slot for this
sender and this kind as taken. The network brings the blobs into the store, and answers either that
the message is complete or that the fetch failed.

The blobs come from the peers that carried the message, its publisher first, and only after the E3
has admitted it (D22). A sender outside the committee therefore costs the node no download at all,
and a member at most one message of each kind. If one peer cannot provide a blob, the next is asked
within the same fetch. If the whole fetch fails, the slot stays with this message, and any later
copy of it starts the next try. That copy is normally the sender's re-send.

Fetching is shared out fairly as well as bounded (D45). A fixed number of reads run at once, fewer
with any one peer, and the next read goes to the message of the sender that has the fewest running.
One member's large message cannot starve another's. Bytes are kept only if they hash to the
reference and have the length that it states.

## Serving blobs

The other direction needs a protection of its own. Shares and proofs are meant for one committee,
but a network identity costs nothing to create, and the chain names none. So each node signs its own
network identity once with its operator key. That signature is its **peer proof**, and the node
shows it with every request for a blob. The proof travels in the request and not in a handshake,
because a fetch can be the first thing that happens on a new connection.

A node answers with bytes only when the proof names an operator on the committee of the blob's E3,
and names the very peer on this connection. A peer that claims to be a member without a valid proof
is disconnected and refused for a while (D55).

A node serves up to eight blobs at once, at most one per member. Each member can have two requests
outstanding at that node, counting both those waiting and the one being served. Within that limit
a request waits for a place; a third outstanding request gets a reply with no blob. This lets a
committee ask for its blobs together without making every member wait for a re-send. With one
place each, the faulty members that a committee tolerates cannot occupy all eight, however slowly
they read.

## Sending again

Gossip gives no receipt, and a node can be down when a message passes. There is one answer to loss,
and it is the same for every kind of message (D19). A node keeps its latest message of each kind,
and sends it again after 30 seconds, then at doubling intervals up to 5 minutes, for at most 8
hours, and only while the work that the message feeds is still running. A receiver that has already
used it ignores the copy. A receiver whose fetch failed tries again.

This one rule replaced a timer for each phase in the earlier node.

There is no history to catch up from (D21). The chain reader can read confirmed logs again as often
as it likes. But a node that misses the last useful re-send of a message has no other source for it.

### What it costs

Re-sending is cheap and blunt. Every member sends every message many times over the life of a DKG.
And a node that comes back after 8 hours, or after the work has ended at the sender, gets nothing.

Refusal is the other cost. A full inbox, a full hold and a busy fetch all turn messages away, and
each of those is made good only by a re-send. When many senders are busy at once, an honest message
may have to come more than once before it gets in.

## Who the node connects to

Networks, deployments and releases run side by side, and a node must talk only to its own kind.
Every protocol name that the node uses starts with the same prefix, which contains the network, the
deployment and the protocol version. A node of another network, or of an incompatible release,
shares no topic and no protocol with this one. The name of the deployment is derived from the
address of the Interfold contract alone (D52).

One part of the node decides whom to dial (D46). It dials the peers in its configuration until they
connect, less and less often the longer they stay away, and with some randomness in the timing, so
that nodes that restart together do not all dial at the same instant. A peer that does not identify
itself on this network within 30 seconds is dropped. A peer that takes part in messages has to
subscribe to the topic, and one that stays connected for 30 seconds without subscribing is
disconnected.

Peers that identify on this network also enter a routing table, and its lookups let the members find
each other. That matters more than it seems. A dealer is often the only peer that has the shares
meant for one recipient, so members need direct connections to each other.

Inbound connections are capped for each group of IP addresses, and a guard refuses any dial that
would reach the node itself (D33, D46).

A **bootstrap node** only helps the others find each other. It answers lookups, does not subscribe
to the topic, offers no blobs, and needs no chain and no gas.

## One operator key, five signatures

The network transport has an identity key of its own. Everything else is signed with the operator's
key, in five different ways.

| What is signed     | How                                                      | Who checks it                                                           |
| ------------------ | -------------------------------------------------------- | ----------------------------------------------------------------------- |
| An envelope        | A hash of a domain string, the message and the send time | Every node, once, at its edge                                           |
| A peer proof       | A hash of a domain string and a network identity         | A node that is asked for a blob                                         |
| A proof's payload  | EIP-191, over the payload of the proof                   | Members that admit a contribution, or check who signed an accused proof |
| A fold attestation | EIP-712, in the domain `InterfoldDkgFoldAttestation`     | Members at admission, and the verifier of the fold on chain             |
| A vote             | EIP-712, in the domain `InterfoldSlashing`               | Members when they count votes, and the `SlashingManager`                |

## Read the code

1. [`Envelope::open`]: ten lines, and the reason why a relay cannot forge.
2. [`Node::classify`], then [`E3::classify`]: the diagram above.
3. [`Resend::due`]: the whole rule for sending again.
4. [`behaviour.rs`], whole: 170 lines, and the best summary of the network there is.
5. [`Driver::on_gossip`] and [`Driver::on_asked`]: the edge of the node, in both directions.

## See it run

The playground models the network and does not run this part of the shell. Each gossip message goes
to every peer, with the delays, losses and splits that you choose.

- [A lossy network and a Micro committee](https://theinterfold.github.io/ciphernode/playground/#scenario/lossy-micro):
  a tenth of the messages are lost and a fifth arrive twice, and re-sending makes up for them.
- [The network splits](https://theinterfold.github.io/ciphernode/playground/#scenario/network-split):
  one member keeps running on the far side of a split, and its messages never cross.

In the tests of the machine:

- [`keys_announced_before_the_committee_is_known_are_fetched_once_it_is`]
- [`a_sender_over_its_share_of_the_hold_is_refused`]
- [`a_failed_fetch_lets_the_next_copy_try_again`]
- [`a_message_goes_again_at_doubling_intervals_up_to_five_minutes_for_eight_hours`]

And in tests that start real nodes in one process:

- [`a_broadcast_reaches_every_peer_and_its_blobs_come_on_request`]
- [`a_message_from_an_operator_the_node_does_not_know_is_not_taken`]
- [`a_peer_that_shows_the_proof_of_another_peer_gets_nothing_and_is_dropped`]

---

Previous: [5. The blockchain](05-the-blockchain.md) · [Contents](README.md) · Next:
[7. Operating and testing](07-operating-and-testing.md)

[`Envelope::open`]: ../../crates/protocol/src/wire.rs#L67
[`Node::classify`]: ../../crates/protocol/src/node.rs#L1189
[`E3::classify`]: ../../crates/protocol/src/e3.rs#L567
[`Resend::due`]: ../../crates/protocol/src/resend.rs#L88
[`behaviour.rs`]: ../../crates/ciphernode/p2p/src/behaviour.rs
[`Driver::on_gossip`]: ../../crates/ciphernode/p2p/src/driver.rs#L666
[`Driver::on_asked`]: ../../crates/ciphernode/p2p/src/driver.rs#L807
[`keys_announced_before_the_committee_is_known_are_fetched_once_it_is`]:
  ../../crates/protocol/src/node.rs#L2143
[`a_sender_over_its_share_of_the_hold_is_refused`]: ../../crates/protocol/src/node.rs#L2231
[`a_failed_fetch_lets_the_next_copy_try_again`]: ../../crates/protocol/src/node.rs#L2286
[`a_message_goes_again_at_doubling_intervals_up_to_five_minutes_for_eight_hours`]:
  ../../crates/protocol/src/resend.rs#L117
[`a_broadcast_reaches_every_peer_and_its_blobs_come_on_request`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L294
[`a_message_from_an_operator_the_node_does_not_know_is_not_taken`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L421
[`a_peer_that_shows_the_proof_of_another_peer_gets_nothing_and_is_dropped`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L555
