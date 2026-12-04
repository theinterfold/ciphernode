# 6. Selection

> **Part III · The life of an E3.** Nodes rank tickets from chain data. The registry decides which
> submitted tickets win, without one peer message.

## What the chain does, and what the node does

The contract runs a lottery. Each eligible operator may submit one **ticket**. The N best
submissions win, subject to the request's limit on seats per bond owner. A ticket's score is a hash
([`ticket_score`]):

```text
score = keccak256(abi.encodePacked(operator, ticketNumber, e3Id, seed))        lower is better
```

An operator with a balance of `k` tickets may use ticket numbers 1 to `k`, so more tickets give more
draws. The seed is randomness that the registry accepts for the request.

The node's part is to decide **whether to submit**, and which ticket. Submitting costs gas, and a
node should take only the work it can do. To decide, it needs to know what the contract will see.

## The node's copy of the registry

For a request made at timestamp `t`, the contract reads past eligibility and ticket balance at
`t − 1`. It also requires the operator to be active and listed when it submits ([`validateTicket`]).
The node builds its [`Registry`] from logs: for each operator it keeps the timestamped [`History`]
of activity, ticket balance and bond owner.

[`Registry::eligible_at`] answers the contract's question for any past time: which operators were
active, with at least one ticket at the request's ticket price, and who owned their bond.

Reading at `t − 1` has one sharp edge: a change in the request's own block does not count toward the
snapshot ([`a_change_in_the_request_s_own_block_does_not_count`]).

## From request to ticket

A request's selection is one small state ([`Selection`]):

```text
 Unseeded ──── seed ────▶ Seeded ──── rank ────▶ Ticketed
                           │  ▲
        owner-capped only  ▼  │  the answer, or 20 s without one
                          Reading
```

1. **`E3Requested`** creates the E3 in `Unseeded`. The fact carries what the request froze: the
   ticket price, the request time, the DKG window and whether an owner cap applies
   ([`CommitteeRequest`]).
2. **The seed arrives**, as `SeedReady` or inside the request itself, with the ticket deadline
   ([`Node::select`]).
3. **The node ranks** ([`Node::rank`]):
   - It takes the operators eligible at `t − 1` that can still submit now: listed by the ciphernode
     registry and active ([`submitters`]).
   - It scores each operator's best ticket and sorts ([`candidates`]).
   - If this node is among the candidates, and holds a ticket in fewer running E3s than it has
     tickets, it emits `Submit(SubmitTicket)` with its best ticket and remembers its rank
     ([`E3::submit_ticket`]).

The last condition is the node's load limit: a node takes at most as many E3s at once as it has
tickets. It is computed from the E3s in the state, so no separate counter can drift. The node stops
submitting at the deadline itself; the contract's time check still accepts a block at that
timestamp.

## The owner cap

A request can cap the committee at one seat per bond owner. Then two things change.

**A shortlist.** Without the cap, every eligible operator that can still submit is a candidate. The
node's drain setting, ticket capacity and deadline still apply. With the cap, it shortlists up to
`N + (N − T) + margin` owners ([`candidate_owners`]), ranking each owner's best operator before the
backups. A node outside the shortlist submits nothing. If an owner is unknown, the node ranks all
the remaining candidates by ticket instead of shortlisting owners.

**One question to the chain.** Whether an owner may hold a seat depends on rules that live only in
the contract: an admission cooldown, pauses, credential windows. So before it ranks, the node asks
the bonding registry which operators are eligible at `t − 1`: the [`EligibilityRead`] effect, which
the chain adapter answers with `eligibilityAt` calls ([`Rpc::eligible`]). The selection waits in
`Reading`.

The read has 20 seconds, and must end 20 seconds before the ticket deadline so that a ticket can
still land ([`ELIGIBILITY_READ`], [`TICKET_RESERVE`]). Without an answer by then, the node ranks
every eligible operator, with no shortlist, and lets the contract reject the others. So a slow RPC
node does not keep the node from submitting.

## When the node's own standing changes

A node that was eligible at `t − 1` can be unable to submit when the seed comes, because it is
inactive or unlisted at that moment, and able again before the deadline. So when a chain fact
changes this node's own activity or listing, it ranks again in every request it holds no ticket for
([`Node::rank_open`]).

## After the ticket deadline

Someone must call `finalizeCommittee`. Every ticket holder owes that call, and they take turns by
rank, 30 seconds apart up to the twentieth turn, to give the first call time to land (chapter 11).

