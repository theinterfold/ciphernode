"use strict";

// The settings drawer. The network and the timing belong to the running world: a change applies
// at once, to what is sent from then on. The terms of new E3s, the world to start, and what the
// lanes show are kept in this browser.

const PREFS_KEY = "playground-prefs";
const DEFAULT_PREFS = {
  terms: {
    size: "minimum",
    compute: 300,
    seed: 4,
    tickets: 99,
    dkg: 10000,
    compute_window: 3600,
    decryption_window: 3600,
  },
  world: { operators: 4, seed: 7, snapshot_every: 10, tickets: 10 },
  view: { registry: false, refused: true, ticks: true, motion: true, speed: 2, track: true },
};

/// What each committee size fixes: N members, H dealers in the roster, T + 1 shares to decrypt.
const SIZES = {
  minimum: { name: "Minimum", n: 3, h: 2, t: 1 },
  micro: { name: "Micro", n: 9, h: 5, t: 4 },
  small: { name: "Small", n: 19, h: 14, t: 9 },
};
/// As many operators as the server takes in a world.
const MAX_OPERATORS = 24;

function loadPrefs() {
  try {
    const saved = JSON.parse(localStorage.getItem(PREFS_KEY) ?? "{}");
    // Older views could put committee members first.
    delete saved.view?.order;
    return {
      terms: { ...DEFAULT_PREFS.terms, ...saved.terms },
      world: { ...DEFAULT_PREFS.world, ...saved.world },
      view: { ...DEFAULT_PREFS.view, ...saved.view },
    };
  } catch {
    return structuredClone(DEFAULT_PREFS);
  }
}

const prefs = loadPrefs();

function savePrefs() {
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
  } catch {}
}

/// `redraw` waits for the focus to leave the drawer, after an answer came while it was in it.
const drawer = { tab: "network", timer: null, network: null, timing: null, redraw: null };

function openSettings(tab) {
  if (tab) drawer.tab = tab;
  closeMenu();
  closePopover();
  $("settings").hidden = false;
  renderSettings();
  $("settings-tabs").querySelector('[aria-selected="true"]').focus();
}

function closeSettings() {
  const hadFocus = $("settings").contains(document.activeElement);
  $("settings").hidden = true;
  if (hadFocus) $("menu-button").focus();
}

function renderSettings() {
  for (const button of $("settings-tabs").querySelectorAll("button")) {
    const chosen = button.value === drawer.tab;
    button.setAttribute("aria-selected", String(chosen));
    button.tabIndex = chosen ? 0 : -1;
    if (chosen) $("settings-panel").setAttribute("aria-labelledby", button.id);
  }
  const tabs = {
    network: networkSettings,
    timing: timingSettings,
    terms: termsSettings,
    world: worldSettings,
    view: viewSettings,
  };
  $("settings-panel").replaceChildren(...tabs[drawer.tab]().filter(Boolean));
}

/// The world's network or timing changed: show it, unless the reader is editing it.
function renderSettingsLive() {
  if ($("settings").hidden || !["network", "timing"].includes(drawer.tab)) return;
  if ($("settings-panel").contains(document.activeElement)) return;
  renderSettings();
}

// ---- Controls ------------------------------------------------------------------------------

let groups = 0;

/// A labelled control, with a hint below it: a line of text, or a node. A control of several
/// inputs, as a span's two ends, is a group: the caption names it, and each input names itself.
function field(label, control, hint) {
  const several = control.querySelectorAll("input, select").length > 1;
  const node = el(several ? "div" : "label", "field");
  const caption = el("span", null, label);
  if (several) {
    caption.id = `field-${(groups += 1)}`;
    node.setAttribute("role", "group");
    node.setAttribute("aria-labelledby", caption.id);
  }
  node.append(caption, control);
  if (hint) node.append(typeof hint === "string" ? el("small", null, hint) : hint);
  return node;
}

/// Whether `operators` are enough for a committee of `size`; a warning when they are not.
function sizeHint(size, operators, where) {
  const { name, n } = SIZES[size];
  if (operators >= n) return el("small", null, `${name} needs ${n} operators; ${where} has ${operators}.`);
  return el(
    "small",
    "warn",
    `${name} needs ${n} operators, and ${where} has ${operators}: the request fails. That is an experiment too.`,
  );
}

