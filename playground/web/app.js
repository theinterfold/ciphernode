"use strict";

// The playground's page. The world lives elsewhere; this page draws it and sends commands.
// Each column is a lane. Time runs down, including when two steps of the protocol overlap.
// Wires join individual deliveries, which keep their IDs when a heading hides their rows.
//
// The page's scripts share one scope: this one draws the lanes and holds the state,
// inspector.js fills the panel on the right, settings.js the settings drawer, tour.js the tour.

const $ = (id) => document.getElementById(id);

/// Where the world runs: "server" when e3-playground serves this page and holds the world, or
/// "browser" on the published site, where a worker in this page runs a world of its own.
const WORLD = document.documentElement.dataset.world ?? "server";

/// Asks the world what `fetch` would ask the server: `world("api/state?…")`. In the browser the
/// worker answers, from the same Rust, built to WebAssembly.
const world = WORLD === "browser" ? inPage() : (url, init) => fetch(url, init);

function inPage() {
  const worker = new Worker("worker.js", { type: "module" });
  const waiting = new Map();
  let asked = 0;
  let broken = null;
  worker.addEventListener("message", ({ data }) => {
    const reply = waiting.get(data.id);
    waiting.delete(data.id);
    const headers = { "Content-Type": "application/json" };
    reply?.resolve(new Response(data.body, { status: data.status, headers }));
  });
  // A world that cannot start, or that stopped, answers nothing more: what was asked, and what
  // is asked later, fails at once.
  worker.addEventListener("error", (event) => {
    event.preventDefault();
    broken = new Error(event.message || "the world in this page could not start");
    for (const reply of waiting.values()) reply.reject(broken);
    waiting.clear();
  });
  return (url, init = {}) =>
    new Promise((resolve, reject) => {
      if (broken) return reject(broken);
      const id = ++asked;
      waiting.set(id, { resolve, reject });
      worker.postMessage({ id, method: init.method ?? "GET", url, body: init.body ?? "" });
    });
}

/// How many commands the world refused or did not answer. The tour checks its own got through.
let failures = 0;

/// What the page says when its world does not answer.
const SILENT =
  WORLD === "browser"
    ? "The world in this page stopped. Reload the page to start a new one."
    : "The playground does not answer. Is e3-playground still running?";
const GAP_H = 18;
const TIME_W = 66;
const MIN_LANE = 150;
const MAX_LANE = 250;
/// With more operators than this, lanes narrow down to `DENSE_LANE` to fit more on screen.
const DENSE_AFTER = 12;
const DENSE_LANE = 118;
/// Time jumps longer than this get a marker between rows.
const GAP_SECS = 60;
/// An E3's life on chain in four phases, each from one of its stages to the next. Complete is not
/// a phase: Decryption ends with the result published, and the E3's total is the four together.
const PHASES = [
  { name: "Selection", from: "Requested", to: "CommitteeFinalized", ends: "committee chosen" },
  { name: "Key generation", from: "CommitteeFinalized", to: "KeyPublished", ends: "key published" },
  {
    name: "Encrypted computation",
    from: "KeyPublished",
    to: "CiphertextReady",
    ends: "ciphertext published",
  },
  { name: "Decryption", from: "CiphertextReady", to: "Complete", ends: "result published" },
];
const PHASE_NAMES = PHASES.map((phase) => phase.name);

const PART_NAMES = {
  selection: "Selection",
  "dkg-1": "DKG 1 · Encryption keys",
  "dkg-2": "DKG 2 · Dealing shares",
  "dkg-3": "DKG 3 · Ready reports",
  "dkg-4": "DKG 4 · The roster",
  "dkg-5": "DKG 5 · Each member’s secret key share",
  "dkg-6": "DKG 6 · Shares of the public key",
  "dkg-7": "DKG 7 · Folding each member’s proofs into one",
  "dkg-8": "DKG 8 · The committee key",
  decryption: "Decryption",
  accusation: "Accusations",
  end: "Letting go",
};

/// Sections of the book that explain what the page shows, beside the ones the server sends with
/// each value.
const BOOK = {
  step: ["02-the-architecture", "a-machine-that-only-decides", "2 · A machine that only decides"],
  effects: ["02-the-architecture", "a-machine-that-only-decides", "2 · A machine that only decides"],
  commit: ["02-the-architecture", "write-it-down-then-act", "2 · Write it down, then act"],
  outbox: ["02-the-architecture", "write-it-down-then-act", "2 · Write it down, then act"],
  restart: ["02-the-architecture", "recovery-is-replay", "2 · Recovery is replay"],
  crash: ["02-the-architecture", "recovery-is-replay", "2 · Recovery is replay"],
  selection: ["03-the-protocol", "from-request-to-ticket", "3 · From request to ticket"],
  finalize: ["03-the-protocol", "after-the-ticket-deadline", "3 · After the ticket deadline"],
  draining: ["07-operating-and-testing", "upgrades", "7 · Upgrades"],
  registry: ["03-the-protocol", "the-nodes-copy-of-the-registry", "3 · The node's registry"],
  rule: ["06-the-network", "one-rule-decides-what-happens-to-a-message", "6 · One rule decides"],
  admission: ["06-the-network", "who-may-say-what", "6 · Who may say what"],
  hold: ["06-the-network", "the-hold", "6 · The hold"],
  fetching: ["06-the-network", "fetching-the-blobs", "6 · Fetching the blobs"],
  resend: ["06-the-network", "sending-again", "6 · Sending again"],
  dkg: ["03-the-protocol", "the-eight-steps", "3 · The eight steps"],
  keys: ["03-the-protocol", "1-encryption-key", "3 · DKG 1 · Encryption key"],
  shares: ["03-the-protocol", "2-shares", "3 · DKG 2 · Shares"],
  ready: ["03-the-protocol", "3-ready", "3 · DKG 3 · Ready"],
  roster: ["03-the-protocol", "4-the-roster", "3 · DKG 4 · The roster"],
  committeeKey: ["03-the-protocol", "8-the-committee-key", "3 · DKG 8 · The committee key"],
  failover: ["03-the-protocol", "failover", "3 · Failover"],
  decryption: ["03-the-protocol", "decryption", "3 · Decryption"],
  plaintext: ["03-the-protocol", "what-the-aggregator-checks", "3 · What the aggregator checks"],
  accusations: ["03-the-protocol", "from-a-fault-to-a-slash", "3 · From a fault to a slash"],
  owed: ["03-the-protocol", "how-long-an-effect-is-owed", "3 · How long an effect is owed"],
  turns: ["03-the-protocol", "duties-and-turns", "3 · Duties and turns"],
  leaving: ["03-the-protocol", "leaving", "3 · Leaving"],
  stages: ["01-the-problem", "the-life-of-an-e3", "1 · The life of an E3"],
  chain: [
    "05-the-blockchain",
    "the-chain-says-when-a-call-is-finished",
    "5 · The chain says when a call is finished",
  ],
  sim: ["07-operating-and-testing", "the-simulator", "7 · The simulator"],
  proving: ["04-the-cryptography", "proving-is-slow-and-large", "4 · Proving is slow and large"],
  clock: ["03-the-protocol", "the-clock", "3 · The clock"],
  trace: ["appendix-e-one-e3", "party-0-a-roster-member-and-the-aggregator", "E · Party 0, step by step"],
  fails: ["03-the-protocol", "when-the-chain-fails-an-e3", "3 · When the chain fails an E3"],
  voters: ["03-the-protocol", "the-voters", "3 · The voters"],
  expulsion: ["03-the-protocol", "expulsion", "3 · Expulsion"],
};

const LEGEND = [
  ["chain", "a chain log the node read"],
  ["tx", "a call that landed on chain; hollow when it logged nothing, red when refused"],
  ["announced", "a peer's message, as gossip announced it"],
  ["peer", "the same message, once its blobs are fetched"],
  ["job", "a job's result"],
  ["signed", "the operator key's signatures"],
  ["fetched", "the ciphertext's bytes, from the availability layer"],
  ["tick", "the node's timer, at its next deadline"],
  ["refused", "dropped by admission, before the journal"],
  ["lost", "lost on the way"],
  ["restart", "a restart: replay the journal, then catch up with the chain"],
];

const store = {
  run: null,
  cursor: 0,
  now: 0,
  next: null,
  setup: null,
  network: null,
  timing: null,
  operators: [],
  chain: [],
  flights: [],
  events: [],
  byId: new Map(),
  /// The event that delivered each item.
  consumer: new Map(),
  /// Deliveries by the row that scheduled them, including timers, losses and manual duplicates.
  children: new Map(),
  /// Each chain fact and the steps that read it, regardless of board folds or reader restarts.
  logs: new Map(),
};

const view = {
  focus: null,
  /// An E3 requested from the page and not on chain yet.
  awaiting: null,
  selected: null,
  proof: null,
  tab: "step",
  rows: [],
  rowOf: new Map(),
  rowEls: new Map(),
  parts: new Map(),
  reads: new Map(),
  folded: new Set(),
  openReads: new Set(),
  expandedSteps: new Set(),
  /// The end of an expanded effect's branch, where its delivery wires begin.
  effectPoints: new Map(),
  height: 0,
  width: 0,
  laneW: 170,
  rowH: 0,
  /// The operators in lane order.
  order: [],
  lastTime: null,
  follow: true,
  playing: false,
  speed: 2,
  seenFlights: new Set(),
  selectedFlight: null,
  queueLimit: 100,
  panelKey: null,
  inspection: null,
  /// Immutable field disclosures for the selected entry, including any open nested values.
  fields: new Map(),
  /// The inspector's sections that are open.
  sections: new Set(),
  scenario: null,
  observations: [],
};

// ---- Small helpers ------------------------------------------------------------------------

function el(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined && text !== null) node.textContent = text;
  return node;
}

function svg(tag, className) {
  const node = document.createElementNS("http://www.w3.org/2000/svg", tag);
  if (className) node.setAttribute("class", className);
  return node;
}

function fmt(n) {
  return Number(n).toLocaleString("en-US");
}

function seconds(n) {
  if (n < 120) return `${fmt(n)} s`;
  if (n < 7200) return `${fmt(Math.round(n / 60))} min`;
  if (n < 172800) return `${fmt(Math.round(n / 360) / 10)} h`;
  return `${fmt(Math.round(n / 8640) / 10)} days`;
}

function book(link) {
  if (!link) return null;
  const [page, section, title] = Array.isArray(link) ? link : [link.page, link.section, link.title];
  const anchor = el("a", "book", title);
  anchor.href = `../explorer/#book/${page}/${section}`;
  // One tab for the book, which its scenario links can name this tab back from.
  anchor.target = "e3-book";
  return anchor;
}

function p(text, className) {
  return el("p", className, text);
}

function line(...parts) {
  const node = el("p");
  node.append(...parts.filter((part) => part !== null && part !== undefined && part !== false));
  return node;
}

function goto(id, text) {
  const button = el("button", "goto", text);
  button.type = "button";
  button.addEventListener("click", () => select(id, { scroll: true }));
  return button;
}

let toastTimer = null;
function toast(text, error = false) {
  const node = $("toast");
  const host = $("share").open ? $("share") : $("masthead");
  if (node.parentElement !== host) host.append(node);
  node.textContent = text;
  node.classList.toggle("error", error);
  node.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (node.hidden = true), error ? 6000 : 4200);
}

function operatorName(lane) {
  return lane === 0 ? "the chain" : `op ${lane}`;
}

// ---- Talking to the server ----------------------------------------------------------------

let queue = Promise.resolve();

