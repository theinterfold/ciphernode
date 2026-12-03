# 14. The network adapter

> **Part IV · The shell.** A libp2p node that gossips small signed envelopes and serves blobs on
> request, to committee members only. The inbox, fetches and serving each have their own limits.

## What the node sees of it

The node knows the network through one trait, [`Network`]: publish an envelope, fetch a message's
blobs, and be told who to deal with ([`Admission`]). Inbound messages arrive in an [`Inbox`]. The
real implementation is [`P2p`].

## Names keep networks apart

Every protocol name starts with the same prefix ([`Protocols::new`]):

```text
interfold/<network ID>/<deployment>/protocol/<protocol version>/…
```

The gossip topic, Identify, Kademlia and the blob protocol all carry it. So a node of another
network, another deployment or an incompatible release shares no topic and no protocol with this
one. When such a peer identifies itself, it is refused and not dialed again for a while
([`Protocols::standing`]).

The deployment is derived from the Interfold contract's address alone ([`deployment`]). The chain ID
is not part of it, because it is optional in a node's configuration, and two nodes of one deployment
must never disagree on the name.

## The parts

[`behaviour.rs`] assembles the libp2p behaviours and sets their protocol limits.

| Part                    | What the node uses it for                                                       |
| ----------------------- | ------------------------------------------------------------------------------- |
| gossipsub               | Spreads envelopes on the network's one topic. No other topic can be subscribed  |
| request-response (CBOR) | Blob requests: an E3, a hash and the requester's proof in; bytes or nothing out |
| Identify                | Shows which network and protocols a peer speaks                                 |
| Kademlia                | Finds peers. It stores no records: blobs travel by request                      |
| [`PeerBook`]            | Decides who is dialed and who stays connected                                   |
| [`InboundIpLimits`]     | Caps inbound connections per remote address group                               |
| [`DialGuard`]           | Wraps the QUIC transport and refuses dials that would reach this node itself    |

One task owns the swarm ([`Driver::run`]). The rest of the node sends it commands through a bounded
channel and never blocks on it: when the channel is full the caller is told the network is busy
([`P2p::send`]). Disk reads and writes run off that task.

## A message comes in

[`Driver::on_gossip`] judges each gossip message in four steps:

1. **Decode** the envelope, with allocations bounded by its length.
2. **Fresh?** It was sent at most 10 minutes before this node's clock and at most 2 minutes after it
   ([`fresh`]). Every re-send is a new signed copy, so an older copy is a replay.
3. **Open** it: the operator's signature covers the message and send time, and every blob reference
   declares a nonzero length.
4. **A known sender?** The operator is one that a registry's logs named ([`Admission`]).

Gossipsub then gets one of three answers:

| The envelope…                                                     | Answer   | Effect                                          |
| ----------------------------------------------------------------- | -------- | ----------------------------------------------- |
| opens, is fresh, and its sender is known                          | `Accept` | It is passed on to other peers                  |
| opens, but is outside the time window or from an unknown operator | `Ignore` | It is not passed on, and the peer is not blamed |
| does not open                                                     | `Reject` | The peer that passed it on loses score          |

The middle row is deliberate. A node whose chain reader is ahead may already know an operator that
this node does not, and a clock may be off. Neither is the forwarding peer's fault.

If the message is accepted and is for this node, the driver records the publisher and forwarding
peer as possible blob sources, excluding known bootstrap peers, and tries to put it in the inbox.

Who carried a message never matters, only who signed it. A bootstrap node's copy is taken like any
other. If the first copy of a message were refused because of its carrier, gossipsub's duplicate
filter would then drop the honest copies behind it.

## The inbox

The [`Inbox`] sits between the swarm's task and the node's loop. It holds 64 MiB in all, and at most
128 messages and 8 MiB per sender, counted by envelope size. A new copy that would exceed either a
sender's share or the global cap is refused ([`InboxWriter::push`]); a later re-send can try again.
The node reads one message per sender in rotation.

## Fetching blobs

When the machine asks for a message's blobs, the driver looks at which of them the store lacks and
hands those to the [`Fetcher`]:

