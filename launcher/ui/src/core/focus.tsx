// Focus movement for every shell (plan §4.1; plan-amendments "Phase 1 design"
// item 2). A shell marks its focusable items with useFocusable(); this module
// decides where focus goes, handles OK/Back/Home and draws the focus ring
// (core.css), which no shell can turn off. Home is caught here, before any
// shell sees the key.

import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  useSyncExternalStore,
  type ReactNode,
} from "react";
import { actionForKey } from "./input";
import { nextIndex, type Box, type Direction } from "./navigation";
import type { Action } from "./protocol";

interface Entry {
  el: HTMLElement;
  onSelect?: () => void;
}

class FocusRegistry {
  entries = new Map<string, Entry>();
  focused: string | null = null;
  listeners = new Set<() => void>();
  /** Back handlers of sub-screens, keyed by mount order (useBackHandler). */
  backHandlers = new Map<number, () => void>();

  constructor() {
    // Known from creation: children's effects (focusItem) run before the provider's.
    registries.add(this);
  }

  subscribe = (l: () => void) => {
    this.listeners.add(l);
    return () => this.listeners.delete(l);
  };
  getFocused = () => this.focused;

  focus(id: string | null) {
    if (id === this.focused) return;
    this.focused = id;
    if (id) this.entries.get(id)?.el.focus({ preventScroll: true });
    for (const l of this.listeners) l();
  }

  /** Visible entries in document order. */
  ordered(): [string, Entry][] {
    return [...this.entries.entries()]
      .filter(([, e]) => e.el.isConnected && e.el.getClientRects().length > 0)
      .sort(([, a], [, b]) => (a.el.compareDocumentPosition(b.el) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1));
  }

  /**
   * One item is always focused (input rule): if the focused item is gone or
   * nothing is focused, the first visible item takes the focus.
   */
  ensure() {
    const list = this.ordered();
    if (list.some(([id]) => id === this.focused)) return;
    this.focused = null;
    this.focus(list.length > 0 ? list[0][0] : null);
  }

  /** Checks after React has finished the current update. */
  ensureSoon() {
    queueMicrotask(() => this.ensure());
  }

  move(direction: Direction) {
    const list = this.ordered();
    if (list.length === 0) return;
    const current = list.findIndex(([id]) => id === this.focused);
    if (current < 0) {
      this.focus(list[0][0]);
      return;
    }
    // Layout boxes without the focus transform, so growth never changes the choice.
    const boxes: Box[] = list.map(([, e]) => {
      const r = e.el.getBoundingClientRect();
      return { x: r.left, y: r.top, width: r.width, height: r.height };
    });
    const next = nextIndex(boxes, current, direction);
    this.focus(list[next][0]);
  }

  /** Back goes to the most deeply nested, most recently mounted sub-screen first. */
  back(fallback?: () => void) {
    if (this.backHandlers.size === 0) {
      fallback?.();
      return;
    }
    this.backHandlers.get(Math.max(...this.backHandlers.keys()))?.();
  }
}

/** Every provider's registry that is (or is about to be) on screen. */
const registries = new Set<FocusRegistry>();

/**
 * Moves the focus to the item registered as `id` (a new view taking the focus
 * to its first choice). Returns false when there is no such item on screen.
 */
export function focusItem(id: string): boolean {
  for (const registry of [...registries].reverse()) {
    if (registry.entries.get(id)?.el.isConnected) {
      registry.focus(id);
      return true;
    }
  }
  return false;
}

interface FocusApi {
  registry: FocusRegistry;
}

const FocusContext = createContext<FocusApi | null>(null);

export interface FocusProviderProps {
  children: ReactNode;
  /** Back with nothing to go back to (the home screen) does nothing. */
  onBack?: () => void;
  /** Called for Home, after focus has gone back to the first item. */
  onHome: () => void;
  /** Any other action (play/pause, digits ...) for the current screen. */
  onAction?: (action: Action) => void;
}

export function FocusProvider({ children, onBack, onHome, onAction }: FocusProviderProps) {
  const registry = useMemo(() => new FocusRegistry(), []);
  const handlers = useRef({ onBack, onHome, onAction });
  useLayoutEffect(() => {
    handlers.current = { onBack, onHome, onAction };
  });
  const api = useMemo(() => ({ registry }), [registry]);

  useEffect(() => {
    registries.add(registry);
    return () => {
      registries.delete(registry);
    };
  }, [registry]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const action = actionForKey(event);
      if (!action) return;
      event.preventDefault();
      event.stopPropagation();
      handle(registry, action, handlers.current);
    };
    // Remote buttons the daemon forwards (`input` messages, gamepad) take the same path.
    const onRemote = (event: Event) => {
      setPointer(false);
      handle(registry, (event as CustomEvent<Action>).detail, handlers.current);
    };
    const run = (action: Action) => handle(registry, action, handlers.current);
    const cleanups = [
      listen("keydown", (e) => {
        setPointer(false);
        onKey(e);
      }, true),
      listen(ACTION_EVENT, onRemote),
      ...pointerInput(run),
    ];
    return () => cleanups.forEach((c) => c());
  }, [registry]);

  return <FocusContext.Provider value={api}>{children}</FocusContext.Provider>;
}

function handle(
  registry: FocusRegistry,
  action: Action,
  h: { onBack?: () => void; onHome: () => void; onAction?: (a: Action) => void },
) {
  switch (action) {
    case "up":
    case "down":
    case "left":
    case "right":
      registry.move(action);
      return;
    case "rowPrev":
      registry.move("up");
      return;
    case "rowNext":
      registry.move("down");
      return;
    case "ok": {
      const id = registry.focused;
      if (id) registry.entries.get(id)?.onSelect?.();
      return;
    }
    case "back":
      registry.back(h.onBack);
      return;
    case "home": {
      const first = registry.ordered()[0];
      registry.focus(first ? first[0] : null);
      h.onHome();
      return;
    }
    default:
      h.onAction?.(action);
  }
}

