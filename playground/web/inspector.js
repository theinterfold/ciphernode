"use strict";

// The panel on the right: one step at a time (a plain summary first, the details folded below),
// the focused E3 on chain, and what is in flight.

function showTab(tab) {
  view.tab = tab;
  view.panelKey = null;
  renderPanel();
}

function renderPanel() {
  for (const button of $("tabs").querySelectorAll("button")) {
    button.setAttribute("aria-selected", String(button.value === view.tab));
  }
  const panel = $("panel");
  const show = (nodes) => panel.replaceChildren(...nodes.filter((node) => node));
  if (view.tab === "e3") return show(e3Panel());
  if (view.tab === "flight") return show(flightPanel());
  // A step's page changes only as what it sent lands.
  const event = store.byId.get(view.selected);
  const landed = event ? consequences(event).length : 0;
  const pending = event ? store.flights.filter((f) => f.cause === event.id).length : 0;
  const key = `${store.run}:${view.selected}:${landed}:${pending}`;
  if (view.panelKey === key) return;
  const same = view.panelKey?.startsWith(`${store.run}:${view.selected}:`);
  const scroll = panel.scrollTop;
  view.panelKey = key;
  show(event ? eventPanel(event) : introPanel());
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
  const tour = el("button", "btn btn-primary", "Take the tour");
  tour.type = "button";
  tour.addEventListener("click", () => startTour("dashboard"));
  const follow = el("button", "btn", "Follow one E3");
  follow.type = "button";
  follow.addEventListener("click", () => startTour("e3"));
  const actions = el("div", "help-actions");
  actions.append(tour, follow);
  return [
    el("h2", null, "One step at a time"),
    p(
      "Press Step to deliver the next thing in flight, or Play. Click a row to read that step: what the node took in, what it did, and why.",
      "lede",
    ),
    actions,
    el("h3", "eyebrow", "Marks"),
    legendList(),
    line(book(BOOK.step), " ", book(BOOK.sim)),
  ];
}

