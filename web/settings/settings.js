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
    } else if (msg.type === "paused") {
      $("paused").textContent = msg.paused ? "PAUSED" : "off";
    }
  },
});
