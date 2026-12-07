// Step 5: starter apps. Saved with the existing saveApp message; the daemon
// fetches each icon. Programs (VacuumTube, BackWhenTV) must be installed
// first; BackWhenTV can use its website instead. YouTube comes in two forms
// and only one is chosen. Jellyfin is saved in step 6, once its server is
// picked. Trial apps (not known to work with the remote) are listed last.

import { useCallback, useEffect, useState } from "react";
import { Button, Status, StepFrame, useWizard } from "../frame";
import type { ComponentStatus } from "../../core/protocol";
import { STARTERS, starterApp, type ProgramComponent, type Starter } from "../starters";

const PROGRAM_NAMES: Record<ProgramComponent, string> = {
  vacuumTube: "VacuumTube",
  backWhenTv: "BackWhenTV",
};

export function Apps() {
  const w = useWizard();
  const { api, update } = w;
  const [components, setComponents] = useState<ComponentStatus[] | null>(null);
  const [chosen, setChosen] = useState<Set<string> | null>(
    w.progress.apps.length > 0 ? new Set(w.progress.apps) : null,
  );
  /** Starters that use their website because the program is not wanted or did not install. */
  const [useWebsite, setUseWebsite] = useState<Set<string>>(new Set());
  const [installing, setInstalling] = useState<ProgramComponent | null>(null);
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

  const component = (id: string | undefined) => (id ? components?.find((c) => c.id === id) : undefined);
  const programMissing = (s: Starter) => s.kind === "program" && !component(s.program)?.present;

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

  const install = async (s: Starter) => {
    if (!s.program) return;
    const program = s.program;
    setInstalling(program);
    setMessage(null);
    let ok = false;
    try {
      const r = await api.call({ kind: "install", installer: program });
      ok = r.ok;
      if (!r.ok) setMessage(`${PROGRAM_NAMES[program]} could not be added: ${r.message}`);
    } catch {
      setMessage(`${PROGRAM_NAMES[program]} could not be added.`);
    }
    update((p) => ({ ...p, components: { ...p.components, [program]: ok ? "installed" : "failed" } }));
    // A program that will not install falls back to its website, where there is one.
    if (!ok && s.fallbackUrl) setUseWebsite((u) => new Set(u).add(s.id));
    await check();
    setInstalling(null);
  };

  const chosenStarters = STARTERS.filter((s) => chosen?.has(s.id));
  /** Chosen programs that are not installed and have no website chosen instead. */
  const blocked = chosenStarters.filter((s) => programMissing(s) && !useWebsite.has(s.id));

  const save = () => {
    const saved: string[] = [];
    for (const s of chosenStarters) {
      if (s.kind === "jellyfin") {
        saved.push(s.id); // saved in step 6, with the server
        continue;
      }
      const app = starterApp(s, { programPath: component(s.program)?.path, useFallback: useWebsite.has(s.id) });
      if (!app) continue;
      api.saveApp(app);
      saved.push(s.id);
    }
    update((p) => ({ ...p, apps: saved }));
    w.finish("apps", "done");
  };

  const card = (s: Starter, i: number) => {
    const isChosen = chosen?.has(s.id) ?? false;
    const helper = component(s.helper);
    const program = component(s.program);
    let note: string | null = null;
    if (s.helper && helper && !helper.present) note = "Needs Stremio Service, not added yet.";
    if (s.program && program && !program.present) {
      note = useWebsite.has(s.id) ? "Uses the website." : `Needs ${PROGRAM_NAMES[s.program]}, not added yet.`;
    }
    if (s.trial) note = "May need a mouse.";
    return (
      <Button
        key={s.id}
        id={`app-${s.id}`}
        variant="choice"
        initialFocus={i === 0}
        pressed={isChosen}
        onSelect={() => toggle(s)}
      >
        <span className="setup-choice__name">{s.name}</span>
        <span className="setup-choice__detail">{s.about}</span>
        {note && <span className="setup-choice__detail setup-choice__detail--warning">{note}</span>}
        <span className="setup-choice__mark">{isChosen ? "Chosen" : "Not chosen"}</span>
      </Button>
    );
  };

  return (
    <StepFrame
      step="apps"
      canNext={chosen !== null && installing === null && blocked.length === 0}
      onNext={save}
      nextLabel="Add these apps"
      intro={<p>Choose the apps for the home screen. You can change them later.</p>}
    >
      {blocked.map((s) => {
        const program = s.program as ProgramComponent;
        const size = component(program)?.downloadMb;
        return (
          <div key={s.id} className="setup-notice">
            <Status tone="warning">
              {`${s.name} needs ${PROGRAM_NAMES[program]}. Add it now${size ? ` (a download of about ${size} MB)` : ""}${
                s.fallbackUrl ? ", or use the website instead" : ", or choose something else"
              }.`}
            </Status>
            {installing === null && (
              <div className="setup-row__actions">
                <Button id={`apps-install-${program}`} variant="primary" onSelect={() => void install(s)}>
                  {`Add ${PROGRAM_NAMES[program]}`}
                </Button>
                {s.fallbackUrl && (
                  <Button id={`apps-website-${s.id}`} onSelect={() => setUseWebsite((u) => new Set(u).add(s.id))}>
                    Use the website
                  </Button>
                )}
              </div>
            )}
          </div>
        );
      })}
      {installing && <Status>{`Adding ${PROGRAM_NAMES[installing]}. This can take a few minutes…`}</Status>}
      {message && <Status tone="warning">{message}</Status>}
      {chosen === null ? (
        <Status>Loading…</Status>
      ) : (
        <>
          <div className="setup-grid setup-grid--wide">
            {STARTERS.filter((s) => !s.trial).map(card)}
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
          <h2 className="setup-heading">Also worth a try</h2>
          <div className="setup-grid setup-grid--wide">{STARTERS.filter((s) => s.trial).map((s) => card(s, -1))}</div>
        </>
      )}
    </StepFrame>
  );
}
