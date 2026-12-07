// @ts-check
/**
 * Reconnecting WebSocket client for the inputviz server.
 *
 * Reconnects forever with exponential backoff (250 ms → 5 s). Callers get
 * parsed messages and a connected/disconnected callback; they should render
 * nothing (not an error) while disconnected, so OBS shows a clean scene.
 */

/**
 * @typedef {{type: "hello", app: string, version: string, protocol: number, paused: boolean}} HelloMsg
 * @typedef {{type: "key", key: string, down: boolean}} KeyMsg
 * @typedef {{type: "button", button: "left"|"right"|"middle"|"x1"|"x2", down: boolean}} ButtonMsg
 * @typedef {{type: "motion", dx: number, dy: number, wheelX: number, wheelY: number}} MotionMsg
 * @typedef {{type: "paused", paused: boolean}} PausedMsg
 * @typedef {HelloMsg | KeyMsg | ButtonMsg | MotionMsg | PausedMsg} ServerMessage
 */

export const PROTOCOL_VERSION = 1;

/**
 * @param {object} handlers
 * @param {(msg: ServerMessage) => void} handlers.onMessage
 * @param {(connected: boolean) => void} [handlers.onStatus]
 * @returns {{close: () => void}}
 */
export function connect({ onMessage, onStatus }) {
  const url = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws`;
  let delay = 250;
  let closed = false;
  /** @type {WebSocket | null} */
  let ws = null;
  /** @type {ReturnType<typeof setTimeout> | null} */
  let timer = null;

  const open = () => {
    if (closed) return;
    ws = new WebSocket(url);
    ws.onopen = () => {
      delay = 250;
      onStatus?.(true);
    };
    ws.onmessage = (ev) => {
      try {
        onMessage(/** @type {ServerMessage} */ (JSON.parse(ev.data)));
      } catch {
        // Ignore malformed frames rather than breaking the overlay.
      }
    };
    ws.onclose = () => {
      onStatus?.(false);
      if (closed) return;
      timer = setTimeout(open, delay);
      delay = Math.min(delay * 2, 5000);
    };
    // onerror is always followed by onclose; nothing to do here.
  };
  open();

  return {
    close() {
      closed = true;
      if (timer) clearTimeout(timer);
      ws?.close();
    },
  };
}
