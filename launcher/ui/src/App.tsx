// The launcher UI: picks the active shell, applies its skin, and hosts the
// core behaviour (focus, input, Home) around it. Talks to the daemon through
// link(): the Tauri bridge in the launcher window, the mock in a browser.
//
// The setup wizard is rendered *instead of* the FocusProvider tree, not inside
// it: it brings its own provider and on-screen Home button. App's daemon
// listener and display effects keep running either way.

import { useEffect, useSyncExternalStore } from "react";
import { activeShell, setActiveShell } from "./core/activeShell";
import { screen } from "./core/actions";
import { useDisplay } from "./core/data/hooks";
import { stores } from "./core/data/store";
import type { ScreenName } from "./core/data/types";
import { FocusProvider, PointerHomeButton, dispatchAction } from "./core/focus";
import { link } from "./core/link";
import { createFrameMeter, watchMoves } from "./core/metrics";
import { PROTOCOL_VERSION } from "./core/protocol";
import { inTauri, loadHomeIntoStores, refreshWeatherIntoStore } from "./core/tauriLink";
import { Settings, settingsAction, type SettingsSection } from "./settings/Settings";
import { SetupWizard } from "./setup";
import { setupApi } from "./setup/api";
import { readProgress } from "./setup/progress";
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

/** Home screen tiles that open a part of settings rather than a screen of their own. */
const SETTINGS_SCREENS: Partial<Record<ScreenName, SettingsSection | null>> = {
  settings: null,
  themes: "themes",
  wallpaper: "themes",
};

/**
 * The first start (no finished setup) opens the wizard. In a plain browser
 * only with ?firstRun=1, so the picture check sees the home screen.
 */
function routeFirstRun(): () => void {
  if (!inTauri && new URLSearchParams(location.search).get("firstRun") !== "1") return () => {};
  let live = true;
  setupApi()
    .call({ kind: "loadProgress" })
    .then(
      (saved) => {
        // Only if the viewer has not already gone somewhere else.
        if (live && !readProgress(saved).finishedAt && screen.get() === null) screen.set("setup");
      },
      // No answer: stay home (Home always wins); setup can be started from settings.
      () => {},
    );
  return () => {
    live = false;
  };
}

export function App() {
  const shell = findShell(useSyncExternalStore(activeShell.subscribe, activeShell.get, activeShell.get));
  const display = useDisplay();
  const current = useSyncExternalStore(screen.subscribe, screen.get, screen.get);

  useEffect(() => applySkin(shell.defaultSkin), [shell]);
  useEffect(() => applyDisplay(display), [display]);
  useEffect(routeFirstRun, []);

  useEffect(() => {
    const daemon = link();
    const off = daemon.onMessage((m) => {
      if (m.type === "state") stores.session.set(m.state);
      if (m.type === "input") dispatchAction(m.action);
      if (m.type === "launchFailed") stores.notice.set(m.message);
      if (m.type === "display") stores.display.set({ textScale: m.textScale, reduceMotion: m.reduceMotion, lite: m.lite });
      if (m.type === "adminMenu") screen.set("settings");
      if (m.type === "configChanged" && inTauri) {
        void loadHomeIntoStores().then((home) => {
          if (home && !home.safeTheme) setActiveShell(home.shell);
        });
      }
    });
    daemon.send({ type: "ready", protocol: PROTOCOL_VERSION, shell: findShell(activeShell.get()).id });

    // Heartbeat with the worst frame time of the last focus moves (0 when idle),
    // and the weather card; both stop while an app is in front or the window is hidden.
    const meter = createFrameMeter();
    const unwatch = watchMoves(meter);
    let beat: number | undefined;
    let weather: number | undefined;
    const sync = () => {
      // The heartbeat follows the daemon's session only: whether the window
      // should be visible is the daemon's call, and a WebView that wrongly
      // thinks it is hidden must not get itself restarted (the Wyse did).
      if (stores.session.get().name !== "app") {
        beat ??= window.setInterval(() => daemon.send({ type: "heartbeat", frameMs: meter.takeWorst() }), HEARTBEAT_EVERY);
      } else {
        window.clearInterval(beat);
        beat = undefined;
      }
      if (onScreen()) {
        if (inTauri && weather === undefined) {
          void refreshWeatherIntoStore();
          weather = window.setInterval(() => void refreshWeatherIntoStore(), WEATHER_EVERY);
        }
      } else {
        window.clearInterval(weather);
        weather = undefined;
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
  }, []);

  const close = () => screen.set(null);
  if (current === "setup") return <SetupWizard onDone={close} />;

  const Home = shell.Home;
  const settings = current !== null && current in SETTINGS_SCREENS;
  return (
    <FocusProvider
      onHome={() => {
        screen.set(null);
        link().send({ type: "home" });
      }}
      // Sub-screens take Back first (useBackHandler); what is left closes the screen.
      onBack={close}
      onAction={(action) => {
        if (settings) settingsAction(action);
      }}
    >
      {settings ? <Settings key={current} start={SETTINGS_SCREENS[current] ?? null} onClose={close} /> : <Home />}
      <PointerHomeButton />
    </FocusProvider>
  );
}
