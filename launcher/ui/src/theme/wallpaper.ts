// Wallpaper references (docs/contracts.md §2) to something CSS can show.
//
// - `bundled:<id>`: themes/default/wallpapers/<id>.{jpg,png,webp}, bundled by Vite.
// - `pack:<file>` and `user:<file>`: files in the config folder, which only the
//   Tauri side can serve; it registers a resolver with setWallpaperResolver().
//
// A picture that is missing or does not load gives the token gradient
// (--wallpaper-fallback), never a broken screen.

const bundled = import.meta.glob<string>("../../../../themes/default/wallpapers/*.{jpg,png,webp}", {
  eager: true,
  query: "?url",
  import: "default",
});

const byId = new Map<string, string>();
for (const [path, url] of Object.entries(bundled)) {
  const file = path.slice(path.lastIndexOf("/") + 1);
  const id = file.slice(0, file.lastIndexOf("."));
  // jpg, then png, then webp, as the Rust side (theme::wallpaper_file) looks.
  if (!byId.has(id) || file.endsWith(".jpg")) byId.set(id, url);
}

/** The ids of the bundled wallpapers, for pickers. */
export function bundledWallpapers(): string[] {
  return [...byId.keys()].sort();
}

export type WallpaperResolver = (kind: "pack" | "user", file: string) => string | null;

let resolver: WallpaperResolver = () => null;

/** For the Tauri bridge: how to turn `pack:`/`user:` files into URLs. */
export function setWallpaperResolver(next: WallpaperResolver): void {
  resolver = next;
}

/** The same safety rules as Wallpaper::parse_ref in crates/core/src/skin.rs. */
function parseRef(ref: string): { kind: "bundled" | "pack" | "user"; rest: string } | null {
  const at = ref.indexOf(":");
  if (at < 0) return null;
  const kind = ref.slice(0, at);
  const rest = ref.slice(at + 1);
  const safe = rest.length > 0 && rest.length <= 120 && !rest.includes("..") && !rest.startsWith("/") && !/[\\:]/.test(rest);
  if (!safe || (kind !== "bundled" && kind !== "pack" && kind !== "user")) return null;
  return { kind, rest };
}

/** A URL for the reference, or null when there is no such picture here. */
export function wallpaperUrl(ref: string): string | null {
  const parsed = parseRef(ref);
  if (!parsed) return null;
  if (parsed.kind === "bundled") return byId.get(parsed.rest) ?? null;
  return resolver(parsed.kind, parsed.rest);
}

/** A CSS value for --wallpaper-image. */
export function cssImage(url: string | null): string {
  return url ? `url("${url.replace(/["\\\n]/g, encodeURIComponent)}")` : "var(--wallpaper-fallback)";
}

/**
 * Bundled pictures are known to exist. Others are loaded first and used only
 * if they load; `done` gets the CSS value to use.
 */
export function loadWallpaper(ref: string, done: (css: string) => void): () => void {
  // `none`: the shell draws no picture (Big and Clear). Needs the contract
  // change requested in the theme agent's report before Rust accepts it.
  if (ref === "none") {
    done("none");
    return () => {};
  }
  const url = wallpaperUrl(ref);
  const parsed = parseRef(ref);
  if (!url || parsed?.kind === "bundled") {
    done(cssImage(url));
    return () => {};
  }
  let live = true;
  const probe = new Image();
  probe.onload = () => live && done(cssImage(url));
  probe.onerror = () => live && done(cssImage(null));
  probe.src = url;
  return () => {
    live = false;
  };
}
