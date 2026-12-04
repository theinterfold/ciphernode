# 8. The DKG

> **Part III · The life of an E3.** Eight steps take a committee from its individual keys to one
> published key. Which steps a member performs depends on whether it joins the roster or acts as
> aggregator. The chain's deadline bounds the DKG.

## The shape

A [`Dkg`] is one member's DKG for one E3. The `CommitteeFinalized` fact creates it ([`Dkg::start`]).
It is over when the chain publishes the key, or when it fails at this node.

Two things make the code easy to follow once you know them:

- **Party IDs.** The committee is sorted by address, and a member's index in it is its party ID. The
  DKG uses this order for roster slots and aggregator selection.
- **Own progress and peers' inputs are kept apart.** The node's own progress is one enum, [`Phase`].
  What peers sent is kept in separate collections (keys, shares, Ready reports, rosters, C4 proofs,
  keyshares and folds), because a peer's message arrives whatever this node has reached.

## The clock

The request froze a DKG window. Finalization tells the node the chain's DKG deadline. The clock
starts at `deadline − window`, regardless of when this node reads the finalization:

```text
 0%                  10%                                      75%                  100%
  │───────────────────│────────────────────────────────────────│────────────────────│
 window start     key cutoff                             share checkpoint      DKG deadline
```

- **Key cutoff** ([`DkgTiming::key_cutoff`]): a key that is not valid by then does not count.
- **Share checkpoint** ([`DkgTiming::share_checkpoint`]): from then on a Ready report no longer
  waits for missing dealers.

These are cutoffs, not start signals. With all inputs present, key collection can close and the
roster can form well before either cutoff, as in [Appendix E](appendix-e-one-e3.md).

## The eight steps

| #   | Step           | Who            | Sends                                | Code                  |
| --- | -------------- | -------------- | ------------------------------------ | --------------------- |
| 1   | Encryption key | every member   | `EncryptionKey` (C0)                 | [`keys.rs`]           |
| 2   | Shares         | every member   | `Shares`, one per recipient (C2, C3) | [`shares.rs`]         |
| 3   | Ready          | every member   | `Ready`                              | [`shares.rs`]         |
| 4   | Roster         | the aggregator | `Roster`                             | [`roster.rs`]         |
| 5   | Decryption key | roster members | `DecryptionKey` (C4)                 | [`decryption_key.rs`] |
| 6   | Keyshare       | roster members | `Keyshare` (C1)                      | [`decryption_key.rs`] |
| 7   | Node fold      | roster members | `NodeFold`                           | [`fold.rs`]           |
| 8   | Committee key  | the aggregator | a transaction, not a message         | [`aggregation.rs`]    |

### 1. Encryption key

Each member makes a BFV key pair that the others will encrypt its shares to, with a C0 proof. It
keeps the first signed key of every other member and has a job check each one.

Key collection closes as soon as the key of every member the chain has not expelled is valid
([`Dkg::close_keys_if_all_in`]). At the key cutoff it closes anyway, if at least H keys are valid,
this node's own among them. With fewer, the DKG fails here ([`Dkg::close_keys_at_cutoff`]).

### 2. Shares

Now the member is a **dealer**. One job ([`Dkg::start_shares`]) makes its public-key share, splits
its secret key and its smudging noise into Shamir shares, and encrypts each member's shares to that
member's C0 key. It proves C1, C2a and C2b once, and C3 for every other member and share row.

A member that has no valid key here, or has been expelled, gets no shares. Its slot is still proved,
encrypted under the dealer's own key, because the node fold of step 7 needs C3 proofs for every
other member's slot. Of those C3 proofs, the dealer signs only the ones for shares it sends. It also
signs C1, C2a and C2b.

All signatures of this step come from one `Sign` request ([`DkgSignature::DealerProofs`]), and the
shares go out as one `Shares` message per recipient ([`Dkg::shares_signed`]).

On the receiving side, the node keeps each dealer's first signed shares and runs one check per
dealer: decrypt the shares with its own C0 secret key, and check them against the dealer's C2 and C3
proofs.

### 3. Ready

A **Ready report** names the dealers whose shares this node verified, itself included. Each entry is
a [`Dealer`]: the member and a hash of its contribution. The hash covers the dealer's public-key
share and the public inputs of its C2 proofs, not the proof bytes, which are randomized.