function numberInput(value, min, max, onChange, step = 1) {
  const input = el("input");
  input.type = "number";
  input.min = min;
  input.max = max;
  input.step = step;
  input.value = value;
  let last = value;
  input.addEventListener("change", () => {
    const parsed = Number(input.value);
    const valid = input.value.trim() !== "" && input.checkValidity() && Number.isFinite(parsed);
    if (!valid || parsed < min || parsed > max) {
      const what = step === 1 ? "whole number" : "value";
      toast(`Pick a ${what} from ${fmt(min)} to ${fmt(max)}.`, true);
      input.value = last;
      return;
    }
    last = parsed;
    onChange(parsed);
  });
  return input;
}

/// A chance, set in percent.
function percentInput(chance, onChange, max = 100) {
  const wrap = el("span", "inputs");
  const input = el("input");
  input.type = "range";
  input.min = 0;
  input.max = max;
  input.step = 1;
  input.value = Math.round(chance * 100);
  const output = el("output", null, `${input.value}%`);
  input.addEventListener("input", () => (output.textContent = `${input.value}%`));
  input.addEventListener("change", () => onChange(Number(input.value) / 100));
  wrap.append(input, output);
  return wrap;
}

/// A span of seconds: from `min` to `max`.
function spanInput(span, onChange, limit = 86400) {
  const wrap = el("span", "inputs");
  const value = { ...span };
  const min = numberInput(value.min, 1, limit, (secs) => {
    value.min = secs;
    if (value.max < secs) value.max = secs;
    onChange({ ...value });
  });
  const max = numberInput(value.max, 1, limit, (secs) => {
    value.max = secs;
    if (value.min > secs) value.min = secs;
    onChange({ ...value });
  });
  min.setAttribute("aria-label", "From, in seconds");
  max.setAttribute("aria-label", "To, in seconds");
  wrap.append(min, el("span", "muted", "to"), max, el("span", "muted", "s"));
  return wrap;
}

/// A control with a name of its own, for one that no label wraps alone.
function named(control, name) {
  control.setAttribute("aria-label", name);
  return control;
}

function checkbox(checked, onChange) {
  const input = el("input");
  input.type = "checkbox";
  input.checked = checked;
  input.addEventListener("change", () => onChange(input.checked));
  return input;
}

function choice(value, options, onChange) {
  const select = el("select");
  for (const [option, text] of options) {
    const node = el("option", null, text);
    node.value = option;
    select.append(node);
  }
  select.value = value;
  select.addEventListener("change", () => onChange(select.value));
  return select;
}

/// A preset's button: pressed, and out of reach, while its values are the ones in use.
function preset(text, handler, inUse = false) {
  const button = el("button", "btn", text);
  button.type = "button";
  button.addEventListener("click", handler);
  if (inUse) {
    button.disabled = true;
    button.setAttribute("aria-pressed", "true");
    button.title = "In use";
  }
  return button;
}

/// Whether `values` already hold every field of `wanted`.
function holds(values, wanted) {
  return Object.entries(wanted).every(
    ([key, value]) => JSON.stringify(values?.[key]) === JSON.stringify(value),
  );
}

const NETWORKS = [
  ["Calm", { latency: { min: 1, max: 1 }, drop: 0, duplicate: 0 }],
  ["Busy", { latency: { min: 1, max: 5 }, drop: 0, duplicate: 0.1 }],
  ["Lossy", { latency: { min: 1, max: 3 }, drop: 0.1, duplicate: 0.2 }],
];

const TIMINGS = [
  [
    "All a second",
    {
      proving: { min: 1, max: 1 },
      checking: { min: 1, max: 1 },
      fetching: { min: 1, max: 1 },
      inclusion: { min: 1, max: 1 },
    },
  ],
  [
    "Closer to real",
    {
      proving: { min: 60, max: 300 },
      checking: { min: 5, max: 30 },
      fetching: { min: 1, max: 5 },
      inclusion: { min: 12, max: 12 },
    },
  ],
];

