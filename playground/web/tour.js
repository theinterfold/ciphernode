"use strict";

// An optional tour, in two parts: what each part of the page is for, then one E3 from its request
// to its plaintext. A step points at a part of the page; one waits for the reader to act; the E3
// part runs the world to each phase before it points at the row where the phase happens.

const SEEN_KEY = "playground-tour-seen";
const tour = { name: null, steps: [], index: 0, cleanup: null, element: null };

function tourActive() {
  return tour.name !== null;
}

/// Finds the latest row that `matches`, selects it, and brings it into view.
function focusRow(matches) {
  const event = [...store.events].reverse().find((e) => visible(e) && matches(e));
  if (!event) return null;
  select(event.id);
  reveal(event.id, "auto");
  return view.rowEls.get(event.id) ?? null;
}

function newestRow() {
  const last = view.rows[view.rows.length - 1];
  if (!last) return null;
  reveal(last.event.id, "auto");
  return view.rowEls.get(last.event.id) ?? null;
}

const isStep = (name, kind) => (e) =>
  e.type === "step" && e.input.name === name && (!kind || e.input.kind === kind);
const isCall = (name) => (e) => e.type === "tx" && e.name === name && e.accepted;

/// Waits for the reader to deliver something.
function waitForStep(done) {
  const start = store.cursor;
  const handler = () => {
    if (store.cursor > start) done();
  };
  document.addEventListener("world", handler);
  return () => document.removeEventListener("world", handler);
}

const DASHBOARD_TOUR = [
  {
    title: "A committee in your browser",
    text: [
      "Each operator here runs the v2 node's real machine and engine. Everything between them waits in flight until you deliver it: gossip, job results, signatures, calls to the chain, timers.",
      "This tour shows what each part of the page is for. It takes two minutes, and you can leave it at any time.",
    ],
  },
  {
    target: "#clock",
    title: "Virtual time",
    text: [
      "Time here is virtual. It jumps to whatever is due next, so an hour-long window can pass in one delivery.",
    ],
  },
  {
    target: "#step",
    title: "Deliver one thing",
    text: [
      "Step delivers the next thing in flight to its node, which applies it as one step of its machine.",
    ],
    wait: waitForStep,
    waiting: "Press Step to go on.",
    // With nothing in flight, Step is greyed out: there is nothing to wait for.
    canWait: () => store.next !== null,
    idle: "Nothing is in flight now, so Step is greyed out until something is sent.",
  },
  {
    target: newestRow,
    title: "One row per delivery",
    text: [
      "The row you just delivered. Its mark says what came in. After the arrow, what the node did in that step: run a job, sign, gossip, call the chain. ×2 means it did that twice.",
      "Hover a row to read it in plain words.",
    ],
  },
  {
    target: "#heads",
    title: "One lane per operator",
    text: [
      "The chain is on the left, then one lane per operator. Once the committee is chosen, the lanes follow party order, party 0 first.",
      "Each card says the operator's role in the focused E3, where it is in the protocol, and its journal and outbox.",
    ],
  },
  {
    target: "#body",
    title: "Wires",
    text: [
      "A wire joins a row to the row that sent what it delivered. Messages cross lanes; jobs and signatures loop back in their own lane; chain logs fan out to every node. A dot runs along each new wire.",
    ],
  },
  {
    target: "#band",
    title: "What is in flight",
    text: [
      "Everything sent but not delivered yet waits here, under the lane it goes to, in the order it will arrive. Click one to deliver it next, delay it, duplicate it or drop it.",
    ],
  },
  {
    target: "#inspector",
    before: async () => {
      const last = view.rows[view.rows.length - 1];
      if (last) select(last.event.id);
    },
    title: "The inspector",
    text: [
      "Click a row to read its step here: a summary first, then what came in, what the node did, what the engine committed, and the node's state. The folded parts stay as you leave them.",
    ],
  },
  {
    target: () => $("heads").querySelector(".card-name"),
    title: "Faults and settings, per operator",
    text: [
      "Click an operator's name to crash it, take it down, stall its chain writer, make it deal failing shares, drain it, cut it off from the network, or change its tickets.",
    ],
  },
  {
    target: "#deliver",
    title: "Going faster",
    text: [
      "Play delivers one thing after another, at the speed you pick. Run to delivers everything until a milestone of the focused E3: its committee, its key, its plaintext.",
    ],
  },
  {
    target: ".focus",
    title: "The focused E3",
    text: [
      "The strip follows one E3 through its stages on chain. Request more with + E3 in the chain's lane, and pick which one the page follows here.",
    ],
  },
  {
    target: "#scenario-button",
    title: "Scenarios",
    text: [
      "Ready-made experiments: a crash, a cheating dealer, a stalled key publisher, a split network, slow proofs, and more. Each starts a new world and sets the scene.",
    ],
  },
  {
    target: "#settings-button",
    title: "Settings",
    text: [
      "The network (delay, loss, duplicates, each operator's link), how long work and calls take, the terms of new E3s, the world to start, and what the lanes show.",
    ],
  },
  {
    title: "That is the page",
    text: [
      "Next, follow one E3 from its request to its plaintext. That starts a new world, and stops at each phase to show you where it happens.",
    ],
    next: "Follow one E3",
    onNext: () => startTour("e3"),
  },
];

