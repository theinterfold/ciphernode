# 9. Decryption

> **Part III · The life of an E3.** Decryption takes everything it trusts from the chain: the
> committee, roster, key commitment and ciphertext hash. A member can use its local sealed key only
> if it was made for that published roster.

## Authority comes from the chain

The key is published by one aggregator, with one roster. A node's own DKG may have seen things
differently: it may have failed locally, or accepted another roster. So decryption does not ask the
DKG what the roster is. It reads it from the chain.

The [`ChainFact::KeyPublished`] fact carries the committee in the registry's order, the key's
commitment, and two things that the chain decoder reads out of the key proof's public inputs
([`decode::roster`]): the roster, and each roster member's [`KeyAnchor`] (chapter 8, step 7).

[`E3::key_published`] builds the [`Decryption`] from that fact. Its [`Handover`] combines the
published roster, expulsions recorded by the DKG and convictions recorded by the accusation machine.
The local sealed key is included **only if** this node summed it over the same roster the chain
names. A node with a key for another roster sends no share. It can still check shares and aggregate.

## The steps

```text
 chain: CiphertextReady (hash, locator, deadline)
   │   every member: compute the decryption domain, emit Fetch
   ▼
 Fetched                                 the bytes hashed to what the chain named
   │   a roster member with a key: Run(MakeShares) ─▶ Sign(C6) ─▶ Gossip(DecryptionShares)
   ▼
 ciphertext and T + 1 non-expelled roster members' shares are here   the aggregator's budget starts
   │   the aggregator: Run(CheckShares) for every share that is here
   ▼
 T + 1 shares are valid
   │   the aggregator: Run(AggregatePlaintext) with exactly those ─▶ Submit(PublishPlaintext)
   ▼
 chain: StageChanged(Complete)
```

### The ciphertext is fetched, not read from a log

The chain logs only the ciphertext's hash and where an availability layer holds its bytes. The
machine sees that as a [`DataRef`]: a hash and a locator it does not read. It emits a `Fetch`
effect, the runtime gets the bytes from the availability reader, checks them against the hash,
stores them as a blob and answers `Fetched` ([`Effects::fetch`]).

Two things follow. A slow availability layer delays only this E3, and the outbox repeats the fetch
after a restart. And another availability layer needs a new reader and its configuration, not a
change to the machine: only the layer's own reader decodes the locator.

### The decryption domain

Every C6 proof, and the final proof, bind one value ([`decryption_domain`]):

```text
domain = keccak256(abi.encode(chainId, interfold, e3Id, committeeHash, ciphertextHash, keyCommitment))
```

The contract recomputes it when it verifies the plaintext, so the Rust encoding must match
Solidity's byte for byte. A share made for one E3, one ciphertext or one key is useless for any
other.

### Shares

A roster member with its sealed key makes one share and one C6 proof **per ciphertext** in the
fetched payload, then sends them in one message ([`Decryption::ciphertext_fetched`]). The node
admits the first such message from each non-expelled roster peer and checks the signatures on every
C6 ([`Decryption::admits`]).

Even committee members outside the roster keep these messages. That lets them take over as
aggregator without a decryption key of their own.

### The plaintext

The aggregator is chosen by the same failover rule as in the DKG (chapter 8), with a budget of 10
minutes. The clock starts only when this node has **both** the fetched ciphertext and shares from at
least T + 1 non-expelled roster members ([`Decryption::advance`]). Shares that arrive before the
ciphertext wait for it.

It checks every share that is here. With circuit proofs, each C6 must verify and bind the share,
ciphertext, domain and the sending member's on-chain key commitments ([`c6_binds`]). A proof copied
from another member names the wrong key.

When T + 1 members' shares are valid, the aggregator takes the first T + 1 in committee order among
those already verified. The [`plaintext`] job combines their shares and returns the plaintext and
proof for the **first ciphertext** in the payload. The protocol asks the chain writer to publish
them. A share that fails is left out; if too few roster members remain to reach T + 1, decryption
fails here ([`DecryptionFailure`]).

### The end

