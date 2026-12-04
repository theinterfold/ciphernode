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
  view: { order: "party", refused: true, ticks: true, motion: true },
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

const drawer = { tab: "network", timer: null };

function openSettings(tab) {
  if (tab) drawer.tab = tab;
  closeMenus();
  closePopover();
  $("settings").hidden = false;
  $("settings-button").setAttribute("aria-expanded", "true");
  renderSettings();
}

function closeSettings() {
  $("settings").hidden = true;
  $("settings-button").setAttribute("aria-expanded", "false");
}

function renderSettings() {
  for (const button of $("settings-tabs").querySelectorAll("button")) {
    button.setAttribute("aria-selected", String(button.value === drawer.tab));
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

/// A labelled control, with a hint below it: a line of text, or a node.
function field(label, control, hint) {
  const node = el("label", "field");
  node.append(el("span", null, label), control);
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
  input.addEventListener("change", () => {
    const parsed = Number(input.value);
    if (!Number.isFinite(parsed) || parsed < min || parsed > max) {
      toast(`Pick a value from ${fmt(min)} to ${fmt(max)}.`, true);
      return;
    }
    onChange(parsed);
  });
  return input;
}

/// A chance, set in percent.
function percentInput(chance, onChange, max = 60) {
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
  wrap.append(min, el("span", "muted", "to"), max, el("span", "muted", "s"));
  return wrap;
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

function preset(text, handler) {
  const button = el("button", "btn", text);
  button.type = "button";
  button.addEventListener("click", handler);
  return button;
}

function saved(text = "Applied to what is sent from now on.") {
  const status = document.querySelector("#settings-panel .saved");
  if (status) {
    status.textContent = text;
    clearTimeout(drawer.timer);
    drawer.timer = setTimeout(() => (status.textContent = ""), 2500);
  }
}

async function applyNetwork(network) {
  const reply = await send({ op: "network", network });
  if (reply?.ok) saved();
  renderSettings();
}

async function applyTiming(timing) {
  const reply = await send({ op: "timing", timing });
  if (reply?.ok) saved();
  renderSettings();
}

// ---- Tabs ----------------------------------------------------------------------------------

function networkSettings() {
  const network = structuredClone(store.network);
  if (!network) return [p("Loading…", "muted")];
  const change = (update) => applyNetwork({ ...network, ...update });
  const nodes = [
    p(
      "How gossip travels between operators. A change applies to what is sent from now on; what is already in flight keeps its time.",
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
    preset("Calm", () => change({ latency: { min: 1, max: 1 }, drop: 0, duplicate: 0 })),
    preset("Busy", () => change({ latency: { min: 1, max: 5 }, drop: 0, duplicate: 0.1 })),
    preset("Lossy", () => change({ latency: { min: 1, max: 3 }, drop: 0.1, duplicate: 0.2 })),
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
    const current = network.links.find((l) => l.operator === op.number) ?? {
      operator: op.number,
      latency: 0,
      drop: 0,
      cut: false,
    };
    const update = (patch) => {
      const linked = { ...current, ...patch };
      const links = network.links.filter((l) => l.operator !== op.number);
      if (linked.latency || linked.drop || linked.cut) links.push(linked);
      change({ links });
    };
    const row = el("tr");
    const cells = [
      el("span", null, `op ${op.number}`),
      numberInput(current.latency, 0, 86400, (latency) => update({ latency })),
      numberInput(Math.round(current.drop * 100), 0, 100, (drop) => update({ drop: drop / 100 })),
      checkbox(current.cut, (cut) => update({ cut })),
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
  heal.append(preset("Reset every link", () => change({ links: [] })));
  nodes.push(heal, el("p", "saved"));
  return nodes;
}

const TIMES = [
  ["proving", "Making a proof", "keys, shares, decryption keys, folds, aggregates"],
  ["checking", "Checking a member", "its key, shares, keyshare or decryption share"],
  ["fetching", "Fetching", "a peer's blobs, the ciphertext, an eligibility read"],
  ["inclusion", "A call reaching its block", "from the writer's submission to the chain"],
];

function timingSettings() {
  const timing = store.timing;
  if (!timing) return [p("Loading…", "muted")];
  const change = (update) => applyTiming({ ...timing, ...update });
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
    preset("All a second", () =>
      change({
        proving: { min: 1, max: 1 },
        checking: { min: 1, max: 1 },
        fetching: { min: 1, max: 1 },
        inclusion: { min: 1, max: 1 },
      }),
    ),
    preset("Closer to real", () =>
      change({
        proving: { min: 60, max: 300 },
        checking: { min: 5, max: 30 },
        fetching: { min: 1, max: 5 },
        inclusion: { min: 12, max: 12 },
      }),
    ),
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
    numberInput(never ? 300 : terms.compute, 1, 604800, (secs) => change({ compute: secs })),
    el("span", "muted", "s"),
    el("span", "muted", "never"),
    checkbox(never, (on) => change({ compute: on ? null : 300 })),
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
    layout();
    renderRows();
    renderHeads();
    renderBand(false);
  };
  const fields = el("div", "fields");
  fields.append(
    field(
      "Lanes",
      choice(
        prefs.view.order,
        [
          ["party", "by party in the focused E3"],
          ["operator", "by operator number"],
        ],
        (order) => change({ order }),
      ),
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
  return [p("What the lanes show. Kept in this browser.", "lede"), fields];
}

function setUpSettings() {
  $("settings-button").addEventListener("click", () =>
    $("settings").hidden ? openSettings() : closeSettings(),
  );
  $("settings-close").addEventListener("click", closeSettings);
  $("settings-tabs").addEventListener("click", (event) => {
    if (!event.target.value) return;
    drawer.tab = event.target.value;
    renderSettings();
  });
}
