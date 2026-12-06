// Every installed shell. Adding a shell means adding a folder and one line here
// (the lead does that; shell agents only edit their own folder).

import bigClear from "./big-clear";
import livingRoom from "./living-room";
import type { ShellManifest } from "./types";

export const shells: ShellManifest[] = [livingRoom, bigClear];

export const defaultShell = livingRoom;

export function findShell(id: string | null | undefined): ShellManifest {
  return shells.find((s) => s.id === id) ?? defaultShell;
}
