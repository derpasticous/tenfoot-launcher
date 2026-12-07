// What the wizard remembers between runs. Saved by the daemon (setup.json in
// the config folder) after every step and after every answer inside a step,
// so a restart halfway resumes where it stopped (acceptance test T21).

import type { JellyfinServer, Place, SelfTestResult, TestAction } from "../core/protocol";

/** Button -> action overrides for one device (the `saveInputMap` map; config.json `inputMap`). */
export type InputMap = Partial<Record<TestAction, string>>;

export const STEPS = [
  "welcome",
  "system",
  "input",
  "weather",
  "apps",
  "signIn",
  "look",
  "startup",
  "finalCheck",
] as const;

export type StepId = (typeof STEPS)[number];

export const STEP_TITLES: Record<StepId, string> = {
  welcome: "Welcome",
  system: "Check this computer",
  input: "Test your buttons",
  weather: "Weather",
  apps: "Choose apps",
  signIn: "Sign in",
  look: "Choose a look",
  startup: "Starting up",
  finalCheck: "Final check",
};

export type StepState = "done" | "skipped";
export type ComponentOutcome = "present" | "installed" | "skipped" | "failed";
export type ButtonOutcome = "ok" | "remapped" | "skipped";
export type SignInOutcome = "ok" | "notKept" | "skipped";

export interface SetupProgress {
  schema: 1;
  current: StepId;
  steps: Partial<Record<StepId, StepState>>;
  adminCodeSet: boolean;
  components: Record<string, ComponentOutcome>;
  /** deviceId → button → outcome. */
  input: Record<string, Partial<Record<TestAction | "move" | "click", ButtonOutcome>>>;
  inputMaps: Record<string, InputMap>;
  weather: Place | null;
  /** App ids of the starter apps that were added. */
  apps: string[];
  addOwn: boolean;
  /** The Jellyfin server picked in step 6 (its tile is saved then). */
  jellyfin: JellyfinServer | null;
  signIn: Record<string, SignInOutcome>;
  look: { shell: string; textScale: number } | null;
  startup: { autolaunch: boolean | null; signInHelperOpened: boolean; tvAccountOpened: boolean };
  selfTest: Record<string, SelfTestResult>;
  finishedAt: string | null;
}

export function emptyProgress(): SetupProgress {
  return {
    schema: 1,
    current: "welcome",
    steps: {},
    adminCodeSet: false,
    components: {},
    input: {},
    inputMaps: {},
    weather: null,
    apps: [],
    addOwn: false,
    jellyfin: null,
    signIn: {},
    look: null,
    startup: { autolaunch: null, signInHelperOpened: false, tvAccountOpened: false },
    selfTest: {},
    finishedAt: null,
  };
}

/** Accepts whatever was saved, filling gaps from an empty record. */
export function readProgress(saved: unknown): SetupProgress {
  const base = emptyProgress();
  if (!saved || typeof saved !== "object") return base;
  const s = saved as Partial<SetupProgress>;
  if (s.schema !== 1) return base;
  const current = STEPS.includes(s.current as StepId) ? (s.current as StepId) : base.current;
  return { ...base, ...s, current, startup: { ...base.startup, ...s.startup } };
}

export function stepNumber(step: StepId): number {
  return STEPS.indexOf(step) + 1;
}

export function nextStep(step: StepId): StepId | null {
  return STEPS[STEPS.indexOf(step) + 1] ?? null;
}

export function previousStep(step: StepId): StepId | null {
  return STEPS[STEPS.indexOf(step) - 1] ?? null;
}
