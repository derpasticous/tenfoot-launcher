// Step 6: sign in once per service. Open the app (existing launch message),
// sign in, press Home; then open it again and ask whether the sign-in stayed
// (the same check spike 0.2 does by hand).

import { useState } from "react";
import { Button, Status, StepFrame, useWizard } from "../frame";
import type { SignInOutcome } from "../progress";
import { Keyboard } from "../keyboard";
import type { JellyfinServer } from "../../core/protocol";
import { findStarter, normaliseJellyfinAddress, starterApp, starterName } from "../starters";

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
      <div className="setup-row__actions setup-row__actions--columns">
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

/** Jellyfin needs its server first: found on the network, or typed in. */
function JellyfinServerRow({ first }: { first: boolean }) {
  const w = useWizard();
  const { api, update } = w;
  const [phase, setPhase] = useState<"idle" | "searching" | "typing" | "checking">("idle");
  const [servers, setServers] = useState<JellyfinServer[] | null>(null);
  const [typed, setTyped] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  /** Where the focus goes when the buttons come back (the one pressed was removed). */
  const [back, setBack] = useState<"search" | "type" | null>(null);

  const leaveTyping = () => {
    setBack("type");
    setPhase("idle");
  };

  const choose = (server: JellyfinServer) => {
    const starter = findStarter("jellyfin");
    const app = starter && starterApp(starter, { jellyfin: server });
    if (!app) return;
    api.saveApp(app);
    update((p) => ({ ...p, jellyfin: server }));
  };

  const search = async () => {
    setMessage(null);
    setPhase("searching");
    const found = await api.call({ kind: "jellyfinDiscover" }).catch(() => [] as JellyfinServer[]);
    setServers(found);
    setBack("search");
    if (found.length === 0) setMessage("No Jellyfin server answered on this network. You can type its address instead.");
    setPhase("idle");
  };

  const checkTyped = async () => {
    let address: string;
    try {
      address = normaliseJellyfinAddress(typed);
    } catch {
      setMessage("That does not look like an address. It is usually like 192.168.1.20:8096.");
      return;
    }
    setMessage(null);
    setPhase("checking");
    const r = await api
      .call({ kind: "jellyfinCheck", address })
      .catch(() => ({ ok: false as const, message: "Tenfoot's helper did not answer." }));
    if (r.ok) choose({ ...r.server, address });
    else {
      setMessage(r.message);
      setPhase("typing");
    }
  };

  return (
    <li className="setup-row">
      <div className="setup-row__text">
        <h2 className="setup-row__name">Jellyfin</h2>
        <p className="setup-row__about">First choose the Jellyfin server at home.</p>
        {phase === "searching" && <Status>Looking for Jellyfin on this network…</Status>}
        {phase === "checking" && <Status>Checking the address…</Status>}
        {message && <Status tone="warning">{message}</Status>}
        {phase === "typing" && (
          <>
            <p className="setup-text">Type the server address, for example 192.168.1.20:8096.</p>
            <Keyboard idPrefix="jellyfin" value={typed} onChange={setTyped} onLeave={leaveTyping} />
          </>
        )}
      </div>
      <div className="setup-row__actions setup-row__actions--columns">
        {phase === "idle" && (
          <>
            {(servers ?? []).map((server, i) => (
              <Button
                key={server.address}
                id={`jellyfin-server-${i}`}
                variant="choice"
                initialFocus={back === "search" && i === 0 ? "always" : false}
                onSelect={() => choose(server)}
              >
                <span className="setup-choice__name">{server.name}</span>
                <span className="setup-choice__detail">{server.address}</span>
              </Button>
            ))}
            <Button
              id="jellyfin-search"
              initialFocus={back === "search" && (servers ?? []).length === 0 ? "always" : first}
              onSelect={() => void search()}
            >
              {servers ? "Look again" : "Find Jellyfin on this network"}
            </Button>
            <Button id="jellyfin-type" initialFocus={back === "type" ? "always" : false} onSelect={() => setPhase("typing")}>
              Type the address
            </Button>
          </>
        )}
        {phase === "typing" && (
          <>
            <Button id="jellyfin-check" variant="primary" disabled={typed.length === 0} onSelect={() => void checkTyped()}>
              Use this address
            </Button>
            <Button id="jellyfin-cancel" onSelect={leaveTyping}>
              Cancel
            </Button>
          </>
        )}
      </div>
    </li>
  );
}

export function SignIn() {
  const w = useWizard();
  const apps = w.progress.apps.filter((id) => findStarter(id)?.signIn);
  const needsServer = apps.includes("jellyfin") && !w.progress.jellyfin;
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
          {apps.map((id, i) =>
            id === "jellyfin" && needsServer ? (
              <JellyfinServerRow key={id} first={i === 0} />
            ) : (
              <AppSignIn key={id} appId={id} first={i === 0} />
            ),
          )}
        </ul>
      )}
      {apps.includes("jellyfin") && w.progress.jellyfin && (
        <Button id="jellyfin-change" onSelect={() => w.update((p) => ({ ...p, jellyfin: null }))}>
          {`Use a different Jellyfin server (now ${w.progress.jellyfin.address})`}
        </Button>
      )}
    </StepFrame>
  );
}