The node sends its report once it names at least H dealers and there is nothing left to wait for
([`Dkg::send_ready_if_due`]): every non-expelled dealer's shares have a verdict, the share
checkpoint has passed, or the node has already reached the point where it waits only for dealers
whose keys it did not validate. Those dealers got no shares from this node, so they cannot share a
roster with it.

**Ready reports only grow.** While still collecting shares, a node sends a larger report when a
later check adds a dealer. A member's new report must contain its old one, or it is refused
([`Dkg::admits_ready`]).

### 4. The roster

Every member that makes a decryption key must sum shares from the **same** H dealers, or the keys
will not fit together. The roster is that set. The members do not vote on it. One member proposes,
and each other member checks the proposal against what it has seen:

- The **aggregator** is the first member in committee order that can still act (see "Failover"
  below). It proposes the first H dealers, in committee order, whose Ready reports all name each
  other's contributions ([`Dkg::select_ready_roster`]).
- A held roster is **usable** ([`Dkg::is_usable`]) when neither the proposer nor any dealer in it is
  expelled, the member's own Ready report contains it, the proposer's report contains it, and so
  does every report the member holds from a dealer in it.
- It accepts the usable roster of the lowest proposer that is not later than the current aggregator
  ([`Dkg::accept_best_roster`]).

Accepting a roster fixes it for this node, and starts step 5 in the same step of the machine.

This is not Byzantine agreement, and it does not have to be. The chain verifies one key proof for
one roster, and decryption takes the roster from that proof (chapter 9).

### 5. Decryption key

A roster member sums the roster dealers' shares for it, its own included, into its **decryption
key**: its share of the committee's secret key. The key is sealed. The C4 proofs show that the sum
uses exactly the shares the roster's C2 proofs committed to ([`Dkg::start_decryption_key`]).

A member outside the roster makes no key. It still checks every roster member's C4 proofs, so that
an accusation against a roster member can reach its quorum.

### 6. Keyshare

A roster member sends its keyshare, the public-key share from step 2 with its C1 proof, once it has
a verdict on every other roster member's C4 ([`Dkg::send_keyshare_if_due`]). If T or fewer roster
members have a valid decryption key, the key could never decrypt anything, and the DKG fails here
instead.

### 7. Node fold

In parallel, a roster member folds all its own proofs, C0 to C4, into one recursive proof
([`Dkg::start_fold`]). The fold's public inputs commit to the member's decryption key. These two
commitments are the member's **anchors**: decryption will check the member's shares against them
(chapter 9). The member signs an attestation of the anchors for its party ID ([`FoldAttestation`]),
and sends both as `NodeFold`.

### 8. The committee key

Every member keeps the roster's keyshares and folds, so any member can be the key aggregator. The
aggregator ([`Dkg::advance_aggregation`]):

1. checks every roster keyshare's C1 proof,
2. folds the roster's node folds into one proof, one member at a time in roster order, as the folds
   arrive,
3. sums the public-key shares into the committee key, proves C5, and combines it with the fold.

The result is a `Submit(PublishCommittee)` effect ([`Dkg::key_aggregated`]) with the key, its
commitment, the proof and every roster member's attestation. Chapter 13 follows it to the chain.

When the chain logs the key, the `KeyPublished` fact ends the DKG and starts decryption
([`E3::key_published`]).

## Failover

Steps 4 and 8, and the plaintext of chapter 9, each need one member to act. [`Failover`] answers
"who" for all three:

- The aggregator is the first member in committee order that the chain has not expelled, that H
  members have not convicted (chapter 10), and that has not let its budget run out in this phase.
- A budget starts from local inputs: 10 minutes once this node can derive or holds a usable roster
  ([`ROSTER_BUDGET`]); 40 minutes once every roster keyshare is here, even if some folds are still
  missing ([`PUBLIC_KEY_BUDGET`]); 10 minutes once the ciphertext and T + 1 eligible roster members'
  decryption shares are here.
- When the budget runs out, the next member is the aggregator, with a fresh budget. The last member
  left stays.

Each node runs this rule on its own inputs, so nodes can disagree for a while about who the
aggregator is. That is safe: an aggregator that has started finishes even if another takes over, and
the chain takes one key.