/** The window event that carries remote buttons the daemon forwards (and setup/gate.ts listens to). */
export const ACTION_EVENT = "tvl-action";

function listen<K extends keyof WindowEventMap>(
  type: K | string,
  handler: (event: WindowEventMap[K]) => void,
  capture = false,
): () => void {
  const h = handler as EventListener;
  window.addEventListener(type, h, { capture, passive: false });
  return () => window.removeEventListener(type, h, { capture });
}

/**
 * Mouse, air mouse and touch (input rule). No mode toggle: whichever device
 * was used last wins. While a mouse is in use, <html data-pointer="mouse">
 * shows the on-screen Home button (PointerHomeButton).
 */
function setPointer(on: boolean) {
  const root = document.documentElement;
  const value = on ? "mouse" : "none";
  if (root.dataset.pointer !== value) root.dataset.pointer = value;
}

/** Wheel steps closer together than this count as one (a wheel sends bursts). */
const WHEEL_GAP = 250;
/** A touch that moves farther than this many CSS pixels is a swipe. */
const SWIPE_DISTANCE = 60;

function pointerInput(run: (action: Action) => void): (() => void)[] {
  let lastWheel = 0;
  let touchStart: { x: number; y: number } | null = null;
  return [
    listen("pointermove", (e) => {
      if (e.pointerType === "mouse") setPointer(true);
    }),
    // Right-click = Back.
    listen("contextmenu", (e) => {
      e.preventDefault();
      run("back");
    }),
    // The scroll wheel moves between rows.
    listen("wheel", (e) => {
      e.preventDefault();
      if (e.timeStamp - lastWheel < WHEEL_GAP || e.deltaY === 0) return;
      lastWheel = e.timeStamp;
      run(e.deltaY > 0 ? "down" : "up");
    }),
    // Touch: tap is a click (handled by the element); a swipe moves focus.
    listen("pointerdown", (e) => {
      touchStart = e.pointerType === "touch" ? { x: e.clientX, y: e.clientY } : null;
    }),
    listen("pointerup", (e) => {
      if (!touchStart || e.pointerType !== "touch") return;
      const dx = e.clientX - touchStart.x;
      const dy = e.clientY - touchStart.y;
      touchStart = null;
      if (Math.max(Math.abs(dx), Math.abs(dy)) < SWIPE_DISTANCE) return;
      if (Math.abs(dy) > Math.abs(dx)) run(dy < 0 ? "down" : "up");
      else run(dx < 0 ? "right" : "left");
    }),
  ];
}

/**
 * The on-screen Home button for mouse users. Drawn by the core on every screen;
 * core.css shows it only while <html data-pointer="mouse">.
 */
export function PointerHomeButton() {
  return (
    <button type="button" className="core-pointer-home" onClick={() => dispatchAction("home")}>
      Home
    </button>
  );
}

/** For the daemon's `input` messages: the same path as a key press. */
export function dispatchAction(action: Action): void {
  window.dispatchEvent(new CustomEvent(ACTION_EVENT, { detail: action }));
}

export interface Focusable {
  ref: (el: HTMLElement | null) => void;
  focused: boolean;
  /** Spread on the element: keeps it out of the Tab order, marks it for core.css. */
  props: {
    "data-focusable": true;
    "data-focused": boolean;
    tabIndex: -1;
    onClick: () => void;
    onMouseEnter: () => void;
  };
}

/**
 * Marks an element as focusable. `autoFocus` focuses it when nothing is.
 * Mouse: hovering focuses, clicking selects.
 */
export function useFocusable(id: string, onSelect?: () => void, autoFocus = false): Focusable {
  const api = useContext(FocusContext);
  if (!api) throw new Error("useFocusable needs a FocusProvider");
  const { registry } = api;
  const focusedId = useSyncExternalStore(registry.subscribe, registry.getFocused, registry.getFocused);
  const select = useRef(onSelect);
  useLayoutEffect(() => {
    select.current = onSelect;
  });

  const ref = useCallback(
    (el: HTMLElement | null) => {
      if (el) {
        registry.entries.set(id, { el, onSelect: () => select.current?.() });
        if (autoFocus && registry.focused === null) registry.focus(id);
        else registry.ensureSoon();
      } else {
        registry.entries.delete(id);
        if (registry.focused === id) registry.ensureSoon();
      }
    },
    [registry, id, autoFocus],
  );

  const focused = focusedId === id;
  return {
    ref,
    focused,
    props: {
      "data-focusable": true,
      "data-focused": focused,
      tabIndex: -1,
      onClick: () => {
        registry.focus(id);
        select.current?.();
      },
      onMouseEnter: () => registry.focus(id),
    },
  };
}

let backOrder = 0;

/**
 * Lets a sub-screen (a list inside a settings section, a picker) take Back
 * while `active`: Back runs `handler` instead of leaving the screen. The most
 * deeply nested handler goes first (order of first render, which React does
 * parent before child). Home is never affected: it always goes home.
 * Keep a visible Back button as well, for mouse users.
 */
export function useBackHandler(handler: () => void, active = true): void {
  const api = useContext(FocusContext);
  if (!api) throw new Error("useBackHandler needs a FocusProvider");
  const { registry } = api;
  const [order] = useState(() => ++backOrder);
  const latest = useRef(handler);
  useLayoutEffect(() => {
    latest.current = handler;
  });
  useEffect(() => {
    if (!active) return;
    registry.backHandlers.set(order, () => latest.current());
    return () => {
      registry.backHandlers.delete(order);
    };
  }, [registry, order, active]);
}
