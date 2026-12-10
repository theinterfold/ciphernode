"use strict";

// Saving and sharing a run. The world keeps each run as a recipe: the setup it started from, then
// every change since, in order, steps included. The world is deterministic, so the same recipe
// rebuilds the same world, at the same moment. A link carries the recipe, focused E3, selected row
// and any proof being inspected, packed into its address: http://127.0.0.1:4747/#run=1.… on a
// desktop, or this page's own address on the published site. A saved run is such a link, kept
// under a name in this browser's storage until it is deleted.

/// The page a link opens: the published playground itself, or, from a desktop, the playground a
/// colleague runs, at its usual address unless they chose a port.
const SHARE_PAGE =
  WORLD === "browser" ? location.origin + location.pathname : "http://127.0.0.1:4747/";
const RUN_LINK = "#run=";
const RUN_FORMAT = "1";
/// Longer links than this may not survive every chat: a file is safer.
const LONG_LINK = 8000;
/// Where this browser keeps the saved runs. Storage belongs to the page's address, so a
/// playground on another port keeps a list of its own.
const SAVED_KEY = "playground-saved-runs";

const sharing = { link: null, shared: null, summary: "", pending: null, disarm: null };

/// JSON, deflated, in base64url: what follows `#run=1.` in a link.
async function pack(value) {
  const json = new Blob([JSON.stringify(value)]);
  const deflated = json.stream().pipeThrough(new CompressionStream("deflate-raw"));
  const bytes = new Uint8Array(await new Response(deflated).arrayBuffer());
  let binary = "";
  for (const byte of bytes) binary += String.fromCharCode(byte);
  return btoa(binary).replaceAll("+", "-").replaceAll("/", "_").replace(/=+$/, "");
}

/// The most a link inflates to. A recipe the world replays is far smaller; a link made to inflate
/// to much more would hold up the tab before the world could refuse it.
const MAX_UNPACKED = 8 << 20;
const TOO_LARGE = "it holds far more than a run";

async function unpack(text) {
  const binary = atob(text.replaceAll("-", "+").replaceAll("_", "/"));
  const bytes = Uint8Array.from(binary, (char) => char.charCodeAt(0));
  const inflated = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  const reader = inflated.getReader();
  const chunks = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > MAX_UNPACKED) {
      await reader.cancel();
      throw new Error(TOO_LARGE);
    }
    chunks.push(value);
  }
  return JSON.parse(await new Blob(chunks).text());
}

/// The run in a link or a file, or why there is none.
async function readShared(text) {
  const at = text.indexOf(RUN_LINK);
  if (at >= 0) {
    // The link ends where its base64url does: a chat may put words right after it.
    const found = /^([^.\s]*)\.([A-Za-z0-9_-]+)/.exec(text.slice(at + RUN_LINK.length));
    if (found?.[1] !== RUN_FORMAT) throw new Error("it comes from another playground");
    const packed = found[2];
    try {
      return await unpack(packed);
    } catch (error) {
      if (error.message === TOO_LARGE) throw error;
      throw new Error("the link is damaged, perhaps cut short");
    }
  }
  try {
    return JSON.parse(text);
  } catch {
    throw new Error("it is not JSON");
  }
}

/// How much a recipe holds, in words.
function describe(recipe) {
  const steps = recipe.moves.reduce((sum, move) => sum + (move.op === "steps" ? move.count : 0), 0);
  const changes = recipe.moves.filter((move) => !["steps", "wait"].includes(move.op)).length;
  const { operators, seed, terms } = recipe.setup;
  const size = SIZES[terms?.size]?.name ?? "Minimum";
  return `${operators} operators, a ${size} committee and seed ${seed}, then ${changes} change${changes === 1 ? "" : "s"} and ${fmt(steps)} deliveries`;
}

/// This run as it is now, from the server: its recipe and what is on screen, as a link.
async function capture() {
  // In the commands' line: after what the page asked for, and before anything it asks for next,
  // so the recipe, the time and the rows on screen are of one moment of the run.
  const moment = queue.then(async () => {
    const response = await world(`api/recipe?run=${store.run ?? 0}`);
    const recipe = await response.json().catch(() => null);
    if (!response.ok) {
      throw new Error(recipe?.error ?? `the playground answered ${response.status}`);
    }
    const selected = store.byId.get(view.selected);
    const field = view.fields.get(`proof-${view.selected}-${view.proof}`);
    const proof = field?.isConnected && !field.closest("details:not([open])") ? view.proof : undefined;
    return {
      shared: { recipe, view: { focus: view.focus, selected: view.selected, proof, scenario: view.scenario?.id } },
      now: store.now,
      selected,
    };
  });
  queue = moment.catch(() => null);
  const { shared, now, selected } = await moment;
  const link = `${SHARE_PAGE}${RUN_LINK}${RUN_FORMAT}.${await pack(shared)}`;
  const summary = `${describe(shared.recipe)}, up to ${fmt(now)} s`;
  const proof = selected?.proofs?.[shared.view.proof];
  const target = proof ? `${proof.name} · ${proof.subject}` : "the selected row";
  const where = selected ? ` It opens on ${target}: ${operatorName(selected.lane)} at ${fmt(selected.at)} s.` : "";
  return { shared, link, summary, where };
}

