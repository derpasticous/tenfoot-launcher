// The starter apps offered in step 5. Saved with the existing saveApp
// message; the daemon fetches each icon itself (feature A order: the website
// icons, or the .exe icon for programs), so no icon is set here. Browser,
// window mode and the YouTube H.264 method are left to the defaults the
// Phase 0 trials choose (docs/contracts.md §5).

import type { AppEntry } from "../core/protocol";
import type { JellyfinServer } from "./protocol";

/** A program the system check installs (its path becomes launch.command). */
export type ProgramComponent = "vacuumTube" | "backWhenTv";

export interface Starter {
  id: string;
  name: string;
  /** One short line for the carer. */
  about: string;
  /** Needs a sign-in to be useful (step 6). */
  signIn: boolean;
  /**
   * website: `url`. program: the installed `program` (blocks until it is there,
   * unless `fallbackUrl` is chosen). jellyfin: the server is picked in step 6.
   */
  kind: "website" | "program" | "jellyfin";
  url?: string;
  program?: ProgramComponent;
  /** Arguments for the program. */
  args?: string[];
  /** The website to use when the program is missing or will not install. */
  fallbackUrl?: string;
  /** A component the website needs to be useful (a warning, not a block). */
  helper?: "stremioService";
  /** Only one of a group can be chosen (the two YouTube options). */
  group?: "youtube";
  /** Not known to work with the remote yet: listed last, "May need a mouse". */
  trial?: boolean;
}

export const STARTERS: Starter[] = [
  {
    id: "stremio",
    name: "Stremio",
    about: "Films and series. Needs Stremio Service.",
    signIn: true,
    kind: "website",
    helper: "stremioService",
    url: "https://web.stremio.com",
  },
  {
    id: "roku-channel",
    name: "The Roku Channel",
    about: "Free films and live channels.",
    signIn: true,
    kind: "website",
    url: "https://therokuchannel.roku.com",
  },
  {
    // VacuumTube (github.com/shy1132/VacuumTube): YouTube's TV interface as a program.
    // Its own --fullscreen (owner's decision); fullscreen "auto" still lets the
    // daemon check it and bring it to the front.
    id: "youtube-tv-app",
    name: "YouTube for TV",
    about: "YouTube made for the remote, without ads.",
    signIn: true,
    kind: "program",
    program: "vacuumTube",
    args: ["--fullscreen"],
    group: "youtube",
  },
  {
    id: "youtube",
    name: "YouTube in the browser",
    about: "The YouTube website. Use this if YouTube for TV does not work.",
    signIn: true,
    kind: "website",
    group: "youtube",
    url: "https://www.youtube.com",
  },
  {
    // BackWhenTV (github.com/michaelrobgrove/backwhentv): starts fullscreen by itself.
    // Its web player also works with the remote (arrows change channel).
    id: "backwhen-tv",
    name: "BackWhenTV",
    about: "Free classic TV channels, like cable in the nineties.",
    signIn: false,
    kind: "program",
    program: "backWhenTv",
    args: [],
    fallbackUrl: "https://www.backwhentv.com/tv/",
  },
  {
    id: "jellyfin",
    name: "Jellyfin",
    about: "Your own films and series, from a Jellyfin server at home.",
    signIn: true,
    kind: "jellyfin",
  },
  {
    id: "local-now",
    name: "Local Now",
    about: "Free news, weather and classic TV channels (US only).",
    signIn: false,
    kind: "website",
    url: "https://localnow.com",
    trial: true,
  },
];

const base = (s: Starter) => ({
  schema: 1,
  id: s.id,
  name: s.name,
  tile: { background: { mode: "auto" as const }, size: "normal" as const },
  fullscreen: "auto" as const,
});

const website = (s: Starter, url: string): AppEntry => ({
  ...base(s),
  launch: { kind: "website", url, browser: "auto", profile: "separate" },
});

/**
 * The tile for a starter, or null while it cannot be made yet (a program that
 * is not installed, a Jellyfin server not chosen).
 */
export function starterApp(
  s: Starter,
  opts: { programPath?: string; useFallback?: boolean; jellyfin?: JellyfinServer | null } = {},
): AppEntry | null {
  switch (s.kind) {
    case "website":
      return s.url ? website(s, s.url) : null;
    case "program":
      if (opts.programPath) {
        return { ...base(s), launch: { kind: "program", command: opts.programPath, args: s.args ?? [] } };
      }
      return opts.useFallback && s.fallbackUrl ? website(s, s.fallbackUrl) : null;
    case "jellyfin":
      return opts.jellyfin ? website(s, `${opts.jellyfin.address}/web/`) : null;
  }
}

export function findStarter(appId: string): Starter | undefined {
  return STARTERS.find((s) => s.id === appId);
}

export function starterName(appId: string): string {
  return findStarter(appId)?.name ?? appId;
}

/**
 * A typed Jellyfin address made complete: http:// when no scheme is given,
 * Jellyfin's usual port 8096 when no port is given, no trailing slash.
 */
export function normaliseJellyfinAddress(typed: string): string {
  let a = typed.trim().replace(/\/+$/, "").replace(/\/web$/i, "");
  if (!/^https?:\/\//i.test(a)) a = `http://${a}`;
  const url = new URL(a);
  if (!url.port && url.protocol === "http:") url.port = "8096";
  return `${url.protocol}//${url.host}${url.pathname === "/" ? "" : url.pathname}`;
}