const E3_TOUR = [
  {
    title: "One E3, from request to plaintext",
    text: [
      "This part starts a new world: four operators and a Minimum committee, so N = 3 members, H = 2 dealers in the roster, and T + 1 = 2 shares to decrypt. The network and timing are set back to the plain ones.",
      "At each phase it stops, selects the row where the phase happens, and the inspector tells that step.",
    ],
    next: "Start",
  },
  {
    before: async () => {
      await reset(PLAIN);
      await until({ kind: "stage", e3: 1, stage: "Requested" });
    },
    target: () => focusRow(isCall("RequestE3")),
    title: "A request",
    text: [
      "The requester asks the contracts for an E3. Every node reads the request from the chain, and waits for the committee's seed.",
    ],
    link: BOOK.selection,
  },
  {
    before: () => until({ kind: "step", input: "SeedReady" }),
    target: () => focusRow(isStep("SeedReady")),
    title: "Tickets",
    text: [
      "The randomness provider gives the seed. Each node ranks itself with it and, if it can win a seat, submits a ticket.",
    ],
    link: BOOK.selection,
  },
  {
    before: () => until({ kind: "stage", e3: 1, stage: "CommitteeFinalized" }),
    target: () => focusRow(isCall("FinalizeCommittee")),
    title: "The committee",
    text: [
      "After the ticket deadline, the node first in turn calls finalizeCommittee, and the contracts take the N best tickets. From here the lanes follow party order: party 0 first.",
    ],
    link: BOOK.finalize,
  },
  {
    before: () => until({ kind: "step", input: "EncryptionKey", source: "peer" }),
    target: () => focusRow(isStep("EncryptionKey", "peer")),
    title: "8.1 · Encryption keys",
    text: [
      "Each member makes a BFV key with its C0 proof, has the operator key sign it, and gossips it. The others fetch its blobs and check it: this is one of those checks starting.",
    ],
    link: BOOK.keys,
  },
  {
    before: () => until({ kind: "step", input: "SharesChecked" }),
    target: () => focusRow(isStep("SharesChecked")),
    title: "8.2 · Shares",
    text: [
      "Each member deals shares of its secret to every other member, encrypted to their keys, with proofs C1 to C3. Each recipient checks what it was dealt.",
    ],
    link: BOOK.shares,
  },
  {
    before: () => until({ kind: "step", input: "Roster", source: "announced" }),
    target: () => focusRow(isStep("Roster", "announced")),
    title: "8.3 and 8.4 · Ready, then the roster",
    text: [
      "Members report the dealers they verified. Party 0, the aggregator, proposes the roster of H dealers whose shares make the key, and every member accepts the same one.",
    ],
    link: BOOK.roster,
  },
  {
    before: () => until({ kind: "stage", e3: 1, stage: "KeyPublished" }),
    target: () => focusRow(isCall("PublishCommittee")),
    title: "8.5 to 8.8 · The committee key",
    text: [
      "Roster members make their decryption keys and send keyshares and proof folds. The aggregator sums the public key, proves it, and publishes it. The chain's KeyPublished ends the DKG.",
    ],
    link: BOOK.committeeKey,
  },
  {
    before: () => until({ kind: "stage", e3: 1, stage: "CiphertextReady" }),
    target: () => focusRow(isCall("PublishCiphertext")),
    title: "The computation",
    text: [
      "The requester computes on inputs encrypted under the committee key, outside the committee, and publishes the ciphertext. The gap before this row is that computation.",
    ],
    link: BOOK.decryption,
  },
  {
    before: () => until({ kind: "step", input: "PlaintextMade" }),
    target: () => focusRow(isStep("PlaintextMade")),
    title: "Decryption",
    text: [
      "Roster members fetch the ciphertext and make decryption shares, with C6 proofs. The aggregator checks T + 1 of them and combines the plaintext, with C7.",
    ],
    link: BOOK.plaintext,
  },
  {
    before: () => until({ kind: "stage", e3: 1, stage: "Complete" }),
    target: () => focusRow(isCall("PublishPlaintext")),
    title: "Complete",
    text: ["The plaintext lands on chain, and the E3 is complete."],
    link: BOOK.plaintext,
  },
  {
    before: () => until({ kind: "ended", e3: 1 }),
    target: "#heads",
    title: "Letting go",
    text: [
      "Each node reads the completion and lets the E3 go: it owes nothing more for it. The cards say so.",
    ],
    link: BOOK.leaving,
  },
  {
    title: "Your turn",
    text: [
      "Click any row to read its step. Then try a scenario: crash a node, make a dealer cheat, split the network, and watch the same protocol get through it.",
    ],
    next: "Finish",
  },
];

