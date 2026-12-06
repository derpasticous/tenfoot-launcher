// First-time setup wizard (plan-amendments "First-time setup wizard").
// Nine steps, each skippable; progress is saved after every step and every
// answer, so a restart resumes where it stopped. Remote first (useFocusable),
// mouse and gamepad through the same core. Rule 1: everything outside the
// screen goes through ./api.ts to the daemon.
//
// SetupWizard brings its own FocusProvider, so App renders it *instead of*
// its own FocusProvider tree (not inside it). Back goes to the previous
// step; Home opens the list of steps (the wizard's home).

import { useCallback, useEffect, useLayoutEffect, useMemo, useState } from "react";
import { screen } from "../core/actions";
import { FocusProvider, PointerHomeButton } from "../core/focus";
import { setupApi } from "./api";
import { Button, Status, WizardContext, type Wizard } from "./frame";
import { handleOtherAction, installInputGate } from "./gate";
import {
  STEPS,
  STEP_TITLES,
  nextStep,
  previousStep,
  readProgress,
  stepNumber,
  type SetupProgress,
  type StepId,
} from "./progress";
import { Apps } from "./steps/Apps";
import { FinalCheck } from "./steps/FinalCheck";
import { InputTest } from "./steps/InputTest";
import { Look } from "./steps/Look";
import { SignIn } from "./steps/SignIn";
import { Startup } from "./steps/Startup";
import { SystemCheck } from "./steps/SystemCheck";
import { Weather } from "./steps/Weather";
import { Welcome } from "./steps/Welcome";
import "./theme/tokens.css";
import "./setup.css";

type View = "step" | "overview";

function Overview({ progress, onOpen, onLeave }: { progress: SetupProgress; onOpen: (s: StepId) => void; onLeave: () => void }) {
  return (
    <section className="setup-step" aria-labelledby="setup-overview-title">
      <header className="setup-step__head">
        <p className="setup-step__count">Tenfoot</p>
        <h1 id="setup-overview-title" className="setup-step__title">
          Setup
        </h1>
        <div className="setup-step__intro">
          <p>Choose a step to do it now. You can leave setup and come back later.</p>
        </div>
      </header>
      <div className="setup-step__body">
        <Button id="overview-continue" variant="primary" onSelect={() => onOpen(progress.current)}>
          {`Go on with step ${stepNumber(progress.current)}: ${STEP_TITLES[progress.current]}`}
        </Button>
        <ol className="setup-overview">
          {STEPS.map((step) => (
            <li key={step}>
              <Button id={`overview-${step}`} variant="choice" onSelect={() => onOpen(step)}>
                <span className="setup-choice__name">{`${stepNumber(step)}. ${STEP_TITLES[step]}`}</span>
                <span className="setup-choice__mark">
                  {progress.steps[step] === "done" ? "Done" : progress.steps[step] === "skipped" ? "Skipped" : "Not done yet"}
                </span>
              </Button>
            </li>
          ))}
        </ol>
      </div>
      <footer className="setup-step__foot">
        <Button id="overview-leave" onSelect={onLeave}>
          Leave setup for now
        </Button>
      </footer>
    </section>
  );
}

function CurrentStep({ step, onFinish }: { step: StepId; onFinish: () => void }) {
  switch (step) {
    case "welcome":
      return <Welcome />;
    case "system":
      return <SystemCheck />;
    case "input":
      return <InputTest />;
    case "weather":
      return <Weather />;
    case "apps":
      return <Apps />;
    case "signIn":
      return <SignIn />;
    case "look":
      return <Look />;
    case "startup":
      return <Startup />;
    case "finalCheck":
      return <FinalCheck onFinish={onFinish} />;
  }
}

export function SetupWizard({ onDone }: { onDone: () => void }) {
  // Before FocusProvider's listeners (layout effects run before passive ones).
  useLayoutEffect(() => installInputGate(), []);

  const api = useMemo(() => setupApi(), []);
  const [progress, setProgress] = useState<SetupProgress | null>(null);
  const [view, setView] = useState<View>("step");
  const [resumed, setResumed] = useState(false);
  const [loadError, setLoadError] = useState(false);
  const [backHandler, setBackHandler] = useState<(() => void) | null>(null);

  useEffect(() => {
    const start = (p: SetupProgress) => {
      setProgress(p);
      if (p.finishedAt) setView("overview");
      else setResumed(Object.keys(p.steps).length > 0);
    };
    api.call({ kind: "loadProgress" }).then(
      (saved) => start(readProgress(saved)),
      () => {
        setLoadError(true);
        start(readProgress(null));
      },
    );
  }, [api]);

  const update = useCallback((change: (p: SetupProgress) => SetupProgress) => {
    setProgress((p) => (p ? change(p) : p));
  }, []);

  // Saved after every change, so a restart resumes here (T21).
  useEffect(() => {
    if (progress) void api.call({ kind: "saveProgress", progress }).catch(() => undefined);
  }, [api, progress]);

  const complete = useCallback(() => {
    if (!progress) return;
    const steps = { ...progress.steps, finalCheck: progress.steps.finalCheck ?? "done" };
    const next = { ...progress, steps, finishedAt: new Date().toISOString() };
    setProgress(next);
    // Saved here as well: onDone usually unmounts the wizard before the effect runs.
    void api.call({ kind: "saveProgress", progress: next }).catch(() => undefined);
    onDone();
    if (next.addOwn) screen.set("addApp");
  }, [api, progress, onDone]);

  const goTo = useCallback(
    (step: StepId) => {
      setBackHandler(null);
      update((p) => ({ ...p, current: step }));
      setResumed(false);
      setView("step");
    },
    [update],
  );

  const wizard = useMemo<Wizard | null>(() => {
    if (!progress) return null;
    return {
      api,
      progress,
      update,
      finish(step, state) {
        update((p) => ({ ...p, steps: { ...p.steps, [step]: state } }));
        const next = nextStep(step);
        if (next) goTo(next);
        else complete();
      },
      goBack() {
        const prev = previousStep(progress.current);
        if (prev) goTo(prev);
      },
      setBack(handler) {
        // A function in state must be wrapped, or React would call it.
        setBackHandler(() => handler);
      },
    };
  }, [api, progress, update, goTo, complete]);

  const onBack = () => {
    if (view === "overview") {
      setView("step");
      return;
    }
    if (backHandler) backHandler();
    else wizard?.goBack();
  };

  return (
    <FocusProvider onBack={onBack} onHome={() => setView("overview")} onAction={handleOtherAction}>
      <main className="setup" lang="en">
        {!wizard ? (
          <Status>Loading…</Status>
        ) : (
          <WizardContext.Provider value={wizard}>
            {loadError && <Status tone="warning">Your earlier answers could not be read, so setup starts again.</Status>}
            {resumed && view === "step" && <Status>Welcome back. Setup goes on where you stopped.</Status>}
            {view === "overview" ? (
              <div className="setup__page">
                <Overview progress={wizard.progress} onOpen={goTo} onLeave={onDone} />
              </div>
            ) : (
              // key: each step starts fresh, with its own focus and state.
              <div key={wizard.progress.current} className="setup__page">
                <CurrentStep step={wizard.progress.current} onFinish={complete} />
              </div>
            )}
          </WizardContext.Provider>
        )}
      </main>
      <PointerHomeButton />
    </FocusProvider>
  );
}
