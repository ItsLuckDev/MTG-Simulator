// The page only draws the state the server sends and turns clicks into actions:
// the game itself lives in the Rust backend (see backend/src/game.rs for the actions).

const API = "http://127.0.0.1:1514";
const BACK = "assets/card_back.png";
const ZONES = ["library", "hand", "battlefield", "graveyard", "exile", "command"];
const ZONE_NAMES = {
    library: "Library",
    hand: "Hand",
    battlefield: "Battlefield",
    graveyard: "Graveyard",
    exile: "Exile",
    command: "Command",
};
const DRAG_THRESHOLD = 5; // px the pointer must move before a press becomes a drag (less = a click)

const menu = document.getElementById("menu");
const viewer = document.getElementById("viewer");
const viewerFilter = document.getElementById("viewer-filter");
const preview = document.getElementById("preview");
const logEl = document.getElementById("log");

let state = null; // last state sent by the server
let viewerZone = null; // zone shown in the viewer, null when it is closed
let viewerLimit = null; // only the top N cards of the library ("Look"), null = all
let drag = null; // the card being pressed or dragged, see "Drag and drop"
let suppressClick = false; // the click that ends a drag must not also tap the card

// ---------- Server ----------

async function send(action) {
    const res = await fetch(`${API}/action`, {
        method: "POST",
        // no Content-Type header: the body goes as text/plain, so the browser skips the CORS preflight
        body: JSON.stringify(action),
    });
    if (!res.ok) {
        showError(await res.text()); // e.g. a token Scryfall doesn't know
        return false;
    }
    render(await res.json());
    return true;
}

async function loadState() {
    const res = await fetch(`${API}/state`);
    render(await res.json());
}

function showError(message) {
    logEl.textContent = message;
    logEl.classList.add("error");
}

// ---------- Drawing ----------

// One card, the same element in every zone. faceDown hides it (top of the library); the
// player's own face-down cards show their back too, but the preview still shows their front.
function cardElement(card, faceDown = false) {
    const el = document.createElement("div");
    el.className = "card";
    el.dataset.id = card.id;
    el.tabIndex = 0; // reachable with Tab: Enter = click, Shift+F10 = menu

    const img = document.createElement("img");
    const hideFace = faceDown || card.faceDown;
    img.src = hideFace ? BACK : (card.image ?? BACK);
    img.alt = faceDown ? "Top card of the library" : card.faceDown ? `${card.name} (face down)` : card.name;
    img.draggable = false; // the browser must not start its own image drag
    if (card.image && !faceDown) img.dataset.preview = card.image;
    el.append(img);

    if (card.counters !== 0) {
        el.append(badge("counter", card.counters > 0 ? `+${card.counters}` : card.counters));
    }
    if (card.tax > 0) el.append(badge("tax", `Tax ${card.tax}`));
    return el;
}

function badge(className, text) {
    const span = document.createElement("span");
    span.className = className;
    span.textContent = text;
    return span;
}

function render(s) {
    state = s;
    const player = s.player;
    const enemy = s.enemy;

    setText("playerLife", player.life);
    setText("playerPoison", player.poison);
    setText("playerCommanderDamage", player.commanderDamage);
    setText("enemyLife", enemy.life);
    setText("enemyPoison", enemy.poison);
    setText("enemyCommanderDamage", enemy.commanderDamage);
    setText("turn", `Turn ${s.turn} · ${s.active === "player" ? "your turn" : "enemy's turn"}`);
    // London mulligan: after a mulligan, put that many cards on the bottom (card menu)
    setText("mulligan", player.mulligans > 0 ? `Mulligan (${player.mulligans})` : "Mulligan");
    document.getElementById("undo").disabled = !s.canUndo;
    document.getElementById("redo").disabled = !s.canRedo;
    logEl.textContent = s.log.at(-1) ?? "";
    logEl.title = s.log.slice(-10).reverse().join("\n"); // older results on hover
    logEl.classList.remove("error");
    for (const zone of ZONES) setText(`count-${zone}`, `(${player[zone].length})`);

    document.getElementById("tokenList").replaceChildren(
        ...player.tokens.map((name) => Object.assign(document.createElement("option"), { value: name })),
    );

    document.querySelector("#hand .cards").replaceChildren(...player.hand.map((card) => cardElement(card)));

    const battlefield = document.getElementById("battlefield");
    battlefield.querySelectorAll(":scope > .card").forEach((el) => el.remove());
    for (const card of player.battlefield) {
        const el = cardElement(card);
        el.style.left = `${card.x}%`;
        el.style.top = `${card.y}%`;
        el.classList.toggle("tapped", card.tapped);
        battlefield.append(el);
    }

    // piles show only their top card; the library's stays face down
    const tops = {
        library: player.library[0], // the server sends the library top first
        graveyard: player.graveyard.at(-1),
        exile: player.exile.at(-1),
        command: player.command.at(-1),
    };
    for (const [zone, card] of Object.entries(tops)) {
        const slot = document.querySelector(`#${zone} .slot`);
        slot.replaceChildren(...(card ? [cardElement(card, zone === "library")] : []));
    }

    // enemy: only public information
    setText(
        "enemyZones",
        `Hand ${enemy.hand} · Library ${enemy.library} · Graveyard ${enemy.graveyard.length} · Exile ${enemy.exile.length}`,
    );
    const enemyField = document.getElementById("enemy-battlefield");
    enemyField.hidden = enemy.battlefield.length === 0;
    enemyField.replaceChildren(...enemy.battlefield.map(readOnlyCard));

    if (viewerZone) renderViewer();
}