/// Commands go one at a time, in order; each reply brings the world as it now is.
function send(command, options = {}) {
  // The run the page shows as the command is asked for. One asked for while a new world is on its
  // way names this run's operators and items: the world refuses it, not apply it to the new one.
  const run = store.run ?? 0;
  queue = queue.then(() => post(command, { ...options, run })).catch(() => null);
  return queue;
}

let busy = 0;
let busyTimer = null;

/// A command that takes a while says so beside the board's clock: a Small committee's
/// run to its key is thousands of steps.
function working(on) {
  busy += on ? 1 : -1;
  clearTimeout(busyTimer);
  if (busy > 0) {
    busyTimer = setTimeout(() => {
      document.body.classList.add("busy");
      renderControls();
    }, 300);
  } else if (document.body.classList.contains("busy")) {
    document.body.classList.remove("busy");
    renderControls();
  }
}

/// A command has been running long enough to say so: playback waits for it.
function blocked() {
  return document.body.classList.contains("busy");
}

async function post(command, options) {
  working(true);
  try {
    return await deliver(command, options);
  } finally {
    working(false);
  }
}

async function deliver(command, { animate = false, quiet = false, run = store.run ?? 0 } = {}) {
  let reply;
  try {
    const response = await world("api/command", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ since: store.cursor, run, command }),
    });
    // A world that stopped, as one whose WebAssembly panicked, answers nothing useful again.
    if (response.status >= 500) throw new Error(`the world answered ${response.status}`);
    reply = await response.json();
  } catch {
    failures += 1;
    toast(SILENT, true);
    stopPlaying();
    return null;
  }
  if (!reply.ok) failures += 1;
  // A debug server can still be running the previous binary while serving this page's new JS.
  if (command.op === "step" && command.count === 1 && reply.ran?.steps === 1) {
    reply.stepped ??= store.flights[0];
  }
  if (reply.state) absorb(reply.state, animate);
  if (!reply.ok && !quiet) toast(reply.error ?? "That did not work.", true);
  return reply;
}

async function load() {
  try {
    const response = await world(`api/state?since=${store.cursor}&run=${store.run ?? 0}`);
    if (response.status >= 500) throw new Error(`the world answered ${response.status}`);
    const state = await response.json();
    if (!response.ok) return toast(state.error ?? SILENT, true);
    absorb(state, false);
  } catch {
    toast(SILENT, true);
  }
}

function absorb(state, animate) {
  const fresh = state.run !== store.run;
  if (fresh) {
    store.events = [];
    store.byId.clear();
    store.consumer.clear();
    store.children.clear();
    store.logs.clear();
    view.selected = null;
    view.proof = null;
    view.tab = "step";
    view.focus = null;
    view.awaiting = null;
    view.seenFlights.clear();
    view.selectedFlight = null;
    view.inspection = null;
    view.fields.clear();
    view.sections.clear();
    view.panelKey = null;
    view.folded.clear();
    view.openReads.clear();
    view.expandedSteps.clear();
    view.queueLimit = 100;
    view.scenario = null;
    view.observations = [];
    closePopover();
  }
  Object.assign(store, {
    run: state.run,
    cursor: state.cursor,
    now: state.now,
    next: state.next,
    setup: state.setup,
    network: state.network,
    timing: state.timing,
    operators: state.operators,
    chain: state.chain,
    flights: state.flights,
  });
  const added = [];
  for (const event of state.events) {
    if (store.byId.has(event.id)) continue;
    store.events.push(event);
    store.byId.set(event.id, event);
    if (event.cause != null) {
      if (!store.children.has(event.cause)) store.children.set(event.cause, []);
      store.children.get(event.cause).push(event.id);
    }
    if (event.item !== null && event.item !== undefined) store.consumer.set(event.item, event.id);
    if (event.type === "tx") {
      for (const fact of event.facts) store.logs.set(readKey(fact), { source: event, reads: [] });
    } else if (event.log) {
      const key = readKey(event);
      const log = store.logs.get(key);
      if (!log.reads.length) view.openReads.add(key);
      log.reads.push(event);
    }
    added.push(event);
  }
  observe(added);
  const focus = view.focus;
  // An E3 just requested gets the focus once its request is on chain.
  if (view.awaiting !== null && !queuedRequest(view.awaiting)) {
    if (store.chain.some((r) => r.e3 === view.awaiting)) view.focus = view.awaiting;
    view.awaiting = null; // The request landed or was dropped.
  }
  if (view.focus === null || !store.chain.some((r) => r.e3 === view.focus)) {
    view.focus = store.chain.length ? store.chain[store.chain.length - 1].e3 : null;
  }
  if (view.selectedFlight !== null && !store.flights.some((f) => f.id === view.selectedFlight)) {
    view.selectedFlight = null;
  }
  const moved = layout();
  // Rows of the E3 in focus stand out, so a new focus redraws them.
  if (fresh || moved || view.focus !== focus) {
    renderRows();
  } else {
    appendRows(added, animate && prefs.view.motion && added.length <= 8);
  }
  renderHeads();
  renderBand(animate);
  renderControls();
  renderPanel();
  renderSettingsLive();
  if (added.length) followDelivery(added, animate);
  document.dispatchEvent(new CustomEvent("world", { detail: { added } }));
}

// ---- Layout -------------------------------------------------------------------------------

function focusRequest() {
  return store.chain.find((request) => request.e3 === view.focus) ?? null;
}

function laneIndex(lane) {
  if (lane === 0) return 0;
  const index = view.order.indexOf(lane);
  return index < 0 ? 0 : index + 1;
}

function laneX(lane) {
  return TIME_W + (laneIndex(lane) + 0.5) * view.laneW;
}

/// Fits the lanes to the board. Whether the geometry or the lane order changed.
function layout() {
  const board = $("board");
  // Each operator keeps its column when a committee is finalized or the focused E3 changes.
  const order = store.operators.map((op) => op.number).sort((a, b) => a - b);
  const lanes = order.length + 1;
  const available = board.clientWidth - TIME_W;
  // Leave room for the mark, its gap and the margins when bringing the label into view.
  board.style.setProperty("--label-room", `${Math.max(1, available - 42)}px`);
  const narrowest = order.length > DENSE_AFTER ? DENSE_LANE : MIN_LANE;
  const laneW = Math.max(narrowest, Math.min(MAX_LANE, Math.floor(available / lanes)));
  board.classList.toggle("dense", laneW < MIN_LANE);
  const width = Math.max(TIME_W + lanes * laneW, board.clientWidth);
  const rowH = parseFloat(getComputedStyle(board).getPropertyValue("--row-h"));
  const changed =
    laneW !== view.laneW || rowH !== view.rowH || width !== view.width || order.join() !== view.order.join();
  view.laneW = laneW;
  view.rowH = rowH;
  view.width = width;
  view.order = order;
  document.documentElement.style.setProperty("--lane-w", `${laneW}px`);
  return changed;
}

function scrollToEnd() {
  cancelGlide();
  const board = $("board");
  board.scrollTop = board.scrollHeight;
}

/// The board's own glide. The browser's smooth scroll stops when the lane cards or what is in
/// flight are redrawn, which every delivery does; this one sets the position each frame.
let glide = null;

function cancelGlide() {
  if (glide) cancelAnimationFrame(glide);
  glide = null;
}

/// Scrolls the board to `left` and `top`, gliding there over a quarter second unless `smooth` is
/// false or the reader prefers less motion.
function scrollBoard(left, top, smooth) {
  cancelGlide();
  const board = $("board");
  const still = matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (!smooth || still) {
    board.scrollTo(Math.max(0, left), Math.max(0, top));
    return;
  }
  const from = { left: board.scrollLeft, top: board.scrollTop, at: performance.now() };
  const frame = (now) => {
    const t = Math.min(1, (now - from.at) / 260);
    const ease = 1 - (1 - t) ** 3;
    board.scrollLeft = from.left + (Math.max(0, left) - from.left) * ease;
    board.scrollTop = from.top + (Math.max(0, top) - from.top) * ease;
    glide = t < 1 ? requestAnimationFrame(frame) : null;
  };
  glide = requestAnimationFrame(frame);
}

/// Shows what was just delivered, wherever the board is scrolled: brings its row into view, and
/// flashes the card of the node that took it. With Follow off, the view stays where it is, unless
/// it was already at the newest row.
function followDelivery(added, animate) {
  const last = added.findLast(visible);
  if (!last) return;
  if (!prefs.view.track) {
    if (view.follow) scrollToEnd();
    return;
  }
  view.follow = true;
  const quick = tourActive() || !prefs.view.motion || (view.playing && view.speed > 4);
  bringIntoView(last.id, quick ? "auto" : "smooth");
  if (animate && prefs.view.motion) flashCard(last.lane);
}

/// Scrolls the board as little as it takes to show a row: its mark and its words, and the mark of
/// the row that sent it when both fit on screen.
function bringIntoView(id, behavior = "smooth") {
  const index = view.rowOf.get(id);
  const event = store.byId.get(id);
  if (!event) return;
  const heading = view.folded.has(partKey(event))
    ? view.parts.get(partKey(event))
    : view.reads.get(readKey(event));
  const row = index === undefined ? heading : view.rows[index];
  if (!row) return;
  const board = $("board");
  const margin = 12;
  // Vertically, rows show between the cards and what is in flight.
  const heads = $("heads").offsetHeight;
  const band = $("band").offsetHeight;
  const y = heads + row.top;
  let top = board.scrollTop;
  if (y < top + heads + margin) top = y - heads - margin;
  else if (y + view.rowH > top + board.clientHeight - band - margin) {
    top = y + view.rowH - board.clientHeight + band + margin;
  }
  if (index === undefined) {
    scrollBoard(board.scrollLeft, top, false);
    return;
  }
  const left = labelScrollLeft(event, true);
  // A long way is a jump, not a glide.
  const far =
    Math.abs(top - board.scrollTop) > 2 * board.clientHeight ||
    Math.abs(left - board.scrollLeft) > 2 * board.clientWidth;
  scrollBoard(left, top, behavior === "smooth" && !far);
}

/// Keep the event name past the sticky time column. Show the lane card and sender if they fit.
function labelScrollLeft(event, withSender = false) {
  const board = $("board");
  const margin = 12;
  const x = laneX(event.lane);
  const half = view.laneW / 2;
  const label = view.rowEls.get(event.id).querySelector(".label");
  const start = label.offsetLeft;
  const end = start + label.offsetWidth;
  const room = board.clientWidth - TIME_W - 2 * margin;
  let from = Math.min(x - half, start);
  let to = Math.max(x + half, end);
  if (to - from > room) {
    from = Math.min(x - 5, start);
    to = Math.max(x + 5, end);
  }
  const cause = store.byId.get(event.cause);
  if (withSender && cause && view.rowOf.has(cause.id)) {
    const sender = laneX(cause.lane);
    if (Math.max(to, sender + 24) - Math.min(from, sender - 24) <= room) {
      from = Math.min(from, sender - 24);
      to = Math.max(to, sender + 24);
    }
  }
  if (from < board.scrollLeft + TIME_W + margin) return from - TIME_W - margin;
  if (to > board.scrollLeft + board.clientWidth - margin) return to - board.clientWidth + margin;
  return board.scrollLeft;
}

/// The card of the node that took the latest delivery flashes once.
function flashCard(lane) {
  const index = lane === 0 ? 0 : view.order.indexOf(lane) + 1;
  $("heads").querySelectorAll(".card")[index]?.classList.add("acted");
}

// ---- Rows ---------------------------------------------------------------------------------

function idleTick(event) {
  return (
    event.type === "step" &&
    event.input.kind === "tick" &&
    !event.part &&
    event.before === event.after &&
    !event.other_e3s?.length &&
    !event.deadlines.length &&
    !event.effects.length &&
    !event.stopped.length
  );
}

