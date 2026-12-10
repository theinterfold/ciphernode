"use strict";

// The panel on the right: one input, its historical state and effects; the E3; the delivery queue.

function showTab(tab) {
  const changed = view.tab !== tab;
  view.tab = tab;
  view.panelKey = null;
  renderPanel();
  if (changed) $("panel").scrollTop = 0;
}

/// Which tabs have something to show, and why the others do not.
function tabsWithContent() {
  return {
    step: null,
    e3: store.chain.length || queuedRequest() ? null : "No E3 yet",
    flight: null,
    watch: view.scenario ? null : "Choose a scenario to see what to watch for",
  };
}

function renderPanel() {
  const empty = tabsWithContent();
  if (empty[view.tab]) view.tab = "step";
  renderE3Picker();
  for (const button of $("tabs").querySelectorAll("button")) {
    const chosen = button.value === view.tab;
    button.setAttribute("aria-selected", String(chosen));
    // One stop on Tab for the tablist: its arrow keys move within it.
    button.tabIndex = chosen ? 0 : -1;
    if (chosen) $("panel").setAttribute("aria-labelledby", button.id);
    button.disabled = Boolean(empty[button.value]);
    if (button.value === "watch") {
      button.hidden = !view.scenario;
      const done = view.observations.filter(Boolean).length;
      button.textContent = view.scenario ? `Watch · ${done}/${view.scenario.watch.length}` : "Watch";
    }
    button.title = empty[button.value] ?? "";
    if (button.value === "flight") {
      button.textContent = `Queue · ${fmt(store.flights.length)}`;
    }
  }
  const panel = $("panel");
  const show = (nodes) => panel.replaceChildren(...nodes.filter((node) => node));
  if (view.tab === "e3") return show(e3Panel());
  if (view.tab === "flight") return renderFlightPanel(panel);
  if (view.tab === "watch") {
    const key = `watch:${store.run}:${view.scenario.id}:${view.observations.join(",")}`;
    if (view.panelKey !== key) {
      view.panelKey = key;
      show(watchPanel());
    }
    return;
  }
  // A step's page changes only as what it sent lands.
  const event = store.byId.get(view.selected);
  const landed = event ? consequences(event).length : 0;
  // What it sent that is still on its way, with when each is due, which a delay or an expedite
  // changes; and the lane's steps around it, which its arrows go to.
  const logs = new Set(event?.facts?.map(readKey));
  const flights = event ? store.flights.filter((f) => f.cause === event.id || (f.log && logs.has(readKey(f)))) : [];
  const pending = flights.map((f) => `${f.id}@${f.due}:${f.input_kind ?? f.kind}:${f.unavailable ?? ""}`).join(",");
  const around = event ? `${neighbour(event.id, -1, true)}~${neighbour(event.id, 1, true)}` : "";
  const reads = event?.log ? store.logs.get(readKey(event)).reads.length : 0;
  const key = `${store.run}:${view.selected}:${landed}:${pending}:${around}:${reads}`;
  if (view.panelKey === key) return;
  const same = view.panelKey?.startsWith(`${store.run}:${view.selected}:`);
  const scroll = panel.scrollTop;
  const active = same && panel.contains(document.activeElement) ? document.activeElement : null;
  view.panelKey = key;
  show(event ? eventPanel(event) : introPanel());
  if (active?.isConnected) active.focus({ preventScroll: true });
  panel.scrollTop = same ? scroll : 0;
}

function legendList() {
  const list = el("div", "legend");
  for (const [kind, text] of LEGEND) {
    const swatch = el("span", "swatch");
    swatch.append(el("span", `mark ${kind}`));
    list.append(swatch, el("span", null, text));
  }
  return list;
}

function introPanel() {
  const follow = el("button", "btn", "Follow one E3");
  follow.type = "button";
  follow.addEventListener("click", () => startTour("e3"));
  return [
    el("h2", null, "One step at a time"),
    p("An E3 is one encrypted computation. Press Step for one delivery or Run E3 to see the result."),
    p("Select a row to see what happened.", "muted"),
    section("guide", "Reading the board", null, () => [
      follow, legendList(), line(book(BOOK.step), " ", book(BOOK.sim)),
    ]),
  ];
}

/// A disclosure keeps the reader's choice across redraws. Pass a function to build expensive
/// content (including journal reads) only when opened.
function section(id, title, hint, children) {
  const details = el("details", "section");
  const body = el("div", "section-body");
  const fill = () => {
    const nodes = typeof children === "function" ? children() : children;
    body.replaceChildren(...nodes.filter(Boolean));
  };
  details.open = view.sections.has(id);
  if (details.open || typeof children !== "function") fill();
  details.addEventListener("toggle", () => {
    if (!details.isConnected) return;
    if (details.open) {
      view.sections.add(id);
      if (!body.hasChildNodes()) fill();
    } else {
      view.sections.delete(id);
    }
  });
  const summary = el("summary");
  summary.append(el("span", "eyebrow", title));
  if (hint) summary.append(el("span", "hint", hint));
  details.append(summary, body);
  return details;
}