/// A name for a run nobody named: the focused E3, the phase it is in, and the time.
function defaultName() {
  const request = focusRequest();
  const at = `${fmt(store.now)} s`;
  return request ? `E3 ${request.e3} · ${phaseOf(request).label} · ${at}` : `A world at ${at}`;
}

async function openShare() {
  const dialog = $("share");
  if (dialog.open) return;
  stopPlaying();
  closeMenu();
  closePopover();
  closeSettings();
  help(false);
  $("save-name").value = "";
  $("share-paste").value = "";
  $("share-link").value = "";
  $("share-summary").textContent = "Reading this run…";
  $("share-long").hidden = true;
  $("share-copy").textContent = "Copy link";
  const buttons = [$("save-run"), $("share-copy"), $("share-download")];
  for (const button of buttons) button.disabled = true;
  renderSaved();
  dialog.showModal();
  $("save-name").focus();
  // The page is inert while the last delivery finishes and the snapshot is packed.
  const pending = capture();
  sharing.pending = pending;
  try {
    const snapshot = await pending;
    if (sharing.pending !== pending) return; // Closed or reopened while packing.
    Object.assign(sharing, snapshot);
    $("share-summary").textContent = `This run: ${snapshot.summary}.${snapshot.where}`;
    $("share-link").value = snapshot.link;
    $("share-long").hidden = snapshot.link.length <= LONG_LINK;
    $("save-name").placeholder = defaultName();
    for (const button of buttons) button.disabled = false;
  } catch (error) {
    if (sharing.pending !== pending) return;
    closeShare();
    toast(`The playground did not give its run: ${error.message}.`, true);
  }
}

function closeShare() {
  if (!$("share").open) return;
  sharing.pending = null;
  disarmClear();
  $("share").close();
  $("menu-button").focus();
}

async function copyLink() {
  try {
    await navigator.clipboard.writeText(sharing.link);
    $("share-copy").textContent = "Copied";
  } catch {
    $("share-link").select();
    toast("The browser would not copy it: the link is selected, copy it from the box.", true);
  }
}

function downloadRun() {
  const file = new Blob([JSON.stringify(sharing.shared, null, 2)], { type: "application/json" });
  const anchor = el("a");
  anchor.href = URL.createObjectURL(file);
  anchor.download = `playground-run-${store.now}s.json`;
  anchor.click();
  setTimeout(() => URL.revokeObjectURL(anchor.href), 1000);
}

// ---- Runs saved in this browser ----------------------------------------------------------------

/// The saved runs, newest first. Each is `{ id, name, saved, summary, link }`: its link holds the
/// whole run, so a saved run needs nothing else to open.
function savedRuns() {
  try {
    const runs = JSON.parse(localStorage.getItem(SAVED_KEY) ?? "[]");
    return Array.isArray(runs) ? runs.filter((run) => run?.id && typeof run.link === "string") : [];
  } catch {
    return [];
  }
}

/// Stores the list, or says why it could not: storage is small, and a browser can refuse it.
function keepRuns(runs) {
  try {
    if (runs.length) localStorage.setItem(SAVED_KEY, JSON.stringify(runs));
    else localStorage.removeItem(SAVED_KEY);
    return true;
  } catch {
    toast("This browser has no room for it: delete some saved runs, or download this one.", true);
    return false;
  }
}

function saveRun() {
  const name = $("save-name").value.trim() || defaultName();
  const run = {
    id: `${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`,
    name,
    saved: Date.now(),
    summary: sharing.summary,
    link: sharing.link,
  };
  if (!keepRuns([run, ...savedRuns()])) return;
  $("save-name").value = "";
  $("save-name").placeholder = defaultName();
  renderSaved();
  toast(`Saved “${name}” in this browser.`);
}

async function openSaved(run) {
  try {
    await loadShared(await readShared(run.link), `“${run.name}”`);
  } catch (error) {
    toast(`“${run.name}” did not open: ${error.message}.`, true);
  }
}

function deleteSaved(run) {
  if (!keepRuns(savedRuns().filter((kept) => kept.id !== run.id))) return;
  renderSaved();
  toast(`Deleted “${run.name}”.`);
}

/// Delete all takes two clicks: the first arms it for a few seconds.
function clearSaved() {
  const button = $("saved-clear");
  const count = savedRuns().length;
  if (!button.classList.contains("armed")) {
    button.classList.add("armed");
    button.textContent = `Sure? Delete all ${count}`;
    sharing.disarm = setTimeout(disarmClear, 4000);
    return;
  }
  disarmClear();
  if (!keepRuns([])) return;
  renderSaved();
  toast(`Deleted ${count === 1 ? "the saved run" : `all ${count} saved runs`}.`);
}

function disarmClear() {
  clearTimeout(sharing.disarm);
  const button = $("saved-clear");
  button.classList.remove("armed");
  button.textContent = "Delete all";
}