## When a DKG stops here

| [`DkgFailure`]              | Cause                                                                          |
| --------------------------- | ------------------------------------------------------------------------------ |
| `StartedAfterKeyCutoff`     | This node read the finalized committee at or after the key cutoff              |
| `TooFewKeys`                | At cutoff, fewer than H live keys are valid, or this node has not sent its own |
| `Expelled`                  | The chain expelled this node                                                   |
| `RosterMemberExpelled`      | The chain expelled a roster member before the key was published                |
| `TooFewValidDecryptionKeys` | T or fewer roster members have a valid decryption key                          |
| `DeadlinePassed`            | The DKG deadline passed                                                        |

A failure here is local. The node writes a note that says why and which members it waited for
([`Noted::DkgFailed`]), and stops its DKG work. It does not fail the E3: the chain does that, at its
own deadline (chapter 11). And another member's key can still land. That is why the node keeps its
sealed decryption key even after a local failure.

## Expelled and convicted

Two different things remove a member, and the code keeps them apart:

- **Expelled** is a chain fact. Every node will read it, so every rule may use it ([`Dkg::expel`]):
  the DKG stops waiting for the member, and no roster may hold it.
- **Convicted** is this node's own count of H votes against a member (chapter 10). Nodes reach that
  count at different times. So it only moves work away from the member ([`Dkg::convict`]): the
  member is no aggregator, and this node proposes no roster with it. A roster that a node _receives_
  must still pass the Ready-report checks. Only chain expulsion, not local conviction, disqualifies
  a member on those grounds; nodes that have counted different votes can still accept the same
  roster.

## Why it is this way

- Ready reports only grow (D12). One verification job per dealer (D13). Signatures are requested in
  batches (D14).
- Only roster members make a decryption key and send a keyshare (D15). Accepting a roster fixes it
  (D16).
- H votes move aggregation off a member before the chain does (D31). A convicted member is left out
  of the roster a node chooses (D48).
- A dealer signs the C3 proofs of the shares it sends, not its placeholders (D36). Folding follows
  arrivals (D43).

## Read the code

1. [`Phase`]: this node's progress, as one enum.
2. [`keys.rs`], whole: 140 lines that show the pattern of every step (admit, receive, make, sign,
   check, close).
3. [`Dkg::send_ready_if_due`]: the three reasons a report goes out.
4. [`Dkg::is_usable`] and [`Dkg::select_ready_roster`]: the roster's two rules.
5. [`Failover`]: 120 lines, used three times.
6. [`Dkg::advance_aggregation`]: step 8 as one function.

## See it run

- [`at_the_key_cutoff_h_valid_keys_suffice`]
- [`a_dealer_never_signs_or_sends_a_slot_it_withholds`]
- [`ready_waits_for_a_missing_dealer_until_the_share_checkpoint`]
- [`a_later_member_s_roster_waits_until_the_aggregator_s_budget_runs_out`]
- [`a_received_roster_that_names_a_convicted_member_is_accepted`]
- [`a_member_outside_the_roster_makes_no_decryption_key_but_checks_the_roster_s`]
- [`the_roster_is_folded_a_step_at_a_time_as_its_folds_arrive`]
- In the simulator, with crashes and lost messages:
  [`members_that_accept_a_roster_accept_the_same_one`] and
  [`the_committee_publishes_one_key_and_every_member_sees_the_dkg_end`].

---

Previous: [7. Messages between members](07-messages.md) · [Contents](README.md) · Next:
[9. Decryption](09-decryption.md)