function visible(event) {
  if (event.setup) return event.type === "tx" || prefs.view.registry;
  if (!prefs.view.refused && event.type === "refused") return false;
  if (!prefs.view.ticks && idleTick(event)) return false;
  return true;
}

// A row belongs to its input, but its journal entry can also pass another E3's deadline.
function stepFor(event, e3) {
  if (event.type !== "step") return null;
  return event.e3 === e3 ? event : event.other_e3s?.find((other) => other.e3 === e3);
}

function quiet(event) {
  if (idleTick(event) || event.type === "refused") return true;
  return store.chain.length > 1 && event.e3 !== null && event.e3 !== view.focus && !stepFor(event, view.focus);
}

function renderRows() {
  view.rows = [];
  view.rowOf.clear();
  view.rowEls.clear();
  view.parts.clear();
  view.reads.clear();
  view.effectPoints.clear();
  view.height = 0;
  view.lastTime = null;
  $("rows").replaceChildren();
  $("wires").replaceChildren(svg("g", "settled"), svg("g", "pending"));
  appendRows(store.events, false);
  markSelection();
}

function partKey(event) {
  return event.part ? `${event.e3}:${event.part}` : null;
}

function readKey(event) {
  const log = event.log;
  return log ? `${log.chain_id}:${log.block}:${log.log_index}` : null;
}

// Each part gets one heading at its first delivery. Later deliveries of that part keep their
// actual positions. The same holds for readers of one log, even if a reader was down or late.
function foldHeading(fragment, key, read, event) {
  const open = read ? view.openReads.has(key) : !view.folded.has(key);
  const row = el("div", read ? "fold reads" : "fold part");
  row.style.top = `${view.height}px`;
  const button = el("button", "disclosure");
  button.type = "button";
  button.setAttribute("aria-expanded", String(open));
  const title = read ? event.input.name : PART_NAMES[event.part];
  const scope = !read && event.e3 !== null ? `E3 ${event.e3} · ` : "";
  const count = el("span", "fold-count");
  const controls = el("div", "fold-controls");
  row.append(el("span", "t", fmt(event.at)), controls);
  if (read) {
    const inspect = goto(event.id, title);
    inspect.classList.add("read-title");
    inspect.title = `Inspect ${operatorName(event.lane)}'s read of ${title}`;
    controls.append(inspect);
    button.setAttribute("aria-label", `${open ? "Fold" : "Show"} reads of ${title}`);
  } else {
    button.append(el("b", null, scope + title));
  }
  button.append(count);
  button.addEventListener("click", () => {
    const state = read ? view.openReads : view.folded;
    if (state.has(key)) state.delete(key);
    else state.add(key);
    const y = row.getBoundingClientRect().top;
    renderRows();
    const next = (read ? view.reads : view.parts).get(key);
    $("board").scrollTop += next.row.getBoundingClientRect().top - y;
    next.button.focus({ preventScroll: true });
  });
  controls.append(button);
  fragment.append(row);
  const heading = { row, button, count, top: view.height, n: 0, first: event };
  if (read && open) {
    // A recovering reader can be thousands of rows away from the others.
    const jump = el("select", "read-jump");
    jump.setAttribute("aria-label", "Go to a read of this chain fact");
    jump.append(new Option("Go to a read…", ""));
    jump.addEventListener("change", () => {
      if (jump.value) select(Number(jump.value), { scroll: true });
      jump.value = "";
    });
    controls.append(jump);
    heading.jump = jump;
  }
  view.height += view.rowH;
  return heading;
}

function countRead(group, event) {
  group.n++;
  const when = event.at === group.first.at ? "" : ` · ${fmt(group.first.at)}–${fmt(event.at)} s`;
  group.count.textContent = `${group.n} ${group.n === 1 ? "read" : "reads"}${when}`;
  group.jump?.append(new Option(`${operatorName(event.lane)} at ${fmt(event.at)} s`, event.id));
}

function appendRows(events, animate) {
  const fragment = document.createDocumentFragment();
  const wires = $("wires").querySelector(".settled");
  const fresh = [];
  for (const event of events) {
    if (!visible(event) && event.id !== view.selected) continue;
    const part = partKey(event);
    const read = readKey(event);
    const group = view.parts.get(part);
    const reads = view.reads.get(read);
    if (group) {
      group.count.textContent = `${fmt(++group.n)} rows`;
      if (view.folded.has(part)) continue;
    }
    if (reads) {
      countRead(reads, event);
      if (!view.openReads.has(read)) continue;
    }
    const gap = view.lastTime !== null ? event.at - view.lastTime : 0;
    if (gap > GAP_SECS) {
      fragment.append(gapMarker(view.height, gap));
      view.height += GAP_H;
    }
    const newTime = event.at !== view.lastTime;
    view.lastTime = event.at;
    if (part && !group) {
      const heading = foldHeading(fragment, part, false, event);
      heading.n = 1;
      heading.count.textContent = "1 row";
      heading.button.title = "Fold or show every row of this part. Other parts keep their places in time.";
      view.parts.set(part, heading);
      if (view.folded.has(part)) continue;
    }
    if (read && !reads) {
      const heading = foldHeading(fragment, read, true, event);
      view.reads.set(read, heading);
      countRead(heading, event);
      if (!view.openReads.has(read)) continue;
    }
    const top = view.height;
    const index = view.rows.length;
    view.rows.push({ event, top });
    view.rowOf.set(event.id, index);
    const row = rowElement(event, top, newTime || read !== null, animate);
    view.rowEls.set(event.id, row);
    fragment.append(row);
    view.height = top + view.rowH;
    const parents = sources(event);
    if (parents.has(view.selected)) row.classList.add("related");
    for (const source of parents) {
      const wire = wireFor(event, source);
      if (wire) {
        wires.append(wire);
        if (animate) fresh.push(wire);
      }
    }
    if (view.expandedSteps.has(event.id)) appendStepBranches(event, fragment, wires);
  }
  $("rows").append(fragment);
  size();
  drawPending();
  for (const wire of fresh) travel(wire);
}

function size() {
  const height = view.height + 30;
  const body = $("body");
  body.style.width = `${view.width}px`;
  body.style.minHeight = `${height}px`;
  $("rows").style.height = `${height}px`;
  const wires = $("wires");
  wires.setAttribute("width", view.width);
  wires.setAttribute("height", height);
}

function gapMarker(top, gap) {
  const node = el("div", "gap", `${seconds(gap)} later`);
  node.style.top = `${top}px`;
  node.style.width = `${view.width}px`;
  return node;
}

function markClass(event) {
  switch (event.type) {
    case "step":
      return event.input.kind;
    case "tx":
      if (!event.accepted) return "tx rejected";
      return event.facts.length ? "tx" : "tx empty";
    default:
      return event.type;
  }
}

/// A Shares announcement, a fetched Shares message and an answer from the signer are distinct
/// inputs. Use the same names at both ends of a wire and while a delivery is still queued.
function deliveryName(event) {
  const label = event.input ?? event;
  const kind = label.input_kind ?? label.kind;
  if (["announced", "peer", "signed", "fetched", "fetch_failed"].includes(kind)) {
    return `${variantName(kind)} ${label.name}`;
  }
  return label.name ?? variantName(event.type);
}

function rowElement(event, top, newTime, fresh) {
  const row = el("div", "row");
  row.style.top = `${top}px`;
  row.style.width = `${view.width}px`;
  row.dataset.id = event.id;
  if (fresh) row.classList.add("fresh");
  if (quiet(event)) row.classList.add("quiet");
  const time = el("span", newTime ? "t new" : "t", newTime ? fmt(event.at) : "");
  const x = laneX(event.lane);
  const mark = el("span", `mark ${markClass(event)}`);
  mark.style.left = `${x}px`;
  const kind = event.type === "step" ? event.input.kind : event.type;
  mark.setAttribute("role", "img");
  mark.setAttribute("aria-label", `${operatorName(event.lane)}: ${variantName(kind)}`);
  const name = deliveryName(event);
  const label = el("button", "label", name);
  label.type = "button";
  label.setAttribute("aria-label", `${name} · ${operatorName(event.lane)} at ${fmt(event.at)} s`);
  const expands = event.type === "step" && (event.proofs?.length || event.deadlines.length || event.effects.length);
  const right = view.width - x;
  const onRight = right >= x - TIME_W || right > 300;
  const side = onRight ? "left" : "right";
  const start = onRight ? x : right;
  const room = onRight ? right : x - TIME_W;
  row.append(time, mark);
  if (expands) {
    const open = view.expandedSteps.has(event.id);
    const toggle = el("button", "branch-toggle", open ? "▾" : "▸");
    toggle.type = "button";
    toggle.style[side] = `${start + 6}px`;
    toggle.setAttribute("aria-expanded", String(open));
    const contents = event.proofs?.length ? "proofs and effects" : "effects";
    toggle.title = `${open ? "Hide" : "Show"} ${contents} for ${name} · ${operatorName(event.lane)}`;
    toggle.setAttribute("aria-label", toggle.title);
    toggle.addEventListener("click", (click) => {
      click.stopPropagation();
      if (open) view.expandedSteps.delete(event.id);
      else view.expandedSteps.add(event.id);
      renderRows();
      select(event.id);
      view.rowEls.get(event.id).querySelector(".branch-toggle").focus({ preventScroll: true });
    });
    row.append(toggle);
  }
  const gap = expands ? 28 : 12;
  label.classList.toggle("end", !onRight);
  label.style[side] = `${start + gap}px`;
  label.style.maxWidth = `min(${room - gap - 8}px, var(--label-room))`;
  row.append(label);
  row.addEventListener("click", () => select(event.id));
  return row;
}

/// Local branches belong to the parent journal entry. They have no clock, event ID or queue item
/// of their own. An effect that dispatched work is the origin of the wire to its actual delivery.
function appendStepBranches(event, fragment, wires) {
  const parent = point(view.rows[view.rowOf.get(event.id)]);
  const side = parent.x + 300 < view.width ? 1 : -1;
  const branch = (kind, text, target) => {
    const tip = { x: parent.x + side * 18, y: view.height + view.rowH / 2 };
    const button = el("button", `branch-label ${kind}`);
    button.type = "button";
    button.textContent = text;
    button.title = `${text} · inspect in this journal entry`;
    button.style.top = `${view.height}px`;
    button.style[side === 1 ? "left" : "right"] = `${(side === 1 ? tip.x : view.width - tip.x) + 10}px`;
    button.style.maxWidth = `${(side === 1 ? view.width - tip.x : tip.x - TIME_W) - 12}px`;
    button.addEventListener("click", () => inspectBranch(event, target));
    fragment.append(button);
    view.height += view.rowH;
    return tip;
  };
  const connect = (kind, path) => {
    const wire = svg("path", `wire ${kind} local-branch`);
    wire.setAttribute("d", path);
    wire.dataset.from = event.id;
    if (event.id === view.selected) wire.classList.add("hot");
    wires.append(wire);
  };
  const stem = (tip) => `M${parent.x},${parent.y} V${tip.y} H${tip.x}`;
  const forSigning = [];
  for (const [i, proof] of (event.proofs ?? []).entries()) {
    const tip = branch("proof", `${proof.name} · ${proof.subject}`, `proof-${event.id}-${i}`);
    connect("job", stem(tip));
    if (proof.sign_index != null) forSigning.push(tip);
  }
  const signing = event.effects.find((effect) => effect.kind === "sign" && effect.e3 === event.e3);
  for (const effect of [...event.deadlines, ...event.effects]) {
    const text = [labelCode(effect), effect.detail].filter(Boolean).join(" · ");
    const tip = branch("effect-branch", text, `effect-${effect.key}`);
    connect("other", stem(tip));
    if (effect.kind === "gossip") {
      view.effectPoints.set(`${event.id}:${effect.key}`, tip);
    } else {
      for (const id of effect.items) view.effectPoints.set(id, tip);
    }
    if (effect === signing) {
      for (const p of forSigning) {
        connect("signature", `M${p.x},${p.y} h${side * 5} V${tip.y} H${tip.x}`);
      }
    }
  }
}

