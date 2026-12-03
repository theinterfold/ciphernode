# 13. The chain adapter

> **Part IV · The shell.** Reading: confirmed logs become facts, in order. Writing: a call is
> finished when the chain says so, never when the node thinks so.

The reader and writer use the same confirmation depth. Each asks for its own **confirmed head**: the
latest height it sees minus that depth. Their observations can be at different blocks.

## Reading

### One poll

[`Reader::poll`] does this:

1. It asks for the head. It reads only up to the confirmed head, because newer blocks can still be
   replaced.
2. It asks for the logs of the contracts it reads, for the next range of blocks. If the provider
   refuses the range as too wide, the reader narrows its window and asks again. It keeps the
   narrower window for the rest of that reader's run ([`Reader::fetch`]).
3. It decodes the logs ([`decode`]).
4. If a log named a randomness provider or a slashing manager the reader did not know, it adds the
   contract and reads the same blocks again, since that contract's logs were filtered out.
5. It completes the facts that need contract state (see below).
6. Only after all the reads succeed does it advance its next-block cursor. A failed poll delivers no
   partial batch.

The reader may deliver a log twice, after a failed poll or a restart. That is fine: the machine
skips every log at or before the last position it applied ([`Node::apply_chain`]).

### Facts that need contract state

Some logs do not carry everything the machine needs. The decoder marks them as a [`PendingRead`],
and the reader fills them in with view calls ([`Reader::read`]):

| Log                                  | Also read from the contracts                                       |
| ------------------------------------ | ------------------------------------------------------------------ |
| `E3Requested`                        | ticket price, committee deadline, seed if there is one, DKG window |
| `SortitionCommitteeFinalized`        | DKG deadline, DKG window                                           |
| `RandomnessFulfilled`                | the seed and the ticket deadline                                   |
| `CommitteeProofPublished`            | compute deadline                                                   |
| `CiphertextOutputReferencePublished` | decryption deadline                                                |

These reads use the confirmed head, so they do not need archival state at the log's block. One
important value changes: accepting randomness moves the committee deadline. A request read after
that can already carry the seed and updated deadline.

### Decoding rules worth knowing

- **A request is several logs of one transaction.** The registry logs the fold-attestation context
  and the owner cap before the Interfold logs `E3Requested`. The decoder pairs them by transaction
  and E3 ([`Decoder`]).
- **A request this release cannot serve is skipped.** If the build does not admit its crypto
  configuration, the decoder emits no request fact and the machine creates no E3 state
  ([`Decoder::requested`]).
- **The roster comes from the key proof.** It is not a log field. The decoder reads the roster's
  committee slots and each member's key commitments from the proof's public inputs
  ([`decode::roster`]).
- **An unreadable recognized log stops the node.** Bad event data or an unknown stage can make a
  fact unsafe to apply ([`DecodeError`]). Unrecognized event topics are simply skipped.
- **Only facts the machine acts on are kept.** Other events stay on the chain for forensic tools.

### Waiting for the next log

Over a WebSocket, the reader asks the chain node to announce new logs of its contracts, and reads
when one is announced. While an announced block still lacks its confirmations it polls at the poll
interval. After a successful poll it waits at most a minute before polling again ([`LONGEST_WAIT`]),
so a missed announcement need not hide a log. Over HTTP it simply polls ([`Reader::wait`]).

## Writing

### From a submission to calls

[`Writer::submit`] turns one `Submit` effect into its contract calls ([`calls`]) and delivers them
in order. Most submissions are one call. Publishing a key is several: `publishCommittee` with the
proof, then one `publishCommitteePublicKey` per chunk of the key's bytes.

### Delivering one call

[`deliver`] repeats [`attempt`] until the chain says the call is finished, with waits that double
from 30 seconds to 10 minutes. One attempt:

1. **Ask the confirmed state.** The call is run, without sending, against the confirmed head. If it
   reverts, the revert is read (next section).
2. **Size the gas at the newest block.** If the newest blocks refuse a call that the confirmed state
   takes, the attempt ends with "not yet" ([`Estimate::NotYet`]): those blocks can still be
   replaced, so the node neither sends nor counts the call as done.
3. **Send, and wait for a confirmed receipt.** A transaction that reverts on chain is not an answer
   either: the next attempt asks the chain again.

This keeps a revert in a replaceable block from ending a delivery. Gas is estimated where the
transaction is about to run.

### The chain says when a call is finished

Each contract function has its own reading of its reverts ([`reverts.rs`]). There are three answers
([`reverts::Verdict`]):

| Answer     | Meaning                                                                 | The delivery               |
| ---------- | ----------------------------------------------------------------------- | -------------------------- |
| `Retry`    | It is too early, or the chain node has not seen that it is time         | waits and tries again      |
| `Applied`  | The chain already has what the call asks for, from this node or another | is done                    |
| `Obsolete` | The chain can no longer take this call                                  | ends, with what follows it |

