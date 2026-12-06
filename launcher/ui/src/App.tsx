// The launcher UI: picks the active shell, applies its skin, and hosts the
// core behaviour (focus, input, Home) around it.

import { useEffect, useSyncExternalStore } from "react";
import { screen } from "./core/actions";
import { useDisplay } from "./core/data/hooks";
import { stores } from "./core/data/store";
import { FocusProvider, PointerHomeButton, dispatchAction } from "./core/focus";
import { link } from "./core/link";
import { PROTOCOL_VERSION } from "./core/protocol";
import { Settings } from "./settings/Settings";
import { findShell } from "./shells/registry";
import { applyDisplay, applySkin } from "./theme/apply";

/** Plan §3.5 rule 6: a heartbeat every 2 s while visible. */
const HEARTBEAT_EVERY = 2_000;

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
    });
    daemon.send({ type: "ready", protocol: PROTOCOL_VERSION, shell: shell.id });
    const beat = window.setInterval(() => {
      if (document.visibilityState === "visible") daemon.send({ type: "heartbeat", frameMs: 0 });
    }, HEARTBEAT_EVERY);
    return () => {
      off();
      window.clearInterval(beat);
    };
  }, [shell]);

  const Home = shell.Home;
  return (
    <FocusProvider
      onHome={() => {
        screen.set(null);
        link().send({ type: "home" });
      }}
      onBack={() => screen.set(null)}
    >
      {current === "settings" ? <Settings onClose={() => screen.set(null)} /> : <Home />}
      <PointerHomeButton />
    </FocusProvider>
  );
}