/// The playground's snake_case tags as the code spells them: `fetch_blobs` is `FetchBlobs`.
function variantName(tag) {
  return tag.replace(/(?:^|_)([a-z])/g, (_, letter) => letter.toUpperCase());
}

// ---- Wires --------------------------------------------------------------------------------

function wireKind(event) {
  switch (event.type) {
    case "step":
      return (
        {
          chain: "chain",
          announced: "message",
          peer: "blobs",
          fetch_failed: "blobs",
          job: "job",
          signed: "signature",
          fetched: "ciphertext",
          eligibility: "eligibility",
        }[event.input.kind] ?? "other"
      );
    case "tx":
      return "tx";
    case "refused":
      return "message";
    case "lost":
      return "lost";
    default:
      return "other";
  }
}

function point(row) {
  return { x: laneX(row.event.lane), y: row.top + view.rowH / 2 };
}

function curve(a, b) {
  if (Math.abs(a.x - b.x) < 1) {
    const x = a.x + 11;
    return `M${a.x + 6},${a.y} H${x} V${b.y} H${b.x + 6}`;
  }
  const dy = b.y - a.y;
  return `M${a.x},${a.y} C${a.x},${a.y + dy * 0.55} ${b.x},${b.y - dy * 0.45} ${b.x},${b.y}`;
}

function sources(event) {
  const ids = new Set();
  if (event.cause != null) ids.add(event.cause);
  if (event.log) ids.add(store.logs.get(readKey(event)).source.id);
  return ids;
}

function wireStart(row, item, gossipKey) {
  const key = gossipKey == null ? item : `${row.event.id}:${gossipKey}`;
  return view.effectPoints.get(key) ?? point(row);
}

function wireFor(event, source) {
  const from = view.rowOf.get(source);
  const to = view.rowOf.get(event.id);
  if (from === undefined || to === undefined) return null;
  const path = svg("path", `wire ${wireKind(event)}`);
  const start = wireStart(view.rows[from], event.item, event.gossip_key);
  path.setAttribute("d", curve(start, point(view.rows[to])));
  path.dataset.from = source;
  path.dataset.to = event.id;
  if (source === view.selected || event.id === view.selected) path.classList.add("hot");
  return path;
}

const FLIGHT_WIRE = {
  chain: "chain",
  gossip: "message",
  job: "job",
  signature: "signature",
  blobs: "blobs",
  ciphertext: "ciphertext",
  eligibility: "eligibility",
  tx: "tx",
  caught_up: "other",
  tick: "other",
  setting: "other",
};

/// A pending wire ends at the foot of its destination lane. A catch-up read also links back to
/// the same confirmed log that its peers read, even when a restart queued the delivery.
function drawPending() {
  const group = $("wires").querySelector(".pending");
  if (!group) return;
  const bottom = view.height + 14;
  const paths = [];
  for (const flight of store.flights) {
    for (const source of sources(flight)) {
      const from = view.rowOf.get(source);
      if (from === undefined) continue;
      const a = wireStart(view.rows[from], flight.id, flight.gossip_key);
      const b = { x: laneX(flight.lane), y: bottom };
      const path = svg("path", `wire pending ${FLIGHT_WIRE[flight.kind] ?? "other"}`);
      path.setAttribute("d", curve(a, b));
      path.dataset.from = source;
      path.dataset.flight = flight.id;
      if (source === view.selected || flight.id === view.selectedFlight) path.classList.add("hot");
      paths.push(path);
    }
  }
  group.replaceChildren(...paths);
}

const WIRE_COLOR = {
  chain: "--chain",
  tx: "--chain",
  ciphertext: "--chain",
  eligibility: "--chain",
  message: "--msg",
  blobs: "--msg",
  job: "--job",
  signature: "--sign",
  lost: "--fault",
  other: "--muted",
};

