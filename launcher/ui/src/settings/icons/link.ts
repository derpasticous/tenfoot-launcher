// The settings screen's icon messages (feature A). The UI only asks; the
// daemon reads disks, downloads and writes app files (CLAUDE.md rule 1).
//
// PROPOSED PROTOCOL ADDITION (docs/contracts.md §4 is frozen; the lead adds it):
//   UI -> daemon   { type: "icons", ...IconsRequest }
//   daemon -> UI   { type: "icons", reply: IconsReply }
// Rust mirror and handler: crates/core/src/icons/requests.rs. Until the lead
// adds the message to core/protocol.ts, this file talks to the daemon link with
// a cast, and the browser preview uses the mock below.

import { link } from "../../core/link";
import type { DaemonMessage, IconSource, UiMessage } from "../../core/protocol";
import { bundledUrl } from "./bundled";
import { readToken } from "./contrast";

export type IconPick =
  | { from: "bundled"; name: string }
  /** A picture file (PNG, JPG, SVG, ICO) from a folder or USB stick. */
  | { from: "file"; path: string }
  /** A program (.exe) or shortcut whose own picture is used. */
  | { from: "program"; path: string };

export interface Crop {
  mode: "fit" | "fill";
  /** 1 to 4. */
  zoom: number;
  /** The point of the picture kept in the middle, 0 to 1. */
  centerX: number;
  centerY: number;
}

export const DEFAULT_CROP: Crop = { mode: "fit", zoom: 1, centerX: 0.5, centerY: 0.5 };

export type TileBackground = { mode: "auto" } | { mode: "color"; color: string };
export type BrowseWant = "picture" | "program";

export type IconsRequest =
  | { action: "describe"; appId: string }
  | { action: "browse"; path?: string; want: BrowseWant }
  | { action: "preview"; appId: string; pick: IconPick; crop: Crop }
  | { action: "set"; appId: string; pick: IconPick; crop: Crop }
  | { action: "reset"; appId: string }
  | { action: "refresh"; appId?: string }
  | { action: "background"; appId: string; background: TileBackground };

export interface Colors {
  background: string;
  foreground: string;
}

export type EntryKind = "drive" | "usb" | "folder" | "picture" | "program";

export interface FolderEntry {
  name: string;
  path: string;
  kind: EntryKind;
}

export type IconsReply =
  | { kind: "tile"; appId: string; source: IconSource; background: TileBackground; autoColors: Colors }
  /** `parent` null: this is the list of places; "" means "back to the list of places". */
  | { kind: "folder"; path: string | null; parent: string | null; entries: FolderEntry[]; more: boolean }
  | { kind: "preview"; appId: string; image: string; colors: Colors }
  | { kind: "done"; appId: string | null; message: string }
  | { kind: "failed"; appId: string | null; message: string };

export interface IconsLink {
  send(request: IconsRequest): void;
  onReply(listener: (reply: IconsReply) => void): () => void;
}

/** Talks to the daemon over the UI link. */
export function createDaemonIconsLink(): IconsLink {
  return {
    send(request) {
      link().send({ type: "icons", ...request } as unknown as UiMessage);
    },
    onReply(listener) {
      return link().onMessage((m: DaemonMessage) => {
        const message = m as unknown as { type: string; reply?: IconsReply };
        if (message.type === "icons" && message.reply) listener(message.reply);
      });
    },
  };
}

/** What the mock was asked, for the picture check and tests. */
export const mockSent: IconsRequest[] = [];

/**
 * Answers like the daemon, from made-up folders, for the browser preview
 * (`npm run dev:ui`, `npm run shots`). Pictures shown are the bundled ones.
 */
export function createMockIconsLink(): IconsLink {
  const listeners = new Set<(r: IconsReply) => void>();
  const backgrounds = new Map<string, TileBackground>();
  const custom = new Set<string>();
  const reply = (r: IconsReply) => queueMicrotask(() => listeners.forEach((l) => l(r)));
  const autoColors = (): Colors => ({
    background: readToken(["--sample-tile-2", "--color-surface-strong"]) ?? "",
    foreground: readToken(["--color-text"]) ?? "",
  });
  const usb = "E:\\";
  const holiday = "E:\\Holiday";
  const folders: Record<string, FolderEntry[]> = {
    [usb]: [
      { name: "Holiday", path: holiday, kind: "folder" },
      { name: "garden.jpg", path: "E:\\garden.jpg", kind: "picture" },
      { name: "grandchildren.png", path: "E:\\grandchildren.png", kind: "picture" },
    ],
    [holiday]: [{ name: "beach.jpg", path: "E:\\Holiday\\beach.jpg", kind: "picture" }],
    "C:\\Program Files": [
      { name: "Solitaire", path: "C:\\Program Files\\Solitaire", kind: "folder" },
      { name: "chess.exe", path: "C:\\Program Files\\chess.exe", kind: "program" },
    ],
  };
  return {
    send(request) {
      mockSent.push(request);
      switch (request.action) {
        case "describe":
          reply({
            kind: "tile",
            appId: request.appId,
            source: custom.has(request.appId) ? "custom" : "monogram",
            background: backgrounds.get(request.appId) ?? { mode: "auto" },
            autoColors: autoColors(),
          });
          return;
        case "browse": {
          if (!request.path) {
            reply({
              kind: "folder",
              path: null,
              parent: null,
              more: false,
              entries: [
                { name: "This computer (C:)", path: request.want === "program" ? "C:\\Program Files" : "C:\\", kind: "drive" },
                { name: "USB stick (E:)", path: usb, kind: "usb" },
              ],
            });
            return;
          }
          const entries = folders[request.path] ?? [];
          const parent = request.path === holiday ? usb : "";
          reply({ kind: "folder", path: request.path, parent, more: false, entries });
          return;
        }
        case "preview": {
          const name = request.pick.from === "bundled" ? request.pick.name : request.pick.from === "file" ? "photos" : "game";
          reply({ kind: "preview", appId: request.appId, image: bundledUrl(name) ?? "", colors: autoColors() });
          return;
        }
        case "set":
          custom.add(request.appId);
          reply({ kind: "done", appId: request.appId, message: "The new picture is saved." });
          return;
        case "reset":
          custom.delete(request.appId);
          reply({ kind: "done", appId: request.appId, message: "The tile uses its automatic picture again." });
          return;
        case "refresh":
          reply({ kind: "done", appId: request.appId ?? null, message: "The automatic pictures are up to date." });
          return;
        case "background":
          backgrounds.set(request.appId, request.background);
          reply({ kind: "done", appId: request.appId, message: "The tile colour is saved." });
          return;
      }
    },
    onReply(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
}

let current: IconsLink | null = null;

/** The daemon link in the app; the mock in a plain browser (where core/link is the mock too). */
export function iconsLink(): IconsLink {
  if (!current) {
    link();
    current = window.tvlTest ? createMockIconsLink() : createDaemonIconsLink();
  }
  return current;
}

export function setIconsLink(next: IconsLink): void {
  current = next;
}
