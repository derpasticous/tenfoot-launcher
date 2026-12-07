// Step 3: find the connected remotes, controllers and mice and test each
// button that matters (arrows, OK, Back, Home). A button that does not
// register can be replaced by another one (remapping). While a test listens,
// the gate (../gate.ts) takes every press, so Back and Home are recorded
// instead of leaving the step.

import { useCallback, useEffect, useRef, useState } from "react";
import { Button, Status, StepFrame, useWizard } from "../frame";
import { catchInput, deliverPress } from "../gate";
import type { ButtonOutcome, InputMap } from "../progress";
import type { InputDevice, RawPress, TestAction } from "../../core/protocol";

const SEQUENCE: TestAction[] = ["up", "down", "left", "right", "ok", "back", "home"];
/** How long to wait for a press before offering another button. */
const LISTEN_MS = 12_000;

const NAMES: Record<TestAction, string> = {
  up: "Up",
  down: "Down",
  left: "Left",
  right: "Right",
  ok: "OK",
  back: "Back",
  home: "Home",
};

function prompt(kind: InputDevice["kind"], action: TestAction): string {
  if (kind === "gamepad") {
    if (action === "ok") return "Press A on the controller.";
    if (action === "back") return "Press B on the controller.";
    if (action === "home") return "Press the round button in the middle, or hold Back and Start together.";
    return `Press ${NAMES[action]} on the cross-shaped pad.`;
  }
  if (action === "ok") return "Press OK on the remote. It is often the middle button.";
  if (action === "back") return "Press Back on the remote.";
  if (action === "home") return "Press Home on the remote.";
  return `Press the ${NAMES[action]} arrow on the remote.`;
}

const KIND_NAMES: Record<InputDevice["kind"], string> = {
  remote: "remote",
  gamepad: "controller",
  mouse: "mouse",
};

type Phase = "listen" | "remap";

/** Tests one remote or controller, button by button. */
function ButtonTest({ device, onDone }: { device: InputDevice; onDone: (r: Record<string, ButtonOutcome>, map: InputMap) => void }) {
  const [index, setIndex] = useState(0);
  const [phase, setPhase] = useState<Phase>("listen");
  const [hint, setHint] = useState<string | null>(null);
  const results = useRef<Record<string, ButtonOutcome>>({});
  const map = useRef<InputMap>({});
  const action = SEQUENCE[index];

  const advance = useCallback(
    (outcome: ButtonOutcome) => {
      results.current[action] = outcome;
      setHint(null);
      setPhase("listen");
      if (index + 1 < SEQUENCE.length) setIndex(index + 1);
      else onDone(results.current, map.current);
    },
    [action, index, onDone],
  );

  useEffect(() => {
    const matches = (p: RawPress) =>
      p.deviceId === device.id || (p.deviceId === "daemon" && device.kind !== "mouse") ||
      (p.deviceId === "keyboard" && device.kind === "remote");
    const release = catchInput((p) => {
      if (!matches(p)) return;
      if (phase === "remap") {
        map.current[action] = p.button;
        advance("remapped");
      } else if (p.action === action) {
        advance("ok");
      } else {
        setHint(`That was a different button. ${prompt(device.kind, action)}`);
      }
    });
    const timer = window.setTimeout(() => {
      if (phase === "listen") setPhase("remap");
      else advance("skipped");
    }, LISTEN_MS);
    return () => {
      release();
      window.clearTimeout(timer);
    };
  }, [action, phase, device, advance]);

  return (
    <div className="setup-test" aria-live="assertive">
      <p className="setup-step__count">
        Button {index + 1} of {SEQUENCE.length}
      </p>
      {phase === "listen" ? (
        <p className="setup-test__prompt">{prompt(device.kind, action)}</p>
      ) : (
        <>
          <p className="setup-test__prompt">We did not see {NAMES[action]}.</p>
          <p className="setup-text">
            Press the button you want to use for {NAMES[action]} instead. Or wait, and this button is skipped.
          </p>
        </>
      )}
      {hint && <Status tone="warning">{hint}</Status>}
      <p className="setup-text">Waiting for a button…</p>
    </div>
  );
}

/** Tests a mouse or air mouse: move it, then click. */
function MouseTest({ onDone }: { onDone: (r: Record<string, ButtonOutcome>) => void }) {
  const [moved, setMoved] = useState(false);
  useEffect(() => {
    if (moved) return;
    const onMove = (e: PointerEvent) => {
      if (e.pointerType === "mouse") setMoved(true);
    };
    const timer = window.setTimeout(() => onDone({ move: "skipped", click: "skipped" }), LISTEN_MS * 2);
    window.addEventListener("pointermove", onMove);
    return () => {
      window.removeEventListener("pointermove", onMove);
      window.clearTimeout(timer);
    };
  }, [moved, onDone]);

  return (
    <div className="setup-test" aria-live="assertive">
      {!moved ? (
        <p className="setup-test__prompt">Move the mouse.</p>
      ) : (
        <>
          <p className="setup-test__prompt">The mouse works. Now click this button.</p>
          <Button id="mouse-click" variant="primary" onSelect={() => onDone({ move: "ok", click: "ok" })}>
            Click me
          </Button>
        </>
      )}
    </div>
  );
}