function saved(text = "Applied to what is sent from now on.") {
  const status = document.querySelector("#settings-panel .saved");
  if (status) {
    status.textContent = text;
    clearTimeout(drawer.timer);
    drawer.timer = setTimeout(() => (status.textContent = ""), 2500);
  }
}

/// Applies a change to the network last asked for, not to the one drawn: an edit made before the
/// world answers the one before it keeps that one. `update` is the fields that change, or a
/// function from the network to the next.
function changeNetwork(update) {
  const latest = drawer.network ?? store.network;
  drawer.network = typeof update === "function" ? update(latest) : { ...latest, ...update };
  return applyNetwork(drawer.network);
}

async function applyNetwork(network) {
  const reply = await send({ op: "network", network });
  // The edit last asked for is this one's, or a later one's built on it: a later one keeps its
  // own, whatever became of this.
  if (drawer.network === network) drawer.network = null;
  answered(reply);
  return reply;
}

/// A change was answered: the drawer shows the world's settings, and says the change applied.
/// Not under a field the user is in: their unfinished input stays, and the drawer catches up
/// once they leave it.
function answered(reply) {
  const panel = $("settings-panel");
  if (!panel.contains(document.activeElement)) renderSettings();
  else if (!drawer.redraw) {
    // The focus can move from field to field: the drawer waits until it leaves all of them.
    drawer.redraw = () =>
      setTimeout(() => {
        if (!drawer.redraw || panel.contains(document.activeElement)) return;
        panel.removeEventListener("focusout", drawer.redraw);
        drawer.redraw = null;
        renderSettings();
      });
    panel.addEventListener("focusout", drawer.redraw);
  }
  if (reply?.ok) saved();
}

/// No link: what an operator has until a change gives it one.
function noLink(number) {
  return { operator: number, latency: 0, drop: 0, cut: false };
}

/// Changes one operator's link in the network last asked for. A link back to no delay, no loss
/// and no cut is no link at all.
function changeLink(number, patch) {
  return changeNetwork((latest) => {
    const now = latest.links.find((l) => l.operator === number) ?? noLink(number);
    const linked = { ...now, ...patch };
    const links = latest.links.filter((l) => l.operator !== number);
    if (linked.latency || linked.drop || linked.cut) links.push(linked);
    return { ...latest, links };
  });
}

function changeTiming(update) {
  drawer.timing = { ...(drawer.timing ?? store.timing), ...update };
  return applyTiming(drawer.timing);
}

async function applyTiming(timing) {
  const reply = await send({ op: "timing", timing });
  if (drawer.timing === timing) drawer.timing = null;
  answered(reply);
  return reply;
}

// ---- Tabs ----------------------------------------------------------------------------------

function networkSettings() {
  const network = structuredClone(drawer.network ?? store.network);
  if (!network) return [p("Loading…", "muted")];
  const change = (update) => changeNetwork(update);
  const nodes = [
    p(
      "How gossip travels between operators. A change applies to new messages; queued messages keep their due times.",
      "lede",
    ),
    el("h3", "eyebrow", "Gossip"),
  ];
  const fields = el("div", "fields");
  fields.append(
    field("Takes", spanInput(network.latency, (latency) => change({ latency }), 3600)),
    field(
      "Lost",
      percentInput(network.drop, (drop) => change({ drop })),
      "The chance that a message never reaches a peer. Senders re-send what is still useful.",
    ),
    field(
      "Arrives twice",
      percentInput(network.duplicate, (duplicate) => change({ duplicate })),
    ),
  );
  nodes.push(fields);
  const presets = el("div", "presets");
  presets.append(
    ...NETWORKS.map(([text, values]) => preset(text, () => change(values), holds(network, values))),
  );
  nodes.push(presets);

  nodes.push(el("h3", "eyebrow", "Each operator's link"));
  nodes.push(
    p(
      "A link adds its delay and its loss to every message to or from its operator. Operators cut off are on one side of a split, the others on the other: no gossip or blob crosses it, and the chain stays reachable from both.",
      "muted",
    ),
  );
  const table = el("table", "links");
  const head = el("tr");
  for (const title of ["", "+ delay (s)", "lost (%)", "cut off"]) head.append(el("th", null, title));
  table.append(head);
  for (const op of store.operators) {
    const current = network.links.find((l) => l.operator === op.number) ?? noLink(op.number);
    const update = (patch) => changeLink(op.number, patch);
    const row = el("tr");
    const cells = [
      el("span", null, `op ${op.number}`),
      named(
        numberInput(current.latency, 0, 86400, (latency) => update({ latency })),
        `op ${op.number}: added delay, in seconds`,
      ),
      named(
        numberInput(Math.round(current.drop * 100), 0, 100, (drop) => update({ drop: drop / 100 })),
        `op ${op.number}: lost, in percent`,
      ),
      named(
        checkbox(current.cut, (cut) => update({ cut })),
        `op ${op.number}: cut off`,
      ),
    ];
    for (const cell of cells) {
      const td = el("td");
      td.append(cell);
      row.append(td);
    }
    table.append(row);
  }
  nodes.push(table);
  const heal = el("div", "presets");
  const reset = preset("Reset every link", () => change({ links: [] }));
  able(reset, network.links.length > 0, "Every link is plain already", "Give every operator the network's own link");
  heal.append(reset);
  nodes.push(heal, el("p", "saved"));
  return nodes;
}

