// @ts-check
// Milestone 1 placeholder overlay: proves the data path end to end.
import { connect } from "/common/connection.js";

const root = /** @type {HTMLElement} */ (document.getElementById("root"));
const keysEl = /** @type {HTMLElement} */ (document.getElementById("keys"));
const buttonsEl = /** @type {HTMLElement} */ (document.getElementById("buttons"));
const wheelEl = /** @type {HTMLElement} */ (document.getElementById("wheel"));
const vector = /** @type {SVGLineElement} */ (/** @type {unknown} */ (document.getElementById("vector")));
const dot = /** @type {SVGCircleElement} */ (/** @type {unknown} */ (document.getElementById("dot")));

/** @type {Set<string>} */
const keys = new Set();
/** @type {Set<string>} */
const buttons = new Set();
let vx = 0, vy = 0;
let wheelUntil = 0;
let paused = false;

function clearAll() {
  keys.clear();
  buttons.clear();
  vx = vy = 0;
  render();
}

function render() {
  keysEl.replaceChildren(...[...keys].map((k) => {
    const el = document.createElement("span");
    el.className = "chip";
    el.textContent = k;
    return el;
  }));
  buttonsEl.replaceChildren(...[...buttons].map((b) => {
    const el = document.createElement("span");
    el.className = "btn";
    el.textContent = b.toUpperCase();
    return el;
  }));
}

/** Smoothly decay the motion vector every animation frame. */
function animate() {
  vx *= 0.85;
  vy *= 0.85;
  const len = Math.hypot(vx, vy);
  const scale = len > 40 ? 40 / len : 1;
  const x = vx * scale, y = vy * scale;
  vector.setAttribute("x2", x.toFixed(1));
  vector.setAttribute("y2", y.toFixed(1));
  dot.setAttribute("cx", x.toFixed(1));
  dot.setAttribute("cy", y.toFixed(1));
  if (performance.now() > wheelUntil) wheelEl.textContent = "";
  requestAnimationFrame(animate);
}
requestAnimationFrame(animate);

connect({
  onStatus(connected) {
    // Show nothing at all while disconnected.
    root.hidden = !connected;
    if (!connected) clearAll();
  },
  onMessage(msg) {
    switch (msg.type) {
      case "hello":
        paused = msg.paused;
        clearAll();
        break;
      case "paused":
        paused = msg.paused;
        clearAll();
        break;
      case "key":
        if (paused) return;
        msg.down ? keys.add(msg.key) : keys.delete(msg.key);
        render();
        break;
      case "button":
        if (paused) return;
        msg.down ? buttons.add(msg.button) : buttons.delete(msg.button);
        render();
        break;
      case "motion":
        if (paused) return;
        vx += msg.dx;
        vy += msg.dy;
        if (msg.wheelY || msg.wheelX) {
          wheelEl.textContent =
            msg.wheelY > 0 ? "▲ wheel" : msg.wheelY < 0 ? "▼ wheel" : msg.wheelX > 0 ? "▶ wheel" : "◀ wheel";
          wheelUntil = performance.now() + 250;
        }
        break;
    }
  },
});
