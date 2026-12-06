// Step 8: starting up. Autolaunch (existing autolaunch message), the
// automatic sign-in helper (opens the Windows screen; no passwords stored)
// and an optional TV account (opens Windows account settings). Shell mode is
// deliberately not offered here: settings offers it after a week of use.

import { useEffect, useState } from "react";
import type { AutolaunchStatus } from "../../core/protocol";
import { Button, Status, StepFrame, useWizard } from "../frame";
import type { TvAccountStatus } from "../protocol";

export function Startup() {
  const w = useWizard();
  const { api, update } = w;
  const [status, setStatus] = useState<AutolaunchStatus | null>(null);
  const [busy, setBusy] = useState(false);
  const [account, setAccount] = useState<TvAccountStatus | null>(null);

  useEffect(() => {
    void api.autolaunch("status").then(setStatus);
    api.call({ kind: "tvAccount", action: "status" }).then(setAccount, () => setAccount(null));
  }, [api]);

  const setAutolaunch = async (on: boolean) => {
    setBusy(true);
    const s = await api.autolaunch(on ? "enable" : "disable");
    setStatus(s);
    update((p) => ({ ...p, startup: { ...p.startup, autolaunch: s ? s.enabled : null } }));
    setBusy(false);
  };

  const enabled = status?.enabled ?? false;

  return (
    <StepFrame step="startup" intro={<p>Choose what happens when the computer is switched on.</p>}>
      <ul className="setup-list">
        <li className="setup-row">
          <div className="setup-row__text">
            <h2 className="setup-row__name">Start Tenfoot by itself</h2>
            <p className="setup-row__about">Tenfoot opens on its own when the computer starts. Recommended.</p>
            <p className="setup-row__state">
              {status === null ? "Checking…" : enabled ? "On" : "Off"}
            </p>
          </div>
          <div className="setup-row__actions">
            <Button
              id="startup-autolaunch"
              initialFocus
              variant="choice"
              pressed={enabled}
              disabled={busy || status === null}
              onSelect={() => void setAutolaunch(!enabled)}
            >
              {enabled ? "Turn off" : "Turn on"}
            </Button>
          </div>
        </li>
        <li className="setup-row">
          <div className="setup-row__text">
            <h2 className="setup-row__name">Sign in to Windows by itself</h2>
            <p className="setup-row__about">
              So nobody has to type a password when the TV starts. Tenfoot opens the right Windows screen; a carer
              with a keyboard finishes it there. Tenfoot never keeps the password.
            </p>
            {status?.autoSignIn === true && <p className="setup-row__state">Already on.</p>}
          </div>
          <div className="setup-row__actions">
            <Button
              id="startup-signin"
              onSelect={() => {
                void api.autolaunch("openSignInSettings");
                update((p) => ({ ...p, startup: { ...p.startup, signInHelperOpened: true } }));
              }}
            >
              Open the Windows screen
            </Button>
          </div>
        </li>
        <li className="setup-row">
          <div className="setup-row__text">
            <h2 className="setup-row__name">A separate account for the TV (optional)</h2>
            <p className="setup-row__about">
              Keeps the TV apart from your own files and settings. A carer sets it up in Windows.
            </p>
            {account?.exists && <p className="setup-row__state">{`There is already a TV account${account.name ? `: ${account.name}` : ""}.`}</p>}
          </div>
          <div className="setup-row__actions">
            <Button
              id="startup-account"
              onSelect={() => {
                void api.call({ kind: "tvAccount", action: "openSettings" });
                update((p) => ({ ...p, startup: { ...p.startup, tvAccountOpened: true } }));
              }}
            >
              Open Windows accounts
            </Button>
          </div>
        </li>
      </ul>
      {w.progress.startup.signInHelperOpened && (
        <Status>When you are done in Windows, come back here with the Home button.</Status>
      )}
    </StepFrame>
  );
}
