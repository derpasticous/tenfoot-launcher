// Shared pieces of the wizard: the context every step reads, the focusable
// button, and the step frame with Back / Skip / Next.

import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useFocusable } from "../core/focus";
import type { SetupApi } from "./api";
import { STEPS, STEP_TITLES, stepNumber, type SetupProgress, type StepId } from "./progress";

export interface Wizard {
  api: SetupApi;
  progress: SetupProgress;
  /** Changes the saved record and saves it at once (resumable). */
  update(change: (p: SetupProgress) => SetupProgress): void;
  /** Marks the step and moves on. */
  finish(step: StepId, state: "done" | "skipped"): void;
  goBack(): void;
  /** Steps may take over Back for a moment (a sub-list, a second code entry). */
  setBack(handler: (() => void) | null): void;
}

export const WizardContext = createContext<Wizard | null>(null);

export function useWizard(): Wizard {
  const w = useContext(WizardContext);
  if (!w) throw new Error("useWizard needs SetupWizard");
  return w;
}

/** While `active`, Back runs `handler` instead of going to the previous step. */
export function useBack(active: boolean, handler: () => void): void {
  const { setBack } = useWizard();
  const ref = useRef(handler);
  useLayoutEffect(() => {
    ref.current = handler;
  });
  useEffect(() => {
    if (!active) return;
    setBack(() => ref.current());
    return () => setBack(null);
  }, [active, setBack]);
}

export interface ButtonProps {
  id: string;
  children: ReactNode;
  onSelect: () => void;
  variant?: "primary" | "plain" | "choice";
  /** Shown as chosen (aria-pressed), for choices. */
  pressed?: boolean;
  /** Still reachable, but does nothing and says why through `children`. */
  disabled?: boolean;
  autoFocus?: boolean;
  /**
   * Take the focus on arrival: "soft" only from the footer or a yielding item
   * (the step's first real item, arriving late), "always" unconditionally
   * (Next, which appears once the step has what it needs).
   */
  initialFocus?: boolean | "always";
  /** Lets a later initialFocus item take the focus from this one. */
  yieldFocus?: boolean;
  className?: string;
}

export function Button({
  id,
  children,
  onSelect,
  variant = "plain",
  pressed,
  disabled,
  autoFocus,
  initialFocus,
  yieldFocus,
  className,
}: ButtonProps) {
  const f = useFocusable(id, () => (disabled ? undefined : onSelect()), autoFocus);
  const el = useRef<HTMLButtonElement | null>(null);
  // The core focuses without scrolling; long lists scroll the focused item into view.
  useEffect(() => {
    if (f.focused) el.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [f.focused]);
  // Content that arrives late (a list from the daemon) takes the focus from
  // the footer once, so OK acts on the step and not on "Skip".
  const take = f.props.onMouseEnter;
  const took = useRef(false);
  useEffect(() => {
    if (!initialFocus || took.current) return;
    took.current = true;
    const active = document.activeElement;
    if (initialFocus === "always" || !active || active === document.body || active.closest(".setup-step__foot, [data-yield]")) {
      take();
    }
  }, [initialFocus, take]);
  return (
    <button
      type="button"
      ref={(node) => {
        el.current = node;
        f.ref(node);
      }}
      {...f.props}
      className={`setup-button setup-button--${variant}${className ? ` ${className}` : ""}`}
      aria-pressed={pressed}
      aria-disabled={disabled || undefined}
      data-yield={yieldFocus || undefined}
    >
      {children}
    </button>
  );
}

export interface StepFrameProps {
  step: StepId;
  intro: ReactNode;
  children: ReactNode;
  /** Label of the main button; "Next" by default. */
  nextLabel?: string;
  /** Hide Next until the step has what it needs (Skip is always there). */
  canNext?: boolean;
  onNext?: () => void;
  /** Hide the footer while the step is listening for buttons. */
  footer?: boolean;
}

export function StepFrame({ step, intro, children, nextLabel = "Next", canNext = true, onNext, footer = true }: StepFrameProps) {
  const w = useWizard();
  const first = step === STEPS[0];
  // Next that appears later (the step now has what it needs) takes the focus;
  // Next that is there from the start leaves it on the step's first item.
  const [readyAtStart] = useState(canNext);
  return (
    <section className="setup-step" aria-labelledby="setup-step-title">
      <header className="setup-step__head">
        <p className="setup-step__count">
          Tenfoot setup · Step {stepNumber(step)} of {STEPS.length}
        </p>
        <h1 id="setup-step-title" className="setup-step__title">
          {STEP_TITLES[step]}
        </h1>
        <div className="setup-step__intro">{intro}</div>
      </header>
      <div className="setup-step__body">{children}</div>
      {footer && (
        <footer className="setup-step__foot">
          {canNext && (
            <Button id={`${step}-next`} variant="primary" initialFocus={readyAtStart ? true : "always"} onSelect={() => (onNext ? onNext() : w.finish(step, "done"))}>
              {nextLabel}
            </Button>
          )}
          <Button id={`${step}-skip`} onSelect={() => w.finish(step, "skipped")}>
            Skip this step
          </Button>
          {!first && (
            <Button id={`${step}-back`} onSelect={w.goBack}>
              Go back
            </Button>
          )}
        </footer>
      )}
    </section>
  );
}

/** A short status line that screen readers announce. */
export function Status({ children, tone = "normal" }: { children: ReactNode; tone?: "normal" | "good" | "warning" }) {
  return (
    <output className={`setup-status setup-status--${tone}`}>{children}</output>
  );
}
