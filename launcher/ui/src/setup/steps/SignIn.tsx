// Step 6: sign in once per service. Open the app (existing launch message),
// sign in, press Home; then open it again and ask whether the sign-in stayed
// (the same check spike 0.2 does by hand).

import { useState } from "react";
import { Button, Status, StepFrame, useWizard } from "../frame";
import type { SignInOutcome } from "../progress";
import { STARTERS, starterName } from "../starters";

type Phase = "idle" | "open" | "signedIn" | "checking" | "ask";

const OUTCOME_TEXT: Record<SignInOutcome, string> = {
  ok: "Signed in, and it stays signed in.",
  notKept: "The sign-in did not stay. Try again and choose “Remember me” or “Stay signed in”.",
  skipped: "Skipped.",
};

function AppSignIn({ appId, first }: { appId: string; first: boolean }) {
  const w = useWizard();
  const [phase, setPhase] = useState<Phase>("idle");
  const [error, setError] = useState<string | null>(null);
  const outcome = w.progress.signIn[appId];
  const name = starterName(appId);

  const record = (o: SignInOutcome) => {
    w.update((p) => ({ ...p, signIn: { ...p.signIn, [appId]: o } }));
    setPhase("idle");
  };

  const open = async (next: Phase, after: Phase) => {
    setError(null);
    setPhase(next);
    const r = await w.api.openApp(appId);
    if (r.ok) setPhase(after);
    else {
      setError(r.message);
      setPhase("idle");
    }
  };

  return (
    <li className="setup-row">
      <div className="setup-row__text">
        <h2 className="setup-row__name">{name}</h2>
        <p className="setup-row__state">
          {phase === "open"
            ? `${name} is open. Sign in there, then press Home.`
            : phase === "signedIn"
              ? "Now check that the sign-in stays."
              : phase === "checking"
                ? `${name} is open again. Look, then press Home.`
                : phase === "ask"
                  ? `Were you still signed in to ${name}?`
                  : outcome
                    ? OUTCOME_TEXT[outcome]
                    : "Not signed in yet."}
        </p>
        {error && <Status tone="warning">{`${name} did not open: ${error}`}</Status>}
      </div>
      <div className="setup-row__actions">
        {phase === "idle" && (
          <>
            <Button id={`signin-open-${appId}`} initialFocus={first} onSelect={() => void open("open", "signedIn")}>
              {outcome === "ok" ? `Open ${name} again` : `Open ${name} to sign in`}
            </Button>
            {!outcome && (
              <Button id={`signin-skip-${appId}`} onSelect={() => record("skipped")}>
                Skip
              </Button>
            )}
          </>
        )}
        {phase === "signedIn" && (
          <Button id={`signin-check-${appId}`} variant="primary" onSelect={() => void open("checking", "ask")}>
            Check the sign-in
          </Button>
        )}
        {phase === "ask" && (
          <>
            <Button id={`signin-yes-${appId}`} variant="primary" onSelect={() => record("ok")}>
              Yes, still signed in
            </Button>
            <Button id={`signin-no-${appId}`} onSelect={() => record("notKept")}>
              No
            </Button>
          </>
        )}
      </div>
    </li>
  );
}

export function SignIn() {
  const w = useWizard();
  const apps = w.progress.apps.filter((id) => STARTERS.find((s) => s.id === id)?.signIn);
  return (
    <StepFrame
      step="signIn"
      intro={
        <p>
          Some apps need you to sign in once. A carer can do this. Each app opens; sign in, then press Home to come
          back here.
        </p>
      }
    >
      {apps.length === 0 ? (
        <Status>No apps need a sign-in. Choose apps in the step before, or go on.</Status>
      ) : (
        <ul className="setup-list">
          {apps.map((id, i) => (
            <AppSignIn key={id} appId={id} first={i === 0} />
          ))}
        </ul>
      )}
    </StepFrame>
  );
}
