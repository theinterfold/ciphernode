# Ciphernode playground

A committee makes a public key together, then decrypts a result without any one member holding the
whole secret key. One such requested computation is an **E3**. Deliver a message, a job result or a
chain fact and see what the receiving node does next. You can stop an operator, split the network
or stall a writer and follow the same E3 through recovery.

```sh
cargo run -p e3-playground            # then open http://127.0.0.1:4747/
cargo run -p e3-playground -- --open  # or let it open the browser
```

`--port PORT` picks another port. Without it, the playground takes 4747, or any free port if 4747 is
taken. The first build compiles the workspace's shared crates (see the main README).

A world already has its first request queued. Press **Step** for one delivery, **Play** to watch
them arrive, or **Run E3** to finish the focused E3 and see the result. **Menu → Run to** stops at
a milestone of that E3. While waiting for its next chain fact, earlier deliveries for other E3s
still land in order. When all nodes have let it go and no pending call can log another fact, the
option is disabled. A failed E3 can still log its settlement and governance's release. A Small
committee takes thousands of deliveries; `cargo run --release -p e3-playground` runs long
scenarios faster than a debug build.

## On the web

The playground is also published, with the book, at
<https://theinterfold.github.io/ciphernode/playground/>. There it has no server: the page starts a
worker that runs a world of its own, the same Rust built to WebAssembly, so each visitor, and each
tab, starts with a fresh world, and saved runs stay in that visitor's browser.

`python3 docs/site.py` builds the published site into `target/site`: the explorer with the book, the
playground's page, and its world, built with `wasm-pack` for the `wasm32-unknown-unknown` target
that `rust-toolchain.toml` installs. Install `wasm-pack` first, the version CI uses, with
`cargo install wasm-pack --version 0.13.1 --locked`. Serve it with any static server, such as
`python3 -m http.server -d target/site`. CI builds it for every pull request, and publishes it from
`main`.

## What you see

**Menu → Help & tour → Take the tour** walks through the page, then follows one E3 from its
request to its plaintext, stopping at the row where each phase happens. While Help is open,
Tab stays in the dialog; Escape returns to Menu.

- **Lanes.** From left to right: the chain, op 1, op 2, op 3, and so on. Each operator keeps
  its column when the committee is finalized or you switch E3s. The **Time** column shows the
  current virtual time in seconds above the delivery times. Each row shows one event name.
  For example, select `Signed EncryptionKeyProof` in an operator's lane to see
  how it received its signature and announced its encryption key.
- **Headings.** Fold Selection, any of the eight steps of distributed key generation (DKG), or
  Decryption. Each heading starts at its first delivery. Steps overlap: if DKG 5 continues after
  DKG 7 starts, its later rows still sit at their own times. Operators that read the same chain
  fact share one heading, even when one reads it late. Click its name to inspect the first read;
  fold or show its individual reads and wires with the read count.
  The inspector's links, lane arrows and **J/K** open the exact delivery, including a folded one.
  A read during catch-up links to both the restart and the original chain fact.
- **Wires.** A wire joins a delivery to its cause. Select the ▸ beside an event for its individual
  effects and proof outputs. At `SharesMade`, each C3 names its recipient and row; a proof made
  only for the fold has no wire into `Sign`. Select a proof for its blob hash, public inputs and
  the hash the node asked to sign. Select an effect for its fields and links to the deliveries
  it produced, including copies and losses. Local branches belong to one journal entry, even
  when it contains many proofs.
- **Queue.** The band under each lane shows its next two scheduled items. **Next** marks the
  first across all lanes: pressing Step advances to its due time and delivers it. Click an item
  for its source, destination and due time. Expand **Delivery details** for its controls or
  **All queued deliveries** for the full list in time order. **Show more deliveries** moves
  keyboard focus to the first newly shown item. The available actions depend on the item:
  for example, **Make due now** changes its place in the queue,
  **Delay by** moves it later and **Fail the fetch** changes a blob fetch into a failed fetch.
  A fetch from a peer that is down or cut off shows `FetchFailed`. If the peer becomes reachable
  before delivery, the queue updates. While other items land, the selected item's controls keep
  their keyboard focus and the duration you chose.
- **Lane heads.** One card per operator. Its badge is its place in the focused E3's committee:
  P0 is first to aggregate; a dash means the lottery left it out. A dot says whether it is up.
  The track follows it from its ticket through key generation to decryption. Click its name for **Journal & outbox**,
  including its next wake-up, or **Faults & settings**. **+ E3** in the chain's lane requests
  another E3; the page follows it once its request lands.
- **The top bar.** **Step** delivers one item, **Play/Pause** controls playback, and **Run E3**
  runs the focused E3. **Menu** holds the scenarios and milestones. If a chain reader is
  offline, Step names the read it skipped. If Run E3 stops before every node has let go, the
  inspector stays where it was. When the run reaches its target, the E3 tab shows that request's
  result. With Follow on, the board scrolls to each delivery and the receiving node's card
  flashes. **Menu → Start over** restarts the same world from time 0; after the run is underway,
  it asks for a second click.
- **The inspector.** **Step** shows what happened. `SeedReady` shows the seed and ticket deadline
  directly. **Step details** opens the input, the historical state and the effects. Open **Input
  fields** or **Effect fields** for the recorded values. Fields stay open as the selected entry's
  deliveries land; a new run starts with the details folded. **Changed fields** compares the
  state before and after the entry. **State after this entry** includes the other facts and **Show raw
  state**. If the step also passed another E3's deadline, **State for** switches between their
  histories. **Explanation & journal** shows whether this entry saved a snapshot and what was
  left in the outbox.
  Select a chain call and open **Call details** for its arguments, contract state, logs and readers.
  **E3** shows the current phase or result. If several E3s are on chain, **Focused E3** here
  chooses which one the board follows. Expand **Phase timeline**, **Committee** or **Request
  terms** for the timings, members or deadlines.