function renderSaved() {
  disarmClear();
  const runs = savedRuns();
  $("saved-count").textContent = runs.length
    ? `${runs.length} saved in this browser`
    : "Nothing saved in this browser yet.";
  $("saved-clear").hidden = !runs.length;
  const when = (ms) =>
    new Date(ms).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
  $("saved-list").replaceChildren(
    ...runs.map((run) => {
      const open = el("button", "btn", "Open");
      open.type = "button";
      open.title = "Rebuild this run here, in place of the world you have";
      open.addEventListener("click", () => openSaved(run));
      const remove = el("button", "btn", "Delete");
      remove.type = "button";
      remove.title = "Delete it from this browser";
      remove.addEventListener("click", () => deleteSaved(run));
      const actions = el("span", "saved-actions");
      actions.append(open, remove);
      const row = el("div", "saved-run");
      const meta = [run.summary, `saved ${when(run.saved)}`].filter(Boolean).join(" · ");
      row.append(el("b", "saved-name", run.name), actions, el("span", "saved-meta", meta));
      row.title = run.name;
      return row;
    }),
  );
}

// ---- Opening a run -------------------------------------------------------------------------------

/// Rebuilds a run here, saved or shared, and shows what was on screen when it was kept.
/// Opens a shared run. Its answer from the world: none when the world did not answer.
async function loadShared(shared, what = "A shared run") {
  const recipe = shared?.recipe ?? shared;
  if (!recipe?.setup || !Array.isArray(recipe.moves)) {
    toast("That is not a playground run.", true);
    return { ok: false };
  }
  closeShare();
  if (tourActive()) endTour();
  stopPlaying();
  const reply = await send({ op: "replay", recipe });
  if (!reply?.ok) return reply;
  const { focus, selected, proof, scenario } = shared.view ?? {};
  const followed = SCENARIOS.find((s) => s.id === scenario);
  if (followed) followScenario(followed);
  if (focus !== undefined && focus !== null && focus !== view.focus) {
    if (store.chain.some((request) => request.e3 === focus)) {
      focusOn(focus);
      renderControls();
    }
  }
  const event = store.byId.get(selected);
  if (event) {
    if (Number.isSafeInteger(proof) && proof >= 0 && proof < (event.proofs?.length ?? 0)) {
      inspectBranch(event, `proof-${selected}-${proof}`, true);
    } else {
      select(selected, { scroll: true });
    }
  }
  toast(reply.note ?? `${what}: ${describe(recipe)}, up to ${fmt(store.now)} s.`, Boolean(reply.note));
  return reply;
}

async function openPasted() {
  const text = $("share-paste").value.trim();
  if (!text) return;
  try {
    await loadShared(await readShared(text));
  } catch (error) {
    toast(`That does not hold a playground run: ${error.message}.`, true);
  }
}

async function openFile(event) {
  const [file] = event.target.files;
  event.target.value = "";
  if (!file) return;
  try {
    await loadShared(await readShared(await file.text()));
  } catch (error) {
    toast(`That file does not hold a playground run: ${error.message}.`, true);
  }
}

/// A link to a run opens it: once the page has the world, so the replay comes after it. The link
/// stays in the address until it is read for good, opened or refused: a reload before then tries
/// again, and one after does not rebuild the run over what was done since.
async function openSharedLink() {
  if (!location.hash.startsWith(RUN_LINK)) return;
  const link = location.hash;
  // The page's first state comes first in the commands' line. Without it the world does not
  // answer, and the page says so: the link waits for a reload.
  await queue;
  if (store.run === null) return;
  let reply;
  try {
    reply = await loadShared(await readShared(link));
  } catch (error) {
    toast(`That link does not hold a playground run: ${error.message}.`, true);
    reply = { ok: false };
  }
  if (reply && location.hash === link) {
    history.replaceState(null, "", location.pathname + location.search);
  }
}

function setUpShare() {
  $("share-button").addEventListener("click", openShare);
  setUpDialog($("share"), $("save-name"), $("share-close"), closeShare);
  $("save-run").addEventListener("click", saveRun);
  $("save-name").addEventListener("keydown", (event) => {
    if (event.key === "Enter") $("save-run").click();
  });
  $("saved-clear").addEventListener("click", clearSaved);
  $("share-copy").addEventListener("click", copyLink);
  $("share-download").addEventListener("click", downloadRun);
  $("share-open").addEventListener("click", openPasted);
  $("share-paste").addEventListener("keydown", (event) => {
    if (event.key === "Enter") openPasted();
  });
  $("share-file-button").addEventListener("click", () => $("share-file").click());
  $("share-file").addEventListener("change", openFile);
  // Another tab of this playground saved or deleted a run.
  window.addEventListener("storage", (event) => {
    if (event.key === SAVED_KEY && $("share").open) renderSaved();
  });
  window.addEventListener("hashchange", openSharedLink);
  openSharedLink();
}

document.addEventListener("DOMContentLoaded", setUpShare);
