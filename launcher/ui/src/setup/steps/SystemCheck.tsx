// Step 2: what this computer has. For anything missing: what it is, and
// install or skip. The daemon installs (scripts/setup/, signature checked);
// the graphics driver only gets instructions.

import { useCallback, useEffect, useState } from "react";
import { Button, Status, StepFrame, useWizard } from "../frame";
import type { ComponentId, ComponentStatus, InstallChoice, InstallStage } from "../../core/protocol";

const ABOUT: Record<ComponentId, { name: string; what: string }> = {
  webview2: { name: "WebView2", what: "Draws the Tenfoot screen. Tenfoot needs it." },
  browser: { name: "A web browser", what: "Opens YouTube, The Roku Channel and other sites. Edge, Brave or Chrome." },
  stremioService: { name: "Stremio Service", what: "Lets the Stremio app play films. Only needed for Stremio." },
  mpv: { name: "mpv player", what: "Plays films and music from a USB stick." },
  vacuumTube: { name: "VacuumTube", what: "YouTube made for the remote, without ads. Only needed for YouTube for TV." },
  backWhenTv: { name: "BackWhenTV", what: "Free classic TV channels. Only needed for the BackWhenTV app." },
  graphicsDriver: { name: "Graphics driver", what: "Makes video smooth. Without it, films may stutter." },
};

const INSTALLER_NAME: Record<InstallChoice, string> = {
  webview2: "WebView2",
  brave: "Brave",
  chrome: "Chrome",
  stremioService: "Stremio Service",
  mpv: "mpv",
  vacuumTube: "VacuumTube",
  backWhenTv: "BackWhenTV",
};

const STAGE_TEXT: Record<InstallStage, string> = {
  downloading: "Downloading…",
  checking: "Checking it is genuine…",
  installing: "Installing…",
  done: "Installed.",
  failed: "Could not install.",
};

type Busy = { installer: InstallChoice; stage: InstallStage } | null;

export function SystemCheck() {
  const w = useWizard();
  const [items, setItems] = useState<ComponentStatus[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<Busy>(null);
  const [failures, setFailures] = useState<Partial<Record<ComponentId, string>>>({});
  const [driverHelp, setDriverHelp] = useState(false);

  const { api, update } = w;
  const check = useCallback(() => {
    setError(null);
    api
      .call({ kind: "systemCheck" })
      .then((list) => {
        setItems(list);
        update((p) => {
          const components = { ...p.components };
          for (const c of list) if (c.present && components[c.id] !== "installed") components[c.id] = "present";
          return { ...p, components };
        });
      })
      .catch(() => setError("The check did not finish. Try again, or skip this step."));
  }, [api, update]);

  useEffect(check, [check]);

  useEffect(
    () =>
      w.api.onEvent((e) => {
        if (e.kind === "installProgress") setBusy({ installer: e.installer, stage: e.stage });
      }),
    [w.api],
  );

  const install = async (id: ComponentId, installer: InstallChoice) => {
    if (busy) return;
    setBusy({ installer, stage: "downloading" });
    let outcome: "installed" | "failed" = "failed";
    try {
      const r = await w.api.call({ kind: "install", installer });
      outcome = r.ok ? "installed" : "failed";
      setFailures((f) => ({ ...f, [id]: r.ok ? undefined : r.message }));
    } catch (e) {
      setFailures((f) => ({ ...f, [id]: e instanceof Error ? e.message : "Something went wrong." }));
    }
    w.update((p) => ({ ...p, components: { ...p.components, [id]: outcome } }));
    setBusy(null);
    check();
  };

  const skip = (id: ComponentId) => w.update((p) => ({ ...p, components: { ...p.components, [id]: "skipped" } }));

  const missing = (items ?? []).filter((c) => !c.present && c.installers.length > 0 && w.progress.components[c.id] !== "skipped");

  /** One after another: the daemon installs one thing at a time. */
  const installAll = () =>
    missing.reduce<Promise<void>>((chain, c) => chain.then(() => install(c.id, c.installers[0])), Promise.resolve());

  return (
    <StepFrame
      step="system"
      canNext={items !== null && !busy}
      intro={<p>Tenfoot checks that this computer has what it needs. Anything missing can be added here.</p>}
    >
      {items === null && !error && <Status>Checking this computer…</Status>}
      {error && (
        <>
          <Status tone="warning">{error}</Status>
          <Button id="system-retry" onSelect={check}>
            Check again
          </Button>
        </>
      )}
      {missing.length > 1 && !busy && (
        <Button id="system-install-all" variant="primary" initialFocus onSelect={() => void installAll()}>
          Add everything that is missing
        </Button>
      )}
      {busy && <Status>{`${INSTALLER_NAME[busy.installer]}: ${STAGE_TEXT[busy.stage]}`}</Status>}
      <ul className="setup-list">
        {(items ?? []).map((c) => {
          const outcome = w.progress.components[c.id];
          const failure = failures[c.id];
          return (
            <li key={c.id} className="setup-row" data-state={c.present ? "ready" : "missing"}>
              <div className="setup-row__text">
                <h2 className="setup-row__name">{ABOUT[c.id].name}</h2>
                <p className="setup-row__about">{ABOUT[c.id].what}</p>
                <p className="setup-row__state">
                  {c.present
                    ? `Ready${c.detail ? ` (${c.detail})` : ""}`
                    : outcome === "skipped"
                      ? "Skipped. You can add it later in Settings."
                      : failure
                        ? `Could not add it: ${failure}`
                        : `Missing${c.downloadMb ? `. Download: about ${c.downloadMb} MB` : ""}`}
                </p>
              </div>
              {!c.present && outcome !== "skipped" && !busy && (
                <div className="setup-row__actions">
                  {c.installers.map((inst) => (
                    <Button key={inst} id={`install-${inst}`} onSelect={() => void install(c.id, inst)}>
                      {failure ? `Try ${INSTALLER_NAME[inst]} again` : `Add ${INSTALLER_NAME[inst]}`}
                    </Button>
                  ))}
                  {c.id === "graphicsDriver" && (
                    <Button
                      id="driver-help"
                      onSelect={() => {
                        setDriverHelp(true);
                        void w.api.call({ kind: "openDriverHelp" });
                      }}
                    >
                      Show me how
                    </Button>
                  )}
                  <Button id={`skip-${c.id}`} onSelect={() => skip(c.id)}>
                    Skip
                  </Button>
                </div>
              )}
              {c.id === "graphicsDriver" && driverHelp && !c.present && (
                <p className="setup-row__about">
                  Tenfoot cannot add this driver by itself. On a computer with a keyboard, open Windows Update,
                  choose Optional updates and install the AMD display driver. If none is offered, ask your carer to
                  get the driver for the AMD Radeon HD 8330E from amd.com.
                </p>
              )}
            </li>
          );
        })}
      </ul>
    </StepFrame>
  );
}