function readMore(...links) {
  const seen = new Set();
  const anchors = links
    .filter(Boolean)
    .map((link) => (Array.isArray(link) ? link : [link.page, link.section, link.title]))
    .filter(([page, section]) => !seen.has(`${page}/${section}`) && seen.add(`${page}/${section}`))
    .map(book);
  if (!anchors.length) return null;
  const node = el("div", "read-more");
  node.append(el("span", "eyebrow", "Read more in the book"), ...anchors);
  return node;
}

function labelCode({ kind, name }) {
  if (kind === "read") return "ReadEligibility";
  const variant = variantName(kind);
  return name === variant ? name : `${variant} ${name}`;
}

function header(title, event) {
  const head = el("div", "step-head");
  const when = [
    `${fmt(event.at)} s`,
    event.type === "step" ? `op ${event.lane}` : null,
    event.e3 !== null ? `E3 ${event.e3}` : null,
    PART_NAMES[event.part],
  ];
  head.append(
    el("h2", null, title),
    el("span", "when", when.filter(Boolean).join(" · ")),
  );
  const nav = el("div", "nav-row");
  const navButton = (text, id, hint) => {
    const button = el("button", "btn", text);
    button.type = "button";
    button.title = hint;
    if (text === "◀" || text === "▶") button.setAttribute("aria-label", hint);
    button.disabled = id === null || id === undefined;
    button.addEventListener("click", () => select(id, { scroll: true }));
    return button;
  };
  nav.append(
    navButton("◀", neighbour(event.id, -1, true), "The lane's step before"),
    navButton("▶", neighbour(event.id, 1, true), "The lane's step after"),
    navButton("What sent it", event.cause ?? null, "The row that sent what this one delivered"),
  );
  const who = event.lane === 0 ? "The chain" : `Op ${event.lane}`;
  return [head, p(`${who} ${event.did}.`, "step-outcome"), nav];
}

function eventPanel(event) {
  switch (event.type) {
    case "step":
      return stepPanel(event);
    case "tx":
      return txPanel(event);
    case "restart":
      return restartPanel(event);
    case "caught_up":
      return caughtUpPanel(event);
    case "refused":
      return [
        ...header(`op ${event.lane} · refused`, event),
        section("delivery-context", "Delivery details", null, [p(event.summary), causeLine(event), readMore(BOOK.admission, BOOK.rule)]),
      ];
    case "lost":
      return [
        ...header(`${operatorName(event.lane)} · lost`, event),
        section("delivery-context", "Delivery details", null, [
          causeLine(event),
          p(event.input.kind === "tx"
            ? "The call never reached the contracts, so there is no chain log for it."
            : "Gossip has no delivery receipt. A node that missed the message gets another chance when the sender sends it again."),
          readMore(BOOK.resend),
        ]),
      ];
    case "offline":
      return [
        ...header(`op ${event.lane} · down`, event),
        section("recovery", "Recovery details", null, [
          p(event.summary),
          p("While the node is down, gossip sent to it is lost. After it starts again its reader catches up with the chain."),
          event.abandoned.length ? abandonedList(event.abandoned) : null,
          readMore(BOOK.crash),
        ]),
      ];
    default:
      return [...header(operatorName(event.lane), event)];
  }
}

function causeLine(event) {
  const cause = store.byId.get(event.cause);
  if (!cause) return null;
  const travel = event.at - event.sent;
  return line(
    `Sent at ${fmt(event.sent)} by `,
    goto(cause.id, `${operatorName(cause.lane)}'s row`),
    travel ? `, ${seconds(travel)} on the way.` : ", in the same second.",
  );
}

const ADMISSION_TEXT = {
  Deliver: "the node uses it now.",
  Fetch: "the node uses it once its blobs are in the store, so it fetches them first.",
  Hold: "it waits in the hold for the chain fact that lets the node judge it.",
};

/// Where items went, one line for each outcome: the rows that took them, the ones still in
/// flight, and the ones that went nowhere.
function fates(received, flying, { chainReads = false, gone = 0 } = {}) {
  const outcomes = { delivered: [], refused: [], lost: [] };
  for (const event of received) {
    const kind = event.type === "refused" || event.type === "lost" ? event.type : "delivered";
    outcomes[kind].push(event);
  }
  const lines = [];
  const rows = (text, events) => {
    if (!events.length) return;
    const node = el("span", "sub", text);
    events.forEach((event, index) => {
      if (index) node.append(", ");
      const name = chainReads ? "" : `${deliveryName(event)} · `;
      node.append(goto(event.id, `${name}${operatorName(event.lane)} at ${fmt(event.at)} s`));
    });
    lines.push(node);
  };
  rows(chainReads ? "Read by " : "Delivered: ", outcomes.delivered);
  rows("Refused at admission: ", outcomes.refused);
  rows("Lost: ", outcomes.lost);
  if (flying.length) {
    const queued = el("span", "sub", "Queued: ");
    flying.forEach((flight, i) => {
      if (i) queued.append(", ");
      const link = el("button", "goto", nextDelivery(flight));
      link.type = "button";
      link.addEventListener("click", () => showFlight(flight.id));
      queued.append(link);
    });
    lines.push(queued);
  }
  if (gone) lines.push(el("span", "sub", gone === 1 ? "Called off, or dropped" : `${gone} called off, or dropped`));
  return lines;
}