For example, for `markE3Failed` ([`mark_failed`]): "the failure condition is not met" and "still in
the grace period" are `Retry`, "already failed" is `Applied`, and "already complete" is `Obsolete`.

A revert that the function does not list says nothing of the kind, so the call is tried again for as
long as the node owes it. A paused contract or a lagging chain node passes. The runtime ends the
retries when the machine no longer owes the effect (chapter 11).

A later turn (chapter 11), or an outbox retry after a crash (chapter 4), can finish without sending
if confirmed state already answers the call. Two nodes that check before either transaction lands
can both broadcast. A finished submission is not evidence that this operator's transaction landed:
another node may have done the work, or the call may have become obsolete.

### Key chunks are only logs

A chunk of the public key changes no contract state. It is only a log, so no revert will ever say
"you sent this already". Before each chunk, the node looks for its own copy in the logs since the
block that finalized the committee ([`Wallet::key_chunk`]): a confirmed copy is done, an unconfirmed
one waits, and a missing one goes out. If the log lookup fails, [`attempt`] also proceeds to
estimate and send. This favors delivering a complete key over avoiding a duplicate chunk.

Chunks also go out when another aggregator's `publishCommittee` landed first. Readers of the key
keep any complete copy whose commitment matches the chain's, so a second copy costs only gas.

## The operator's account

[`Wallet`] is the operator's account. Calls run at the same time; only choosing a nonce and
broadcasting take turns ([`Wallet::send`]).

- **It remembers what it sent.** Every unmined transaction is kept by nonce in a file, written
  before the broadcast ([`Unmined`]). A restart still knows them.
- **A call sent again replaces its own transaction.** It reuses the nonce with higher fees
  ([`replacement`]), so it never queues behind an earlier copy of itself that is stuck on low fees.
- **A new call never takes a kept nonce**, whatever the chain node's pending count says.
- **It frees abandoned nonces.** A transaction whose call nobody sends any more, because the runtime
  stopped the effect, could sit on low fees for ever, and every later transaction of the account
  would wait behind it. A call counts as driven while a delivery runs, its waits included
  ([`Wallet::drive`]). Once a minute the wallet looks, and a nonce it finds undriven twice in a row
  is replaced by an empty transaction to the account itself ([`Wallet::free_abandoned`]).

## Connections and trust

One type opens every connection ([`Endpoint`]). Reading uses the URL's own transport, and a
WebSocket reconnects for the life of the node. Sending always uses HTTP to the same chain node,
because a receipt wait over a WebSocket would leave a new-block subscription open for good.

The node believes its RPC endpoint: its logs, its receipts, and the reverts that end a call's
retries. A dishonest endpoint can make the node miss anything, or take part in anything. Checking
each answer against a second, independent endpoint is the known design for a node that should not
trust its RPC, and it is not built.

## The seams

Two traits separate the logic from alloy: [`Rpc`] is what the reader needs from a chain node, and
[`Account`] is what the writer needs from the operator's account. The real implementations are
[`ChainNode`] and [`Wallet`]. The tests implement both traits in memory, so the reader's and the
writer's rules are tested without a chain.

## Why it is this way

- The reader waits for announcements; the wallet sends over HTTP (D30). One builder for connections,
  and a provider's limit is learned once (D40).
- The reader keeps the facts the machine acts on (D37).
- The chain says when a call is finished (D39). Writer retries do not jitter (D34).
- Whether a call goes out follows the reader; its gas follows where it will run (D57).
- A losing key's chunks still go out (D35). A call that only writes a log is finished when its log
  says so (D58).
- The account frees a nonce that no call drives (D60).
- The operator's RPC is inside the node's trust boundary (D53).

## Read the code

1. [`Reader::poll`]: the six points above.
2. [`Decoder`]: follow the event matches for Interfold, the ciphernode registry and the bonding
   registry.
3. [`attempt`] and [`read_revert`]: one try at one call.
4. [`reverts.rs`], whole: 180 lines that hold everything the node knows about the contracts' errors.
5. [`Wallet::send`]: the nonce rules, with a comment for each.

## See it run

- [`a_poll_reads_the_blocks_the_head_has_confirmed`]
- [`a_range_the_provider_rejects_is_learned_for_good`]
- [`a_request_is_read_with_the_parts_its_transaction_logged_first`]
- [`an_unknown_stage_stops_ingestion`]
- [`a_call_waits_out_the_errors_of_a_chain_node_that_is_behind`]
- [`a_call_goes_on_through_a_revert_it_cannot_place`]
- [`the_chunks_the_chain_has_are_not_sent_again`] and
  [`chunks_still_go_out_when_the_chain_s_logs_cannot_be_read`]
- [`a_call_the_newest_blocks_refuse_waits_for_them_to_be_confirmed`]
- Against a real `anvil`: [`an_abandoned_transaction_does_not_hold_up_later_ones`] and
  [`a_new_call_after_a_restart_does_not_take_a_kept_nonce`].

