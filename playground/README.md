# Ciphernode playground

A committee of simulated operators in one process, drawn in the browser. Each operator runs the v2
node's real `Node` machine inside the real `Engine`. Everything between them is in flight until you
deliver it: gossip, job results, signatures, transactions, chain logs and timers. You can deliver
one thing at a time and see the step it causes, or break things and watch the node recover.

```sh
cargo run -p e3-playground            # then open http://127.0.0.1:4747/
cargo run -p e3-playground -- --open  # or let it open the browser
```

`--port PORT` picks another port. Without it, the playground takes 4747, or any free port if 4747 is
taken. The first build compiles the workspace's shared crates (see the main README).

A Small committee takes thousands of deliveries. A debug build runs one from its request to its
plaintext in about 10 s, a release build (`cargo run --release -p e3-playground`) in about 2.

## What you see

**Take the tour** in the page's header walks through it in two parts. The first points at each part
of the page. The second starts a new world and follows one E3 from its request to its plaintext,
stopping at each phase on the row where it happens. A first visit offers the tour once.

- **Lanes.** The chain is on the left, then one column per operator. Once the focused E3 has a
  committee, the operators follow its party order, party 0 first. Time runs down. Each row is one
  thing delivered. In an operator's lane it is an input that the engine applied in one step. In the
  chain lane it is a call that landed on the contracts. A mark's shape and color say what the input
  was. After the arrow, a row lists what the step asked for, one label for each kind: two
  `Run CheckShares` read `Run CheckShares ×2`. **How to read this** in the page has the full key.
- **Wires.** A wire joins a row to the row that sent what it delivered. Messages run between lanes.
  Jobs and signatures loop back into their own lane. Chain logs fan out from the chain lane. A
  dashed wire is still in flight: it ends in the band below the lanes.
- **The band.** What is in flight for each lane, in delivery order. Click an item to deliver it
  next, delay it, duplicate it, drop it, or fail a blob fetch.
- **Lane heads.** Each operator's role in the focused E3, where its DKG or decryption is, its
  journal and outbox, and its next deadline. **+ E3** in the chain's lane requests another E3; the
  page follows it once its request lands.
- **The inspector.** **Step** tells the selected row in one sentence, then folds the details: what
  came in, what the node did and where each effect went, what the engine committed with the outbox
  after it, and the node's state, rebuilt from its journal. **E3** has the focused E3's stages as a
  timeline, its committee in party order, and its terms. **In flight** lists everything still on the
  way, with one bar of actions for the item you pick. Each part links to its section of the book.

Click an operator's name for its faults and its own settings: crash and restart it, take it down,
have it deal shares whose proof fails, drain it, stall its chain writer, make it read the chain
late, cut it off from the network, or change its tickets for the next request.

**Settings** holds the rest:

| Tab      | What it sets                                                                                      |
| -------- | ------------------------------------------------------------------------------------------------- |
| Network  | How long gossip takes, how much is lost or arrives twice; each operator's own delay, loss and cut |
| Timing   | How long a proof, a check, a fetch and a call's inclusion take, each as a span of seconds         |
| E3 terms | The committee size (Minimum, Micro or Small) and the timeouts of the E3s you request next         |
| World    | The operators (up to 24), the seed, the snapshot interval and the tickets of a new world          |
| View     | Lane order, and whether to show refused messages, idle timers and animations                      |

The network and the timing apply at once to what is sent from then on. The rest is kept in the
browser.

**Scenarios ▾** sets up a scenario and pauses:

| Scenario                          | What it shows                                                       | Book   |
| --------------------------------- | ------------------------------------------------------------------- | ------ |
| A quiet E3                        | Selection, the eight DKG steps and decryption, as Appendix E        | 6–9, E |
| Crash the aggregator              | Replay, results that die with the process, the catch-up             | 4      |
| A dealer cheats                   | A failing C2a proof, the accusation, the votes, the slash           | 10     |
| The key publisher's writer stalls | The outbox holds its call; the next member takes over               | 8, 9   |
| A member is down through the DKG  | Lost gossip, a roster without it, its catch-up                      | 7, 8   |
| The network splits                | A member that runs but cannot reach the others; a roster without it | 7, 8   |
| An operator drains                | No ticket from a draining operator; another takes its seat          | 6      |
| Slow proofs                       | Proofs that take minutes, and a DKG that stretches over its window  | 8      |
| The requester never computes      | Failure in turns, settlement, and every node letting the E3 go      | 11     |
| A lossy Micro committee           | Re-sends that make up for lost and duplicated messages              | 7      |
| A Small committee                 | 19 of 22 operators, a roster of 14 dealers, 10 shares to decrypt    | 1, 8   |

## What is real

| Part                    | In the playground                                                                                                                           |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| Protocol rules          | Real: `e3_protocol::node::Node`                                                                                                             |
| Durability              | Real `Engine` on `MemoryStore`: journal, snapshots and outbox; a restart replays them                                                       |
| The runtime's behaviour | Copied: classify before the journal, stop what is no longer owed, run recovered work after a catch-up                                       |
| Jobs                    | `e3_sim::MockJobs`: results of the right shape, no cryptography                                                                             |
| Signatures              | Real operator signatures, with the test keys of `e3_protocol::testing`                                                                      |
| Contracts               | A model: ranked tickets, the first key and plaintext, failure, settlement, slashing at H votes                                              |
| Network                 | A model: each gossip message to every peer (shares only to their recipient), with delay, loss, duplicates, each operator's link, and splits |

The default world is the one of [Appendix E](../docs/book/appendix-e-one-e3.md): four operators, a
Minimum committee and seed 7. A test checks that the aggregator's steps match that appendix up to
the key's publication, second for second.

The contract model counts deadlines from each request's terms. By default, tickets close 99 s after
the request. The DKG deadline is the ticket deadline plus a 10,000 s window. The requester computes
for 300 s once the key is published, and has an hour to publish the ciphertext. The committee then
has an hour to publish the plaintext. Every proof, check, fetch, gossip message and call takes a
second. **Settings** changes all of these.

## How it differs from `e3-sim`

`e3-sim` tests properties of whole committees, with random faults. The playground's world takes one
delivery at a time. It records what caused each one, and lets you pick the faults. It reuses the
simulator's mock jobs. The world is in `src/world.rs`, what the page sees of it in
`src/world/report.rs`, its settings in `src/settings.rs`, and the contract model in
`src/contracts.rs`. The page is in `web/`: `app.js` draws the lanes, `inspector.js` the panel on the
right, `settings.js` the settings, and `tour.js` the tour. A debug build serves the page from `web/`
on each request, so a reload shows an edit; a release build serves the copy it was built with.

```sh
cargo test -p e3-playground
```

## Safety

The server listens only on `127.0.0.1`. It answers only requests addressed to its own host and port.
It takes commands only as JSON, and only from its own page's origin.