- It asks the peers that sent the message, the publisher first.
- At most 8 reads run at once, at most 2 with one peer, and at most 256 MiB are on their way.
- The next read goes to the message of the sender with the fewest reads running
  ([`Fetcher::next_fetch_to_read`]), so one member's large message cannot starve another's.
- Bytes are kept only if they hash to the reference and have its length ([`Driver::store`]).
  Otherwise the next peer is asked.
- A fetch that waits too long ends. A later copy of the same announcement can start a new one.

## Serving blobs

A blob goes only to a member of its E3's committee. But a libp2p peer ID costs nothing to make, and
the chain names none. So each node signs its own peer ID once with its operator key (a
[`PeerProof`]), and shows that proof in every blob request ([`BlobRequest`]). The proof travels in
the request, not in a handshake, because a fetch can be the first thing on a new connection.

[`Driver::on_asked`] answers with bytes only when both hold:

- the operator the proof names is on the committee of the blob's E3, as the machine last told the
  network ([`Driver::may_read`]),
- the proof names the peer on this connection.

A peer that shows a member's name without a valid proof is disconnected and refused for a while.

[`Serving`] allows eight active responses across the node. Each member can have two requests
outstanding, but only one being read or sent. When a place frees up, the first queued request from a
member with no active response goes next. Its membership is checked again when the disk read starts.

## Who the node connects to

- **Configured peers** are dialed until they connect, less often the longer they stay away, and with
  jitter so that nodes restarted together do not dial together ([`PeerBook`]).
- **A peer must identify** on this network within 30 seconds, or it is dropped.
- **A peer must subscribe** to the topic. One that stays connected for 30 seconds without it is
  disconnected, and dialed less and less often. Bootstrap nodes are the exception.
- **Kademlia finds the rest.** Peers that identify on this network can enter the routing table.
  Lookups help members reach the publisher, often the only peer with a recipient's encrypted shares.
- **Inbound connections are capped** per IPv4 address or IPv6 /56 prefix ([`InboundIpLimits`]). A
  per-peer limit alone would be useless, since peer IDs are free.

## Bootstrap nodes

A bootstrap node only helps the others find each other ([`P2p::bootstrap`]). It answers Kademlia
lookups, does not subscribe to the topic, offers no blobs, and needs no chain and no gas. Peers see
from its Identify that it offers no blob protocol and treat it accordingly.

## Why it is this way

- Blobs travel from their publisher, not through DHT records (D22).
- The network keeps the earlier node's admission limits; delivery is best effort with re-sends
  (D33).
- Fetching is fair and bounded (D45). One owner decides who to dial (D46).
- Who carried a message does not matter; who signed it does (D51).
- The deployment's name is the Interfold address alone (D52).
- A blob goes only to its E3's committee, in the order asked (D55).

## Read the code

1. [`behaviour.rs`], whole: 170 lines, and the best summary of the network there is.
2. [`Driver::on_gossip`]: the four steps and the three answers.
3. [`Driver::on_asked`], then [`Serving::next_turn`].
4. The module comment of [`peers.rs`]: the dialing rules in a few bullets.

## See it run

These tests start real nodes in one process, connected over loopback QUIC.

- [`a_broadcast_reaches_every_peer_and_its_blobs_come_on_request`]
- [`an_envelope_its_sender_did_not_sign_is_dropped`]
- [`an_old_or_future_copy_is_not_delivered`]
- [`a_message_from_an_operator_the_node_does_not_know_is_not_taken`]
- [`a_blob_goes_only_to_a_member_of_its_committee`]
- [`a_peer_that_shows_the_proof_of_another_peer_gets_nothing_and_is_dropped`]
- [`a_blob_with_other_bytes_is_never_stored`]
- [`nodes_that_know_only_a_bootstrap_node_find_each_other`]

The queues have unit tests of their own: [`a_sender_over_its_share_is_refused_and_others_are_not`],
[`the_sender_with_the_fewest_reads_running_goes_next`] and
[`members_that_stop_reading_cannot_take_every_place`].