const TIMES = [
  ["proving", "Making a proof", "proofs for keys, shares and results; folding proofs together"],
  ["checking", "Checking a member", "its encryption key, shares it dealt, share of the public key or decryption share"],
  ["fetching", "Fetching", "a peer's blobs, the ciphertext, an eligibility read"],
  ["inclusion", "A call reaching its block", "from the writer's submission to the chain"],
];

function timingSettings() {
  const timing = drawer.timing ?? store.timing;
  if (!timing) return [p("Loading…", "muted")];
  const change = (update) => changeTiming(update);
  const nodes = [
    p(
      "How long each kind of work takes, drawn at random within its span. Applies to work started from now on.",
      "lede",
    ),
  ];
  const fields = el("div", "fields");
  for (const [key, label, hint] of TIMES) {
    fields.append(field(label, spanInput(timing[key], (span) => change({ [key]: span })), hint));
  }
  nodes.push(fields);
  const presets = el("div", "presets");
  presets.append(
    ...TIMINGS.map(([text, values]) => preset(text, () => change(values), holds(timing, values))),
  );
  nodes.push(presets, el("p", "saved"));
  nodes.push(readMore(BOOK.dkg));
  return nodes;
}

function termsSettings() {
  const terms = prefs.terms;
  const change = (update) => {
    Object.assign(terms, update);
    savePrefs();
    renderSettings();
  };
  const never = terms.compute === null;
  const compute = el("span", "inputs");
  compute.append(
    named(
      numberInput(never ? 300 : terms.compute, 1, 604800, (secs) => change({ compute: secs })),
      "Seconds",
    ),
    el("span", "muted", "s"),
    el("span", "muted", "never"),
    named(
      checkbox(never, (on) => change({ compute: on ? null : 300 })),
      "Never",
    ),
  );
  if (never) compute.firstChild.disabled = true;
  const secs = (key, max = 604800) => {
    const wrap = el("span", "inputs");
    wrap.append(
      numberInput(terms[key], 1, max, (value) => change({ [key]: value })),
      el("span", "muted", "s"),
    );
    return wrap;
  };
  const fields = el("div", "fields");
  fields.append(
    field(
      "Committee",
      choice(
        terms.size,
        Object.entries(SIZES).map(([size, { name, n, h, t }]) => [
          size,
          `${name} · N ${n}, H ${h}, T ${t}`,
        ]),
        (size) => change({ size }),
      ),
      sizeHint(terms.size, store.operators.length, "this world"),
    ),
    field("The requester computes for", compute, "After the key is published."),
    field("The seed comes after", secs("seed"), "From the request."),
    field("Tickets close after", secs("tickets"), "From the request."),
    field(
      "DKG window",
      secs("dkg"),
      "From the ticket deadline. Keys count only in its first tenth.",
    ),
    field("The ciphertext is due within", secs("compute_window"), "From the key's publication."),
    field("The plaintext is due within", secs("decryption_window"), "From the ciphertext."),
  );
  const request = el("button", "btn btn-primary", "Request an E3 now");
  request.type = "button";
  request.addEventListener("click", requestE3);
  const defaults = preset("Back to the defaults", () => change({ ...DEFAULT_PREFS.terms }));
  able(defaults, !holds(terms, DEFAULT_PREFS.terms), "These are the defaults", "Back to the defaults");
  const actions = el("div", "presets");
  actions.append(request, defaults);
  return [
    p(
      "The terms of E3s you request from now on (+ E3 in the chain's lane), and of E3 1 when you start a new world.",
      "lede",
    ),
    fields,
    actions,
    readMore(BOOK.stages, BOOK.turns),
  ];
}