/// A folded part of the panel, which stays open or closed as the reader left it.
function section(id, title, hint, children) {
  const details = el("details", "section");
  details.open = view.sections.has(id);
  details.addEventListener("toggle", () => {
    if (details.open) view.sections.add(id);
    else view.sections.delete(id);
  });
  const summary = el("summary");
  summary.append(el("span", "eyebrow", title));
  if (hint) summary.append(el("span", "hint", hint));
  const body = el("div", "section-body");
  body.append(...children.filter(Boolean));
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

function header(title, event) {
  const head = el("div", "step-head");
  head.append(
    el("h2", null, title),
    el("span", "when", `${fmt(event.at)} s${event.e3 !== null ? ` · E3 ${event.e3}` : ""}`),
  );
  const nav = el("div", "nav-row");
  const navButton = (text, id, hint) => {
    const button = el("button", "btn", text);
    button.type = "button";
    button.title = hint;
    button.disabled = id === null || id === undefined;
    button.addEventListener("click", () => select(id, { scroll: true }));
    return button;
  };
  nav.append(
    navButton("◀", neighbour(event.id, -1, true), "The lane's step before"),
    navButton("▶", neighbour(event.id, 1, true), "The lane's step after"),
    navButton("What sent it", event.cause ?? null, "The row that sent what this one delivered"),
  );
  return [head, nav, el("p", "story", event.summary)];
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
        causeLine(event),
        readMore(BOOK.admission, BOOK.rule),
      ];
    case "lost":
      return [
        ...header(`${operatorName(event.lane)} · lost`, event),
        causeLine(event),
        p(
          "Gossip has no delivery receipt. The sender sends a message again, now and then, while it is still useful; a node that missed it gets another chance only that way.",
          "muted",
        ),
        readMore(BOOK.resend),
      ];
    case "offline":
      return [
        ...header(`op ${event.lane} · down`, event),
        p(
          "While it is down, gossip sent to it is lost, and the chain goes on without it: its reader reads what it missed when it starts again.",
          "muted",
        ),
        event.abandoned.length ? abandonedList(event.abandoned) : null,
        readMore(BOOK.crash),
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
function fates(items) {
  const outcomes = { delivered: [], refused: [], lost: [] };
  const flying = [];
  let gone = 0;
  for (const item of items) {
    const consumer = store.byId.get(store.consumer.get(item));
    if (consumer) {
      const kind = consumer.type === "refused" || consumer.type === "lost" ? consumer.type : "delivered";
      outcomes[kind].push(consumer);
      continue;
    }
    const flight = store.flights.find((f) => f.id === item);
    if (flight) flying.push(flight);
    else gone += 1;
  }
  const lines = [];
  const rows = (text, events) => {
    if (!events.length) return;
    const node = el("span", "sub", text);
    events.forEach((event, index) => {
      if (index) node.append(", ");
      node.append(goto(event.id, `${operatorName(event.lane)} at ${fmt(event.at)}`));
    });
    lines.push(node);
  };
  rows("Delivered to ", outcomes.delivered);
  rows("Refused by ", outcomes.refused);
  rows("Lost on the way to ", outcomes.lost);
  if (flying.length) {
    const due = new Set(flying.map((flight) => flight.due));
    const text =
      due.size === 1
        ? `In flight to ${flying.map((f) => operatorName(f.lane)).join(", ")}, due at ${fmt(flying[0].due)}`
        : `In flight to ${flying.map((f) => `${operatorName(f.lane)} (due ${fmt(f.due)})`).join(", ")}`;
    lines.push(el("span", "sub", text));
  }
  if (gone) lines.push(el("span", "sub", gone === 1 ? "Called off, or dropped" : `${gone} called off, or dropped`));
  return lines;
}

function effectList(effects, deadline) {
  const list = el("ul", "effects");
  for (const effect of effects) {
    const item = el("li", `effect ${effect.kind}`);
    const what = el("span", "what");
    what.append(
      el("b", null, `${deadline ? "⏱ " : ""}${FX_WORDS[effect.kind] ?? effect.kind}`),
      ` ${effect.name}`,
    );
    const outcomes = fates(effect.items);
    if (effect.lost.length) {
      const lanes = effect.lost.map((n) => `op ${n}`).join(", ");
      outcomes.push(el("span", "sub", `Lost on the way to ${lanes}`));
    }
    if (effect.status === "held") outcomes.push(el("span", "sub", "Held in the outbox"));
    item.append(el("span", "key", effect.key), what);
    if (effect.detail) item.append(el("span", "sub", effect.detail));
    item.append(...outcomes);
    list.append(item);
  }
  return list;
}

function outboxList(entries) {
  if (!entries.length) return p("Empty: nothing is owed.", "muted");
  const list = el("ul", "outbox");
  for (const entry of entries) {
    const item = el("li");
    item.append(
      el("span", "muted", entry.key),
      el("span", null, `${FX_WORDS[entry.kind] ?? entry.kind} ${entry.name}`),
      el("span", "state", entry.state),
    );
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

function phaseChange(event) {
  if (event.before === event.after) return null;
  const change = el("div", "phase-change");
  change.append(
    el("span", null, event.before ?? "nothing yet"),
    el("span", "arrow", "→"),
    el("b", null, event.after ?? "let the E3 go"),
  );
  return change;
}

function stepPanel(event) {
  const nodes = header(`op ${event.lane} · step ${event.seq}`, event);
  nodes.push(phaseChange(event));

  const input = [];
  const what = el("p");
  what.append(el("b", null, `${event.input.kind.replace("_", " ")} ${event.input.name}`));
  if (event.input.from) what.append(` from op ${event.input.from}`);
  input.push(what);
  if (event.input.detail) input.push(p(event.input.detail, "muted"));
  input.push(causeLine(event));
  if (event.admission) {
    input.push(
      p(
        `Admission, before the journal: ${event.admission}: ${ADMISSION_TEXT[event.admission] ?? ""}`,
      ),
    );
  }
  if (event.answers) {
    input.push(p(`It answers outbox entry ${event.answers}, which ends in this same commit.`));
  }
  nodes.push(section("input", "What came in", event.input.name, input));

  const count = event.deadlines.length + event.effects.length;
  const effects = [];
  if (event.deadlines.length) {
    effects.push(
      p("A deadline had passed: every step applies those first.", "muted"),
      effectList(event.deadlines, true),
    );
  }
  if (event.effects.length) effects.push(effectList(event.effects, false));
  if (!count) effects.push(p("Nothing. The node waits for something else.", "muted"));
  nodes.push(section("effects", "What it did", count ? `${count}` : "nothing", effects));

  const engine = [
    p(
      `One transaction: the input with its time, ${count} effect${count === 1 ? "" : "s"} into the outbox${event.answers ? `, the end of entry ${event.answers}` : ""}${event.snapshot ? ", and a snapshot of the whole state" : ""}. Only then do the effects run.`,
    ),
    p(
      event.snapshot
        ? "The snapshot replaced the journal before it; a restart now starts here."
        : `${event.since_snapshot} journal entr${event.since_snapshot === 1 ? "y" : "ies"} after the latest snapshot (one every ${store.setup?.snapshot_every ?? "?"} steps): a restart replays ${event.since_snapshot === 1 ? "it" : "them"}.`,
      "muted",
    ),
  ];
  if (event.stopped.length) {
    engine.push(
      p(
        `No longer owed after this step, so the runtime stopped them: ${event.stopped.join(", ")}.`,
      ),
    );
  }
  engine.push(el("span", "eyebrow", `Outbox after the step (${event.outbox.length})`));
  engine.push(outboxList(event.outbox));
  nodes.push(section("engine", "The engine", `step ${event.seq}`, engine));

  nodes.push(section("state", "The node's state", null, [stateBlock(event)]));
  const links = [event.input.link];
  for (const effect of [...event.deadlines, ...event.effects]) links.push(effect.link);
  nodes.push(readMore(...links, BOOK.step, BOOK.commit));
  return nodes;
}

function stateBlock(event) {
  const holder = el("div");
  const button = el("button", "btn", `Show op ${event.lane}'s state after this step`);
  button.type = "button";
  const render = (data) => {
    holder.replaceChildren(
      p(
        `Rebuilt by replaying op ${data.operator}'s journal up to step ${data.seq}, as a restart would.`,
        "muted",
      ),
      tree(data.state),
    );
  };
  button.addEventListener("click", async () => {
    button.disabled = true;
    try {
      const response = await fetch(`/api/inspect?event=${event.id}&run=${store.run}`);
      const data = await response.json();
      if (!response.ok) throw new Error(data.error);
      view.inspection = { id: event.id, data };
      render(data);
    } catch (error) {
      button.disabled = false;
      toast(error.message || "The state is not available.", true);
    }
  });
  holder.append(button);
  if (view.inspection?.id === event.id) render(view.inspection.data);
  return holder;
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

function txPanel(event) {
  if (event.setup) {
    const facts = el("ul", "list");
    for (const fact of event.facts) facts.append(el("li", null, `${fact.name} · ${fact.detail}`));
    return [
      el("h2", null, "The registry, at time 0"),
      el("p", "story", event.summary),
      p(
        "Before any request, the chain lists the operators: each active, with its tickets, its own bond owner, and enabled; and the slashing manager and vote validity that each request snapshots. Every node builds its copy of the registry from these facts.",
        "muted",
      ),
      section("facts", "Facts", `${event.facts.length}`, [facts]),
      readMore(BOOK.registry),
    ];
  }
  const nodes = header(`Chain · block ${fmt(event.at)}`, event);
  const call = [line(el("b", null, `${event.from} → ${event.name}`), ` · ${event.detail}`)];
  call.push(causeLine(event));
  if (!event.accepted) {
    call.push(
      p(
        "The node that sent it learns of this only by what the chain logs, or does not.",
        "muted",
      ),
    );
  }
  nodes.push(section("call", "The call", event.name, call));
  if (event.facts.length) {
    const logged = [];
    for (const fact of event.facts) {
      logged.push(line(el("b", null, fact.name), ` · ${fact.detail}`));
      const reads = el("p", "fates");
      reads.append(...fates(fact.items));
      logged.push(reads);
    }
    nodes.push(section("effects", "What the chain logged", `${event.facts.length}`, logged));
  }
  nodes.push(readMore(event.link, ...event.facts.map((fact) => fact.link), BOOK.chain));
  return nodes;
}

function restartPanel(event) {
  const nodes = header(
    `op ${event.lane} · ${event.why === "crash" ? "crash and restart" : "back up"}`,
    event,
  );
  if (event.matches === true) {
    nodes.push(
      line(el("span", "pill ok", "same state"), " The rebuilt state equals the state it stopped in."),
    );
  } else if (event.matches === false) {
    nodes.push(
      line(el("span", "pill bad", "different"), " The rebuilt state differs from the one it stopped in."),
    );
  }
  if (event.abandoned.length) nodes.push(abandonedList(event.abandoned));
  nodes.push(
    section("recovered", "Recovered from the outbox", `${event.pending.length}`, [
      outboxList(event.pending),
      p(
        `They wait: first the reader catches up with the chain, from the last log the machine applied (${event.catch_up} to read again now), because an E3 may have moved on. Then the node runs the effects it still owes and ends the others.`,
        "muted",
      ),
    ]),
  );
  nodes.push(readMore(BOOK.restart, BOOK.crash));
  return nodes;
}

function caughtUpPanel(event) {
  const nodes = header(`op ${event.lane} · caught up`, event);
  nodes.push(
    section("effects", "Still owed: run again", `${event.owed.length}`, [
      event.owed.length ? effectList(event.owed, false) : p("None.", "muted"),
    ]),
    section("over", "No longer owed: ended", `${event.over.length}`, [
      event.over.length ? effectList(event.over, false) : p("None.", "muted"),
    ]),
    readMore(BOOK.restart, BOOK.owed),
  );
  return nodes;
}

// ---- The E3 -------------------------------------------------------------------------------

function e3Panel() {
  const request = focusRequest();
  if (!request) return [el("h2", null, "No E3 yet"), p("Request one with + E3 in the chain's lane.", "lede")];
  const terms = request.terms;
  const nodes = [
    el("h2", null, `E3 ${request.e3}`),
    p(
      `${request.size} committee: N ${request.n} members, H ${request.h} in the roster, T ${request.t} + 1 shares to decrypt.`,
      "lede",
    ),
  ];
  const reached = new Map(request.stages);
  const failed = request.stage === "Failed";
  const timeline = el("div", "timeline");
  let previous = null;
  const by = {
    KeyPublished: request.key_by && `published by op ${request.key_by}`,
    Complete: request.plaintext_by && `published by op ${request.plaintext_by}`,
    Failed: request.failed && `${request.failed}${request.settled ? ", settled" : ""}${request.released ? ", released" : ""}`,
  };
  const stages = failed ? [...STAGES.filter((stage) => reached.has(stage)), "Failed"] : STAGES;
  for (const stage of stages) {
    const at = reached.get(stage);
    const node = el("div", "milestone");
    if (at !== undefined) node.classList.add(stage === "Failed" ? "failed" : "done");
    node.append(
      el("span", "dot"),
      el("span", null, STAGE_NAMES[stage]),
      el("span", "at", at !== undefined ? fmt(at) : "—"),
    );
    if (at !== undefined && previous !== null) {
      node.append(el("span", "took", `${seconds(at - previous)} after the stage before`));
    }
    if (by[stage]) node.append(el("span", "by", by[stage]));
    if (at !== undefined) previous = at;
    timeline.append(node);
  }
  nodes.push(timeline);
  if (!["Complete", "Failed"].includes(request.stage)) {
    nodes.push(p(`The ${request.stage} stage times out after ${fmt(request.deadline)}.`, "muted"));
  }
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
  nodes.push(section("committee", "The committee", `${request.committee.length || "—"}`, [parties]));
  const terms_ = el("dl", "kv");
  const dd = (term, value) => terms_.append(el("dt", null, term), el("dd", null, value));
  dd("Tickets", `until ${seconds(terms.tickets)} after the request`);
  dd("DKG window", `${seconds(terms.dkg)} after the ticket deadline`);
  dd("Computation", terms.compute === null ? "never: the E3 times out" : `${seconds(terms.compute)} after the key`);
  dd("Ciphertext due", `${seconds(terms.compute_window)} after the key`);
  dd("Plaintext due", `${seconds(terms.decryption_window)} after the ciphertext`);
  nodes.push(section("terms", "Its terms", null, [terms_]));
  nodes.push(
    p(
      request.holders.length
        ? `Still held by ${request.holders.map((n) => `op ${n}`).join(", ")}.`
        : "No node holds it any more.",
      "muted",
    ),
  );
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
  nodes.push(readMore(BOOK.stages, handovers.length ? BOOK.failover : null, BOOK.leaving));
  return nodes;
}

// ---- In flight ----------------------------------------------------------------------------

function flightPanel() {
  const nodes = [];
  const picked = store.flights.find((f) => f.id === view.selectedFlight);
  const bar = el("div", "action-bar");
  if (picked) {
    const what = el("div", "what");
    what.append(
      el("b", null, flightText(picked)),
      ` → ${operatorName(picked.lane)}, due ${fmt(picked.due)}`,
    );
    bar.append(what, p(picked.detail, "muted"));
    if (picked.actions.length) bar.append(flightActions(picked));
    else bar.append(p("Nothing to do with this one: it is the node's own.", "muted"));
  } else {
    bar.append(
      p(
        "Pick one below to hurry, delay, duplicate or drop it. The first is delivered next.",
        "muted",
      ),
    );
  }
  nodes.push(el("h2", null, `In flight (${fmt(store.flights.length)})`), bar);
  const list = el("div", "flights");
  for (const flight of store.flights.slice(0, 300)) {
    const row = el("button", "flight-row");
    row.type = "button";
    if (flight.id === view.selectedFlight) row.classList.add("selected");
    const what = el("span");
    what.append(el("b", null, flightText(flight)), ` → ${operatorName(flight.lane)}`);
    row.append(el("span", "muted", `@ ${fmt(flight.due)}`), what);
    row.addEventListener("click", () => {
      view.selectedFlight = flight.id === view.selectedFlight ? null : flight.id;
      renderPanel();
      renderBand(false);
      drawPending();
    });
    list.append(row);
  }
  nodes.push(list);
  if (store.flights.length > 300) {
    nodes.push(p(`… and ${fmt(store.flights.length - 300)} more.`, "muted"));
  }
  return nodes;
}
