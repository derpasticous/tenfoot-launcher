// Step 9: the launch-and-return self-test for each app, then a plain summary
// of what is ready and what was skipped.

import { useState } from "react";
import { Button, Status, StepFrame, useWizard } from "../frame";
import { STEPS, STEP_TITLES, type SetupProgress } from "../progress";
import { findStarter, starterName } from "../starters";

const COMPONENT_NAMES: Record<string, string> = {
  webview2: "WebView2",
  browser: "Web browser",
  stremioService: "Stremio Service",
  mpv: "mpv player",
  vacuumTube: "VacuumTube",
  backWhenTv: "BackWhenTV",
  graphicsDriver: "Graphics driver",
};

/** Plain lines for the summary: what is ready, and what is left to do. */
export function summarise(p: SetupProgress): { ready: string[]; skipped: string[] } {
  const ready: string[] = [];
  const skipped: string[] = [];
  for (const step of STEPS) {
    if (step === "finalCheck") continue;
    if (p.steps[step] === "skipped") skipped.push(`${STEP_TITLES[step]}: skipped`);
    else if (!p.steps[step]) skipped.push(`${STEP_TITLES[step]}: not done yet`);
  }
  if (p.adminCodeSet) ready.push("The settings code is set.");
  else skipped.push("No settings code yet.");
  for (const [id, outcome] of Object.entries(p.components)) {
    const name = COMPONENT_NAMES[id] ?? id;
    if (outcome === "present" || outcome === "installed") ready.push(`${name} is ready.`);
    else skipped.push(`${name}: ${outcome === "failed" ? "could not be added" : "skipped"}`);
  }
  if (p.weather) ready.push(`Weather for ${p.weather.name}.`);
  for (const id of p.apps) {
    const test = p.selfTest[id];
    const signIn = p.signIn[id];
    const needsSignIn = findStarter(id)?.signIn ?? false;
    if (id === "jellyfin" && !p.jellyfin) skipped.push("Jellyfin: no server chosen yet");
    else if (test && !test.ok) skipped.push(`${starterName(id)}: did not pass the check`);
    else if (needsSignIn && signIn === "notKept") skipped.push(`${starterName(id)}: the sign-in does not stay`);
    else if (needsSignIn && (signIn === "skipped" || !signIn)) skipped.push(`${starterName(id)}: not signed in`);
    else ready.push(`${starterName(id)} is ready.`);
  }
  for (const [device, buttons] of Object.entries(p.input)) {
    const bad = Object.values(buttons).filter((b) => b === "skipped").length;
    if (bad > 0) skipped.push(`${device === "mouse" ? "Mouse" : "A remote or controller"}: ${bad} button${bad > 1 ? "s" : ""} did not work`);
  }
  if (p.startup.autolaunch) ready.push("Tenfoot starts by itself.");
  else skipped.push("Tenfoot does not start by itself yet.");
  if (p.addOwn) ready.push("Next: add your own apps.");
  return { ready, skipped };
}

export function FinalCheck({ onFinish }: { onFinish: () => void }) {
  const w = useWizard();
  const [running, setRunning] = useState<string | null>(null);
  // Jellyfin has no tile until its server is chosen.
  const apps = w.progress.apps.filter((id) => id !== "jellyfin" || w.progress.jellyfin !== null);

  const runAll = () =>
    apps.reduce<Promise<void>>(
      (chain, appId) =>
        chain.then(async () => {
          setRunning(appId);
          const result = await w.api
            .call({ kind: "selfTest", appId })
            .catch((e: unknown) => ({ appId, ok: false, message: e instanceof Error ? e.message : "No answer." }));
          w.update((p) => ({ ...p, selfTest: { ...p.selfTest, [appId]: result } }));
        }),
      Promise.resolve(),
    ).finally(() => setRunning(null));

  const { ready, skipped } = summarise(w.progress);

  return (
    <StepFrame
      step="finalCheck"
      canNext={running === null}
      nextLabel="Start using Tenfoot"
      onNext={onFinish}
      intro={<p>Tenfoot opens each app and comes back, to check that everything works.</p>}
    >
      {apps.length > 0 && running === null && (
        <Button id="final-run" variant="primary" initialFocus onSelect={() => void runAll()}>
          {Object.keys(w.progress.selfTest).length > 0 ? "Check the apps again" : "Check the apps"}
        </Button>
      )}
      {running && <Status>{`Checking ${starterName(running)}…`}</Status>}
      {apps.length > 0 && (
        <ul className="setup-list">
          {apps.map((id) => {
            const r = w.progress.selfTest[id];
            return (
              <li key={id} className="setup-row" data-state={r ? (r.ok ? "ready" : "missing") : undefined}>
                <div className="setup-row__text">
                  <h2 className="setup-row__name">{starterName(id)}</h2>
                  <p className="setup-row__state">{r ? r.message : running === id ? "Checking…" : "Not checked yet."}</p>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      <div className="setup-summary">
        <div>
          <h2 className="setup-heading">Ready</h2>
          {ready.length === 0 ? <p className="setup-text">Nothing yet.</p> : (
            <ul className="setup-summary__list">
              {ready.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
        </div>
        <div>
          <h2 className="setup-heading">Still to do</h2>
          {skipped.length === 0 ? <p className="setup-text">Nothing. Everything is set up.</p> : (
            <>
              <ul className="setup-summary__list">
                {skipped.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
              <p className="setup-text">You can finish these later: Settings, then Run setup again.</p>
            </>
          )}
        </div>
      </div>
    </StepFrame>
  );
}
