// @ts-check
// Milestone 1 placeholder settings page.
import { connect } from "/common/connection.js";

/** @param {string} id */
const $ = (id) => /** @type {HTMLElement} */ (document.getElementById(id));

const obsUrl = `${location.protocol}//${location.host}/overlay`;
$("obs-url").textContent = obsUrl;
$("copy").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(obsUrl);
    $("copy").textContent = "Copied!";
  } catch {
    $("copy").textContent = "Copy failed";
  }
  setTimeout(() => ($("copy").textContent = "Copy"), 1500);
});

/**
 * @typedef {{layout: string, confident: boolean, reason: string}} LayoutSuggestion
 * @typedef {{totalKeys: number, functionKeys: number}} KeyboardDetails
 * @typedef {{id: string, name: string, kind: "keyboard"|"mouse", isVirtual: boolean,
 *   keyboard: KeyboardDetails | null, suggestedLayout: LayoutSuggestion | null}} DeviceInfo
 * @typedef {{source: string, devices: DeviceInfo[], activeKeyboard: string | null,
 *   activeMouse: string | null, isoLanguage: boolean}} DevicesSnapshot
 */

/** @param {string} tag @param {string} text @param {string} [cls] */
function el(tag, text, cls) {
  const e = document.createElement(tag);
  e.textContent = text;
  if (cls) e.className = cls;
  return e;
}

/** @param {DevicesSnapshot} snap */
function renderDevices(snap) {
  const sourceNames = /** @type {Record<string, string>} */ ({
    "raw-input": "Windows Raw Input",
    simulated: "Simulated (--simulate)",
    none: "None",
  });
  $("source").textContent = sourceNames[snap.source] ?? snap.source;
  const byId = (/** @type {string | null} */ id, /** @type {string} */ kind) =>
    snap.devices.find((d) => d.id === id && d.kind === kind);
  const kb = byId(snap.activeKeyboard, "keyboard");
  const mouse = byId(snap.activeMouse, "mouse");
  $("active-keyboard").textContent = kb ? kb.name : "press a key…";
  $("active-mouse").textContent = mouse ? mouse.name : "move the mouse…";
  const sug = kb?.suggestedLayout;
  $("suggested-layout").textContent = sug
    ? `${sug.layout}${sug.confident ? "" : " (fallback)"}: ${sug.reason}`
    : "–";
  $("device-count").textContent = String(snap.devices.length);
  $("device-rows").replaceChildren(
    ...snap.devices.map((d) => {
      const tr = document.createElement("tr");
      const name = el("td", d.name);
      const active =
        (d.kind === "keyboard" && d.id === snap.activeKeyboard) ||
        (d.kind === "mouse" && d.id === snap.activeMouse);
      if (active) name.append(el("span", "active", "tag active"));
      if (d.isVirtual) name.append(el("span", "virtual", "tag"));
      tr.append(name, el("td", d.kind), el("td", d.id, "id"),
        el("td", d.keyboard ? String(d.keyboard.totalKeys) : ""), el("td", ""));
      return tr;
    }),
  );
}

async function pollDevices() {
  try {
    const resp = await fetch("/api/devices");
    if (resp.ok) renderDevices(/** @type {DevicesSnapshot} */ (await resp.json()));
  } catch {
    // Server not reachable; the status badge already says so.
  }
}
pollDevices();
setInterval(pollDevices, 1500);

/** Held keys/buttons, shown in the "Live input" box. */
const held = new Set();
function renderLive() {
  $("live").replaceChildren(...[...held].map((k) => el("span", k)));
}

let count = 0;
connect({
  onStatus(connected) {
    const s = $("status");
    s.textContent = connected ? "connected" : "disconnected";
    s.className = `status ${connected ? "on" : "off"}`;
  },
  onMessage(msg) {
    $("count").textContent = String(++count);
    if (msg.type === "hello") {
      $("version").textContent = `${msg.version} (protocol ${msg.protocol})`;
      $("paused").textContent = msg.paused ? "PAUSED" : "off";
      held.clear();
      renderLive();
    } else if (msg.type === "paused") {
      $("paused").textContent = msg.paused ? "PAUSED" : "off";
      held.clear();
      renderLive();
    } else if (msg.type === "key") {
      msg.down ? held.add(msg.key) : held.delete(msg.key);
      renderLive();
    } else if (msg.type === "button") {
      const name = `Mouse ${msg.button.toUpperCase()}`;
      msg.down ? held.add(name) : held.delete(name);
      renderLive();
    }
  },
});
