// The launcher UI: picks the active shell, applies its skin, and hosts the
// core behaviour (focus, input, Home) around it. Talks to the daemon through
// link(): the Tauri bridge in the launcher window, the mock in a browser.

import { useEffect, useSyncExternalStore } from "react";
import { screen } from "./core/actions";
import { useDisplay } from "./core/data/hooks";
import { stores } from "./core/data/store";
import { FocusProvider, PointerHomeButton, dispatchAction } from "./core/focus";
import { link } from "./core/link";
import { createFrameMeter, watchMoves } from "./core/metrics";
import { PROTOCOL_VERSION } from "./core/protocol";
import { inTauri, loadHomeIntoStores, refreshWeatherIntoStore } from "./core/tauriLink";
import { Settings, settingsAction, settingsBack } from "./settings/Settings";
import { SetupWizard } from "./setup";
import { findShell } from "./shells/registry";
import { applyDisplay, applySkin } from "./theme/apply";

/** Plan §3.5 rule 6: a heartbeat every 2 s while visible. */
const HEARTBEAT_EVERY = 2_000;
/** Plan §4.12: weather at most every 30 minutes (the window side also limits it). */
const WEATHER_EVERY = 30 * 60_000;

/** On screen: the window is visible and no app is in front (plan §3.3: no timers while hidden). */
function onScreen(): boolean {
  return document.visibilityState === "visible" && stores.session.get().name !== "app";
}

export function App({ shellId }: { shellId: string | null }) {
  const shell = findShell(shellId);
  const display = useDisplay();
  const current = useSyncExternalStore(screen.subscribe, screen.get, screen.get);

  useEffect(() => applySkin(shell.defaultSkin), [shell]);
  useEffect(() => applyDisplay(display), [display]);

  useEffect(() => {
    const daemon = link();
    const off = daemon.onMessage((m) => {
      if (m.type === "state") stores.session.set(m.state);
      if (m.type === "input") dispatchAction(m.action);
      if (m.type === "launchFailed") stores.notice.set(m.message);
      if (m.type === "adminMenu") screen.set("settings");
      if (m.type === "configChanged" && inTauri) void loadHomeIntoStores();
    });
    daemon.send({ type: "ready", protocol: PROTOCOL_VERSION, shell: shell.id });

    // Heartbeat with the worst frame time of the last focus moves (0 when idle),
    // and the weather card; both stop while an app is in front or the window is hidden.
    const meter = createFrameMeter();
    const unwatch = watchMoves(meter);
    let beat: number | undefined;
    let weather: number | undefined;
    const sync = () => {
      if (onScreen()) {
        beat ??= window.setInterval(() => daemon.send({ type: "heartbeat", frameMs: meter.takeWorst() }), HEARTBEAT_EVERY);
        if (inTauri && weather === undefined) {
          void refreshWeatherIntoStore();
          weather = window.setInterval(() => void refreshWeatherIntoStore(), WEATHER_EVERY);
        }
      } else {
        window.clearInterval(beat);
        window.clearInterval(weather);
        beat = weather = undefined;
        meter.stop();
      }
    };
    sync();
    const offSession = stores.session.subscribe(sync);
    document.addEventListener("visibilitychange", sync);
    return () => {
      off();
      offSession();
      unwatch();
      document.removeEventListener("visibilitychange", sync);
      window.clearInterval(beat);
      window.clearInterval(weather);
    };
  }, [shell]);

  const Home = shell.Home;
  const close = () => screen.set(null);
  return (
    <FocusProvider
      onHome={() => {
        screen.set(null);
        link().send({ type: "home" });
      }}
      onBack={() => {
        if (current === "settings" && settingsBack()) return;
        close();
      }}
      onAction={(action) => {
        if (current === "settings") settingsAction(action);
      }}
    >
      {current === "settings" ? <Settings onClose={close} /> : current === "setup" ? <SetupWizard onDone={close} /> : <Home />}
      <PointerHomeButton />
    </FocusProvider>
  );
}