The registry's
[`finalizeCommittee`](https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/packages/interfold-contracts/contracts/registry/CiphernodeRegistryOwnable.sol#L717)
requires the seed and **N** selected operators. It records a failure if randomness is missing or
fewer than N seats were filled. **H** is the later DKG roster size; it cannot start a short
committee. On success, the `CommitteeFinalized` fact ends selection in one of two ways:

- **This node is a member.** [`E3::finalize`] records the committee and starts the DKG. The
  committee is sorted by address, and a member's index in it is its **party ID** from here on.
- **It is not.** The node forgets the E3 at once.

## Draining

An operator can tell the node to take no new E3 before an upgrade. The setting is an input, `Drain`,
so a replay ranks exactly as the first run did. A draining node submits no ticket and asks for no
eligibility. The E3s it holds go on to their end. When the setting is lifted, the node ranks again
in the requests still open.

## Why it is this way

- Selection reads the node's own registry history at `t − 1`; only eligibility is asked of the
  contract (D20).
- A node can drain (D61).

## Read the code

1. [`ticket_score`] and [`candidates`]: the ranking, with the owner cap's two sort orders.
2. [`Registry::eligible_at`] and [`History`]: the contract's question, answered for any past time.
3. [`Node::select`], then [`Node::rank`]: every reason a node does not submit is an early return.
4. [`Selection`]: the four states and the comment on each.

## See it run

- [`a_selected_node_submits_its_best_ticket_before_the_committee_deadline`]
- [`a_node_takes_at_most_as_many_e3s_at_once_as_it_has_tickets`]
- [`an_owner_capped_request_ranks_only_the_operators_the_bonding_registry_confirms`]
- [`without_an_answer_in_time_the_node_ranks_every_eligible_operator`]
- [`the_finalizer_calls_after_the_deadline_staggered_by_rank`]
- [`a_draining_node_submits_no_ticket_and_reads_no_eligibility`]

For one actual ticket order and the three nodes it selected, see [Appendix E](appendix-e-one-e3.md).

---

Previous: [5. Blobs](05-blobs.md) · [Contents](README.md) · Next:
[7. Messages between members](07-messages.md)

[`ticket_score`]: ../../crates/protocol/src/selection.rs#L18
[`validateTicket`]:
  https://github.com/theinterfold/interfold/blob/31cd408ea5131de7e700ae3438aecea9000b45bf/packages/interfold-contracts/contracts/lib/RegistrySortitionLib.sol#L335
[`candidate_owners`]: ../../crates/protocol/src/selection.rs#L42
[`candidates`]: ../../crates/protocol/src/selection.rs#L57
[`Registry`]: ../../crates/protocol/src/registry.rs#L18
[`History`]: ../../crates/protocol/src/registry.rs#L34
[`Registry::eligible_at`]: ../../crates/protocol/src/registry.rs#L130
[`Selection`]: ../../crates/protocol/src/e3.rs#L75
[`E3::submit_ticket`]: ../../crates/protocol/src/e3.rs#L517
[`E3::finalize`]: ../../crates/protocol/src/e3.rs#L359
[`CommitteeRequest`]: ../../crates/protocol/src/node.rs#L113
[`EligibilityRead`]: ../../crates/protocol/src/node.rs#L479
[`Node::select`]: ../../crates/protocol/src/node.rs#L1052
[`Node::rank_open`]: ../../crates/protocol/src/node.rs#L1090
[`Node::rank`]: ../../crates/protocol/src/node.rs#L1105
[`ELIGIBILITY_READ`]: ../../crates/protocol/src/node.rs#L1284
[`TICKET_RESERVE`]: ../../crates/protocol/src/node.rs#L1285
[`submitters`]: ../../crates/protocol/src/node.rs#L1300
[`Rpc::eligible`]: ../../crates/ciphernode/chain/src/reader.rs#L100
[`a_change_in_the_request_s_own_block_does_not_count`]: ../../crates/protocol/src/node.rs#L1657
[`a_selected_node_submits_its_best_ticket_before_the_committee_deadline`]:
  ../../crates/protocol/src/node.rs#L1616
[`a_node_takes_at_most_as_many_e3s_at_once_as_it_has_tickets`]:
  ../../crates/protocol/src/node.rs#L1718
[`an_owner_capped_request_ranks_only_the_operators_the_bonding_registry_confirms`]:
  ../../crates/protocol/src/node.rs#L1780
[`without_an_answer_in_time_the_node_ranks_every_eligible_operator`]:
  ../../crates/protocol/src/node.rs#L1801
[`the_finalizer_calls_after_the_deadline_staggered_by_rank`]:
  ../../crates/protocol/src/node.rs#L1731
[`a_draining_node_submits_no_ticket_and_reads_no_eligibility`]:
  ../../crates/protocol/src/node.rs#L1878