function effectFates(event, effect) {
  if (effect.kind === "gossip") {
    // Two Shares effects in the same step have different recipients. Copies, including a copy
    // made by hand later, still name the outbox entry of their own message.
    const received = (store.children.get(event.id) ?? [])
      .map((id) => store.byId.get(id))
      .filter((child) => child.gossip_key === effect.key);
    const flying = store.flights.filter((f) => f.cause === event.id && f.gossip_key === effect.key);
    return fates(received, flying);
  }
  const received = effect.items.map((id) => store.byId.get(store.consumer.get(id))).filter(Boolean);
  const flying = store.flights.filter((f) => effect.items.includes(f.id));
  return fates(received, flying, { gone: effect.items.length - received.length - flying.length });
}

function effectList(event, effects, deadline, valueAt) {
  const list = el("ul", "effects");
  for (const [i, effect] of effects.entries()) {
    const item = el("li", `effect ${effect.kind}`);
    const scope = store.chain.length > 1 ? `E3 ${effect.e3}: ` : "";
    const what = el("b", "what", `${scope}${labelCode(effect)}`);
    const detail = eventDetail(effect);
    const outcomes = effectFates(event, effect);
    if (effect.status === "held") outcomes.push(el("span", "sub", "Held in the outbox"));
    if (deadline) item.append(el("small", "muted", "Deadline passed"));
    item.append(what, el("span", null, detail));
    item.append(...outcomes);
    if (valueAt) {
      item.append(payload("Effect fields", () => valueAt(i), `effect-${effect.key}`));
    }
    list.append(item);
  }
  return list;
}

function eventDetail(label) {
  return label.repeated ? label.words : label.detail || label.words;
}

/// Open the exact public values carried by the input/effect. Nested maps and large proof lists
/// are built only as they are opened. Keep named fields intact when their delivery links update.
function payload(title, load, id) {
  if (id && view.fields.has(id)) return view.fields.get(id);
  const details = el("details", "payload");
  if (id) {
    details.id = id;
    view.fields.set(id, details);
  }
  const body = el("div", "payload-body");
  details.append(el("summary", null, title), body);
  details.addEventListener("toggle", async () => {
    if (!details.open || body.hasChildNodes()) return;
    body.append("Reading…");
    try {
      let value = await load();
      const variants = [];
      while (value && typeof value === "object" && !Array.isArray(value)) {
        const keys = Object.keys(value);
        if (keys.length !== 1 || !/^[A-Z]/.test(keys[0])) break;
        variants.push(keys[0]);
        value = value[keys[0]];
      }
      const path = variants.length ? [el("small", "muted", variants.join(" › "))] : [];
      const entries = value !== null && typeof value === "object" ? Object.entries(value) : [];
      if (!entries.length) {
        body.replaceChildren(...path, el("code", null, value === null ? "None" : typeof value === "object" ? "(empty)" : String(value)));
        return;
      }
      const list = el("div", "payload-values");
      for (const [name, field] of entries) {
        if (field !== null && typeof field === "object") {
          list.append(payload(Array.isArray(field) ? `${name} [${field.length}]` : name, () => field));
        } else {
          const pair = el("dl", "kv");
          pair.append(el("dt", null, name), el("dd", null, field === null ? "None" : String(field)));
          list.append(pair);
        }
      }
      body.replaceChildren(...path, list);
    } catch (error) {
      body.replaceChildren(p(error.message, "muted"));
    }
  });
  return details;
}

function proofList(event, reading) {
  const names = [...new Set(event.proofs.map((p) => p.name))].join(", ");
  const rows = event.proofs.map((proof, i) => {
    const field = payload(`${proof.name} · ${proof.subject}`, async () => {
      const fields = { "Proof blob": proof.data.hash, "Bytes": proof.data.len, "Public inputs": proof.public_inputs };
      if (proof.sign_index != null) {
        const { effects } = await reading.result;
        const index = event.effects.findIndex((e) => e.kind === "sign" && e.e3 === event.e3);
        const batch = effects[event.deadlines.length + index].Sign;
        const label = batch.purpose.Dkg === "FoldAttestation" ? "Fold attestation hash" : `Signing hash ${proof.sign_index + 1}`;
        fields[label] = batch.hashes[proof.sign_index];
      }
      return fields;
    }, `proof-${event.id}-${i}`);
    field.dataset.proof = i;
    return field;
  });
  return section("proofs", `Proof outputs (${event.proofs.length})`, names, [
    p("Returned together by one mock job.", "muted"), ...rows,
  ]);
}

/// Board branches and shared links open the same field of the same journal entry.
function inspectBranch(event, target, scroll = false) {
  if (!view.expandedSteps.has(event.id)) {
    view.expandedSteps.add(event.id);
    renderRows();
  }
  view.sections.add("step-details");
  view.panelKey = null;
  select(event.id, { scroll });
  const field = $(target);
  if (!field) return;
  for (let node = field; node; node = node.parentElement) {
    if (node.tagName === "DETAILS") node.open = true;
  }
  field.querySelector("summary")?.focus({ preventScroll: true });
  field.scrollIntoView({ block: "nearest" });
}

