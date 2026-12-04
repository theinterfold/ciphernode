"use strict";

// The playground's page. The server holds the world; this page draws it and sends commands.
// Each column is a lane (the chain, then one per operator), time runs down, and each row is one
// thing the world delivered. Wires join a row to the row that sent what it delivered.
//
// The page's scripts share one scope: this one draws the lanes and holds the state,
// inspector.js fills the panel on the right, settings.js the settings drawer, tour.js the tour.

const $ = (id) => document.getElementById(id);
const ROW_H = 26;
const GAP_H = 18;
const TIME_W = 66;
const MIN_LANE = 150;
const MAX_LANE = 250;
/// With more operators than this, lanes narrow down to `DENSE_LANE` to fit more on screen.
const DENSE_AFTER = 12;
const DENSE_LANE = 118;
/// Time jumps longer than this get a marker between rows.
const GAP_SECS = 60;
const STAGES = ["Requested", "CommitteeFinalized", "KeyPublished", "CiphertextReady", "Complete"];
const STAGE_NAMES = {
  Requested: "Requested",
  CommitteeFinalized: "Committee",
  KeyPublished: "Key",
  CiphertextReady: "Ciphertext",
  Complete: "Complete",
  Failed: "Failed",
};

/// Sections of the book that explain what the page shows, beside the ones the server sends with
/// each value.
const BOOK = {
  step: ["03-the-machine", "one-step", "3 · One step"],
  effects: ["03-the-machine", "effects", "3 · Effects"],
  commit: ["04-durability", "one-step-one-transaction", "4 · One step, one transaction"],
  outbox: ["04-durability", "the-outbox", "4 · The outbox"],
  restart: ["04-durability", "a-restart", "4 · A restart"],
  crash: ["04-durability", "what-a-crash-costs", "4 · What a crash costs"],
  selection: ["06-selection", "from-request-to-ticket", "6 · From request to ticket"],
  finalize: ["06-selection", "after-the-ticket-deadline", "6 · After the ticket deadline"],
  draining: ["06-selection", "draining", "6 · Draining"],
  registry: ["06-selection", "the-nodes-copy-of-the-registry", "6 · The node's registry"],
  rule: ["07-messages", "one-rule-decides-what-happens-to-a-message", "7 · One rule decides"],
  admission: ["07-messages", "admission-who-may-say-what", "7 · Admission"],
  hold: ["07-messages", "the-hold-waiting-for-the-chain", "7 · The hold"],
  fetching: ["07-messages", "fetching-the-blobs", "7 · Fetching the blobs"],
  resend: ["07-messages", "sending-again", "7 · Sending again"],
  dkg: ["08-dkg", "the-eight-steps", "8 · The eight steps"],
  keys: ["08-dkg", "1-encryption-key", "8.1 · Encryption key"],
  shares: ["08-dkg", "2-shares", "8.2 · Shares"],
  ready: ["08-dkg", "3-ready", "8.3 · Ready"],
  roster: ["08-dkg", "4-the-roster", "8.4 · The roster"],
  committeeKey: ["08-dkg", "8-the-committee-key", "8.8 · The committee key"],
  failover: ["08-dkg", "failover", "8 · Failover"],
  decryption: ["09-decryption", "the-steps", "9 · The steps"],
  plaintext: ["09-decryption", "the-plaintext", "9 · The plaintext"],
  accusations: ["10-accusations", "from-a-fault-to-a-slash", "10 · From a fault to a slash"],
  owed: ["11-endings", "how-long-an-effect-is-owed", "11 · How long an effect is owed"],
  turns: ["11-endings", "duties-and-turns", "11 · Duties and turns"],
  leaving: ["11-endings", "leaving", "11 · Leaving"],
  stages: ["01-what-a-ciphernode-does", "the-stages-of-an-e3", "1 · The stages of an E3"],
  chain: ["13-chain", "the-chain-adapter", "13 · The chain adapter"],
  sim: ["17-testing", "the-simulator", "17 · The simulator"],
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
};

const view = {
  focus: null,
  /// An E3 requested from the page and not on chain yet.
  awaiting: null,
  selected: null,
  tab: "step",
  rows: [],
  rowOf: new Map(),
  rowEls: new Map(),
  height: 0,
  width: 0,
  laneW: 170,
  /// The operators in lane order.
  order: [],
  lastTime: null,
  follow: true,
  playing: false,
  speed: 2,
  seenFlights: new Set(),
  selectedFlight: null,
  panelKey: null,
  inspection: null,
  /// The inspector's sections that are open.
  sections: new Set(["effects"]),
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
  anchor.href = `/explorer/#book/${page}/${section}`;
  anchor.target = "_blank";
  anchor.rel = "noopener";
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
  queue = queue.then(() => post(command, options)).catch(() => null);
  return queue;
}

let busy = 0;
let busyTimer = null;

/// A command that takes a while says so where the next delivery is shown: a Small committee's
/// run to its key is thousands of steps.
function working(on) {
  busy += on ? 1 : -1;
  clearTimeout(busyTimer);
  if (busy > 0) {
    busyTimer = setTimeout(() => {
      $("next").textContent = "working…";
      document.body.classList.add("busy");
    }, 300);
  } else {
    document.body.classList.remove("busy");
    renderControls();
  }
}

