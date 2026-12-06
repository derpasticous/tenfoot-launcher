// Step 1: welcome, and the 4-digit admin code. Digits come from the remote's
// number buttons or the on-screen pad. The daemon hashes and stores the code.

import { useEffect, useState } from "react";
import { Button, Status, StepFrame, useBack, useWizard } from "../frame";
import { onDigit } from "../gate";

const CODE_LENGTH = 4;
const PAD = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "delete", "clear"] as const;

type Phase = "first" | "again" | "saving" | "saved";

export function Welcome() {
  const w = useWizard();
  const [phase, setPhase] = useState<Phase>(w.progress.adminCodeSet ? "saved" : "first");
  const [first, setFirst] = useState("");
  const [typed, setTyped] = useState("");
  const [message, setMessage] = useState<string | null>(null);

  const entering = phase === "first" || phase === "again";

  const restart = (why: string | null) => {
    setTyped("");
    setFirst("");
    setMessage(why);
    setPhase("first");
  };

  /** A full code was entered: remember it, or compare and save it. */
  const complete = (code: string) => {
    if (phase === "first") {
      setFirst(code);
      setTyped("");
      setMessage(null);
      setPhase("again");
      return;
    }
    if (code !== first) {
      restart("The two codes were different. Please choose your code again.");
      return;
    }
    setPhase("saving");
    w.api
      .call({ kind: "setAdminCode", code })
      .then(() => {
        w.update((p) => ({ ...p, adminCodeSet: true }));
        setTyped("");
        setMessage(null);
        setPhase("saved");
      })
      .catch(() => restart("The code could not be saved. Please try again."));
  };

  const add = (digit: string) => {
    if (!entering || typed.length >= CODE_LENGTH) return;
    const next = typed + digit;
    setTyped(next);
    if (next.length === CODE_LENGTH) complete(next);
  };

  useEffect(() => onDigit((d) => add(String(d))));

  // Back during the second entry starts the code again.
  useBack(phase === "again", () => restart(null));

  return (
    <StepFrame
      step="welcome"
      canNext={phase === "saved"}
      intro={
        <>
          <p>Welcome to Tenfoot. A few short steps get this TV ready.</p>
          <p>You can skip any step and come back to it later.</p>
        </>
      }
    >
      <h2 className="setup-heading">Choose a 4-digit code</h2>
      <p className="setup-text">
        The code keeps the settings safe. Write it down and keep it with the TV for your carer.
      </p>
      <div className="setup-columns">
        <div className="setup-columns__side">
          {phase === "saved" ? (
            <Status tone="good">Your code is saved.</Status>
          ) : (
            <>
              <p className="setup-text setup-text--strong" aria-live="polite">
                {phase === "again" ? "Enter the same code again." : "Enter a code with the number buttons."}
              </p>
              <p className="setup-code">
                {Array.from({ length: CODE_LENGTH }, (_, i) => (
                  <span key={i} className="setup-code__dot" data-filled={i < typed.length} aria-hidden="true" />
                ))}
                <span className="visually-hidden">{`${typed.length} of ${CODE_LENGTH} digits entered`}</span>
              </p>
            </>
          )}
          {phase === "saving" && <Status>Saving your code…</Status>}
          {message && <Status tone="warning">{message}</Status>}
        </div>
        {phase === "saved" ? (
          <Button id="code-change" onSelect={() => restart(null)}>
            Choose a different code
          </Button>
        ) : (
          <div className="setup-pad">
            {PAD.map((key) => (
              <Button
                key={key}
                id={`code-${key}`}
                className="setup-pad__key"
                onSelect={() => {
                  if (key === "clear") setTyped("");
                  else if (key === "delete") setTyped((t) => t.slice(0, -1));
                  else add(key);
                }}
              >
                {key === "clear" ? "Clear" : key === "delete" ? "Delete" : key}
              </Button>
            ))}
          </div>
        )}
      </div>
    </StepFrame>
  );
}