// Several proofs may be open. Tabbing past a closed one leaves the last inspected proof selected.
function rememberProof({ target }) {
  const field = target.closest("details[open][data-proof]");
  if (field) view.proof = Number(field.dataset.proof);
}
$("panel").addEventListener("focusin", rememberProof);
$("panel").addEventListener("toggle", rememberProof, true);

function factValues(fact) {
  const seed = fact.value.SeedReady?.seed;
  if (!seed) return p(fact.detail);
  const values = el("dl", "kv");
  values.append(el("dt", null, "Committee seed"), el("dd", null, BigInt(seed.seed).toString()),
    el("dt", null, "Ticket deadline"), el("dd", null, `${fmt(seed.deadline)} s`));
  return values;
}

function outboxList(entries) {
  if (!entries.length) return p("No unfinished work in its outbox.", "muted");
  const list = el("ul", "outbox");
  for (const entry of entries) {
    const item = el("li");
    item.title = `Entry ${entry.key}: ${labelCode(entry)}\n${entry.detail}`;
    const state = { recovered: "waits for catch-up", held: "held back", stopped: "node down", running: "in progress" };
    const scope = store.chain.length > 1 ? `E3 ${entry.e3}: ` : "";
    item.append(el("span", null, scope + entry.words), el("span", "state", state[entry.state]));
    list.append(item);
  }
  return list;
}

function abandonedList(abandoned) {
  const list = el("ul", "list");
  for (const text of abandoned) list.append(el("li", null, text));
  return section("abandoned", "Died with the process", `${abandoned.length}`, [
    list,
    p("Their effects stay in the outbox, which runs them again if they are still owed.", "muted"),
  ]);
}

function stepPanel(event) {
  const nodes = header(deliveryName(event), event);
  const log = store.logs.get(readKey(event));
  const fact = log?.source.facts.find((f) => readKey(f) === readKey(event));
  if (fact?.value.SeedReady) nodes.push(factValues(fact));
  if (event.before !== event.after) {
    nodes.push(line("State: ", event.before ?? "Not held", " → ", event.after ?? "No longer held"));
  }
  if (event.other_e3s?.length) {
    nodes.push(p(`Also updated: ${event.other_e3s.map((other) => `E3 ${other.e3}`).join(", ")}.`, "muted"));
  }
  const count = event.deadlines.length + event.effects.length;
  const proofs = event.proofs?.length ?? 0;
  const hint = [`${count} effect${count === 1 ? "" : "s"}`];
  if (proofs) hint.unshift(`${proofs} proof${proofs === 1 ? "" : "s"}`);
  nodes.push(section("step-details", "Step details", hint.join(" · "), () => stepDetails(event, log, fact)));
  return nodes;
}

function stepDetails(event, log, fact) {
  const reading = inspectionFor(event);
  const input = el("section", "step-input");
  input.append(el("h3", null, `Input · ${variantName(event.input.kind)}`));
  if (event.input.from != null) input.append(p(`From op ${event.input.from}`, "muted"));
  input.append(fact ? factValues(fact) : p(eventDetail(event.input)));
  if (event.proofs?.length) input.append(proofList(event, reading));
  input.append(payload("Input fields", async () => (await reading.result).input, "input-fields"));
  const nodes = [input, stateBlock(event)];

  const effects = el("section", "step-effects");
  const count = event.deadlines.length + event.effects.length;
  effects.append(el("h3", null, `Effects · ${count}`));
  const values = async (i) => (await reading.result).effects[i];
  if (event.deadlines.length) effects.append(effectList(event, event.deadlines, true, values));
  if (event.effects.length) effects.append(effectList(event, event.effects, false, (i) => values(i + event.deadlines.length)));
  if (!count) effects.append(p("No work requested.", "muted"));
  nodes.push(effects);

  const history = [p(event.summary), causeLine(event)];
  const reads = log?.reads ?? [];
  if (log && event.cause !== log.source.id) {
    history.push(line("Its reader caught up with a fact logged by ", goto(log.source.id, `the chain at ${fmt(log.source.at)} s`), "."));
  }
  if (reads.length > 1) {
    const links = line("Reads of this chain fact: ");
    reads.forEach((read, i) => {
      if (i) links.append(", ");
      links.append(goto(read.id, `${operatorName(read.lane)} at ${fmt(read.at)} s`));
    });
    history.push(links);
  }
  if (event.admission) {
    history.push(
      p(
        `Before recording a peer's message, the node checks whether it can use it: ${ADMISSION_TEXT[event.admission] ?? event.admission}`,
      ),
    );
  }
  if (event.answers) {
    history.push(p(`This answer closes outbox entry ${event.answers}.`));
  }
  history.push(p(event.snapshot ? "Snapshot saved at this step." : `Entries since last snapshot or start: ${event.since_snapshot}.`));
  if (event.stopped.length) history.push(p(`Closed because no longer owed: ${event.stopped.join(", ")}.`));
  history.push(el("b", null, "Outbox after the step"), outboxList(event.outbox));
  nodes.push(section("engine", "Explanation & journal", `entry ${event.seq}`, history));
  const links = [event.input.link];
  for (const effect of [...event.deadlines, ...event.effects]) links.push(effect.link);
  nodes.push(readMore(...links, BOOK.step, BOOK.commit));
  return nodes;
}