async function post(command, options) {
  working(true);
  try {
    return await deliver(command, options);
  } finally {
    working(false);
  }
}

async function deliver(command, { animate = false, quiet = false } = {}) {
  let reply;
  try {
    const response = await fetch("/api/command", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ since: store.cursor, run: store.run ?? 0, command }),
    });
    reply = await response.json();
  } catch {
    toast("The playground does not answer. Is e3-playground still running?", true);
    stopPlaying();
    return null;
  }
  if (reply.state) absorb(reply.state, animate);
  if (!reply.ok && !quiet) toast(reply.error ?? "That did not work.", true);
  return reply;
}

async function load() {
  try {
    const response = await fetch(`/api/state?since=${store.cursor}&run=${store.run ?? 0}`);
    absorb(await response.json(), false);
  } catch {
    toast("The playground does not answer. Is e3-playground still running?", true);
  }
}

function absorb(state, animate) {
  const fresh = state.run !== store.run;
  if (fresh) {
    store.events = [];
    store.byId.clear();
    store.consumer.clear();
    view.selected = null;
    view.focus = null;
    view.awaiting = null;
    view.seenFlights.clear();
    view.selectedFlight = null;
    view.inspection = null;
    view.panelKey = null;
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
    if (event.item !== null && event.item !== undefined) store.consumer.set(event.item, event.id);
    added.push(event);
  }
  const focus = view.focus;
  // An E3 just requested gets the focus once its request is on chain.
  if (view.awaiting !== null && store.chain.some((r) => r.e3 === view.awaiting)) {
    view.focus = view.awaiting;
    view.awaiting = null;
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
  if (view.follow && added.length) scrollToEnd();
  document.dispatchEvent(new CustomEvent("world", { detail: { added } }));
}

// ---- Layout -------------------------------------------------------------------------------

function focusRequest() {
  return store.chain.find((request) => request.e3 === view.focus) ?? null;
}

/// The operators in lane order: the focused E3's committee in party order, then the others.
function laneOrder() {
  const numbers = store.operators.map((op) => op.number);
  const request = focusRequest();
  if (prefs.view.order !== "party" || !request || !request.committee.length) return numbers;
  const members = request.committee.filter((n) => numbers.includes(n));
  return [...members, ...numbers.filter((n) => !members.includes(n))];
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
  const order = laneOrder();
  const lanes = order.length + 1;
  const available = board.clientWidth - TIME_W;
  const narrowest = order.length > DENSE_AFTER ? DENSE_LANE : MIN_LANE;
  const laneW = Math.max(narrowest, Math.min(MAX_LANE, Math.floor(available / lanes)));
  board.classList.toggle("dense", laneW < MIN_LANE);
  const width = Math.max(TIME_W + lanes * laneW, board.clientWidth);
  const changed =
    laneW !== view.laneW || width !== view.width || order.join() !== view.order.join();
  view.laneW = laneW;
  view.width = width;
  view.order = order;
  document.documentElement.style.setProperty("--lane-w", `${laneW}px`);
  return changed;
}

function scrollToEnd() {
  const board = $("board");
  board.scrollTop = board.scrollHeight;
}

// ---- Rows ---------------------------------------------------------------------------------

function idleTick(event) {
  return (
    event.type === "step" &&
    event.input.kind === "tick" &&
    !event.deadlines.length &&
    !event.effects.length &&
    !event.stopped.length
  );
}

function visible(event) {
  if (event.setup) return event.type === "tx";
  if (!prefs.view.refused && event.type === "refused") return false;
  if (!prefs.view.ticks && idleTick(event)) return false;
  return true;
}

function quiet(event) {
  if (idleTick(event) || event.type === "refused") return true;
  return store.chain.length > 1 && event.e3 !== null && event.e3 !== view.focus;
}

function renderRows() {
  view.rows = [];
  view.rowOf.clear();
  view.rowEls.clear();
  view.height = 0;
  view.lastTime = null;
  $("rows").replaceChildren();
  $("wires").replaceChildren(svg("g", "settled"), svg("g", "pending"));
  appendRows(store.events, false);
  markSelection();
}

function appendRows(events, animate) {
  const fragment = document.createDocumentFragment();
  const wires = $("wires").querySelector(".settled");
  const fresh = [];
  for (const event of events) {
    if (!visible(event)) continue;
    let top = view.height;
    const gap = view.lastTime !== null ? event.at - view.lastTime : 0;
    if (gap > GAP_SECS) {
      fragment.append(gapMarker(top, gap));
      top += GAP_H;
    }
    const index = view.rows.length;
    view.rows.push({ event, top });
    view.rowOf.set(event.id, index);
    const row = rowElement(event, top, event.at !== view.lastTime, animate);
    view.rowEls.set(event.id, row);
    fragment.append(row);
    view.height = top + ROW_H;
    view.lastTime = event.at;
    const wire = wireFor(event);
    if (wire) {
      wires.append(wire);
      if (animate) fresh.push(wire);
    }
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
  const node = el("div", "gap", `${seconds(gap)} pass with nothing to deliver`);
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
  const label = el("span", "label");
  label.append(...labelParts(event));
  const right = view.width - x;
  const left = x - TIME_W;
  if (right >= left || right > 300) {
    label.style.left = `${x + 12}px`;
    label.style.maxWidth = `${right - 20}px`;
  } else {
    label.classList.add("end");
    label.style.right = `${right + 12}px`;
    label.style.maxWidth = `${left - 20}px`;
  }
  row.title = event.summary;
  row.append(time, mark, label);
  row.addEventListener("click", () => select(event.id));
  return row;
}

const FX_WORDS = {
  run: "Run",
  sign: "Sign",
  gossip: "Gossip",
  submit: "Submit",
  fetch: "Fetch",
  fetch_blobs: "Fetch",
  read: "Read",
  note: "Note",
};

/// What a step asked for, one label for each kind: two `Run CheckShares` read `×2`. Notes are
/// left to the inspector.
function tags(event) {
  const groups = new Map();
  const add = (effect, deadline) => {
    if (effect.kind === "note") return;
    const key = `${deadline}:${effect.kind}:${effect.name}`;
    const group = groups.get(key) ?? { effect, deadline, count: 0, held: false };
    group.count += 1;
    group.held ||= effect.status === "held";
    groups.set(key, group);
  };
  event.deadlines.forEach((effect) => add(effect, true));
  event.effects.forEach((effect) => add(effect, false));
  return [...groups.values()].map(({ effect, deadline, count, held }) => {
    const classes = ["tag", effect.kind, deadline && "deadline", held && "held"];
    const text = `${FX_WORDS[effect.kind] ?? effect.kind} ${effect.name}${count > 1 ? ` ×${count}` : ""}`;
    return el("span", classes.filter(Boolean).join(" "), text);
  });
}

function labelParts(event) {
  const parts = [];
  const name = (text) => parts.push(el("span", "name", text));
  const muted = (text) => parts.push(el("span", "detail", text));
  switch (event.type) {
    case "step": {
      name(event.input.name);
      if (event.input.from !== null && event.input.from !== undefined) {
        parts.push(el("span", "from", ` ← op ${event.input.from}`));
      }
      if (event.admission === "Hold") muted(" · held for a chain fact");
      const labels = tags(event);
      if (labels.length > 4) {
        labels.splice(3, labels.length - 3, el("span", "tag", `+${labels.length - 3} more`));
      }
      if (labels.length) {
        const group = el("span", "tags", "→");
        group.append(...labels);
        parts.push(group);
      } else if (event.input.kind === "tick") {
        muted(" · nothing due");
      }
      break;
    }
    case "tx":
      if (event.setup) {
        name("Registry");
        muted(` · ${event.detail}: ${event.facts.length} facts, read by every node at 0`);
        break;
      }
      name(`${event.from} → ${event.name}`);
      if (!event.accepted) muted(` · refused: ${event.reason}`);
      else if (event.facts.length) muted(` ⇒ ${event.facts.map((f) => f.name).join(", ")}`);
      else muted(" · taken, nothing logged");
      break;
    case "refused":
      name(event.input.name);
      if (event.input.from) parts.push(el("span", "from", ` ← op ${event.input.from}`));
      muted(` · refused before the journal`);
      break;
    case "lost":
      name(event.input.name);
      if (event.input.from) parts.push(el("span", "from", ` ← op ${event.input.from}`));
      muted(` · lost: ${event.reason}`);
      break;
    case "restart":
      name(event.why === "crash" ? "Crash, restart" : "Back up");
      muted(` · replayed ${event.replayed}${event.matches === true ? ", same state" : ""}`);
      break;
    case "caught_up":
      name("Caught up");
      muted(` · ${event.owed.length} run again, ${event.over.length} ended`);
      break;
    case "offline":
      name("Down");
      break;
    case "note":
      muted(event.text);
      break;
  }
  return parts;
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
  return { x: laneX(row.event.lane), y: row.top + ROW_H / 2 };
}

function curve(a, b) {
  if (Math.abs(a.x - b.x) < 1) {
    const x = a.x + 11;
    return `M${a.x + 6},${a.y} H${x} V${b.y} H${b.x + 6}`;
  }
  const dy = b.y - a.y;
  return `M${a.x},${a.y} C${a.x},${a.y + dy * 0.55} ${b.x},${b.y - dy * 0.45} ${b.x},${b.y}`;
}

function wireFor(event) {
  if (event.cause === null || event.cause === undefined) return null;
  const from = view.rowOf.get(event.cause);
  const to = view.rowOf.get(event.id);
  if (from === undefined || to === undefined) return null;
  const path = svg("path", `wire ${wireKind(event)}`);
  path.setAttribute("d", curve(point(view.rows[from]), point(view.rows[to])));
  path.dataset.from = event.cause;
  path.dataset.to = event.id;
  if (event.cause === view.selected || event.id === view.selected) path.classList.add("hot");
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

/// Dashed wires for what is still in flight: from the row that sent it to the foot of its lane.
function drawPending() {
  const group = $("wires").querySelector(".pending");
  if (!group) return;
  const bottom = view.height + 14;
  const paths = [];
  for (const flight of store.flights) {
    if (flight.cause === null || flight.cause === undefined) continue;
    const from = view.rowOf.get(flight.cause);
    if (from === undefined) continue;
    const a = point(view.rows[from]);
    const b = { x: laneX(flight.lane), y: bottom };
    const path = svg("path", `wire pending ${FLIGHT_WIRE[flight.kind] ?? "other"}`);
    path.setAttribute("d", curve(a, b));
    path.dataset.from = flight.cause;
    path.dataset.flight = flight.id;
    if (flight.cause === view.selected || flight.id === view.selectedFlight) {
      path.classList.add("hot");
    }
    paths.push(path);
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
  const items = [];
  if (event.type === "step") {
    for (const effect of [...event.deadlines, ...event.effects]) items.push(...effect.items);
  } else if (event.type === "tx") {
    for (const fact of event.facts) items.push(...fact.items);
  } else if (event.type === "caught_up") {
    for (const effect of event.owed) items.push(...effect.items);
  }
  return items.map((item) => store.consumer.get(item)).filter((id) => id !== undefined);
}

function select(id, { scroll = false, tab = "step" } = {}) {
  view.selected = id;
  if (tab) view.tab = tab;
  view.inspection = null;
  markSelection();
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
  const top = view.rows[index].top + ROW_H / 2 - between / 2;
  let left = board.scrollLeft;
  const x = laneX(store.byId.get(id).lane);
  if (x < left + TIME_W + 16 || x > left + board.clientWidth - 16) {
    left = x - (TIME_W + board.clientWidth) / 2;
  }
  board.scrollTo({ top: Math.max(0, top), left: Math.max(0, left), behavior });
}

function markSelection() {
  for (const row of $("rows").querySelectorAll(".row.selected, .row.related")) {
    row.classList.remove("selected", "related");
  }
  const id = view.selected;
  $("board").classList.toggle("focused", id !== null);
  for (const wire of $("wires").querySelectorAll(".wire")) {
    const hot =
      id !== null && (Number(wire.dataset.from) === id || Number(wire.dataset.to) === id);
    wire.classList.toggle("hot", hot);
  }
  const event = store.byId.get(id);
  if (!event) return;
  view.rowEls.get(id)?.classList.add("selected");
  for (const other of [event.cause, ...consequences(event)]) {
    view.rowEls.get(other)?.classList.add("related");
  }
}

function neighbour(id, direction, sameLane) {
  const index = view.rowOf.get(id);
  const lane = store.byId.get(id)?.lane;
  if (index === undefined) return null;
  for (let i = index + direction; i >= 0 && i < view.rows.length; i += direction) {
    const event = view.rows[i].event;
    if (!sameLane || event.lane === lane) return event.id;
  }
  return null;
}

// ---- Lane heads ---------------------------------------------------------------------------

function renderHeads() {
  const heads = $("heads");
  heads.style.width = `${view.width}px`;
  const corner = el("div", "corner");
  corner.append(el("span", "eyebrow", "time"));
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

function chainCard(selected) {
  const card = el("div", selected ? "card selected" : "card");
  const title = el("div", "card-title");
  const request = el("button", "card-action", "+ E3");
  request.type = "button";
  request.title = "Request another E3, on the terms in Settings";
  request.addEventListener("click", requestE3);
  title.append(el("span", "card-role", "Chain"), request);
  card.append(title, el("div", "card-meta", `block ${fmt(store.now)}`));
  const focused = focusRequest();
  if (focused) {
    card.append(el("div", "card-phase", `E3 ${focused.e3} · ${focused.stage}`));
    const over = ["Complete", "Failed"].includes(focused.stage);
    const meta = over
      ? `${focused.holders.length} nodes still hold it`
      : `times out after ${fmt(focused.deadline)}`;
    card.append(el("div", "card-meta", meta));
  }
  return card;
}

function role(op, request) {
  const mine = op.e3s.find((e) => e.e3 === request?.e3);
  if (!request || !mine) return "";
  const parts = [];
  if (mine.party !== null && mine.party !== undefined) {
    parts.push(`party ${mine.party}`);
    if (mine.roster) parts.push("roster");
    if (mine.expelled) parts.push("expelled");
  } else if (request.committee.length) {
    parts.push("not selected");
  } else if (mine.ticket) {
    parts.push("ticket in");
  } else {
    parts.push("candidate");
  }
  if (request.key_by === op.number) parts.push("published the key");
  if (request.plaintext_by === op.number) parts.push("published the plaintext");
  return parts.join(" · ");
}

function link(number) {
  return store.network?.links.find((l) => l.operator === number);
}

function operatorCard(op, selected) {
  const card = el("div", selected ? "card selected" : "card");
  const title = el("div", "card-title");
  const dot = el("span", op.up ? (op.recovering ? "dot recovering" : "dot") : "dot down");
  dot.title = op.up ? (op.recovering ? "up, catching up with the chain" : "up") : "down";
  const name = el("button", "card-name", `op ${op.number}`);
  name.type = "button";
  name.title = `${op.address}\nFaults, settings and outbox`;
  name.addEventListener("click", (event) => operatorMenu(op.number, event.currentTarget));
  title.append(dot, name);
  card.append(title);
  const request = focusRequest();
  const mine = op.e3s.find((e) => e.e3 === request?.e3);
  const roleText = role(op, request);
  const roleLine = el("div", "card-role", roleText || " ");
  roleLine.title = roleText;
  card.append(roleLine);
  const phase = !request
    ? "waiting for a request"
    : (mine?.phase ?? (mine?.ended ? "let the E3 go" : op.up ? "holds no state for it" : "down"));
  const phaseLine = el("div", "card-phase", phase);
  phaseLine.title = phase;
  card.append(phaseLine);
  const deadline = op.next_deadline !== null ? ` · ⏱ ${fmt(op.next_deadline)}` : "";
  const meta = el("div", "card-meta", `step ${op.steps} · outbox ${op.outbox.length}${deadline}`);
  meta.title = `${op.since_snapshot} journal entries after the snapshot${op.snapshot !== null ? ` taken after step ${op.snapshot}` : ""}`;
  card.append(meta);
  const badges = el("div", "badges");
  const own = link(op.number);
  if (!op.up) badges.append(el("span", "badge fault", "down"));
  if (op.recovering) badges.append(el("span", "badge chain", "catching up"));
  if (op.stalled) badges.append(el("span", "badge fault", "writer stalled"));
  if (op.faulty) badges.append(el("span", "badge fault", "cheats"));
  if (op.draining) badges.append(el("span", "badge chain", "draining"));
  if (op.lag) badges.append(el("span", "badge chain", `reads ${op.lag} s late`));
  if (own?.cut) badges.append(el("span", "badge fault", "cut off"));
  if (own?.latency) badges.append(el("span", "badge chain", `+${own.latency} s link`));
  if (own?.drop) badges.append(el("span", "badge chain", `${Math.round(own.drop * 100)}% lost`));
  if (badges.childElementCount) card.append(badges);
  return card;
}

// ---- What is in flight --------------------------------------------------------------------

const FLIGHT_ICON = {
  chain: "◆",
  gossip: "✉",
  job: "■",
  signature: "✎",
  blobs: "⇣",
  ciphertext: "⇣",
  eligibility: "◇",
  tx: "▣",
  tick: "⏱",
  caught_up: "◎",
  setting: "⚙",
};

function flightText(flight) {
  const from = flight.from !== null && flight.from !== undefined && flight.from !== flight.lane;
  const origin = from ? (flight.from === 0 ? " ← chain" : ` ← op ${flight.from}`) : "";
  return `${FLIGHT_ICON[flight.kind] ?? "·"} ${flight.name}${origin}`;
}

function renderBand(animate) {
  const band = $("band");
  band.style.width = `${view.width}px`;
  const corner = el("div", "corner");
  corner.append(el("div", "eyebrow", "in flight"), el("div", null, fmt(store.flights.length)));
  const lanes = [0, ...view.order];
  const next = store.flights[0]?.id;
  const cells = lanes.map((lane) => {
    const cell = el("div", "band-cell");
    const flights = store.flights.filter((flight) => flight.lane === lane);
    for (const flight of flights.slice(0, 5)) {
      const chip = el("button", `chip ${flight.kind}`);
      chip.type = "button";
      if (flight.id === next) chip.classList.add("next");
      if (flight.id === view.selectedFlight) chip.classList.add("selected");
      if (animate && !view.seenFlights.has(flight.id)) chip.classList.add("arrived");
      chip.append(el("span", "what", flightText(flight)), el("span", "due", fmt(flight.due)));
      chip.title = `${flight.detail}\nsent at ${flight.sent}, due at ${flight.due}${flight.id === next ? " (next)" : ""}`;
      chip.addEventListener("click", (event) => flightMenu(flight.id, event.currentTarget));
      chip.addEventListener("mouseenter", () => hoverFlight(flight, true));
      chip.addEventListener("mouseleave", () => hoverFlight(flight, false));
      cell.append(chip);
    }
    if (flights.length > 5) {
      const more = el("button", "more", `+${flights.length - 5} more`);
      more.type = "button";
      more.addEventListener("click", () => showTab("flight"));
      cell.append(more);
    }
    return cell;
  });
  for (const flight of store.flights) view.seenFlights.add(flight.id);
  band.replaceChildren(corner, ...cells);
}

function hoverFlight(flight, on) {
  for (const wire of $("wires").querySelectorAll(`.pending .wire[data-flight="${flight.id}"]`)) {
    wire.classList.toggle("hot", on || flight.cause === view.selected);
  }
  if (flight.cause !== null) view.rowEls.get(flight.cause)?.classList.toggle("related", on);
}

const ACTION_TEXT = {
  expedite: "Deliver next",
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
    actions.append(actionButton(ACTION_TEXT[action] ?? action, act(action)));
  }
  return actions;
}

// ---- Controls -----------------------------------------------------------------------------

function renderControls() {
  $("now").textContent = fmt(store.now);
  $("next").textContent =
    store.next === null
      ? "nothing in flight"
      : `next at ${fmt(store.next)} · ${fmt(store.flights.length)} in flight`;
  const idle = store.next === null;
  $("step").disabled = idle;
  if (idle && view.playing) stopPlaying();
  $("play").textContent = view.playing ? "Pause" : "Play";
  $("play").setAttribute("aria-pressed", view.playing);
  const focus = $("focus");
  const options = store.chain.map((request) => {
    const option = el("option", null, `${request.e3} · ${request.size}`);
    option.value = request.e3;
    return option;
  });
  focus.replaceChildren(...options);
  if (view.focus !== null) focus.value = view.focus;
  renderStrip();
}

function renderStrip() {
  const strip = $("strip");
  const request = focusRequest();
  if (!request) return strip.replaceChildren(el("span", "stage", "No E3 yet"));
  const reached = new Map(request.stages);
  const failed = request.stage === "Failed";
  const stages = failed ? [...STAGES.filter((stage) => reached.has(stage)), "Failed"] : STAGES;
  strip.replaceChildren(
    ...stages.map((stage) => {
      const at = reached.get(stage);
      const node = el("span", "stage");
      if (at !== undefined) node.classList.add("done");
      if (stage === request.stage) node.classList.add(failed ? "failed" : "now");
      node.append(
        el("b", null, STAGE_NAMES[stage]),
        el("span", null, at !== undefined ? fmt(at) : "—"),
      );
      node.title =
        stage === "Failed" && request.failed
          ? `Failed: ${request.failed}`
          : `${stage}${at !== undefined ? ` at ${at}` : ""}`;
      return node;
    }),
  );
}

function stopPlaying() {
  view.playing = false;
  $("play").textContent = "Play";
  $("play").setAttribute("aria-pressed", "false");
}

async function play() {
  if (view.playing) return stopPlaying();
  view.playing = true;
  view.follow = true;
  renderControls();
  while (view.playing) {
    const reply = await send({ op: "step", count: 1 }, { animate: true });
    if (!reply || !reply.ok || !reply.ran || reply.ran.steps === 0) break;
    await new Promise((resolve) => setTimeout(resolve, 1000 / view.speed));
  }
  stopPlaying();
}

async function step() {
  view.follow = true;
  const reply = await send({ op: "step", count: 1 }, { animate: true });
  const last = [...store.events].reverse().find(visible);
  if (reply?.ok && last && view.selected !== null) select(last.id);
  return reply;
}

async function runTo(spec) {
  const [kind, value] = spec.split(":");
  const e3 = view.focus ?? 1;
  const until = {
    fact: { kind: "fact" },
    stage: { kind: "stage", e3, stage: value },
    ended: { kind: "ended", e3 },
    time: { kind: "time", at: store.now + Number(value) },
    idle: { kind: "idle" },
  }[kind];
  stopPlaying();
  view.follow = true;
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
}

// ---- Menus and popovers -------------------------------------------------------------------

function closeMenus(except) {
  for (const panel of document.querySelectorAll(".menu-panel")) {
    if (panel.id === except) continue;
    panel.hidden = true;
    document.querySelector(`[data-menu="${panel.id}"]`)?.setAttribute("aria-expanded", "false");
  }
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
  pop.hidden = false;
  const box = anchor instanceof Element ? anchor.getBoundingClientRect() : anchor;
  const width = pop.offsetWidth;
  const height = pop.offsetHeight;
  const left = Math.min(box.left, window.innerWidth - width - 12);
  let top = box.bottom + 6;
  if (top + height > window.innerHeight - 12) top = Math.max(12, box.top - height - 6);
  pop.style.left = `${Math.max(12, left)}px`;
  pop.style.top = `${top}px`;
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

/// Changes one operator's own link in the network's settings.
function setLink(number, change) {
  const network = structuredClone(store.network);
  const current = network.links.find((l) => l.operator === number) ?? {
    operator: number,
    latency: 0,
    drop: 0,
    cut: false,
  };
  const updated = { ...current, ...change };
  network.links = network.links.filter((l) => l.operator !== number);
  if (updated.latency || updated.drop || updated.cut) network.links.push(updated);
  return send({ op: "network", network });
}

function operatorMenu(number, anchor) {
  const op = store.operators.find((o) => o.number === number);
  if (!op) return;
  closeMenus();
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
  const chain = el("div", "actions");
  chain.append(
    toggle("Stall its writer", op.stalled, () =>
      send({ op: "stall", operator: number, on: !op.stalled }),
    ),
  );
  for (const secs of [0, 30, 300]) {
    const text = secs ? `reads ${secs} s late` : "reads on time";
    chain.append(
      toggle(text, op.lag === secs, () => send({ op: "lag", operator: number, secs })),
    );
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
  tickets.value = store.setup?.tickets ?? 10;
  const registry = el("div", "field-inline");
  registry.append(
    el("span", null, "Tickets"),
    tickets,
    actionButton("Set", () =>
      send({ op: "registry", operator: number, tickets: Number(tickets.value) }),
    ),
    actionButton("Deactivate", () => send({ op: "registry", operator: number, active: false })),
  );
  const outbox = el("ul", "outbox");
  for (const entry of op.outbox) {
    const item = el("li");
    const kind = FX_WORDS[entry.kind] ?? entry.kind;
    item.append(
      el("span", "muted", entry.key),
      el("span", null, `${kind} ${entry.name}`),
      el("span", "state", entry.state),
    );
    outbox.append(item);
  }
  openPopover(
    anchor,
    [
      el("h4", null, `op ${number} · ${op.short}`),
      p(
        `${op.steps} steps journaled; snapshot ${op.snapshot !== null ? `after step ${op.snapshot}` : "not taken yet"}, ${op.since_snapshot} entries after it.`,
        "muted",
      ),
      el("span", "eyebrow group-title", "Its process"),
      process,
      el("span", "eyebrow group-title", "What it does"),
      protocol,
      el("span", "eyebrow group-title", "Its chain access"),
      chain,
      el("span", "eyebrow group-title", "Its network"),
      network,
      el("span", "eyebrow group-title", "In the registry, from the next request"),
      registry,
      el("span", "eyebrow group-title", `Outbox (${op.outbox.length})`),
      op.outbox.length ? outbox : p("empty", "muted"),
      line(book(BOOK.crash), " ", book(BOOK.draining)),
    ],
    true,
  );
}

/// Sends a fault, then shows the event it caused.
async function fault(command, type) {
  const reply = await send(command);
  if (!reply?.ok) return;
  const last = [...store.events].reverse().find((event) => event.type === type);
  if (last) select(last.id, { scroll: true });
}

function flightMenu(id, anchor) {
  const flight = store.flights.find((f) => f.id === id);
  if (!flight) return;
  closeMenus();
  // Redrawing the band replaces the chip: keep where it was.
  const box = anchor.getBoundingClientRect();
  view.selectedFlight = id;
  renderBand(false);
  drawPending();
  const cause = store.byId.get(flight.cause);
  const children = [
    el("h4", null, `${flight.name} → ${operatorName(flight.lane)}`),
    p(flight.detail, "muted"),
    p(`Sent at ${fmt(flight.sent)}, due at ${fmt(flight.due)}.`),
  ];
  if (cause) {
    children.push(line("Sent by ", goto(cause.id, `${operatorName(cause.lane)}'s row`)));
  }
  if (flight.actions.length) children.push(flightActions(flight));
  else if (flight.kind === "chain") {
    children.push(
      p("The reader reads the chain's log in order; change the operator's lag instead.", "muted"),
    );
  } else if (flight.kind === "signature") {
    children.push(p("The operator key answers at once.", "muted"));
  }
  openPopover(box, children);
}

// ---- Requests, worlds and scenarios -------------------------------------------------------

async function requestE3() {
  const reply = await send({ op: "request", terms: prefs.terms });
  if (!reply?.ok) return;
  view.awaiting = reply.requested;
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
    network: store.network ?? undefined,
    timing: store.timing ?? undefined,
    ...overrides,
  };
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

const SCENARIOS = [
  {
    title: "A quiet E3",
    text: "Four operators, a Minimum committee, nothing goes wrong. Step from the request to the plaintext.",
    run: async () => {
      await reset(PLAIN);
      return "Press Step. The first rows are the request, the seed, and each node's ticket.";
    },
  },
  {
    title: "Crash the aggregator in the middle of the DKG",
    text: "Party 0 crashes while it deals its shares. Watch the replay, the catch-up and the outbox.",
    run: async () => {
      await reset(PLAIN);
      await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" });
      await until({ kind: "time", at: 106 });
      await fault({ op: "crash", operator: party(0) }, "restart");
      return `op ${party(0)} crashed while its shares were being dealt. Once the reader has caught up, the outbox runs the job again.`;
    },
  },
  {
    title: "A dealer cheats",
    text: "Party 1 deals shares whose C2a proof fails. The others accuse it, vote, and slash it out.",
    run: async () => {
      await reset(PLAIN);
      await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" });
      await send({ op: "cheat", operator: party(1), on: true });
      return `op ${party(1)} will deal failing shares. Step on: look for its shares failing, then an accusation, votes, and ProposeSlash.`;
    },
  },
  {
    title: "The key publisher's writer stalls",
    text: "Party 0 makes the key but cannot reach the chain. After its 40-minute budget, the next member publishes.",
    run: async () => {
      await reset(PLAIN);
      await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" });
      await send({ op: "stall", operator: party(0), on: true });
      return `op ${party(0)}'s calls now stay in its outbox. Run to "has its key published" to see who takes over.`;
    },
  },
  {
    title: "A member is down through the DKG",
    text: "Party 2 goes down right after the committee is finalized. The roster forms without it.",
    run: async () => {
      await reset(PLAIN);
      await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" });
      await send({ op: "down", operator: party(2) });
      return `op ${party(2)} is down: gossip to it is lost. Bring it back up from its menu, and watch it catch up.`;
    },
  },
  {
    title: "The network splits",
    text: "Party 2 is cut off from the others, but keeps running. Its messages never cross, and the roster forms without it.",
    run: async () => {
      await reset(PLAIN);
      await until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" });
      await setLink(party(2), { cut: true });
      return `op ${party(2)} is on the other side of a split: look for "the network is split" in its lane.`;
    },
  },
  {
    title: "An operator drains",
    text: "op 4 takes no new E3 before the seed arrives, so it submits no ticket and another operator gets its seat.",
    run: async () => {
      await reset(PLAIN);
      await send({ op: "drain", operator: 4, on: true });
      return "op 4 drains: step through the seed and the tickets, then look at the committee.";
    },
  },
  {
    title: "Slow proofs",
    text: "Every job that makes a proof takes 2 to 10 minutes; checks take seconds. The DKG stretches over the window.",
    run: async () => {
      const timing = { ...PLAIN.timing, proving: { min: 120, max: 600 } };
      await reset({ ...PLAIN, timing });
      return 'Run to "has its key published": the gaps between rows are the proofs being made.';
    },
  },
  {
    title: "The requester never computes",
    text: "The key is published but no ciphertext comes. The nodes mark the E3 failed in turns, settle it, and let it go.",
    run: async () => {
      await reset({ ...PLAIN, terms: { ...PLAIN.terms, compute: null } });
      return 'Run to "fails", then to "is let go by every node".';
    },
  },
  {
    title: "A lossy network and a Micro committee",
    text: "Ten operators, N 9. A tenth of messages lost, a fifth twice, up to 3 s late. Re-sends make up for it.",
    run: async () => {
      const network = { ...PLAIN.network, latency: { min: 1, max: 3 }, drop: 0.1, duplicate: 0.2 };
      await reset({ ...PLAIN, operators: 10, terms: { ...PLAIN.terms, size: "micro" }, network });
      return "Look for red crosses on the wires: messages that never arrived.";
    },
  },
  {
    title: "A Small committee",
    text: "22 operators, N 19, H 14, T 9: the lottery leaves 3 out, 14 dealers make the key, and 10 shares decrypt. Thousands of deliveries: use Run to.",
    run: async () => {
      await reset({ ...PLAIN, operators: 22, terms: { ...PLAIN.terms, size: "small" } });
      return 'Run to "has its committee", then to "has its key published". Each member checks the 18 others, so the DKG takes thousands of deliveries.';
    },
  },
];

function renderScenarios() {
  const menu = $("scenario-menu");
  menu.append(p("Each one starts a new world, sets the scene and pauses.", "menu-note"));
  for (const scenario of SCENARIOS) {
    const button = el("button", "menu-item");
    button.type = "button";
    button.append(scenario.title, el("small", null, scenario.text));
    button.addEventListener("click", async () => {
      closeMenus();
      const message = await scenario.run();
      if (message) toast(message);
    });
    menu.append(button);
  }
}

// ---- Wiring the page ----------------------------------------------------------------------

function setTheme(theme) {
  document.documentElement.dataset.theme = theme;
  try {
    localStorage.setItem("explorer-theme", theme);
  } catch {}
  for (const button of $("theme").querySelectorAll("button")) {
    button.setAttribute("aria-pressed", String(button.value === theme));
  }
}

function help(open) {
  $("help").hidden = !open;
  $("help-button").setAttribute("aria-expanded", String(open));
}

function setUp() {
  setTheme(document.documentElement.dataset.theme);
  $("theme").addEventListener("click", (event) => {
    if (event.target.value) setTheme(event.target.value);
  });
  $("step").addEventListener("click", step);
  $("play").addEventListener("click", play);
  $("speed").addEventListener("change", (event) => (view.speed = Number(event.target.value)));
  view.speed = Number($("speed").value);
  $("focus").addEventListener("change", (event) => {
    view.focus = Number(event.target.value);
    layout();
    renderRows();
    renderHeads();
    renderBand(false);
    renderStrip();
    view.panelKey = null;
    renderPanel();
  });
  for (const button of document.querySelectorAll("[data-menu]")) {
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      const panel = $(button.dataset.menu);
      const open = panel.hidden;
      closeMenus(button.dataset.menu);
      closePopover();
      panel.hidden = !open;
      button.setAttribute("aria-expanded", String(open));
      // A long menu scrolls instead of running off the window.
      if (open) panel.style.maxHeight = `${window.innerHeight - panel.getBoundingClientRect().top - 12}px`;
    });
  }
  for (const button of document.querySelectorAll("[data-run]")) {
    button.addEventListener("click", () => {
      closeMenus();
      runTo(button.dataset.run);
    });
  }
  for (const menu of document.querySelectorAll(".menu-panel")) {
    menu.addEventListener("click", (event) => event.stopPropagation());
  }
  document.addEventListener("click", (event) => {
    if (!event.target.closest(".menu")) closeMenus();
    if (!event.target.closest("#popover, .chip, .card-name, #tour")) closePopover();
  });
  $("tabs").addEventListener("click", (event) => {
    if (event.target.value) showTab(event.target.value);
  });
  $("legend").append(...legendList().childNodes);
  $("help-button").addEventListener("click", () => help(true));
  $("help-close").addEventListener("click", () => help(false));
  $("help").addEventListener("click", (event) => {
    if (event.target === $("help")) help(false);
  });
  const board = $("board");
  board.addEventListener("scroll", () => {
    view.follow = board.scrollHeight - board.scrollTop - board.clientHeight < 60;
  });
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
    if (event.target.closest("input, select, textarea") || event.metaKey || event.ctrlKey) return;
    if (event.altKey || tourActive()) return;
    if (event.key === "Escape") {
      closeMenus();
      closePopover();
      help(false);
      closeSettings();
      if (view.selected !== null) select(null);
    } else if (event.key === "ArrowRight" || event.key === "n") {
      event.preventDefault();
      if (!view.playing) step();
    } else if (event.key === " ") {
      event.preventDefault();
      play();
    } else if (event.key === "j" || event.key === "k") {
      const direction = event.key === "j" ? 1 : -1;
      const id =
        view.selected === null
          ? view.rows[view.rows.length - 1]?.event.id
          : neighbour(view.selected, direction, false);
      if (id !== null && id !== undefined) select(id, { scroll: true });
    } else if (event.key === "?") {
      help(true);
    }
  });
  renderScenarios();
  setUpSettings();
  setUpTour();
  layout();
  load();
}

document.addEventListener("DOMContentLoaded", setUp);