---

Previous: [13. The chain adapter](13-chain.md) · [Contents](README.md) · Next:
[15. The jobs](15-jobs.md)

[`Network`]: ../../crates/ciphernode/p2p/src/lib.rs#L31
[`Protocols::new`]: ../../crates/ciphernode/p2p/src/protocols.rs#L30
[`Protocols::standing`]: ../../crates/ciphernode/p2p/src/protocols.rs#L45
[`behaviour.rs`]: ../../crates/ciphernode/p2p/src/behaviour.rs
[`peers.rs`]: ../../crates/ciphernode/p2p/src/peers.rs
[`P2p`]: ../../crates/ciphernode/p2p/src/driver.rs#L118
[`P2p::bootstrap`]: ../../crates/ciphernode/p2p/src/driver.rs#L150
[`P2p::send`]: ../../crates/ciphernode/p2p/src/driver.rs#L240
[`Driver::run`]: ../../crates/ciphernode/p2p/src/driver.rs#L401
[`Driver::on_gossip`]: ../../crates/ciphernode/p2p/src/driver.rs#L635
[`Driver::on_asked`]: ../../crates/ciphernode/p2p/src/driver.rs#L776
[`Driver::may_read`]: ../../crates/ciphernode/p2p/src/driver.rs#L813
[`Driver::store`]: ../../crates/ciphernode/p2p/src/driver.rs#L870
[`fresh`]: ../../crates/ciphernode/p2p/src/driver.rs#L959
[`Inbox`]: ../../crates/ciphernode/p2p/src/inbox.rs#L57
[`InboxWriter::push`]: ../../crates/ciphernode/p2p/src/inbox.rs#L72
[`Fetcher`]: ../../crates/ciphernode/p2p/src/fetcher.rs#L74
[`Fetcher::next_fetch_to_read`]: ../../crates/ciphernode/p2p/src/fetcher.rs#L181
[`BlobRequest`]: ../../crates/ciphernode/p2p/src/serving.rs#L30
[`Serving`]: ../../crates/ciphernode/p2p/src/serving.rs#L43
[`Serving::next_turn`]: ../../crates/ciphernode/p2p/src/serving.rs#L75
[`PeerBook`]: ../../crates/ciphernode/p2p/src/peers.rs#L83
[`DialGuard`]: ../../crates/ciphernode/p2p/src/transport.rs#L86
[`InboundIpLimits`]: ../../crates/ciphernode/p2p/src/inbound_ip_limits.rs#L97
[`deployment`]: ../../crates/ciphernode/node/src/launch.rs#L266
[`PeerProof`]: ../../crates/protocol/src/wire.rs#L25
[`Admission`]: ../../crates/protocol/src/node.rs#L741
[`a_broadcast_reaches_every_peer_and_its_blobs_come_on_request`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L280
[`an_envelope_its_sender_did_not_sign_is_dropped`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L328
[`an_old_or_future_copy_is_not_delivered`]: ../../crates/ciphernode/p2p/src/driver/tests.rs#L350
[`a_message_from_an_operator_the_node_does_not_know_is_not_taken`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L402
[`a_blob_goes_only_to_a_member_of_its_committee`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L514
[`a_peer_that_shows_the_proof_of_another_peer_gets_nothing_and_is_dropped`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L534
[`a_blob_with_other_bytes_is_never_stored`]: ../../crates/ciphernode/p2p/src/driver/tests.rs#L467
[`nodes_that_know_only_a_bootstrap_node_find_each_other`]:
  ../../crates/ciphernode/p2p/src/driver/tests.rs#L390
[`a_sender_over_its_share_is_refused_and_others_are_not`]:
  ../../crates/ciphernode/p2p/src/inbox.rs#L189
[`the_sender_with_the_fewest_reads_running_goes_next`]:
  ../../crates/ciphernode/p2p/src/fetcher.rs#L356
[`members_that_stop_reading_cannot_take_every_place`]:
  ../../crates/ciphernode/p2p/src/serving.rs#L159
