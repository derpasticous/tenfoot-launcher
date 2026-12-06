// The starter apps offered in step 5. Saved with the existing saveApp
// message; the daemon fetches each icon itself (feature A order: the website
// icons, or the .exe icon for programs), so no icon is set here. Browser,
// window mode and the YouTube H.264 method are left to the defaults the
// Phase 0 trials choose (docs/contracts.md §5).

import type { AppEntry } from "../core/protocol";

export interface Starter {
  id: string;
  name: string;
  /** One short line for the carer. */
  about: string;
  /** Needs a sign-in to be useful (step 6). */
  signIn: boolean;
  /** A system-check component this app needs. */
  needs?: "stremioService" | "vacuumTube";
  /** Only one of a group can be chosen (the two YouTube options). */
  group?: "youtube";
  /** Websites only; programs take the path the system check found. */
  url?: string;
}

export const STARTERS: Starter[] = [
  {
    id: "stremio",
    name: "Stremio",
    about: "Films and series. Needs Stremio Service.",
    signIn: true,
    needs: "stremioService",
    url: "https://web.stremio.com",
  },
  {
    id: "roku-channel",
    name: "The Roku Channel",
    about: "Free films and live channels.",
    signIn: true,
    url: "https://therokuchannel.roku.com",
  },
  {
    // VacuumTube (github.com/shy1132/VacuumTube): YouTube's TV interface as a program.
    id: "youtube-tv-app",
    name: "YouTube for TV",
    about: "YouTube made for the remote, without ads.",
    signIn: true,
    needs: "vacuumTube",
    group: "youtube",
  },
  {
    id: "youtube",
    name: "YouTube in the browser",
    about: "The YouTube website. Use this if YouTube for TV does not work.",
    signIn: true,
    group: "youtube",
    url: "https://www.youtube.com",
  },
];

/** The tile for a starter. `programPath` is VacuumTube.exe as the system check found it. */
export function starterApp(s: Starter, programPath?: string): AppEntry | null {
  const base = {
    schema: 1,
    id: s.id,
    name: s.name,
    tile: { background: { mode: "auto" as const }, size: "normal" as const },
    fullscreen: "auto" as const,
  };
  if (s.url) return { ...base, launch: { kind: "website", url: s.url, browser: "auto", profile: "separate" } };
  // VacuumTube's own --fullscreen (owner's decision); fullscreen "auto" still
  // lets the daemon check it and bring it to the front.
  if (programPath) return { ...base, launch: { kind: "program", command: programPath, args: ["--fullscreen"] } };
  return null;
}

export function starterName(appId: string): string {
  return STARTERS.find((s) => s.id === appId)?.name ?? appId;
}