/// A dot runs along a new wire, from the sender's row to the row that took it.
function travel(path) {
  const length = path.getTotalLength();
  if (!length || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const kind = [...path.classList].find((name) => WIRE_COLOR[name]) ?? "other";
  const dot = svg("circle", "traveller");
  dot.setAttribute("r", 4.5);
  dot.style.fill = `var(${WIRE_COLOR[kind]})`;
  $("wires").append(dot);
  const duration = Math.max(160, Math.min(520, 1100 / view.speed));
  const start = performance.now();
  const ease = (t) => 1 - (1 - t) * (1 - t);
  const frame = (now) => {
    const t = Math.min(1, (now - start) / duration);
    const at = path.getPointAtLength(length * ease(t));
    dot.setAttribute("cx", at.x);
    dot.setAttribute("cy", at.y);
    if (t < 1) requestAnimationFrame(frame);
    else dot.remove();
  };
  requestAnimationFrame(frame);
}

// ---- Selection ----------------------------------------------------------------------------

/// The events that delivered what `event` sent.
function consequences(event) {
  const ids = new Set(store.children.get(event.id));
  for (const fact of event.facts ?? []) {
    for (const read of store.logs.get(readKey(fact)).reads) ids.add(read.id);
  }
  return [...ids];
}

function select(id, { scroll = false, tab = "step" } = {}) {
  const previous = store.byId.get(view.selected);
  const event = store.byId.get(id);
  if (id !== null && !event) return;
  const rebuild = (previous && !visible(previous)) || (event && !view.rowOf.has(id));
  if (event) {
    view.folded.delete(partKey(event));
    if (event.log) view.openReads.add(readKey(event));
  }
  if (view.selected !== id) {
    view.proof = null;
    view.inspection = null;
    view.fields.clear();
  }
  view.selected = id;
  if (tab && view.tab !== tab) {
    view.tab = tab;
    view.panelKey = null;
  }
  if (rebuild) renderRows();
  else {
    markSelection();
    drawPending();
  }
  renderPanel();
  renderHeads();
  if (scroll && id !== null) reveal(id);
}

/// Scrolls the board so a row sits in the middle of the lanes, between the cards and what is in
/// flight, with its own lane in view. The tour needs it in place at once.
function reveal(id, behavior = "smooth") {
  const index = view.rowOf.get(id);
  if (index === undefined) return;
  view.follow = false;
  const board = $("board");
  const between = board.clientHeight - $("heads").offsetHeight - $("band").offsetHeight;
  const top = view.rows[index].top + view.rowH / 2 - between / 2;
  scrollBoard(labelScrollLeft(view.rows[index].event), top, behavior === "smooth");
}

function markSelection() {
  for (const row of $("rows").querySelectorAll(".row.selected, .row.related")) {
    row.classList.remove("selected", "related");
  }
  const id = view.selected;
  $("board").classList.toggle("focused", id !== null);
  for (const wire of $("wires").querySelectorAll(".settled .wire")) {
    const hot =
      id !== null && (Number(wire.dataset.from) === id || Number(wire.dataset.to) === id);
    wire.classList.toggle("hot", hot);
  }
  const event = store.byId.get(id);
  if (!event) return;
  view.rowEls.get(id)?.classList.add("selected");
  for (const other of [...sources(event), ...consequences(event)]) {
    view.rowEls.get(other)?.classList.add("related");
  }
}

function neighbour(id, direction, sameLane) {
  const at = store.byId.get(id);
  if (!at) return null;
  // IDs start at one and count every event, including those inside a fold.
  for (let i = id - 1 + direction; i >= 0 && i < store.events.length; i += direction) {
    const event = store.events[i];
    if (visible(event) && (!sameLane || event.lane === at.lane)) return event.id;
  }
  return null;
}

// ---- Lane heads ---------------------------------------------------------------------------

function renderHeads() {
  const heads = $("heads");
  heads.style.width = `${view.width}px`;
  const corner = el("div", "corner");
  const now = el("div", "current-time", `${fmt(store.now)} s`);
  now.setAttribute("role", "timer");
  now.setAttribute("aria-label", "Virtual time");
  corner.append(el("span", "eyebrow", "time"), now, el("small", "work-status", "Working…"));
  const selectedLane = store.byId.get(view.selected)?.lane;
  const operators = view.order
    .map((number) => store.operators.find((op) => op.number === number))
    .filter(Boolean);
  heads.replaceChildren(
    corner,
    chainCard(selectedLane === 0),
    ...operators.map((op) => operatorCard(op, selectedLane === op.number)),
  );
}

/// The places on a node's track, and the part of the E3 each belongs to.
const TRACK = ["ticket", "encryption key", "dealt shares", "roster", "secret key share and share of the public key", "decryption", "done"];
const PARTS = { selection: [0, 0], dkg: [1, 4], decryption: [5, 5], end: [6, 6] };

/// A row of segments: those before `from` done, those from `from` to `to` current (or failed),
/// and the rest still ahead. `off` marks every segment as one the node takes no part in.
function trackBar(names, { from = 0, to = from, failed = false, done = false, off = false } = {}) {
  const bar = el("div", "track");
  names.forEach((name, index) => {
    const seg = el("span", "seg");
    if (off) seg.classList.add("off");
    else if (done || index < from) seg.classList.add("done");
    else if (index <= to) seg.classList.add(failed ? "failed" : "now");
    bar.append(seg);
  });
  bar.title = names.join(" → ");
  return bar;
}

/// Where an E3 is: the phase it is in (`PHASES.length` once complete), and whether it failed there.
function phaseOf(request) {
  const reached = new Map(request.stages);
  const index = PHASES.findIndex((phase) => !reached.has(phase.to));
  const current = index < 0 ? PHASES.length : index;
  const failed = request.stage === "Failed";
  const label = failed ? "Failed" : (PHASES[current]?.name ?? "Complete");
  return { reached, current, failed, label };
}

/// The E3 timeline: how long each phase took, how it ended and the total.
function phaseRows(request) {
  const { reached, current, failed } = phaseOf(request);
  const failedAt = reached.get("Failed");
  const by = {
    KeyPublished: request.key_by && `key published by op ${request.key_by}`,
    Complete: request.plaintext_by && `result published by op ${request.plaintext_by}`,
  };
  const rows = PHASES.map((phase, index) => {
    const start = reached.get(phase.from);
    const end = reached.get(phase.to);
    if (index < current) {
      const detail = [`${fmt(start)} → ${fmt(end)}`, by[phase.to] || phase.ends];
      return { name: phase.name, state: "done", took: seconds(end - start), detail };
    }
    if (index > current) return { name: phase.name, state: "later", took: null, detail: [] };
    if (failed) {
      const detail = [`${fmt(start)} → ${fmt(failedAt)}`, `failed: ${request.failure_words}`];
      return { name: phase.name, state: "failed", took: seconds(failedAt - start), detail };
    }
    const took = `${seconds(store.now - start)} so far`;
    const detail = [`since ${fmt(start)}`, `times out after ${fmt(request.deadline)}`];
    return { name: phase.name, state: "now", took, detail };
  });
  const start = request.requested_at;
  let total;
  if (failed) {
    const detail = [`${fmt(start)} → ${fmt(failedAt)}`];
    if (request.settled) detail.push("settled");
    if (request.released) detail.push("released");
    total = { name: "Failed", state: "failed", took: seconds(failedAt - start), detail };
  } else if (current === PHASES.length) {
    const end = reached.get("Complete");
    const detail = [`${fmt(start)} → ${fmt(end)}`, "from the request to the result"];
    total = { name: "Complete", state: "done", took: seconds(end - start), detail };
  } else {
    const detail = [`${seconds(store.now - start)} since the request`];
    total = { name: "Complete", state: "later", took: null, detail };
  }
  return { rows, total };
}

/// An E3's four phases as a track: those it finished done, the one it is in lit, or red if it
/// failed there.
function stageBar(request) {
  const { current, failed } = phaseOf(request);
  const done = current === PHASES.length;
  return trackBar(PHASE_NAMES, { from: current, to: current, failed, done });
}

function chainCard(selected) {
  const card = el("div", selected ? "card chain-card selected" : "card chain-card");
  const head = el("div", "node-head");
  const request = el("button", "card-action", "+ E3");
  request.type = "button";
  request.title = "Request another E3, on the terms in Settings";
  request.addEventListener("click", requestE3);
  head.append(el("span", "chain-icon", "◆"), el("b", null, "Chain"), request);
  card.append(head, el("div", "node-meta", `block ${fmt(store.now)}`));
  const focused = focusRequest();
  if (!focused) {
    card.append(el("div", "node-role", "no E3 yet"), trackBar(PHASE_NAMES, { off: true }));
    return card;
  }
  card.append(
    el("div", "node-role", `E3 ${focused.e3} · ${phaseOf(focused).label}`),
    stageBar(focused),
  );
  const over = ["Complete", "Failed"].includes(focused.stage);
  const note = over
    ? `${focused.holders.length || "no"} node${focused.holders.length === 1 ? "" : "s"} still hold it`
    : `times out after ${fmt(focused.deadline)}`;
  card.append(el("div", "track-label", note));
  return card;
}

/// What the operator is to the focused E3: its badge, and its role in words.
function standing(op, request, mine) {
  if (!request) return { badge: ["·", "candidate"], words: "waiting for a request" };
  if (mine?.party !== null && mine?.party !== undefined) {
    const words = [mine.party === 0 ? "first aggregator" : "member"];
    if (mine.roster) words.push("on the roster");
    if (mine.expelled) words.push("expelled");
    const kind = mine.expelled ? "expelled" : "member";
    return { badge: [`P${mine.party}`, kind], words: words.join(" · ") };
  }
  if (request.committee.length) return { badge: ["–", "outside"], words: "not selected" };
  if (op.draining) return { badge: ["·", "candidate"], words: "draining: no ticket" };
  return { badge: ["·", "candidate"], words: mine?.ticket ? "ticket in" : "candidate" };
}

/// Where the operator is with the focused E3: its track, and a few words.
function whereabouts(op, request, mine) {
  if (!request) return [trackBar(TRACK, { off: true }), el("div", "track-label", "no E3 yet")];
  const progress = mine?.progress;
  if (progress) {
    const [first, last] = PARTS[progress.part] ?? [progress.step, progress.step];
    const bar = progress.failed
      ? trackBar(TRACK, { from: first, to: last, failed: true })
      : trackBar(TRACK, { from: progress.step, done: progress.part === "end" });
    // A node that is down stays where it stopped, greyed out.
    if (!op.up) bar.classList.add("frozen");
    const words = op.up ? progress.label : `stopped at ${progress.label}`;
    const label = el("div", progress.failed ? "track-label failed" : "track-label", words);
    label.title = words;
    return [bar, label];
  }
  if (mine?.ended && mine.party === null && request.committee.length) {
    return [trackBar(TRACK, { off: true }), el("div", "track-label", "left out by the lottery")];
  }
  if (mine?.ended) {
    const failed = request.stage === "Failed";
    const bar = failed
      ? trackBar(TRACK, { from: TRACK.length - 1, failed: true })
      : trackBar(TRACK, { done: true });
    return [bar, el("div", "track-label", failed ? "let the failed E3 go" : "done: let the E3 go")];
  }
  const words = op.up ? "holds nothing for it yet" : "down";
  return [trackBar(TRACK, { off: true }), el("div", "track-label", words)];
}

function link(number) {
  return store.network?.links.find((l) => l.operator === number);
}

function operatorCard(op, selected) {
  const request = focusRequest();
  const mine = op.e3s.find((e) => e.e3 === request?.e3);
  const { badge, words } = standing(op, request, mine);
  const classes = ["card", "node"];
  if (selected) classes.push("selected");
  if (!op.up) classes.push("down");
  if (badge[1] === "outside") classes.push("outside");
  const card = el("div", classes.join(" "));

  const head = el("div", "node-head");
  const party = el("span", `badge-party ${badge[1]}`, badge[0]);
  party.title =
    badge[1] === "member" || badge[1] === "expelled"
      ? `Party ${mine.party} of E3 ${request.e3}: its index in the committee`
      : words;
  const name = el("button", "card-name", `op ${op.number}`);
  name.type = "button";
  name.title = `${op.address}\nFaults, settings and outbox`;
  name.addEventListener("click", (event) => operatorMenu(op.number, event.currentTarget));
  const [state, text] = !op.up
    ? ["down", "down"]
    : op.recovering
      ? ["recovering", "catching up"]
      : ["", "up"];
  const status = el("span", `status ${state}`);
  status.append(el("span", `dot ${state}`), el("span", "word", text));
  status.title = !op.up
    ? "Down: gossip to it is lost; it reads what it missed when it starts again"
    : op.recovering
      ? "Up, and catching up with the chain before it runs what it still owes"
      : "Up and running";
  head.append(party, name, status);

  const role = el("div", "node-role", words);
  role.title = words;
  card.append(head, role, ...whereabouts(op, request, mine));

  const badges = el("div", "badges");
  const own = link(op.number);
  if (request?.key_by === op.number) badges.append(el("span", "badge sign", "published the key"));
  if (request?.plaintext_by === op.number) {
    badges.append(el("span", "badge sign", "published the plaintext"));
  }
  if (op.stalled) badges.append(el("span", "badge fault", "writer stalled"));
  if (op.faulty) badges.append(el("span", "badge fault", "cheats"));
  if (op.draining) badges.append(el("span", "badge chain", "draining"));
  if (!op.active) badges.append(el("span", "badge fault", "inactive"));
  if (op.tickets === 0) badges.append(el("span", "badge chain", "no tickets"));
  if (op.lag) badges.append(el("span", "badge chain", `reads ${op.lag} s late`));
  if (own?.cut) badges.append(el("span", "badge fault", "cut off"));
  if (own?.latency) badges.append(el("span", "badge chain", `+${own.latency} s link`));
  if (own?.drop) badges.append(el("span", "badge chain", `${Math.round(own.drop * 100)}% lost`));
  if (badges.childElementCount) card.append(badges);
  return card;
}

// ---- The delivery queue -------------------------------------------------------------------

function flightRoute(flight) {
  const scope = flight.e3 == null ? "" : ` · E3 ${flight.e3}`;
  const note = flight.unavailable ? ` · ${flight.unavailable}` : "";
  return `${flight.source} → ${operatorName(flight.lane)}${scope}${note}`;
}

function nextDelivery(flight) {
  const note = flight.unavailable ? ` · ${flight.unavailable}` : "";
  return `${deliveryName(flight)} → ${operatorName(flight.lane)} at ${fmt(flight.due)} s${note}`;
}

function showFlight(id) {
  const index = store.flights.findIndex((f) => f.id === id);
  if (index < 0) return;
  view.selectedFlight = id;
  view.queueLimit = Math.max(view.queueLimit, index + 1);
  showTab("flight");
  $("panel").querySelector(".action-bar").focus({ preventScroll: true });
  $("panel").scrollTop = 0;
  renderBand(false);
  drawPending();
}

function renderBand(animate) {
  const band = $("band");
  band.style.width = `${view.width}px`;
  const corner = el("button", "corner queue-link");
  corner.type = "button";
  corner.title = "Open all scheduled deliveries in order";
  corner.append(el("span", "eyebrow", "Queue"), el("b", null, fmt(store.flights.length)));
  corner.addEventListener("click", () => {
    view.sections.add("queue-list");
    showTab("flight");
  });
  const lanes = [0, ...view.order];
  const next = store.flights[0]?.id;
  const cells = lanes.map((lane) => {
    const cell = el("div", "band-cell");
    const flights = store.flights.filter((flight) => flight.lane === lane);
    for (const flight of flights.slice(0, 2)) {
      const chip = el("button", `chip ${flight.kind}`);
      chip.type = "button";
      if (flight.id === next) chip.classList.add("next");
      if (flight.id === view.selectedFlight) chip.classList.add("selected");
      if (animate && !view.seenFlights.has(flight.id)) chip.classList.add("arrived");
      if (flight.id === next) chip.append(el("b", "next-badge", "Next"));
      chip.append(el("span", "what", deliveryName(flight)), el("span", "due", `${fmt(flight.due)} s`));
      chip.title = `${flight.words}\n${flightRoute(flight)}\nDue at ${fmt(flight.due)} s. Open in the delivery queue.`;
      chip.addEventListener("click", () => showFlight(flight.id));
      chip.addEventListener("mouseenter", () => hoverFlight(flight, true));
      chip.addEventListener("mouseleave", () => hoverFlight(flight, false));
      cell.append(chip);
    }
    if (flights.length > 2) {
      const more = el("button", "more", `+${flights.length - 2} queued`);
      more.type = "button";
      more.addEventListener("click", () => {
        view.sections.add("queue-list");
        showFlight(flights[2].id);
      });
      cell.append(more);
    }
    return cell;
  });
  for (const flight of store.flights) view.seenFlights.add(flight.id);
  band.replaceChildren(corner, ...cells);
}

function hoverFlight(flight, on) {
  for (const wire of $("wires").querySelectorAll(`.pending .wire[data-flight="${flight.id}"]`)) {
    wire.classList.toggle("hot", on || Number(wire.dataset.from) === view.selected || flight.id === view.selectedFlight);
  }
  if (flight.cause !== null) view.rowEls.get(flight.cause)?.classList.toggle("related", on);
}

const ACTION_TEXT = {
  expedite: "Make due now",
  duplicate: "Duplicate",
  drop: "Drop",
  fail: "Fail the fetch",
};

const DELAYS = [
  [10, "10 s"],
  [60, "1 min"],
  [600, "10 min"],
  [3600, "1 h"],
];

/// The actions an item in flight takes, in one bar: what to do with it is a choice, not a list.
function flightActions(flight) {
  const actions = el("div", "actions");
  const act = (action, secs = 0) => () => send({ op: "act", item: flight.id, action, secs });
  for (const action of flight.actions) {
    if (action === "delay") {
      const wrap = el("span", "delay");
      const choose = el("select");
      choose.setAttribute("aria-label", "Delay duration");
      for (const [secs, text] of DELAYS) {
        const option = el("option", null, text);
        option.value = secs;
        choose.append(option);
      }
      const button = el("button", null, "Delay by");
      button.type = "button";
      button.addEventListener("click", () => {
        closePopover();
        act("delay", Number(choose.value))();
      });
      wrap.append(button, choose);
      actions.append(wrap);
      continue;
    }
    const button = actionButton(ACTION_TEXT[action] ?? action, act(action));
    button.dataset.flightAction = action;
    actions.append(button);
  }
  return actions;
}

// ---- Controls -----------------------------------------------------------------------------

/// Enables a control or not. A disabled one says why in its tooltip.
function able(node, on, why, hint) {
  node.disabled = !on;
  node.title = on ? hint : why;
}

/// The request on its way to the chain, or the first one due if no E3 is named.
function queuedRequest(e3 = null) {
  return store.flights.find((f) => f.kind === "tx" && f.name === "RequestE3" && (e3 === null || f.e3 === e3));
}

function runTarget() {
  return view.awaiting ?? view.focus ?? queuedRequest()?.e3 ?? null;
}

/// Why a "Run to" entry has nothing to run to, or `null` when it has.
function unreachable(spec, e3) {
  const [kind, value] = spec.split(":");
  if (!["fact", "stage", "ended"].includes(kind)) return null;
  if (e3 === null) return "No E3 yet.";
  const request = store.chain.find((r) => r.e3 === e3);
  if (!request) return queuedRequest(e3) ? null : `E3 ${e3} is not queued or on chain.`;
  if (kind === "fact") return request.can_log_fact === false ? `E3 ${e3} has no further chain fact.` : null;
  if (kind === "ended") return request.ended ? `Every node has let E3 ${e3} go.` : null;
  if (new Map(request.stages).has(value)) return `E3 ${e3} is past it.`;
  if (["Complete", "Failed"].includes(request.stage)) return `E3 ${e3} is over.`;
  return null;
}

function renderControls() {
  const idle = store.next === null;
  const waiting = blocked();
  if (idle && view.playing) {
    view.playing = false;
  }

  $("deliver").setAttribute("aria-busy", String(waiting));
  const unavailable = waiting ? "Working…" : idle ? "The delivery queue is empty." : null;
  const manual = view.playing ? "Playing: pause first." : unavailable;
  able($("step"), !manual, manual, "Deliver the first item in the queue (→ or N)");
  able(
    $("play"),
    view.playing || !unavailable,
    unavailable,
    view.playing ? "Pause (space)" : "Deliver one thing after another (space)",
  );
  $("play").setAttribute("aria-pressed", String(view.playing));
  $("play").textContent = view.playing ? "Pause" : "Play";
  const e3 = runTarget();
  const reason = manual ?? unreachable("ended", e3);
  able(
    $("run-e3"),
    !reason,
    reason,
    `Run E3 ${e3} until every node has let it go, then show its result`,
  );
  $("run-menu").querySelector(".menu-note").textContent = e3 === null
    ? "No E3 to run to a milestone."
    : `Deliver until E3 ${e3}…`;
  for (const item of $("run-menu").querySelectorAll("[data-run]")) {
    const reason = manual ?? unreachable(item.dataset.run, e3);
    able(item, !reason, reason, "");
  }
  if ($("follow")) $("follow").checked = prefs.view.track;
  able(
    $("restart"),
    !waiting,
    "Working…",
    $("restart").classList.contains("armed")
      ? "Click again to start over: the world you have is lost"
      : "Start again from time 0 with the same operators, seed and first E3, and the current network and timing",
  );
}

function stopPlaying() {
  if (!view.playing) return;
  view.playing = false;
  renderControls();
}

async function play() {
  if (view.playing) return stopPlaying();
  if (store.next === null || blocked()) return;
  const owner = {};
  view.player = owner;
  view.playing = true;
  renderControls();
  const mine = () => view.playing && view.player === owner;
  while (mine()) {
    const reply = await send({ op: "step", count: 1 }, { animate: true });
    if (!mine()) return;
    if (!reply || !reply.ok || !reply.ran || reply.ran.steps === 0) break;
    await new Promise((resolve) => setTimeout(resolve, 1000 / view.speed));
  }
  if (view.player === owner) stopPlaying();
}

async function step() {
  if (store.next === null || view.playing || blocked()) return null;
  const reply = await send({ op: "step", count: 1 }, { animate: true });
  const item = reply?.stepped;
  if (!item) return reply;
  const id = store.consumer.get(item.id);
  if (id !== undefined && view.tab === "step") {
    select(id);
    if (prefs.view.track) bringIntoView(id);
  } else if (id === undefined && item.unavailable) {
    toast(`${nextDelivery(item)}. No entry was journaled.`);
  }
  return reply;
}

/// Follow on: the board shows each delivery. Off: it stays where it is. Turned on, it goes to the
/// latest one at once.
function toggleFollow() {
  prefs.view.track = !prefs.view.track;
  savePrefs();
  renderControls();
  const last = store.events.findLast(visible);
  if (prefs.view.track && last) {
    view.follow = true;
    bringIntoView(last.id);
  }
}

/// Runs this world again from time 0, after a second click: the first one arms the key.
async function startOver() {
  // Before the world first answers, the page knows neither its time nor its setup.
  if (store.run === null) await queue;
  if (store.run === null) return;
  const key = $("restart");
  if (store.now > 1 && !key.classList.contains("armed")) {
    key.classList.add("armed");
    key.textContent = "Confirm start over";
    renderControls();
    clearTimeout(view.disarm);
    view.disarm = setTimeout(disarm, 3000);
    return;
  }
  disarm();
  closeMenu();
  stopPlaying();
  const reply = await send({
    op: "reset",
    setup: { ...store.setup, network: store.network, timing: store.timing },
  });
  if (reply?.ok) toast("The same world again, from time 0.");
}

function disarm() {
  clearTimeout(view.disarm);
  $("restart").classList.remove("armed");
  $("restart").textContent = "Start over";
  renderControls();
}

async function runTo(spec, e3 = runTarget()) {
  const [kind, value] = spec.split(":");
  const until = {
    fact: { kind: "fact", e3 },
    stage: { kind: "stage", e3, stage: value },
    ended: { kind: "ended", e3 },
    time: { kind: "time", at: store.now + Number(value) },
    idle: { kind: "idle" },
  }[kind];
  stopPlaying();
  const reply = await send({ op: "run", until });
  if (reply?.ok && reply.ran) {
    const { steps, reached } = reply.ran;
    toast(
      reached
        ? `Delivered ${fmt(steps)} things.`
        : `Stopped after ${fmt(steps)} deliveries without getting there.`,
      !reached,
    );
  }
  return reply;
}

// ---- Menus and popovers -------------------------------------------------------------------

function closeMenu() {
  $("menu").hidePopover();
}

/// Tab stays in the dialog, and the board and tour do not act on its keystrokes.
function setUpDialog(dialog, first, last, close) {
  last.addEventListener("click", close);
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) close();
  });
  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  dialog.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (event.key !== "Tab" || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.target === (event.shiftKey ? first : last)) {
      event.preventDefault();
      (event.shiftKey ? last : first).focus();
    }
  });
}