function setText(id, text) {
    document.getElementById(id).textContent = text;
}

// An enemy card: visible (and previewed) but not clickable or draggable. Without data-id the
// handlers below can't mistake it for one of the player's cards, which may share its id.
function readOnlyCard(card) {
    const el = cardElement(card);
    delete el.dataset.id;
    el.tabIndex = -1;
    el.classList.toggle("tapped", card.tapped);
    return el;
}

function findCard(id) {
    for (const zone of ZONES) {
        const card = state.player[zone].find((c) => c.id === id);
        if (card) return { card, zone };
    }
    return null;
}

// ---------- Zone viewer ----------

function openViewer(zone, limit = null) {
    viewerZone = zone;
    viewerLimit = limit;
    viewerFilter.value = "";
    viewer.show(); // not showModal(): cards can still be dragged from it onto the board
    renderViewer();
}

function closeViewer() {
    viewerZone = null;
    viewer.close();
}

function renderViewer() {
    const cards = state.player[viewerZone];
    // top card first: the library already comes that way, the other piles have it last
    let shown = viewerZone === "library" ? cards : [...cards].reverse();
    let title = `${ZONE_NAMES[viewerZone]} (${cards.length}), top card first`;
    if (viewerLimit) {
        shown = shown.slice(0, viewerLimit);
        title = `Top ${shown.length} of the library, top card first`;
    }
    const filter = viewerFilter.value.trim().toLowerCase();
    if (filter) shown = shown.filter((c) => `${c.name} ${c.type}`.toLowerCase().includes(filter));

    setText("viewer-title", title);
    document.getElementById("viewer-shuffle").hidden = viewerZone !== "library";
    viewer.querySelector(".viewer-cards").replaceChildren(...shown.map((card) => cardElement(card)));
}

viewerFilter.addEventListener("input", renderViewer);

// ---------- Card menu ----------

function openMenu(id, x, y) {
    const found = findCard(id);
    if (!found) return;
    const { card, zone } = found;
    const faceDown = zone === "library" && !viewerZone; // the library pile, not the open viewer

    const items = [];
    if (zone === "battlefield") {
        items.push([card.tapped ? "Untap" : "Tap", { type: "tap", id }]);
        items.push(["Add counter (+1)", { type: "counter", id, delta: 1 }]);
        items.push(["Remove counter (−1)", { type: "counter", id, delta: -1 }]);
    }
    if (zone === "battlefield" || zone === "exile") {
        items.push([card.faceDown ? "Turn face up" : "Turn face down", { type: "face_down", id }]);
    }
    if (card.canFlip && !faceDown) items.push(["Flip", { type: "flip", id }]);
    if (!faceDown) items.push(["Create token copy", { type: "clone", id }]);
    for (const to of ["hand", "battlefield", "graveyard", "exile", "command"]) {
        if (to !== zone) items.push([`Move to ${ZONE_NAMES[to]}`, { type: "move", id, to }]);
    }
    items.push(["Move to top of Library", { type: "move", id, to: "library" }]);
    items.push(["Move to bottom of Library", { type: "move", id, to: "library", bottom: true }]);

    const title = document.createElement("div");
    title.className = "menu-title";
    title.textContent = faceDown ? "Top card of the library" : card.name;
    const buttons = items.map(([label, action]) => {
        const button = document.createElement("button");
        button.setAttribute("role", "menuitem");
        button.textContent = label;
        button.addEventListener("click", () => {
            closeMenu();
            send(action);
        });
        return button;
    });
    menu.replaceChildren(title, ...buttons);

    menu.hidden = false;
    // kept inside the window, even when opened near an edge
    menu.style.left = `${Math.max(0, Math.min(x, innerWidth - menu.offsetWidth - 8))}px`;
    menu.style.top = `${Math.max(0, Math.min(y, innerHeight - menu.offsetHeight - 8))}px`;
    buttons[0].focus();
}