/// The three parts of a step share a single historical read. The full state is fetched only
/// when opened. A reply for an old selection cannot replace the new card.
function inspectionFor(event, e3 = view.inspection?.id === event.id ? view.inspection.e3 : event.e3) {
  if (view.inspection?.id === event.id && view.inspection.e3 === e3) return view.inspection;
  const scope = e3 === null ? "" : `&e3=${e3}`;
  const url = `api/inspect?event=${event.id}&run=${store.run}${scope}`;
  const read = async (raw) => {
    const reply = await world(`${url}&raw=${raw ? 1 : 0}`);
    const data = await reply.json();
    if (!reply.ok) throw new Error(data.error || "The journal could not be read.");
    return data;
  };
  view.inspection = { id: event.id, e3, result: read(false), read, raw: false, full: null };
  return view.inspection;
}

function stateBlock(event, e3 = inspectionFor(event).e3) {
  const reading = inspectionFor(event, e3);
  if (reading.card?.isConnected) return reading.card;
  const card = el("section", "state-card");
  reading.card = card;
  const heading = el("h3", null, e3 === null ? "Node state" : `E3 ${e3} state`);
  card.append(heading);
  if (event.other_e3s?.length) {
    const label = el("label", null, "State for ");
    const select = el("select");
    for (const id of [event.e3, ...event.other_e3s.map((other) => other.e3)]) {
      select.append(new Option(`E3 ${id}`, id));
    }
    select.value = String(e3);
    select.addEventListener("change", () => {
      const next = stateBlock(event, Number(select.value));
      card.replaceWith(next);
      next.querySelector("select").focus();
    });
    label.append(select);
    card.append(label);
  }
  const loading = p("Reading its journal…", "muted");
  card.append(loading);
  reading.result.then((data) => {
    if (view.inspection !== reading || !card.isConnected) return;
    loading.remove();
    if (e3 !== null) heading.append(" ", el("span", "stage-tag", data.stage ?? "Not held"));
    const current = data.facts.find((f) => f.name === "This node");
    const transition = el("dl", "kv transition");
    if (current.was != null) {
      transition.append(el("dt", null, "Before"), el("dd", null, current.was || "Not held"));
    }
    transition.append(el("dt", null, `Op ${event.lane} after`), el("dd", null, current.value));
    card.append(transition);
    const others = data.facts.filter((f) => f !== current);
    const changed = [
      ...others.filter((f) => f.was !== null),
      ...data.removed.map((f) => ({ ...f, was: f.value, value: "No longer held" })),
    ];
    const handovers = stepFor(event, e3)?.handovers ?? [];
    for (const handover of handovers) card.append(p(handover.words));
    if (changed.length && current.was === null) {
      // The node can stay in the same phase while a verdict, a roster or a deadline changes.
      card.append(factList(changed.slice(0, 1)));
      if (changed.length > 1) {
        card.append(section("changes", "Other changed fields", String(changed.length - 1), [factList(changed.slice(1))]));
      }
    } else if (changed.length) {
      card.append(section("changes", "Changed fields", String(changed.length), [factList(changed)]));
    }
    const raw = el("button", "btn");
    raw.type = "button";
    const dump = el("div");
    const setRaw = async (open) => {
      reading.raw = open;
      raw.textContent = open ? "Hide raw state" : "Show raw state";
      raw.setAttribute("aria-expanded", String(open));
      dump.replaceChildren();
      if (!open) return;
      dump.append(p("Reading the raw state…", "muted"));
      try {
        reading.full ??= reading.read(true);
        const { state } = await reading.full;
        if (reading.raw && card.isConnected) dump.replaceChildren(tree(state));
      } catch (error) {
        reading.full = null;
        if (reading.raw && card.isConnected) {
          setRaw(false);
          dump.append(p(error.message, "muted"));
        }
      }
    };
    raw.addEventListener("click", () => setRaw(!reading.raw));
    setRaw(reading.raw);
    card.append(section("holdings", "State after this entry", null, [factList(others), raw, dump]));
  }).catch((error) => {
    if (view.inspection !== reading || !card.isConnected) return;
    const retry = el("button", "btn", "Read the state again");
    retry.addEventListener("click", () => {
      view.inspection = null;
      view.fields.clear();
      view.panelKey = null;
      renderPanel();
    });
    loading.remove();
    card.append(p(error.message), retry);
  });
  return card;
}

function factList(facts) {
  const list = el("dl", "state-facts");
  for (const fact of facts) {
    const value = el("dd", null, fact.value);
    if (fact.was != null) value.append(el("small", null, fact.was ? `Before: ${fact.was}` : "New in this step"));
    list.append(el("dt", null, fact.name), value);
  }
  return list;
}

function watchPanel() {
  const scenario = view.scenario;
  const seen = view.observations.filter(Boolean);
  const latest = store.byId.get(Math.max(0, ...seen));
  const pending = scenario.watch.find((_, index) => !view.observations[index]);
  return [
    el("span", "eyebrow", "Watch for · E3 1"),
    el("h2", null, scenario.title),
    p(scenario.text, "lede"),
    pending ? line(el("b", null, "Watch for: "), pending.text) : p("All observations recorded."),
    latest && line("Latest: ", goto(latest.id, `${deliveryName(latest)} · ${operatorName(latest.lane)} at ${fmt(latest.at)} s`)),
    section("checklist", "Scenario checklist", `${seen.length}/${scenario.watch.length}`, () => [watchList(scenario)]),
  ];
}