/// A tablist's arrow keys, Home and End move along its tabs that can be chosen, and choose the one
/// they reach. They stop there: on the board, the right arrow delivers the next thing in flight.
function tablistKeys(list, choose) {
  list.addEventListener("keydown", (event) => {
    const moves = { ArrowLeft: -1, ArrowRight: 1, Home: "first", End: "last" };
    const move = moves[event.key];
    if (move === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    const tabs = [...list.querySelectorAll('[role="tab"]')].filter((tab) => !tab.disabled);
    if (!tabs.length) return;
    const at = tabs.indexOf(document.activeElement);
    const next =
      move === "first"
        ? 0
        : move === "last"
          ? tabs.length - 1
          : (Math.max(at, 0) + move + tabs.length) % tabs.length;
    tabs[next].focus();
    choose(tabs[next].value);
  });
}

function closePopover() {
  const pop = $("popover");
  pop.hidden = true;
  pop.classList.remove("wide");
  if (view.selectedFlight !== null && view.tab !== "flight") {
    view.selectedFlight = null;
    renderBand(false);
    drawPending();
  }
}

/// Opens the popover by `anchor`: an element, or where one was before the page redrew it.
function openPopover(anchor, children, wide = false) {
  const pop = $("popover");
  pop.replaceChildren(...children.filter(Boolean));
  pop.classList.toggle("wide", wide);
  pop.style.maxHeight = "";
  pop.hidden = false;
  const box = anchor instanceof Element ? anchor.getBoundingClientRect() : anchor;
  const width = pop.offsetWidth;
  const height = pop.offsetHeight;
  const left = Math.min(box.left, window.innerWidth - width - 12);
  let top = box.bottom + 6;
  if (top + height > window.innerHeight - 12) top = Math.max(12, box.top - height - 6);
  pop.style.left = `${Math.max(12, left)}px`;
  pop.style.top = `${top}px`;
  pop.style.maxHeight = `${window.innerHeight - top - 12}px`;
}

function actionButton(text, handler) {
  const button = el("button", null, text);
  button.type = "button";
  button.addEventListener("click", async () => {
    closePopover();
    await handler();
  });
  return button;
}

/// A button that shows whether its setting is on.
function toggle(text, on, handler) {
  const button = actionButton(text, handler);
  button.setAttribute("aria-pressed", String(on));
  return button;
}

/// Changes one operator's own link in the network's settings, as the settings drawer does.
function setLink(number, change) {
  return changeLink(number, change);
}

function operatorMenu(number, anchor) {
  const op = store.operators.find((o) => o.number === number);
  if (!op) return;
  closeMenu();
  const own = link(number);
  const process = el("div", "actions");
  if (op.up) {
    process.append(
      actionButton("Crash and restart", () => fault({ op: "crash", operator: number }, "restart")),
      actionButton("Take down", () => send({ op: "down", operator: number })),
    );
  } else {
    process.append(
      actionButton("Bring back up", () => fault({ op: "up", operator: number }, "restart")),
    );
  }
  const protocol = el("div", "actions");
  protocol.append(
    toggle("Deal failing shares", op.faulty, () =>
      send({ op: "cheat", operator: number, on: !op.faulty }),
    ),
    toggle("Drain", op.draining, () => send({ op: "drain", operator: number, on: !op.draining })),
  );
  // A node takes its drain setting as an input: one that is down cannot.
  const drain = protocol.lastChild;
  able(drain, op.up, "It is down: bring it back up first", "Take no new E3, and finish the ones it holds");
  const chain = el("div", "actions");
  chain.append(
    toggle("Stall its writer", op.stalled, () =>
      send({ op: "stall", operator: number, on: !op.stalled }),
    ),
  );
  for (const secs of [0, 30, 300]) {
    const text = secs ? `reads ${secs} s late` : "reads on time";
    const choice = toggle(text, op.lag === secs, () => send({ op: "lag", operator: number, secs }));
    choice.disabled = op.lag === secs;
    chain.append(choice);
  }
  const network = el("div", "actions");
  network.append(
    toggle("Cut off", Boolean(own?.cut), () => setLink(number, { cut: !own?.cut })),
    actionButton("Its link…", () => openSettings("network")),
  );
  const tickets = el("input");
  tickets.type = "number";
  tickets.min = 0;
  tickets.max = 1000;
  tickets.value = op.tickets;
  const set = actionButton("Set", () =>
    send({ op: "registry", operator: number, tickets: Number(tickets.value) }),
  );
  // Set is for a new balance: the one it holds needs no call.
  const changed = () => {
    const value = Number(tickets.value);
    const valid = tickets.value !== "" && Number.isInteger(value) && value >= 0 && value <= 1000;
    able(set, valid && value !== op.tickets, valid ? `It holds ${op.tickets} already` : "0 to 1,000", `Give it ${value} tickets`);
  };
  tickets.addEventListener("input", changed);
  changed();
  const active = toggle("Active", op.active, () =>
    send({ op: "registry", operator: number, active: !op.active }),
  );
  active.title = op.active
    ? "Active: it may hold a seat. Click to deactivate it"
    : "Inactive: it holds no seat. Click to activate it";
  const registry = el("div", "field-inline");
  registry.append(el("span", null, "Tickets"), tickets, set, active);
  openPopover(
    anchor,
    [
      el("h4", null, `op ${number} · ${op.short}`),
      section("operator-work", "Journal & outbox", `step ${op.steps}`, [
        p(`Snapshot ${op.snapshot !== null ? `after step ${op.snapshot}` : "not taken yet"}; ${op.since_snapshot} entries since snapshot or start.`),
        p(op.next_deadline !== null ? `Next wake-up: ${fmt(op.next_deadline)} s.` : "No wake-up scheduled."),
        el("b", null, `Work still owed (${op.outbox.length})`), outboxList(op.outbox),
      ]),
      section("operator-controls", "Faults & settings", null, [
        el("span", "eyebrow group-title", "Its process"), process,
        el("span", "eyebrow group-title", "What it does"), protocol,
        el("span", "eyebrow group-title", "Its chain access"), chain,
        el("span", "eyebrow group-title", "Its network"), network,
        el("span", "eyebrow group-title", "In the registry, from the next request"), registry,
        line(book(BOOK.crash), " ", book(BOOK.draining)),
      ]),
    ],
    true,
  );
}

/// Sends a fault, then shows the event it caused.
async function fault(command, type) {
  const reply = await send(command);
  if (!reply?.ok) return reply;
  const last = [...store.events].reverse().find((event) => event.type === type);
  if (last) select(last.id, { scroll: true });
  return reply;
}

// ---- Requests, worlds and scenarios -------------------------------------------------------

async function requestE3() {
  const reply = await send({ op: "request", terms: structuredClone(prefs.terms) });
  if (!reply?.ok) return;
  view.awaiting = reply.requested;
  renderControls();
  toast(
    `E3 ${reply.requested} is requested. Its call lands in a second, and the page follows it from then on.`,
  );
}

/// A new world from the settings, or from `overrides` for a scenario.
async function reset(overrides = {}) {
  stopPlaying();
  const setup = {
    ...prefs.world,
    terms: prefs.terms,
    network: drawer.network ?? store.network ?? undefined,
    timing: drawer.timing ?? store.timing ?? undefined,
    ...overrides,
  };
  // A link to an operator the new world does not have would stop it from starting.
  if (setup.network) {
    const links = setup.network.links.filter((link) => link.operator <= setup.operators);
    setup.network = { ...setup.network, links };
  }
  return send({ op: "reset", setup });
}

/// Defaults for a scenario: the world it is told with, whatever the settings say.
const PLAIN = {
  operators: 4,
  seed: 7,
  snapshot_every: 10,
  tickets: 10,
  terms: {
    size: "minimum",
    compute: 300,
    seed: 4,
    tickets: 99,
    dkg: 10000,
    compute_window: 3600,
    decryption_window: 3600,
  },
  network: { latency: { min: 1, max: 1 }, drop: 0, duplicate: 0, links: [] },
  timing: {
    proving: { min: 1, max: 1 },
    checking: { min: 1, max: 1 },
    fetching: { min: 1, max: 1 },
    inclusion: { min: 1, max: 1 },
  },
};

function party(index) {
  return store.chain.find((request) => request.e3 === 1)?.committee[index];
}

async function until(until) {
  return send({ op: "run", until });
}

// Scenarios start E3 1. Match the actual log, work request or delivery; a call alone does
// not prove anything was published. Node-wide events (restart, catch-up, drain) have no E3.
function logged(name, test = () => true) {
  return (e) => e.e3 === 1 && e.type === "tx" && e.accepted && e.facts.some((fact) => fact.name === name && test(fact));
}

function asked(kind, name, test = () => true) {
  return (e) => e.type === "step" && [...e.deadlines, ...e.effects].some(
    (effect) => effect.e3 === 1 && effect.kind === kind && effect.name === name && test(effect),
  );
}

function watchFor(text, link, matches) {
  return { text, link, matches };
}

function rosterWithoutThird(e) {
  const request = store.chain.find((r) => r.e3 === 1);
  return logged("KeyPublished")(e) && request?.roster.length > 0 && !request.roster.includes(party(2));
}

const SCENARIOS = [
  {
    id: "quiet",
    title: "A quiet E3",
    text: "Four operators, a Minimum committee, nothing goes wrong. Step from the request to the plaintext.",
    watch: [
      watchFor("Op 4 reads the committee seed and submits its ticket.", BOOK.trace,
        (e) => e.lane === 4 && e.input?.name === "SeedReady" && asked("submit", "SubmitTicket")(e)),
      watchFor("The chain chooses the committee.", BOOK.finalize, logged("CommitteeFinalized")),
      watchFor("Party 0 gets its dealer proofs back in one SharesMade result.", BOOK.trace,
        (e) => e.lane === party(0) && e.input?.name === "SharesMade" && asked("sign", "DealerProofs")(e)),
      watchFor("A dealer sends encrypted shares to its peers.", BOOK.shares, asked("gossip", "Shares")),
      watchFor("A member accepts the roster of dealers whose shares count.", BOOK.roster, asked("note", "RosterAccepted")),
      watchFor("The chain accepts the committee key.", BOOK.committeeKey, logged("KeyPublished")),
      watchFor("The chain accepts the plaintext.", BOOK.plaintext, logged("StageChanged", (f) => f.detail === "Complete")),
    ],
    run: async () => {
      must(await reset(PLAIN));
      return "Press Step. The first rows are the request, the seed, and each node's ticket.";
    },
  },
  {
    id: "aggregator-crash",
    title: "Crash the aggregator in the middle of the DKG",
    text: "The first member in committee order, party 0, crashes while dealing its shares. Its journal rebuilds its state; its outbox keeps the work it had yet to finish.",
    watch: [
      watchFor("Replay rebuilds the state the aggregator stopped in.", BOOK.restart,
        (e) => e.type === "restart" && e.lane === party(0) && e.matches === true),
      watchFor("After catching up, it starts dealing its shares again.", BOOK.outbox,
        (e) => e.type === "caught_up" && e.lane === party(0) && e.owed.some((fx) => fx.e3 === 1 && fx.name === "MakeShares")),
      watchFor("The committee key reaches the chain.", BOOK.committeeKey, logged("KeyPublished")),
    ],
    run: async () => {
      must(await reset(PLAIN));
      must(await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" }));
      must(await until({ kind: "time", at: 106 }));
      must(await fault({ op: "crash", operator: party(0) }, "restart"));
      return `op ${party(0)} crashed while its shares were being dealt. Once the reader has caught up, the outbox runs the job again.`;
    },
  },
  {
    id: "dealer-cheats",
    title: "A dealer cheats",
    text: "Party 1 deals shares with a failing proof. The others check the evidence and vote; the chain can expel the dealer.",
    watch: [
      watchFor("A recipient finds a failing proof in the shares it was dealt.", BOOK.accusations,
        (e) => e.e3 === 1 && e.input?.name === "SharesChecked" && asked("note", "ProofFailed")(e)),
      watchFor("A member gets its vote signed and sends it with the accusation.", BOOK.voters,
        (e) => e.e3 === 1 && e.input?.kind === "signed" && e.input.name === "Vote" && asked("gossip", "Accusation")(e)),
      watchFor("A member asks its writer to propose a slash with the collected votes.", BOOK.accusations, asked("submit", "ProposeSlash")),
      watchFor("The chain logs party 1’s expulsion.", BOOK.expulsion,
        logged("MemberExpelled", (f) => f.detail === `op ${party(1)}`)),
    ],
    run: async () => {
      must(await reset(PLAIN));
      must(await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" }));
      must(await send({ op: "cheat", operator: party(1), on: true }));
      return `op ${party(1)} will deal shares with a failing proof. Follow the accusation and votes in Watch.`;
    },
  },
  {
    id: "writer-stalls",
    title: "The key publisher's writer stalls",
    text: "Party 0 makes the key but cannot reach the chain. After its 40-minute budget, the next member publishes.",
    watch: [
      watchFor("The first aggregator asks to publish; its writer holds the call.", BOOK.outbox,
        (e) => e.lane === party(0) && asked("submit", "PublishCommittee", (fx) => fx.status === "held")(e)),
      watchFor("Another member takes over on its own clock.", BOOK.failover,
        (e) => stepFor(e, 1)?.handovers?.some((h) => h.part === "dkg-8" && h.took_over)),
      watchFor("The chain accepts a different member’s key publication.", BOOK.committeeKey,
        (e) => logged("KeyPublished")(e) && e.from_lane !== party(0)),
    ],
    run: async () => {
      must(await reset(PLAIN));
      must(await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" }));
      must(await send({ op: "stall", operator: party(0), on: true }));
      return `op ${party(0)}'s calls now stay in its outbox. Run to "has its key published" to see who takes over.`;
    },
  },
  {
    id: "member-down",
    title: "A member is down through the DKG",
    text: "Party 2 goes down as the committee forms. Run to the published key to see which dealers contributed to it, then bring the member back up from its lane.",
    watch: [
      watchFor("Party 2 goes down.", BOOK.crash, (e) => e.type === "offline" && e.lane === party(2)),
      watchFor("A message for that member is lost while it is down.", BOOK.resend,
        (e) => e.e3 === 1 && e.type === "lost" && e.lane === party(2) && e.reason === "it was down"),
      watchFor("The chain accepts a key whose roster leaves party 2 out.", BOOK.roster, rosterWithoutThird),
      watchFor("After you bring it back up, its reader catches up.", BOOK.restart,
        (e) => e.type === "caught_up" && e.lane === party(2)),
    ],
    run: async () => {
      must(await reset(PLAIN));
      must(await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" }));
      must(await send({ op: "down", operator: party(2) }));
      return `op ${party(2)} is down: gossip to it is lost. Bring it back up from its menu, and watch it catch up.`;
    },
  },
  {
    id: "network-split",
    title: "The network splits",
    text: "Party 2 is cut off from the others, but keeps running. Its messages never cross, and the roster forms without it.",
    watch: [
      watchFor("The split stops a message on its way to or from party 2.", BOOK.resend,
        (e) => e.e3 === 1 && e.type === "lost" && e.reason.includes("split") && [e.lane, e.input.from].includes(party(2))),
      watchFor("The isolated member still runs its own timer.", BOOK.clock,
        (e) => e.input?.kind === "tick" && e.lane === party(2) && e.e3 === 1 && e.part?.startsWith("dkg-")),
      watchFor("The published roster leaves the isolated member out.", BOOK.roster, rosterWithoutThird),
    ],
    run: async () => {
      must(await reset(PLAIN));
      must(await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" }));
      must(await setLink(party(2), { cut: true }));
      return `op ${party(2)} is on the other side of a split: look for "the network is split" in its lane.`;
    },
  },
  {
    id: "operator-drains",
    title: "An operator drains",
    text: "op 4 takes no new E3 before the seed arrives, so it submits no ticket and another operator gets its seat.",
    watch: [
      watchFor("op 4 takes the instruction to stop accepting new E3s.", BOOK.draining,
        (e) => e.lane === 4 && e.input?.kind === "drain" && e.input.detail === "take new E3s: false"),
      watchFor("Another operator submits a ticket.", BOOK.selection,
        (e) => e.lane !== 4 && asked("submit", "SubmitTicket")(e)),
      watchFor("The committee forms without op 4.", BOOK.finalize,
        (e) => logged("CommitteeFinalized")(e) && !store.chain.find((r) => r.e3 === 1).committee.includes(4)),
    ],
    run: async () => {
      must(await reset(PLAIN));
      must(await send({ op: "drain", operator: 4, on: true }));
      return "op 4 drains: step through the seed and the tickets, then look at the committee.";
    },
  },
  {
    id: "slow-proofs",
    title: "Slow proofs",
    text: "Making a proof takes 2 to 10 minutes; checking one takes seconds. Watch how long the committee waits for each.",
    watch: [
      watchFor("An encryption key and its proof come back at least two minutes after they were requested.", BOOK.proving,
        (e) => e.e3 === 1 && e.input?.name === "EncryptionKeyMade" && e.at - e.sent >= 120),
      watchFor("Another member checks an encryption key in seconds.", BOOK.keys,
        (e) => e.e3 === 1 && e.input?.name === "EncryptionKeyChecked" && e.at - e.sent < 60),
      watchFor("The committee key is accepted on chain.", BOOK.committeeKey, logged("KeyPublished")),
    ],
    run: async () => {
      const timing = { ...PLAIN.timing, proving: { min: 120, max: 600 } };
      must(await reset({ ...PLAIN, timing }));
      return 'Run to "has its key published": the gaps between rows are the proofs being made.';
    },
  },
  {
    id: "no-ciphertext",
    title: "The requester never computes",
    text: "The key is published but no ciphertext comes. The nodes mark the E3 failed in turns, settle it, and let it go.",
    watch: [
      watchFor("The key is published; the ciphertext is due next.", BOOK.decryption, logged("KeyPublished")),
      watchFor("The computation deadline passes and the chain logs the failure.", BOOK.turns,
        logged("Failed", (f) => f.detail === "ComputeTimeout")),
      watchFor("The chain settles the failure.", BOOK.fails, logged("FailureSettled")),
      watchFor("A member lets the failed E3 go.", BOOK.leaving,
        (e) => {
          const change = stepFor(e, 1);
          return change?.before === "the E3 failed" && change.after === null;
        }),
    ],
    run: async () => {
      must(await reset({ ...PLAIN, terms: { ...PLAIN.terms, compute: null } }));
      return 'Run to "fails", then to "is let go by every node".';
    },
  },
  {
    id: "lossy-micro",
    title: "A lossy network and a Micro committee",
    text: "Nine of ten operators form the committee. Gossip can be lost, delayed or delivered twice. A sender repeats messages that are still useful.",
    watch: [
      watchFor("The network loses a message.", BOOK.resend, (e) => e.e3 === 1 && e.type === "lost" && e.reason === "the network lost it"),
      watchFor("A node sends a previously announced message again.", BOOK.resend,
        (e) => e.type === "step" && [...e.deadlines, ...e.effects].some((fx) => fx.e3 === 1 && fx.repeated)),
      watchFor("The chain accepts the committee key.", BOOK.committeeKey, logged("KeyPublished")),
      watchFor("The committee publishes the plaintext.", BOOK.plaintext, logged("StageChanged", (f) => f.detail === "Complete")),
    ],
    run: async () => {
      const network = { ...PLAIN.network, latency: { min: 1, max: 3 }, drop: 0.1, duplicate: 0.2 };
      const terms = { ...PLAIN.terms, size: "micro" };
      must(await reset({ ...PLAIN, operators: 10, terms, network }));
      return "Look for red crosses on the wires: messages that never arrived.";
    },
  },
  {
    id: "small-committee",
    title: "A Small committee",
    text: "The lottery seats 19 of 22 operators, 14 dealers contribute to the key, and 10 shares decrypt. Use Run to for the thousands of deliveries.",
    watch: [
      watchFor("The chain chooses 19 members.", BOOK.finalize,
        (e) => logged("CommitteeFinalized")(e) && store.chain.find((r) => r.e3 === 1).committee.length === 19),
      watchFor("The published key names a roster of 14 dealers.", BOOK.committeeKey,
        (e) => logged("KeyPublished")(e) && store.chain.find((r) => r.e3 === 1).roster.length === 14),
      watchFor("The aggregator starts combining ten checked decryption shares.", BOOK.plaintext,
        (e) => asked("run", "AggregatePlaintext")(e) && store.chain.find((r) => r.e3 === 1).t === 9),
    ],
    run: async () => {
      must(await reset({ ...PLAIN, operators: 22, terms: { ...PLAIN.terms, size: "small" } }));
      return 'Run to "has its committee", then to "has its key published". Each member checks the 18 others, so the DKG takes thousands of deliveries.';
    },
  },
];

function observe(events) {
  if (!view.scenario) return;
  view.scenario.watch.forEach((item, index) => {
    if (view.observations[index]) return;
    const seen = events.find((e) => !e.setup && item.matches(e));
    if (seen) view.observations[index] = seen.id;
  });
}

function followScenario(scenario) {
  view.scenario = scenario;
  view.observations = [];
  observe(store.events);
  if (WORLD === "server") {
    try {
      sessionStorage.setItem("playground-scenario", JSON.stringify({ run: store.run, id: scenario.id }));
    } catch {}
  }
  showTab("watch");
}

/// Scenarios run one at a time: each sets up its world in several commands, which another scenario
/// started meanwhile must not come between.
let scenarios = Promise.resolve();
function runScenario(scenario) {
  const run = scenarios.then(async () => {
    const message = await scenario.run();
    followScenario(scenario);
    return message;
  }).catch((error) => {
    if (!(error instanceof SetupStopped)) throw error;
    // A command the world refused said why already; a run that stopped short says it here.
    if (error.message) toast(error.message, true);
    return null;
  });
  scenarios = run.catch(() => null);
  return run;
}

/// A scenario's setup stops at the first command the world refuses, or at a run that stops short
/// of where the scenario starts: its instructions would describe a world that is not there.
class SetupStopped extends Error {}

function must(reply) {
  if (!reply?.ok) throw new SetupStopped();
  if (reply.ran && !reply.ran.reached) {
    throw new SetupStopped("The scenario stopped: the world did not get to where it starts.");
  }
  return reply;
}

function renderScenarios() {
  const menu = $("scenario-menu");
  menu.append(p("Each one starts a new world, sets the scene and pauses.", "menu-note"));
  for (const scenario of SCENARIOS) {
    const button = el("button", "menu-item");
    button.type = "button";
    button.append(scenario.title, el("small", null, scenario.text));
    button.addEventListener("click", async () => {
      closeMenu();
      const message = await runScenario(scenario);
      if (message) toast(message);
    });
    menu.append(button);
  }
}

/// The book's "See it run" links start a scenario: `/#scenario/dealer-cheats`. This tab names
/// itself, so that each of those links reuses it.
function setUpLinks() {
  window.name = "e3-playground";
  window.addEventListener("hashchange", openLinkedScenario);
  if (WORLD === "server" && !location.hash) {
    // A reload on the desktop reattaches to the same server world. A WebAssembly tab starts fresh.
    try {
      const saved = JSON.parse(sessionStorage.getItem("playground-scenario"));
      if (saved?.run === store.run) {
        const scenario = SCENARIOS.find((s) => s.id === saved.id);
        if (scenario) followScenario(scenario);
      }
    } catch {}
  }
  return openLinkedScenario();
}

async function openLinkedScenario() {
  const id = location.hash.match(/^#scenario\/([\w-]+)$/)?.[1];
  if (!id) return;
  // The link goes first: a reload must not start the scenario again over the world it made.
  history.replaceState(null, "", location.pathname + location.search);
  const scenario = SCENARIOS.find((candidate) => candidate.id === id);
  if (!scenario) return toast(`The playground has no scenario "${id}".`, true);
  if (tourActive()) endTour();
  closeMenu();
  const message = await runScenario(scenario);
  if (message) toast(message);
}

/// Follows another E3 on the board, lane cards and inspector.
function focusOn(e3) {
  view.focus = e3;
  view.awaiting = null;
  layout();
  renderRows();
  renderHeads();
  renderBand(false);
  renderControls();
  view.panelKey = null;
  renderPanel();
}

// ---- Wiring the page ----------------------------------------------------------------------

function help(open) {
  const dialog = $("help");
  if (dialog.open === open) return;
  if (open) {
    closeMenu();
    dialog.showModal();
    $("help-tour").focus();
  } else {
    dialog.close();
    $("menu-button").focus();
  }
}

function setUp() {
  $("step").addEventListener("click", step);
  $("play").addEventListener("click", play);
  $("run-e3").addEventListener("click", async () => {
    const e3 = runTarget();
    // A replay can start with several requests in flight. Follow the one this click runs.
    if (queuedRequest(e3)) view.awaiting = e3;
    const reply = await runTo("ended", e3);
    if (reply?.ok && reply.ran?.reached && view.focus === e3) showTab("e3");
  });
  $("restart").addEventListener("click", startOver);
  view.speed = prefs.view.speed ?? 2;
  $("focus").addEventListener("change", (event) => focusOn(Number(event.target.value)));
  // The menu is a viewport popover; place it below however many lines the top bar needs.
  const menu = $("menu");
  new ResizeObserver(([entry]) => {
    menu.style.setProperty("--masthead-height", `${entry.borderBoxSize[0].blockSize}px`);
  }).observe($("masthead"));
  menu.addEventListener("beforetoggle", (event) => {
    if (event.newState !== "closed") return;
    for (const group of menu.querySelectorAll("details[open]")) group.open = false;
    if ($("restart").classList.contains("armed")) disarm();
  });
  menu.querySelector("a").addEventListener("click", closeMenu);
  for (const button of document.querySelectorAll("[data-run]")) {
    button.addEventListener("click", () => {
      closeMenu();
      runTo(button.dataset.run);
    });
  }
  document.addEventListener("click", (event) => {
    if (!event.target.closest("#popover, .chip, .card-name, #tour")) closePopover();
  });
  $("tabs").addEventListener("click", (event) => {
    if (event.target.value) showTab(event.target.value);
  });
  tablistKeys($("tabs"), showTab);
  $("legend").append(...legendList().childNodes);
  $("help-button").addEventListener("click", () => help(true));
  setUpDialog($("help"), $("help-tour"), $("help-close"), () => help(false));
  const board = $("board");
  board.addEventListener("scroll", () => {
    view.follow = board.scrollHeight - board.scrollTop - board.clientHeight < 60;
  });
  for (const type of ["wheel", "touchstart", "pointerdown"]) {
    board.addEventListener(type, cancelGlide, { passive: true });
  }
  let resizing = null;
  window.addEventListener("resize", () => {
    clearTimeout(resizing);
    resizing = setTimeout(() => {
      if (layout()) {
        renderRows();
        renderHeads();
        renderBand(false);
      }
    }, 120);
  });
  document.addEventListener("keydown", (event) => {
    if ($("menu").matches(":popover-open") || $("help").open || $("share").open) return;
    if (!$("settings").hidden && event.key === "Escape") return closeSettings();
    if (event.target.closest("input, select, textarea") || event.metaKey || event.ctrlKey) return;
    if (event.altKey || tourActive()) return;
    // A focused button takes space and Enter itself: the shortcut would act twice.
    if ((event.key === " " || event.key === "Enter") && event.target.closest("button, summary")) return;
    if (event.key === "Escape") {
      closePopover();
      if (view.selected !== null) select(null);
    } else if (event.key === "ArrowRight" || event.key === "n") {
      event.preventDefault();
      step();
    } else if (event.key === " ") {
      event.preventDefault();
      play();
    } else if (event.key === "j" || event.key === "k") {
      const direction = event.key === "j" ? 1 : -1;
      const id =
        view.selected === null
          ? store.events.findLast(visible)?.id
          : neighbour(view.selected, direction, false);
      if (id !== null && id !== undefined) select(id, { scroll: true });
    } else if (event.key === "f") {
      toggleFollow();
    } else if (event.key === "?") {
      help(true);
    }
  });
  renderScenarios();
  setUpSettings();
  setUpTour();
  layout();
  // The first state is read in the commands' line: no command's answer comes before it, and
  // none is overtaken by it.
  const loaded = queue.then(load);
  queue = loaded.catch(() => null);
  loaded.then(setUpLinks);
}

document.addEventListener("DOMContentLoaded", setUp);