function summary(results: Record<string, ButtonOutcome> | undefined): string {
  if (!results) return "Not tested yet";
  const values = Object.values(results);
  const skipped = values.filter((v) => v === "skipped").length;
  const remapped = values.filter((v) => v === "remapped").length;
  if (skipped > 0) return `${skipped} button${skipped > 1 ? "s" : ""} did not work`;
  if (remapped > 0) return `Works, ${remapped} button${remapped > 1 ? "s" : ""} changed`;
  return "Works";
}

export function InputTest() {
  const w = useWizard();
  const { api, update } = w;
  const [devices, setDevices] = useState<InputDevice[] | null>(null);
  const [testing, setTesting] = useState<InputDevice | null>(null);

  const find = useCallback(() => {
    api.call({ kind: "inputDevices" }).then(setDevices, () => setDevices([]));
  }, [api]);

  useEffect(find, [find]);

  const findAgain = () => {
    setDevices(null);
    find();
  };

  useEffect(
    () =>
      api.onEvent((e) => {
        if (e.kind === "devicesChanged") setDevices(e.devices);
        if (e.kind === "rawPress") deliverPress(e.press);
      }),
    [api],
  );

  const start = (d: InputDevice) => {
    if (d.kind !== "mouse") void api.call({ kind: "inputTest", on: true });
    setTesting(d);
  };

  const finish = useCallback(
    (d: InputDevice, results: Record<string, ButtonOutcome>, map: InputMap = {}) => {
      if (d.kind !== "mouse") void api.call({ kind: "inputTest", on: false });
      if (Object.keys(map).length > 0) void api.call({ kind: "saveInputMap", deviceId: d.id, map });
      update((p) => ({
        ...p,
        input: { ...p.input, [d.id]: results },
        inputMaps: { ...p.inputMaps, [d.id]: { ...p.inputMaps[d.id], ...map } },
      }));
      setTesting(null);
    },
    [api, update],
  );

  const onButtonsDone = useCallback(
    (r: Record<string, ButtonOutcome>, map: InputMap) => testing && finish(testing, r, map),
    [testing, finish],
  );
  const onMouseDone = useCallback((r: Record<string, ButtonOutcome>) => testing && finish(testing, r), [testing, finish]);

  // Leaving the step mid-test must not leave the daemon in test mode.
  useEffect(() => () => void api.call({ kind: "inputTest", on: false }), [api]);

  return (
    <StepFrame
      step="input"
      footer={testing === null}
      intro={<p>Let's check that the buttons you use every day work.</p>}
    >
      {testing ? (
        <>
          <h2 className="setup-heading">Testing the {KIND_NAMES[testing.kind]}</h2>
          {testing.kind === "mouse" ? (
            <MouseTest onDone={onMouseDone} />
          ) : (
            <ButtonTest device={testing} onDone={onButtonsDone} />
          )}
          {/* Keeps one item focused; while listening only a mouse click reaches it. */}
          <Button
            id="input-stop"
            onSelect={() => {
              if (testing.kind !== "mouse") void api.call({ kind: "inputTest", on: false });
              setTesting(null);
            }}
          >
            Stop the test
          </Button>
        </>
      ) : devices === null ? (
        <Status>Looking for remotes, controllers and mice…</Status>
      ) : (
        <>
          {devices.length === 0 && <Status tone="warning">No remote, controller or mouse was found.</Status>}
          <ul className="setup-list">
            {devices.map((d, i) => (
              <li key={d.id} className="setup-row">
                <div className="setup-row__text">
                  <h2 className="setup-row__name">{d.name}</h2>
                  <p className="setup-row__state">{summary(w.progress.input[d.id])}</p>
                </div>
                <div className="setup-row__actions">
                  <Button id={`test-${d.id}`} initialFocus={i === 0} onSelect={() => start(d)}>
                    {w.progress.input[d.id] ? `Test the ${KIND_NAMES[d.kind]} again` : `Test the ${KIND_NAMES[d.kind]}`}
                  </Button>
                </div>
              </li>
            ))}
          </ul>
          <Button id="input-find" onSelect={findAgain}>
            Look for devices again
          </Button>
          <p className="setup-text">Plugged in a controller just now? Choose Look for devices again.</p>
        </>
      )}
    </StepFrame>
  );
}