function startTour(name) {
  closeMenus();
  closePopover();
  help(false);
  closeSettings();
  stopPlaying();
  $("invite").hidden = true;
  tour.cleanup?.();
  tour.name = name;
  tour.steps = name === "e3" ? E3_TOUR : DASHBOARD_TOUR;
  tour.index = 0;
  $("tour").hidden = false;
  showTourStep();
}

function endTour() {
  tour.cleanup?.();
  tour.cleanup = null;
  tour.name = null;
  tour.element = null;
  $("tour").hidden = true;
  try {
    localStorage.setItem(SEEN_KEY, "1");
  } catch {}
}

async function showTourStep() {
  tour.cleanup?.();
  tour.cleanup = null;
  const step = tour.steps[tour.index];
  const last = tour.index === tour.steps.length - 1;
  $("tour-count").textContent = `${tour.name === "e3" ? "One E3" : "The page"} · ${tour.index + 1} of ${tour.steps.length}`;
  $("tour-title").textContent = step.title;
  $("tour-next").disabled = true;
  $("tour-back").disabled = true;
  if (step.before) {
    $("tour-text").replaceChildren(p("Getting there…", "waiting"));
    place(null);
    await step.before();
    if (!tourActive() || tour.steps[tour.index] !== step) return;
  }
  const waits = Boolean(step.wait) && (!step.canWait || step.canWait());
  const text = step.text.map((paragraph) => p(paragraph));
  if (step.link) text.push(line(book(step.link)));
  if (step.wait) text.push(p(waits ? step.waiting : step.idle, "waiting"));
  $("tour-text").replaceChildren(...text);
  // A step that moved the world cannot be stepped back into.
  const previous = tour.steps[tour.index - 1];
  $("tour-back").disabled = tour.index === 0 || Boolean(step.before) || Boolean(previous?.before);
  $("tour-next").textContent = step.next ?? (last ? "Finish" : "Next");
  $("tour-next").disabled = waits;
  const target = resolveTarget(step.target);
  tour.element = target;
  place(target);
  if (waits) {
    tour.cleanup = step.wait(() => {
      tour.cleanup?.();
      tour.cleanup = null;
      nextTourStep();
    });
  }
}