function watchList(scenario) {
  const list = el("ol", "checklist");
  scenario.watch.forEach((item, index) => {
    const event = store.byId.get(view.observations[index]);
    const row = el("li", event ? "seen" : "");
    const status = el("span", "check", event ? "✓" : "○");
    status.setAttribute("aria-label", event ? "Observed" : "Not yet observed");
    const links = el("div", "check-links");
    if (event) links.append(goto(event.id, `${operatorName(event.lane)} at ${fmt(event.at)} s`));
    links.append(book(item.link));
    row.append(status, el("span", null, item.text), links);
    list.append(row);
  });
  return list;
}

const KEY_FIELDS =
  /^(stage|phase|own|aggregation|selection|failure|published|roster|committee|expelled|end|slot):/;

/// `Debug` output as a tree that folds at each brace.
function tree(text) {
  const root = el("div", "tree");
  const stack = [{ node: root }];
  for (const raw of text.split("\n")) {
    const trimmed = raw.trim();
    if (!trimmed) continue;
    const top = stack[stack.length - 1];
    if (/^[}\])],?$/.test(trimmed) && stack.length > 1) {
      stack.pop();
      top.node.parentElement.append(el("div", "close", trimmed));
      continue;
    }
    if (/[{([]$/.test(trimmed)) {
      const details = el("details");
      details.open = stack.length <= 2;
      const summary = el("summary", KEY_FIELDS.test(trimmed) ? "key-line" : null, trimmed);
      const children = el("div", "children");
      details.append(summary, children);
      top.node.append(details);
      stack.push({ node: children });
      continue;
    }
    top.node.append(el("div", KEY_FIELDS.test(trimmed) ? "leaf key-line" : "leaf", trimmed));
  }
  return root;
}

/// A restart replaces an unread delivery. Attribute both the replacement and its eventual
/// journal entry to the original chain fact, without changing which event queued the work.
function loggedFacts(facts) {
  const rows = [];
  for (const fact of facts) {
    const what = el("div", "logged-fact");
    const key = readKey(fact);
    what.append(el("b", null, fact.name), factValues(fact), payload("Log fields", () => fact.value, `log-${key}`));
    const seen = store.logs.get(key).reads;
    const flying = store.flights.filter((f) => f.log && readKey(f) === key);
    const reads = el("p", "fates");
    reads.append(...fates(seen, flying, { chainReads: true }));
    const lanes = new Set([...seen, ...flying].map((e) => e.lane));
    const waiting = store.operators.filter((op) => !lanes.has(op.number)).map((op) => operatorName(op.number));
    if (waiting.length) reads.append(el("span", "sub", `Still to read it: ${waiting.join(", ")}`));
    rows.push(what, reads);
  }
  return rows;
}

function txPanel(event) {
  if (event.setup) {
    return [
      el("h2", null, "The registry, at time 0"),
      p(event.summary, "story"),
      section("facts", "Registry facts", `${event.facts.length}`, () => [
        p("Each node builds its copy of the registry from these facts.", "muted"),
        ...loggedFacts(event.facts), readMore(BOOK.registry),
      ]),
    ];
  }
  const nodes = header(event.name, event);
  const seed = event.facts.find((fact) => fact.value.SeedReady);
  if (seed) nodes.push(factValues(seed));
  if (event.state && event.before_stage !== event.state.stage) {
    nodes.push(line("On chain: ", event.before_stage ?? "Not requested", " → ", event.state.stage));
  }
  nodes.push(section("call-details", "Call details", `${event.facts.length} log${event.facts.length === 1 ? "" : "s"}`,
    () => txDetails(event)));
  return nodes;
}

function txDetails(event) {
  const call = el("section", "step-input");
  call.append(el("h3", null, `Call · ${event.from} → chain`), p(event.detail), payload("Call fields", () => event.call, "call-fields"));
  const nodes = [call];
  if (event.state) {
    const state = el("section", "state-card");
    const heading = el("h3", null, `E3 ${event.e3} on chain `);
    heading.append(el("span", "stage-tag", event.state.stage));
    state.append(heading);
    if (event.before_stage !== event.state.stage) state.append(p(`Before: ${event.before_stage ?? "not requested"}`));
    state.append(payload("Contract state after this call", () => event.state, "contract-fields"));
    nodes.push(state);
  }
  nodes.push(el("h3", null, `Chain logs · ${event.facts.length}`));
  nodes.push(...(event.facts.length ? loggedFacts(event.facts) : [p("No chain log.", "muted")]));
  nodes.push(readMore(event.link, ...event.facts.map((fact) => fact.link), BOOK.chain));
  return nodes;
}

function restartPanel(event) {
  const nodes = header(
    `op ${event.lane} · ${event.why === "crash" ? "crash and restart" : "back up"}`,
    event,
  );
  if (event.matches === false) {
    nodes.push(
      line(el("span", "pill bad", "different"), " The rebuilt state differs from the one it stopped in."),
    );
  }
  nodes.push(section("recovery", "Recovery details", null, () => [
    p(event.summary),
    event.abandoned.length ? abandonedList(event.abandoned) : null,
    el("b", null, `Recovered from the outbox · ${event.pending.length}`),
    outboxList(event.pending),
    p(`First its reader catches up with the chain (${event.catch_up} to read again). Then the node runs the effects it still owes.`),
    readMore(BOOK.restart, BOOK.crash),
  ]));
  return nodes;
}

function caughtUpPanel(event) {
  const nodes = header(`op ${event.lane} · caught up`, event);
  nodes.push(section("recovery", "Recovery details", null, () => [
    p(event.summary),
    el("b", null, `Still owed: run again · ${event.owed.length}`),
    event.owed.length ? effectList(event, event.owed, false) : p("None.", "muted"),
    el("b", null, `No longer owed: ended · ${event.over.length}`),
    event.over.length ? effectList(event, event.over, false) : p("None.", "muted"),
    readMore(BOOK.restart, BOOK.owed),
  ]));
  return nodes;
}

// ---- The E3 -------------------------------------------------------------------------------

function renderE3Picker() {
  const picker = $("e3-picker");
  picker.hidden = view.tab !== "e3" || store.chain.length < 2;
  if (picker.hidden) return;
  const select = $("focus");
  // Request terms are fixed when the request lands. Leave the options alone during playback.
  if (select.dataset.run !== String(store.run) || select.length !== store.chain.length) {
    select.replaceChildren(...store.chain.map((r) => new Option(`E3 ${r.e3} · ${r.size}`, r.e3)));
    select.dataset.run = String(store.run);
  }
  select.value = String(view.focus);
}

function e3Panel() {
  const request = focusRequest();
  if (!request) {
    const queued = queuedRequest(runTarget());
    return queued
      ? [el("h2", null, `E3 ${queued.e3} · Request queued`), p(`The request is due on chain at ${fmt(queued.due)} s.`)]
      : [el("h2", null, "No E3 yet"), p("Request one with + E3 in the chain's lane.")];
  }
  const status = {
    Requested: "Operators submit tickets for a place on the committee.",
    CommitteeFinalized: "The committee is making its public key.",
    KeyPublished: "The public key is on chain. The committee is waiting for the encrypted result.",
    CiphertextReady: "The committee is decrypting the result.",
    Complete: request.plaintext_by ? `Op ${request.plaintext_by} published the plaintext.` : "The plaintext is on chain.",
    Failed: request.failure_words ? `The E3 failed: ${request.failure_words}.` : "The chain marked the E3 as failed.",
  };
  const { rows, total } = phaseRows(request);
  return [
    el("h2", null, `E3 ${request.e3} · ${phaseOf(request).label}`),
    stageBar(request),
    p(status[request.stage]),
    section("timeline", "Phase timeline", total.took, () => phaseTimeline(rows, total)),
    section("committee", "Committee", `${request.committee.length} of ${request.n} seats`, () => committeeDetails(request)),
    section("terms", "Request terms", request.size, () => [requestTerms(request), readMore(BOOK.stages, BOOK.leaving)]),
  ];
}

function phaseTimeline(rows, total) {
  const phase = (row, kind) => {
    const node = el("div", `${kind} ${row.state}`);
    const took = el("span", "took", row.took ?? "—");
    node.append(el("span", "dot"), el("span", null, row.name), took);
    if (row.detail.length) node.append(el("span", "detail", row.detail.join(" · ")));
    return node;
  };
  const timeline = el("div", "timeline");
  timeline.append(...rows.map((row) => phase(row, "phase")));
  return [timeline, phase(total, "phase total")];
}

function committeeDetails(request) {
  const parties = el("div", "parties");
  if (request.committee.length) {
    request.committee.forEach((number, party) => {
      const roles = [];
      if (request.roster.includes(number)) roles.push("roster");
      if (request.expelled.includes(number)) roles.push("expelled");
      if (request.key_by === number) roles.push("published the key");
      if (request.plaintext_by === number) roles.push("published the plaintext");
      const row = el("div", "party");
      row.append(el("span", "muted", `party ${party}`), el("span", null, `op ${number}`));
      if (roles.length) row.append(el("span", null, ""), el("span", "roles", roles.join(" · ")));
      parties.append(row);
    });
    const others = store.operators
      .map((op) => op.number)
      .filter((n) => !request.committee.includes(n));
    if (others.length) {
      parties.append(p(`Not selected: ${others.map((n) => `op ${n}`).join(", ")}`, "muted"));
    }
  } else {
    const tickets = request.tickets.length
      ? `Tickets so far from ${request.tickets.map((n) => `op ${n}`).join(", ")}.`
      : "No ticket yet.";
    parties.append(p(`Not chosen yet. ${tickets}`, "muted"));
  }
  const nodes = [
    p(`${request.size} committee: ${request.n} members, ${request.h} dealers in the roster, ${request.t + 1} shares needed to decrypt.`),
    parties,
    p(
      request.holders.length
        ? `Still held by ${request.holders.map((n) => `op ${n}`).join(", ")}.`
        : "No node currently holds it.",
      "muted",
    ),
  ];
  const first = request.committee[0];
  const handovers = [
    ["key", request.key_by],
    ["plaintext", request.plaintext_by],
  ].filter(([, by]) => by && first && by !== first);
  for (const [what, by] of handovers) {
    nodes.push(
      p(
        `The ${what} came from op ${by}, not party 0 (op ${first}): party 0 did not get it on chain in time, or could not aggregate, so the next member took over.`,
      ),
    );
  }
  if (handovers.length) nodes.push(readMore(BOOK.failover));
  return nodes;
}

function requestTerms(request) {
  const { terms } = request;
  const list = el("dl", "kv");
  const add = (name, value) => list.append(el("dt", null, name), el("dd", null, value));
  add("Tickets", `until ${seconds(terms.tickets)} after the request`);
  add("DKG window", `${seconds(terms.dkg)} after the ticket deadline`);
  add("Computation", terms.compute === null ? "never: the E3 times out" : `${seconds(terms.compute)} after the key`);
  add("Ciphertext due", `${seconds(terms.compute_window)} after the key`);
  add("Plaintext due", `${seconds(terms.decryption_window)} after the ciphertext`);
  return list;
}

// ---- The delivery queue -------------------------------------------------------------------

function renderFlightPanel(panel) {
  const last = store.events.findLast((event) => !event.setup && event.item != null);
  const outcome = ["lost", "refused"].includes(last?.type) ? ` (${last.type})` : "";
  const lastLink = last && line(
    "Last recorded delivery: ",
    goto(last.id, `${deliveryName(last)} · ${operatorName(last.lane)} at ${fmt(last.at)} s${outcome}`),
  );
  const next = store.flights[0];
  if (!next) {
    panel.replaceChildren(el("h2", null, "Delivery queue"), p("Nothing is waiting."));
    if (lastLink) panel.append(lastLink);
    return;
  }
  const picked = store.flights.find((f) => f.id === view.selectedFlight) ?? next;
  const key = `${store.run}:${picked.id}`;
  let bar = panel.querySelector(".action-bar");
  if (bar?.dataset.item !== key) {
    bar = el("section", "action-bar");
    bar.tabIndex = -1;
    bar.dataset.item = key;
    const preview = el("p");
    preview.id = "queue-next";
    const list = el("div");
    list.id = "queue-list";
    panel.replaceChildren(el("h2", null, "Delivery queue"), preview, bar, deliveryDetails(picked), list);
  }
  const preview = $("queue-next");
  preview.hidden = picked === next;
  if (!preview.hidden) {
    const link = el("button", "goto", nextDelivery(next));
    link.type = "button";
    link.addEventListener("click", () => showFlight(next.id));
    preview.replaceChildren("Step will deliver: ", link);
  }
  bar.replaceChildren(
    el("span", "eyebrow", picked === next ? "Next delivery" : "Selected delivery"),
    el("b", null, `${deliveryName(picked)} · ${fmt(picked.due)} s`),
    p(flightRoute(picked)),
  );
  // Keep the open controls mounted. A fetch can change its outcome, or lose its Fail action.
  const words = panel.querySelector(".flight-words");
  if (words) words.textContent = picked.words;
  for (const button of panel.querySelectorAll("[data-flight-action]")) {
    button.hidden = !picked.actions.includes(button.dataset.flightAction);
  }
  $("queue-list").replaceChildren(section("queue-list", "All queued deliveries", fmt(store.flights.length),
    () => [lastLink, ...flightList(picked)]));
}

function deliveryDetails(picked) {
  const hint = picked.actions.length ? "timing & controls" : null;
  return section("delivery-details", "Delivery details", hint, () => {
    const current = store.flights.find((f) => f.id === picked.id);
    const source = store.byId.get(picked.cause);
    const queued = `Queued at ${fmt(picked.sent)} s`;
    const when = source ? line(queued, " by ", goto(source.id, deliveryName(source))) : p(queued);
    const info = [p(current.words, "flight-words"), when];
    if (current.actions.length) info.push(flightActions(current));
    else if (picked.kind === "chain") info.push(p("Chain reads stay in log order.", "muted"));
    return info;
  });
}

function flightList(picked) {
  const list = el("div", "flights");
  for (const flight of store.flights.slice(0, view.queueLimit)) {
    const row = el("button", "flight-row");
    row.type = "button";
    row.setAttribute("aria-pressed", String(flight === picked));
    if (flight === picked) row.classList.add("selected");
    const what = el("span");
    what.append(el("b", null, deliveryName(flight)), el("small", null, flightRoute(flight)));
    const when = el("span", "due", `${fmt(flight.due)} s`);
    if (flight === store.flights[0]) when.prepend(el("small", null, "NEXT"));
    row.append(when, what);
    row.addEventListener("click", () => showFlight(flight.id));
    list.append(row);
  }
  const nodes = [list];
  if (store.flights.length > view.queueLimit) {
    const more = el("button", "btn", "Show more deliveries");
    more.type = "button";
    more.addEventListener("click", () => {
      const firstAdded = view.queueLimit;
      view.queueLimit += 100;
      renderPanel();
      $("queue-list").querySelectorAll(".flight-row")[firstAdded].focus();
    });
    nodes.push(more);
  }
  return nodes;
}