function closeMenu() {
    menu.hidden = true;
}

// ---------- Drag and drop ----------
// Pointer events instead of the browser's HTML drag and drop: the card itself follows the pointer,
// tapped cards don't jump, and it works the same with mouse, pen and touch.
// drag = {id, el, x0, y0} while pressed; after DRAG_THRESHOLD px it also gets the ghost and offsets.

document.addEventListener("pointerdown", (e) => {
    if (e.button !== 0) return;
    const el = e.target.closest(".card[data-id]"); // enemy cards have no data-id: not draggable
    if (!el) return;
    drag = { id: Number(el.dataset.id), el, x0: e.clientX, y0: e.clientY, ghost: null };
});

document.addEventListener("pointermove", (e) => {
    if (!drag) return;
    if (!drag.ghost) {
        if (Math.hypot(e.clientX - drag.x0, e.clientY - drag.y0) < DRAG_THRESHOLD) return;
        startDrag();
    }
    drag.ghost.style.left = `${e.clientX - drag.dx}px`;
    drag.ghost.style.top = `${e.clientY - drag.dy}px`;
    highlightZone(zoneAt(e.clientX, e.clientY));
});

document.addEventListener("pointerup", (e) => {
    if (!drag) return;
    const d = drag;
    drag = null;
    if (!d.ghost) return; // it didn't move: a click, handled by the click listener

    const zoneEl = zoneAt(e.clientX, e.clientY); // before endDrag: the viewer must still let the pointer through
    endDrag(d);
    suppressClick = true;
    setTimeout(() => (suppressClick = false), 0); // in case no click event follows
    if (zoneEl) send(dropAction(d, zoneEl, e));
});

document.addEventListener("pointercancel", () => cancelDrag());

function startDrag() {
    const el = drag.el;
    const rect = el.getBoundingClientRect(); // for a tapped card this is the rotated box...
    const w = el.offsetWidth; // ...while these are the card's own size
    const h = el.offsetHeight;
    // the card turns around its center: its own box starts here
    const left = rect.left + rect.width / 2 - w / 2;
    const top = rect.top + rect.height / 2 - h / 2;
    drag.dx = drag.x0 - left; // where the card was grabbed
    drag.dy = drag.y0 - top;
    drag.h = h;

    const ghost = el.cloneNode(true);
    ghost.classList.add("ghost");
    Object.assign(ghost.style, { width: `${w}px`, height: `${h}px`, left: `${left}px`, top: `${top}px` });
    document.body.append(ghost);
    drag.ghost = ghost;

    el.classList.add("dragging");
    document.body.classList.add("is-dragging");
    preview.hidden = true;
    closeMenu();
}

function endDrag(d) {
    d.ghost.remove();
    d.el.classList.remove("dragging");
    document.body.classList.remove("is-dragging");
    highlightZone(null);
}

function cancelDrag() {
    if (drag?.ghost) endDrag(drag);
    drag = null;
}

function zoneAt(x, y) {
    return document.elementFromPoint(x, y)?.closest("[data-zone]") ?? null;
}

function highlightZone(zoneEl) {
    document.querySelectorAll(".drop").forEach((el) => el !== zoneEl && el.classList.remove("drop"));
    zoneEl?.classList.add("drop");
}

function dropAction(d, zoneEl, e) {
    const action = { type: "move", id: d.id, to: zoneEl.dataset.zone };
    if (action.to === "hand") {
        // dropped before the first card whose middle is right of the pointer: reorders the hand
        const cards = [...zoneEl.querySelectorAll(".card")];
        const index = cards.findIndex((c) => {
            const rect = c.getBoundingClientRect();
            return e.clientX < rect.left + rect.width / 2;
        });
        action.index = index === -1 ? cards.length : index;
    }
    if (action.to === "battlefield") {
        // battlefield cards have their own size: scale the grab point, so it stays under the pointer
        const scale = fieldCardHeight() / d.h;
        const rect = zoneEl.getBoundingClientRect();
        action.x = ((e.clientX - d.dx * scale - rect.left) / rect.width) * 100;
        action.y = ((e.clientY - d.dy * scale - rect.top) / rect.height) * 100;
    }
    return action;
}