function resolveTarget(target) {
  if (!target) return null;
  if (typeof target === "function") return target();
  return document.querySelector(target);
}

function nextTourStep() {
  const step = tour.steps[tour.index];
  if (step.onNext) return step.onNext();
  if (tour.index === tour.steps.length - 1) return endTour();
  tour.index += 1;
  showTourStep();
}

/// What the spotlight lights: for a row, its mark and its words, as far as the board shows them,
/// not the whole width of the lanes.
function targetBox(target) {
  const box = target.getBoundingClientRect();
  if (!target.classList.contains("row")) return box;
  const parts = [".mark", ".label"]
    .map((selector) => target.querySelector(selector)?.getBoundingClientRect())
    .filter(Boolean);
  const board = $("board").getBoundingClientRect();
  return {
    left: Math.max(board.left + TIME_W, Math.min(...parts.map((part) => part.left)) - 4),
    right: Math.min(board.right - 12, Math.max(...parts.map((part) => part.right)) + 4),
    top: box.top,
    bottom: box.bottom,
  };
}

/// Puts the spotlight on `target` and the card beside it; with no target, the card in the middle.
function place(target) {
  const spot = $("tour-spot");
  const card = $("tour-card");
  const margin = 12;
  if (!target) {
    spot.hidden = true;
    $("tour").classList.add("covered");
    card.style.left = `${Math.max(margin, (window.innerWidth - card.offsetWidth) / 2)}px`;
    card.style.top = `${Math.max(margin, (window.innerHeight - card.offsetHeight) / 2)}px`;
    return;
  }
  $("tour").classList.remove("covered");
  const box = targetBox(target);
  const pad = 6;
  const left = Math.max(4, box.left - pad);
  const top = Math.max(4, box.top - pad);
  const right = Math.min(window.innerWidth - 4, box.right + pad);
  const bottom = Math.min(window.innerHeight - 4, box.bottom + pad);
  spot.hidden = false;
  spot.style.left = `${left}px`;
  spot.style.top = `${top}px`;
  spot.style.width = `${right - left}px`;
  spot.style.height = `${bottom - top}px`;
  const width = card.offsetWidth;
  const height = card.offsetHeight;
  let x = Math.min(Math.max(margin, left), window.innerWidth - width - margin);
  let y = bottom + 14;
  if (y + height > window.innerHeight - margin) y = top - height - 14;
  if (y < margin) {
    // Neither below nor above: beside it.
    y = Math.min(Math.max(margin, top), window.innerHeight - height - margin);
    x = right + 14 + width < window.innerWidth ? right + 14 : Math.max(margin, left - width - 14);
  }
  card.style.left = `${x}px`;
  card.style.top = `${y}px`;
}

function setUpTour() {
  $("tour-button").addEventListener("click", () => startTour("dashboard"));
  $("help-tour").addEventListener("click", () => startTour("dashboard"));
  $("tour-next").addEventListener("click", nextTourStep);
  $("tour-back").addEventListener("click", () => {
    if (tour.index === 0) return;
    tour.index -= 1;
    showTourStep();
  });
  $("tour-end").addEventListener("click", endTour);
  document.addEventListener("keydown", (event) => {
    if (!tourActive()) return;
    if (event.key === "Escape") endTour();
    else if (event.key === "ArrowRight" && !$("tour-next").disabled) nextTourStep();
  });
  // The spotlight follows its target when the window changes size.
  window.addEventListener("resize", () => {
    if (tourActive()) place(tour.element?.isConnected ? tour.element : null);
  });
  $("invite-yes").addEventListener("click", () => startTour("dashboard"));
  $("invite-no").addEventListener("click", () => {
    $("invite").hidden = true;
    try {
      localStorage.setItem(SEEN_KEY, "1");
    } catch {}
  });
  let seen = false;
  try {
    seen = localStorage.getItem(SEEN_KEY) === "1";
  } catch {}
  $("invite").hidden = seen;
}