The contract verifies the plaintext's proof and moves the E3 to `Complete`. The node reads that as a
chain fact and lets the E3 go unless it still needs it for accusation work ([`E3::complete`],
chapter 11).

## Why it is this way

- Decryption takes its authority from the chain (D18). Only roster members' shares are admitted
  (D15).
- A ciphertext is fetched, not read from the log (D23). The machine reads no availability layer's
  coordinates (D62).
- A check binds what it received to the proof: the share, the ciphertext, the domain and the
  member's key commitments (D27).

## Read the code

1. [`E3::key_published`]: the handover from the DKG, and the test for "the same roster".
2. [`decryption_domain`] and [`committee_hash`], with the tests below them that pin the bytes.
3. [`Decryption::advance`]: the aggregator, from the first share to the submission.
4. [`decode::roster`]: how the roster and the anchors come out of the key proof's public inputs.

## See it run

- [`a_roster_member_decrypts_with_its_sealed_key_under_the_contract_s_domain`]
- [`decryption_gets_this_node_s_key_only_for_the_roster_it_summed`]
- [`each_member_s_shares_are_checked_against_its_own_key_commitments`]
- [`the_aggregator_combines_exactly_t_plus_one_valid_shares`]
- [`a_failed_share_waits_for_a_backup`]
- In the simulator, with real threshold BFV and placeholder proofs:
  [`with_real_threshold_bfv_the_committee_decrypts_the_requester_s_message`]. A requester encrypts a
  message under the committee's key, and the committee must publish that same message.

---

Previous: [8. The DKG](08-dkg.md) · [Contents](README.md) · Next:
[10. Accusations](10-accusations.md)

[`ChainFact::KeyPublished`]: ../../crates/protocol/src/node.rs#L160
[`DataRef`]: ../../crates/protocol/src/node.rs#L242
[`KeyAnchor`]: ../../crates/protocol/src/dkg/mod.rs#L70
[`E3::key_published`]: ../../crates/protocol/src/e3.rs#L391
[`E3::complete`]: ../../crates/protocol/src/e3.rs#L287
[`Decryption`]: ../../crates/protocol/src/decryption/mod.rs#L172
[`Handover`]: ../../crates/protocol/src/decryption/mod.rs#L123
[`DecryptionFailure`]: ../../crates/protocol/src/decryption/mod.rs#L114
[`Decryption::ciphertext_fetched`]: ../../crates/protocol/src/decryption/mod.rs#L262
[`Decryption::admits`]: ../../crates/protocol/src/decryption/mod.rs#L300
[`Decryption::advance`]: ../../crates/protocol/src/decryption/mod.rs#L442
[`plaintext`]: ../../crates/ciphernode/jobs/src/decryption.rs#L290
[`committee_hash`]: ../../crates/protocol/src/decryption/domain.rs#L13
[`decryption_domain`]: ../../crates/protocol/src/decryption/domain.rs#L25
[`decode::roster`]: ../../crates/ciphernode/chain/src/decode.rs#L438
[`Effects::fetch`]: ../../crates/ciphernode/node/src/effects.rs#L405
[`c6_binds`]: ../../crates/ciphernode/jobs/src/decryption.rs#L247
[`a_roster_member_decrypts_with_its_sealed_key_under_the_contract_s_domain`]:
  ../../crates/protocol/src/decryption/tests.rs#L158
[`each_member_s_shares_are_checked_against_its_own_key_commitments`]:
  ../../crates/protocol/src/decryption/tests.rs#L237
[`the_aggregator_combines_exactly_t_plus_one_valid_shares`]:
  ../../crates/protocol/src/decryption/tests.rs#L264
[`a_failed_share_waits_for_a_backup`]: ../../crates/protocol/src/decryption/tests.rs#L283
[`decryption_gets_this_node_s_key_only_for_the_roster_it_summed`]:
  ../../crates/protocol/src/dkg/tests/aggregation.rs#L312
[`with_real_threshold_bfv_the_committee_decrypts_the_requester_s_message`]:
  ../../crates/testing/sim/src/tests/decryption.rs#L79
