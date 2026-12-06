// Step 5: starter apps. Saved with the existing saveApp message; the daemon
// fetches each icon. YouTube comes in two forms (VacuumTube or the website);
// only one is chosen, and VacuumTube is suggested when it is installed.

import { useCallback, useEffect, useState } from "react";
import { Button, Status, StepFrame, useWizard } from "../frame";
import type { ComponentStatus } from "../protocol";
import { STARTERS, starterApp, type Starter } from "../starters";

export function Apps() {
  const w = useWizard();
  const { api, update } = w;
  const [components, setComponents] = useState<ComponentStatus[] | null>(null);
  const [chosen, setChosen] = useState<Set<string> | null>(
    w.progress.apps.length > 0 ? new Set(w.progress.apps) : null,
  );
  const [installing, setInstalling] = useState(false);
  const [message, setMessage] = useState<string | null>(null);

  const check = useCallback(
    () =>
      api.call({ kind: "systemCheck" }).then(
        (list) => {
          setComponents(list);
          return list;
        },
        () => {
          setComponents([]);
          return [] as ComponentStatus[];
        },
      ),
    [api],
  );

  useEffect(() => {
    void check().then((list) => {
      // First visit: suggest the TV app for YouTube when it is already installed.
      const hasTube = list.some((c) => c.id === "vacuumTube" && c.present);
      setChosen((c) => c ?? new Set(["stremio", "roku-channel", hasTube ? "youtube-tv-app" : "youtube"]));
    });
  }, [check]);

  const component = (id: Starter["needs"]) => components?.find((c) => c.id === id);

  const toggle = (s: Starter) =>
    setChosen((current) => {
      const next = new Set(current);
      if (next.has(s.id)) next.delete(s.id);
      else {
        // One YouTube only.
        for (const other of STARTERS) if (other.group && other.group === s.group) next.delete(other.id);
        next.add(s.id);
      }
      return next;
    });

  const installTube = async () => {
    setInstalling(true);
    setMessage(null);
    try {
      const r = await api.call({ kind: "install", installer: "vacuumTube" });
      if (!r.ok) setMessage(`VacuumTube could not be added: ${r.message}`);
      update((p) => ({ ...p, components: { ...p.components, vacuumTube: r.ok ? "installed" : "failed" } }));
    } catch {
      setMessage("VacuumTube could not be added. You can choose YouTube in the browser instead.");
    }
    await check();
    setInstalling(false);
  };

  const save = () => {
    const saved: string[] = [];
    for (const s of STARTERS) {
      if (!chosen?.has(s.id)) continue;
      const app = starterApp(s, component(s.needs)?.path);
      if (!app) continue;
      api.saveApp(app);
      saved.push(s.id);
    }
    update((p) => ({ ...p, apps: saved }));
    w.finish("apps", "done");
  };

  const tubeMissing = chosen?.has("youtube-tv-app") && !component("vacuumTube")?.present;

  return (
    <StepFrame
      step="apps"
      canNext={chosen !== null && !installing && !tubeMissing}
      onNext={save}
      nextLabel="Add these apps"
      intro={<p>Choose the apps for the home screen. You can change them later.</p>}
    >
      {tubeMissing && (
        <>
          <Status tone="warning">
            {`YouTube for TV needs VacuumTube. Add it now${
              component("vacuumTube")?.downloadMb ? ` (a download of about ${component("vacuumTube")?.downloadMb} MB)` : ""
            }, or choose YouTube in the browser.`}
          </Status>
          {!installing && (
            <Button id="apps-install-tube" variant="primary" onSelect={() => void installTube()}>
              Add VacuumTube
            </Button>
          )}
        </>
      )}
      {installing && <Status>Adding VacuumTube. This can take a few minutes…</Status>}
      {message && <Status tone="warning">{message}</Status>}
      {chosen === null ? (
        <Status>Loading…</Status>
      ) : (
        <div className="setup-grid setup-grid--wide">
          {STARTERS.map((s, i) => {
            const needs = component(s.needs);
            return (
              <Button
                key={s.id}
                id={`app-${s.id}`}
                variant="choice"
                initialFocus={i === 0}
                pressed={chosen.has(s.id)}
                onSelect={() => toggle(s)}
              >
                <span className="setup-choice__name">{s.name}</span>
                <span className="setup-choice__detail">{s.about}</span>
                {s.needs && needs && !needs.present && (
                  <span className="setup-choice__detail setup-choice__detail--warning">
                    {s.needs === "vacuumTube" ? "Needs VacuumTube, not added yet." : "Needs Stremio Service, not added yet."}
                  </span>
                )}
                <span className="setup-choice__mark">{chosen.has(s.id) ? "Chosen" : "Not chosen"}</span>
              </Button>
            );
          })}
          <Button
            id="app-add-own"
            variant="choice"
            pressed={w.progress.addOwn}
            onSelect={() => update((p) => ({ ...p, addOwn: !p.addOwn }))}
          >
            <span className="setup-choice__name">Add your own</span>
            <span className="setup-choice__detail">Add another website or program when setup is finished.</span>
            <span className="setup-choice__mark">{w.progress.addOwn ? "Chosen" : "Not chosen"}</span>
          </Button>
        </div>
      )}
    </StepFrame>
  );
}