function fieldCardHeight() {
    return parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--field-card-h"));
}

// ---------- Mouse ----------

// The click that ends a drag is swallowed here, before any other click listener sees it
document.addEventListener(
    "click",
    (e) => {
        if (!suppressClick) return;
        suppressClick = false;
        e.stopPropagation();
    },
    true,
);

// Click: tap on the battlefield, draw from the library, open the other piles, menu inside the viewer
document.addEventListener("click", (e) => {
    if (!menu.contains(e.target)) closeMenu();
    const el = e.target.closest(".card");
    if (!el) return;
    const id = Number(el.dataset.id);
    const rect = el.getBoundingClientRect();

    if (el.closest("#viewer")) {
        openMenu(id, e.clientX || rect.left, e.clientY || rect.top);
        return;
    }
    const found = findCard(id);
    if (!found) return;
    if (found.zone === "battlefield") send({ type: "tap", id });
    else if (found.zone === "library") send({ type: "draw" });
    else if (found.zone !== "hand") openViewer(found.zone);
});

// Double click on a card in hand: play it
document.addEventListener("dblclick", (e) => {
    const el = e.target.closest("#hand .card");
    if (el) send({ type: "move", id: Number(el.dataset.id), to: "battlefield" });
});

// Right click (or Shift+F10 on a focused card): the card menu
document.addEventListener("contextmenu", (e) => {
    const el = e.target.closest(".card");
    if (!el) return;
    e.preventDefault();
    const rect = el.getBoundingClientRect();
    openMenu(Number(el.dataset.id), e.clientX || rect.left, e.clientY || rect.top);
});

// Big picture of the card under the mouse, on the side away from it
document.addEventListener("mouseover", (e) => {
    const src = e.target.closest(".card")?.querySelector("img")?.dataset.preview;
    const show = Boolean(src) && !drag?.ghost;
    preview.hidden = !show;
    if (show) {
        preview.src = src;
        preview.classList.toggle("right", e.clientX < innerWidth / 2);
    }
});

// ---------- Keyboard shortcuts ----------

const SHORTCUTS = { d: "draw", n: "next_turn", s: "shuffle", u: "untap_all" };

document.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
        if (drag?.ghost) cancelDrag();
        else if (!menu.hidden) closeMenu();
        else if (viewerZone) closeViewer();
        return;
    }
    if (e.target.closest?.("input, textarea, select")) return; // typing a token name, a filter...

    const el = e.target.closest?.(".card");
    if (el && (e.key === "Enter" || e.key === " ")) {
        e.preventDefault();
        el.click();
        return;
    }

    const key = e.key.toLowerCase();
    const ctrl = e.ctrlKey || e.metaKey;
    let action = null;
    if (ctrl && key === "z") action = e.shiftKey ? "redo" : "undo";
    else if (ctrl && key === "y") action = "redo";
    else if (!ctrl && !e.altKey) action = SHORTCUTS[key] ?? null;
    if (action) {
        e.preventDefault();
        send({ type: action });
    }
});

// ---------- Buttons ----------

for (const button of document.querySelectorAll("[data-action]")) {
    button.addEventListener("click", () => send({ type: button.dataset.action }));
}

document.querySelector("[data-view]").addEventListener("click", (e) => {
    openViewer(e.currentTarget.dataset.view);
});

document.getElementById("viewer-close").addEventListener("click", closeViewer);

// life, poison and commander damage
for (const button of document.querySelectorAll("[data-counter]")) {
    button.addEventListener("click", () => {
        send({
            type: "adjust",
            target: button.dataset.target,
            counter: button.dataset.counter,
            delta: Number(button.dataset.delta),
        });
    });
}

for (const button of document.querySelectorAll("[data-roll]")) {
    button.addEventListener("click", () => send({ type: "roll", sides: Number(button.dataset.roll) }));
}

// "Top cards": look at them in the viewer, or mill them
for (const button of document.querySelectorAll("[data-top]")) {
    button.addEventListener("click", () => {
        const count = Math.min(99, Math.max(1, Math.trunc(Number(document.getElementById("topN").value)) || 1));
        if (button.dataset.top === "look") openViewer("library", count);
        else send({ type: "mill", count });
    });
}

document.getElementById("tokenForm").addEventListener("submit", async (e) => {
    e.preventDefault(); // stay on the page instead of submitting the form
    const input = document.getElementById("tokenName");
    if (await send({ type: "create_token", name: input.value })) input.value = "";
});

loadState();
