// The connection to the daemon. In the Tauri app this is the IPC bridge
// (built in Wave 2 by the app-shell agent); in a plain browser (npm run shots,
// development) it is a mock that answers like a daemon and records what was sent.

import { stores } from "./data/store";
import type { DaemonMessage, UiMessage } from "./protocol";

export interface DaemonLink {
  send(message: UiMessage): void;
  onMessage(listener: (message: DaemonMessage) => void): () => void;
}

declare global {
  interface Window {
    /** Test hooks for the picture check and the shell contract test. */
    tvlTest?: { sent: UiMessage[]; receive(message: DaemonMessage): void };
  }
}

/** Answers like a daemon: launch goes to `app` state, home comes back. */
export function createMockLink(): DaemonLink {
  const listeners = new Set<(m: DaemonMessage) => void>();
  const sent: UiMessage[] = [];
  const emit = (m: DaemonMessage) => {
    for (const l of listeners) l(m);
  };
  window.tvlTest = { sent, receive: emit };
  return {
    send(message) {
      sent.push(message);
      if (message.type === "ready") emit({ type: "state", state: { name: "home" } });
      if (message.type === "launch") emit({ type: "state", state: { name: "launching", appId: message.appId } });
      if (message.type === "home") emit({ type: "state", state: { name: "home" } });
      if (message.type === "running") emit({ type: "running", appIds: [], background: [] });
      if (message.type === "weather" && message.action === "search") {
        emit({
          type: "weatherPlaces",
          places: [
            { name: message.name, region: "Sample region", country: "US", latitude: 40, longitude: -83 },
            { name: message.name, region: "Other region", country: "GB", latitude: 52, longitude: -1 },
          ],
        });
      }
      if (message.type === "display") {
        const now = stores.display.get();
        emit({
          type: "display",
          textScale: message.textScale ?? now.textScale,
          reduceMotion: message.reduceMotion ?? now.reduceMotion,
          lite: message.lite ?? now.lite,
        });
      }
    },
    onMessage(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

let current: DaemonLink | null = null;

export function setLink(next: DaemonLink): void {
  current = next;
}

export function link(): DaemonLink {
  if (!current) current = createMockLink();
  return current;
}