[`Dkg`]: ../../crates/protocol/src/dkg/mod.rs#L396
[`Phase`]: ../../crates/protocol/src/dkg/mod.rs#L377
[`Dkg::start`]: ../../crates/protocol/src/dkg/mod.rs#L423
[`Dealer`]: ../../crates/protocol/src/dkg/mod.rs#L140
[`DkgFailure`]: ../../crates/protocol/src/dkg/mod.rs#L358
[`DkgSignature::DealerProofs`]: ../../crates/protocol/src/dkg/mod.rs#L297
[`Dkg::expel`]: ../../crates/protocol/src/dkg/mod.rs#L598
[`Dkg::convict`]: ../../crates/protocol/src/dkg/mod.rs#L620
[`DkgTiming::key_cutoff`]: ../../crates/protocol/src/dkg/timing.rs#L23
[`DkgTiming::share_checkpoint`]: ../../crates/protocol/src/dkg/timing.rs#L28
[`keys.rs`]: ../../crates/protocol/src/dkg/keys.rs
[`shares.rs`]: ../../crates/protocol/src/dkg/shares.rs
[`roster.rs`]: ../../crates/protocol/src/dkg/roster.rs
[`decryption_key.rs`]: ../../crates/protocol/src/dkg/decryption_key.rs
[`fold.rs`]: ../../crates/protocol/src/dkg/fold.rs
[`aggregation.rs`]: ../../crates/protocol/src/dkg/aggregation.rs
[`Dkg::close_keys_if_all_in`]: ../../crates/protocol/src/dkg/keys.rs#L84
[`Dkg::close_keys_at_cutoff`]: ../../crates/protocol/src/dkg/keys.rs#L98
[`Dkg::start_shares`]: ../../crates/protocol/src/dkg/shares.rs#L126
[`Dkg::shares_signed`]: ../../crates/protocol/src/dkg/shares.rs#L161
[`Dkg::admits_ready`]: ../../crates/protocol/src/dkg/shares.rs#L257
[`Dkg::send_ready_if_due`]: ../../crates/protocol/src/dkg/shares.rs#L292
[`ROSTER_BUDGET`]: ../../crates/protocol/src/dkg/roster.rs#L23
[`Dkg::accept_best_roster`]: ../../crates/protocol/src/dkg/roster.rs#L138
[`Dkg::is_usable`]: ../../crates/protocol/src/dkg/roster.rs#L173
[`Dkg::select_ready_roster`]: ../../crates/protocol/src/dkg/roster.rs#L192
[`Dkg::start_decryption_key`]: ../../crates/protocol/src/dkg/decryption_key.rs#L64
[`Dkg::send_keyshare_if_due`]: ../../crates/protocol/src/dkg/decryption_key.rs#L199
[`Dkg::start_fold`]: ../../crates/protocol/src/dkg/fold.rs#L27
[`FoldAttestation`]: ../../crates/protocol/src/dkg/attestation.rs#L35
[`PUBLIC_KEY_BUDGET`]: ../../crates/protocol/src/dkg/aggregation.rs#L29
[`Dkg::key_aggregated`]: ../../crates/protocol/src/dkg/aggregation.rs#L123
[`Dkg::advance_aggregation`]: ../../crates/protocol/src/dkg/aggregation.rs#L157
[`Failover`]: ../../crates/protocol/src/failover.rs#L20
[`Noted::DkgFailed`]: ../../crates/protocol/src/node.rs#L582
[`E3::key_published`]: ../../crates/protocol/src/e3.rs#L391
[`at_the_key_cutoff_h_valid_keys_suffice`]: ../../crates/protocol/src/dkg/tests/keys.rs#L105
[`a_dealer_never_signs_or_sends_a_slot_it_withholds`]:
  ../../crates/protocol/src/dkg/tests/shares.rs#L71
[`ready_waits_for_a_missing_dealer_until_the_share_checkpoint`]:
  ../../crates/protocol/src/dkg/tests/shares.rs#L137
[`a_later_member_s_roster_waits_until_the_aggregator_s_budget_runs_out`]:
  ../../crates/protocol/src/dkg/tests/roster.rs#L64
[`a_received_roster_that_names_a_convicted_member_is_accepted`]:
  ../../crates/protocol/src/dkg/tests/roster.rs#L210
[`a_member_outside_the_roster_makes_no_decryption_key_but_checks_the_roster_s`]:
  ../../crates/protocol/src/dkg/tests/decryption_key.rs#L70
[`the_roster_is_folded_a_step_at_a_time_as_its_folds_arrive`]:
  ../../crates/protocol/src/dkg/tests/aggregation.rs#L205
[`members_that_accept_a_roster_accept_the_same_one`]: ../../crates/testing/sim/src/tests/dkg.rs#L73
[`the_committee_publishes_one_key_and_every_member_sees_the_dkg_end`]:
  ../../crates/testing/sim/src/tests/dkg.rs#L140