Click an operator's name for its faults and its own settings: crash and restart it, take it down,
have it deal shares whose proof fails, drain it, stall its chain writer, make it read the chain
late, cut it off from the network, or change its tickets for the next request.

**Menu → Settings** holds the rest:

| Tab      | What it sets                                                                                      |
| -------- | ------------------------------------------------------------------------------------------------- |
| Network  | How long gossip takes, how much is lost or arrives twice; each operator's own delay, loss and cut |
| Timing   | How long a proof, a check, a fetch and a call's inclusion take, each as a span of seconds         |
| E3 terms | The committee size (Minimum, Micro or Small) and the timeouts of the E3s you request next         |
| World    | The operators (up to 24), the seed, the snapshot interval and the tickets of a new world          |
| View     | Theme, playback speed, Follow, registry setup reads, refused messages, idle timers and animations |

The network and the timing apply at once to what is sent from then on. The rest is kept in the
browser.

**Menu → Scenarios** sets the scene, pauses and opens **Watch**. Expand **Scenario checklist** for all
observations. Each checklist item links to the book.
It gets a check and a link to a particular row only when that run records the observation. A writer
holding a call to publish the key, for example, leaves the publication unchecked until the chain
actually accepts a key. A link to `/#scenario/<id>` starts the same scenario in the playground
tab. The book's See it run sections use these links;
`docs/explorer/generate.py` fails if the book names an id that `web/app.js` does not define.

| Scenario                          | Link               | What it shows                                                       | Book          |
| --------------------------------- | ------------------ | ------------------------------------------------------------------- | ------------- |
| A quiet E3                        | `quiet`            | Selection, the eight DKG steps and decryption, as Appendix E        | 1, 2, 3, E    |
| Crash the aggregator              | `aggregator-crash` | Replay, results that die with the process, the catch-up             | 2             |
| A dealer cheats                   | `dealer-cheats`    | A failing C2a proof, the accusation, the votes, the slash           | 3, 4          |
| The key publisher's writer stalls | `writer-stalls`    | The outbox holds its call; the next member takes over               | 3, 5          |
| A member is down through the DKG  | `member-down`      | Lost gossip, a roster without it, its catch-up                      | 3             |
| The network splits                | `network-split`    | A member that runs but cannot reach the others; a roster without it | 6             |
| An operator drains                | `operator-drains`  | No ticket from a draining operator; another takes its seat          | 7             |
| Slow proofs                       | `slow-proofs`      | Proofs that take minutes, and a DKG that stretches over its window  | 4             |
| The requester never computes      | `no-ciphertext`    | Failure in turns, settlement, and every node letting the E3 go      | 1, 3          |
| A lossy Micro committee           | `lossy-micro`      | Re-sends that make up for lost and duplicated messages              | 6, 7          |
| A Small committee                 | `small-committee`  | 19 of 22 operators, a roster of 14 dealers, 10 shares to decrypt    | 3             |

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
the key's publication, second for second, but for the two Shares addressed to other parties: the
network here sends shares only to their recipient.

The contract model counts deadlines from each request's terms. By default, tickets close 99 s after
the request. The DKG deadline is the ticket deadline plus a 10,000 s window. Once N tickets are in,
the committee can form until then, and a request fails for its formation only after it, as the
contract has it. Votes to slash count until their window ends, and not once governance has released
the E3. The requester computes for 300 s once the key is published, and has an hour to publish the
ciphertext. The committee then has an hour to publish the plaintext. Every proof, check, fetch,
gossip message and call takes a second. **Settings** changes all of these.

## Saving and sharing a run

**Menu → Save or share** pauses playback. The dialog's save, link and download all capture the
same moment. A run travels as its recipe:
the setup it started from, then each move since, such as how many things were delivered, a crash, a
network change, or a delay on one queued delivery. The world is deterministic, so the recipe rebuilds
the same world at the same moment, with the E3 you were following and the row you had selected.
If you were inspecting a proof, the link unfolds that row on the board and opens the same proof
in **Step details**, even when the row belongs to another E3. A link without a proof opens on
the selected row. A scenario's checklist is rebuilt from the replayed events. The server keeps
the recipe as you go, at `/api/recipe`.

A run carries everything that belongs to the world: its operators and seed, the terms of each E3
requested, the network and timing settings and every change to them, and every fault and action. It
does not carry what this browser keeps for you: the terms of new E3s, the world to start, the view
(what the lanes show, the speed, Follow), and the theme.

**Save** keeps the run under a name in this browser's storage until you delete it, one at a time or
all at once. Storage belongs to the page's address, so a playground on another port, or in another
browser, keeps a list of its own.

**Copy link** makes a link that rebuilds the run in a colleague's playground. The link,
`http://127.0.0.1:4747/#run=1.…`, carries the recipe compressed in its address, so it needs nothing
from your playground: it still opens once you have replaced or deleted the run there. It opens in a
playground running on the usual port; on another port, paste it in that playground's Save or share.
A long run can go as a file instead, which the dialog also opens. Opening a run, saved or shared,
replaces the world you have. A run recorded by another version of the playground opens with a
warning, since it may not replay to the same world.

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

With the site served as above, `python3 playground/tests/browser.py` checks the controls and shared
links in Chromium. Install Python's `playwright` package and run `python3 -m playwright install chromium`.
Set `PLAYGROUND_URL` to test another address, including a fresh native server.

## Safety

The server listens only on `127.0.0.1`. It answers only requests addressed to its own host and port.
It takes commands only as JSON, and refuses a command whose `Origin` header names another origin
than its own. It takes a command without that header, as a program such as `curl` sends it.