---

Previous: [12. The runtime](12-runtime.md) · [Contents](README.md) · Next:
[14. The network adapter](14-network.md)

[`Reader::poll`]: ../../crates/ciphernode/chain/src/reader.rs#L228
[`Reader::fetch`]: ../../crates/ciphernode/chain/src/reader.rs#L275
[`Reader::wait`]: ../../crates/ciphernode/chain/src/reader.rs#L306
[`Reader::read`]: ../../crates/ciphernode/chain/src/reader.rs#L380
[`Rpc`]: ../../crates/ciphernode/chain/src/reader.rs#L54
[`LONGEST_WAIT`]: ../../crates/ciphernode/chain/src/reader.rs#L26
[`PendingRead`]: ../../crates/ciphernode/chain/src/decode.rs#L69
[`DecodeError`]: ../../crates/ciphernode/chain/src/decode.rs#L119
[`decode`]: ../../crates/ciphernode/chain/src/decode.rs#L140
[`Decoder`]: ../../crates/ciphernode/chain/src/decode.rs#L152
[`Decoder::requested`]: ../../crates/ciphernode/chain/src/decode.rs#L383
[`decode::roster`]: ../../crates/ciphernode/chain/src/decode.rs#L438
[`Account`]: ../../crates/ciphernode/chain/src/writer.rs#L120
[`Estimate::NotYet`]: ../../crates/ciphernode/chain/src/writer.rs#L96
[`Writer::submit`]: ../../crates/ciphernode/chain/src/writer.rs#L177
[`deliver`]: ../../crates/ciphernode/chain/src/writer.rs#L226
[`attempt`]: ../../crates/ciphernode/chain/src/writer.rs#L243
[`read_revert`]: ../../crates/ciphernode/chain/src/writer.rs#L286
[`calls`]: ../../crates/ciphernode/chain/src/writer.rs#L310
[`reverts.rs`]: ../../crates/ciphernode/chain/src/writer/reverts.rs
[`reverts::Verdict`]: ../../crates/ciphernode/chain/src/writer/reverts.rs#L23
[`mark_failed`]: ../../crates/ciphernode/chain/src/writer/reverts.rs#L126
[`Wallet`]: ../../crates/ciphernode/chain/src/wallet.rs#L39
[`Unmined`]: ../../crates/ciphernode/chain/src/wallet.rs#L78
[`replacement`]: ../../crates/ciphernode/chain/src/wallet.rs#L168
[`Wallet::key_chunk`]: ../../crates/ciphernode/chain/src/wallet.rs#L358
[`Wallet::send`]: ../../crates/ciphernode/chain/src/wallet.rs#L395
[`Wallet::drive`]: ../../crates/ciphernode/chain/src/wallet.rs#L485
[`Wallet::free_abandoned`]: ../../crates/ciphernode/chain/src/wallet.rs#L493
[`Endpoint`]: ../../crates/ciphernode/chain/src/link.rs#L45
[`ChainNode`]: ../../crates/ciphernode/chain/src/rpc.rs#L27
[`Node::apply_chain`]: ../../crates/protocol/src/node.rs#L867
[`a_poll_reads_the_blocks_the_head_has_confirmed`]:
  ../../crates/ciphernode/chain/src/reader/tests.rs#L286
[`a_range_the_provider_rejects_is_learned_for_good`]:
  ../../crates/ciphernode/chain/src/reader/tests.rs#L408
[`a_request_is_read_with_the_parts_its_transaction_logged_first`]:
  ../../crates/ciphernode/chain/src/decode/tests.rs#L46
[`an_unknown_stage_stops_ingestion`]: ../../crates/ciphernode/chain/src/decode/tests.rs#L145
[`a_call_waits_out_the_errors_of_a_chain_node_that_is_behind`]:
  ../../crates/ciphernode/chain/src/writer/tests.rs#L202
[`a_call_goes_on_through_a_revert_it_cannot_place`]:
  ../../crates/ciphernode/chain/src/writer/tests.rs#L262
[`the_chunks_the_chain_has_are_not_sent_again`]:
  ../../crates/ciphernode/chain/src/writer/tests.rs#L298
[`chunks_still_go_out_when_the_chain_s_logs_cannot_be_read`]:
  ../../crates/ciphernode/chain/src/writer/tests.rs#L337
[`a_call_the_newest_blocks_refuse_waits_for_them_to_be_confirmed`]:
  ../../crates/ciphernode/chain/src/writer/tests.rs#L352
[`an_abandoned_transaction_does_not_hold_up_later_ones`]:
  ../../crates/ciphernode/chain/src/wallet/anvil_tests.rs#L32
[`a_new_call_after_a_restart_does_not_take_a_kept_nonce`]:
  ../../crates/ciphernode/chain/src/wallet/anvil_tests.rs#L125