function worldSettings() {
  const world = prefs.world;
  const change = (update) => {
    Object.assign(world, update);
    savePrefs();
    renderSettings();
  };
  const fields = el("div", "fields");
  fields.append(
    field(
      "Operators",
      numberInput(world.operators, 1, MAX_OPERATORS, (operators) => change({ operators })),
      sizeHint(prefs.terms.size, world.operators, "the new world"),
    ),
    field(
      "Seed",
      numberInput(world.seed, 0, 2 ** 31, (seed) => change({ seed })),
      "Fixes the first committee, the delays and the mock jobs' bytes.",
    ),
    field(
      "Snapshot every",
      numberInput(world.snapshot_every, 1, 1000, (snapshot_every) => change({ snapshot_every })),
      "Steps between snapshots of a node's state. A restart replays the journal after one.",
    ),
    field(
      "Tickets per operator",
      numberInput(world.tickets, 0, 1000, (tickets) => change({ tickets })),
      "An operator takes as many E3s at once as it has tickets, and none without.",
    ),
  );
  const start = el("button", "btn btn-primary", "Start a new world");
  start.type = "button";
  start.addEventListener("click", async () => {
    const reply = await reset();
    if (reply?.ok) {
      closeSettings();
      toast("A new world: the registry at time 0, and E3 1 requested at 1.");
    }
  });
  const actions = el("div", "presets");
  actions.append(start);
  return [
    p(
      "A new world starts at time 0 with the registry, then E3 1 on the terms of the E3 terms tab, and the network and timing set now.",
      "lede",
    ),
    fields,
    actions,
  ];
}

function viewSettings() {
  const change = (update) => {
    Object.assign(prefs.view, update);
    savePrefs();
    renderRows();
  };
  const speed = choice(view.speed, [1, 2, 4, 8, 20].map((n) => [n, `${n} / s`]), (value) => {
    view.speed = Number(value);
    prefs.view.speed = view.speed;
    savePrefs();
  });
  const follow = checkbox(prefs.view.track, toggleFollow);
  follow.id = "follow";
  const fields = el("div", "fields");
  fields.append(
    field("Theme", choice(document.documentElement.dataset.theme, [["light", "Light"], ["dark", "Dark"]], setTheme)),
    field("Playback speed", speed, "Deliveries per second while playing."),
    field("Follow each delivery", follow, "Scroll to its row and flash its operator's card. Shortcut: F."),
    field(
      "Registry reads at time 0",
      checkbox(prefs.view.registry, (registry) => change({ registry })),
      "Show the individual setup deliveries before the first E3 request.",
    ),
    field(
      "Messages refused at admission",
      checkbox(prefs.view.refused, (refused) => change({ refused })),
      "Announcements a node drops before its journal, such as everything an unselected node hears.",
    ),
    field(
      "Timers that find nothing due",
      checkbox(prefs.view.ticks, (ticks) => change({ ticks })),
    ),
    field(
      "Animate new rows",
      checkbox(prefs.view.motion, (motion) => change({ motion })),
    ),
  );
  return [fields];
}

function setUpSettings() {
  $("settings-button").addEventListener("click", () => openSettings());
  $("settings-close").addEventListener("click", closeSettings);
  const chooseTab = (tab) => {
    drawer.tab = tab;
    renderSettings();
  };
  $("settings-tabs").addEventListener("click", (event) => {
    if (event.target.value) chooseTab(event.target.value);
  });
  tablistKeys($("settings-tabs"), chooseTab);
}
