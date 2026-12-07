// A pretend daemon for the browser preview and the picture check. Progress
// is kept in localStorage so "restart halfway" can be tried in a browser.
// Nothing here installs or starts anything.

import type { SetupApi, SetupKind, RequestOf } from "./api";
import type { ComponentStatus, Country, InstallChoice, Place, SetupEvent, SetupResults } from "../core/protocol";

const PROGRESS_KEY = "tenfoot-setup-progress";
/** Short pauses so the preview shows the waiting states. */
const STEP_MS = 700;

const wait = (ms: number) => new Promise((ok) => window.setTimeout(ok, ms));

const COUNTRIES: Country[] = [
  { code: "US", name: "United States" },
  { code: "GB", name: "United Kingdom" },
  { code: "CA", name: "Canada" },
  { code: "IE", name: "Ireland" },
  { code: "AU", name: "Australia" },
];

const PLACES: Record<string, [string, string, number, number][]> = {
  US: [
    ["Chicago", "Illinois", 41.88, -87.63],
    ["Columbus", "Ohio", 39.96, -83.0],
    ["Denver", "Colorado", 39.74, -104.99],
    ["Houston", "Texas", 29.76, -95.37],
    ["Los Angeles", "California", 34.05, -118.24],
    ["Miami", "Florida", 25.77, -80.19],
    ["New York", "New York", 40.71, -74.01],
    ["Phoenix", "Arizona", 33.45, -112.07],
    ["Portland", "Oregon", 45.52, -122.68],
    ["Seattle", "Washington", 47.61, -122.33],
  ],
  GB: [
    ["Birmingham", "England", 52.48, -1.9],
    ["Cardiff", "Wales", 51.48, -3.18],
    ["Edinburgh", "Scotland", 55.95, -3.19],
    ["Leeds", "England", 53.8, -1.55],
    ["London", "England", 51.51, -0.13],
    ["Manchester", "England", 53.48, -2.24],
  ],
  CA: [
    ["Calgary", "Alberta", 51.05, -114.07],
    ["Montreal", "Quebec", 45.5, -73.57],
    ["Toronto", "Ontario", 43.65, -79.38],
    ["Vancouver", "British Columbia", 49.28, -123.12],
  ],
  IE: [
    ["Cork", "Munster", 51.9, -8.47],
    ["Dublin", "Leinster", 53.35, -6.26],
    ["Galway", "Connacht", 53.27, -9.05],
  ],
  AU: [
    ["Adelaide", "South Australia", -34.93, 138.6],
    ["Brisbane", "Queensland", -27.47, 153.03],
    ["Melbourne", "Victoria", -37.81, 144.96],
    ["Perth", "Western Australia", -31.95, 115.86],
    ["Sydney", "New South Wales", -33.87, 151.21],
  ],
};

export function createMockSetupApi(): SetupApi {
  const query = new URLSearchParams(location.search);
  if (query.get("setupReset") === "1") localStorage.removeItem(PROGRESS_KEY);
  // ?setupMissing=1 pretends Stremio Service, mpv and the driver are missing.
  const missing = query.get("setupMissing") === "1";
  const installed = new Set<InstallChoice>();
  const listeners = new Set<(e: SetupEvent) => void>();
  const emit = (e: SetupEvent) => {
    for (const l of listeners) l(e);
  };

  const components = (): ComponentStatus[] => [
    { id: "webview2", present: true, detail: "WebView2 131.0", installers: ["webview2"] },
    { id: "browser", present: true, detail: "Microsoft Edge", installers: ["brave", "chrome"] },
    {
      id: "stremioService",
      present: !missing || installed.has("stremioService"),
      installers: ["stremioService"],
    },
    { id: "mpv", present: !missing || installed.has("mpv"), installers: ["mpv"] },
    {
      id: "vacuumTube",
      present: installed.has("vacuumTube"),
      path: installed.has("vacuumTube") ? "C:/Users/tv/AppData/Local/Programs/VacuumTube/VacuumTube.exe" : undefined,
      downloadMb: 241,
      installers: ["vacuumTube"],
    },
    {
      id: "backWhenTv",
      present: installed.has("backWhenTv"),
      path: installed.has("backWhenTv") ? "C:/Users/tv/AppData/Local/Programs/backwhentv-windows/BackWhenTV.exe" : undefined,
      downloadMb: 74,
      installers: ["backWhenTv"],
    },
    {
      id: "graphicsDriver",
      present: !missing,
      detail: missing ? "Microsoft Basic Display Adapter" : "AMD Radeon HD 8330E",
      installers: [],
    },
  ];

  const handlers: { [K in SetupKind]: (r: RequestOf<K>) => Promise<SetupResults[K]> | SetupResults[K] } = {
    loadProgress: () => {
      const text = localStorage.getItem(PROGRESS_KEY);
      return text ? (JSON.parse(text) as unknown) : null;
    },
    saveProgress: (r) => {
      localStorage.setItem(PROGRESS_KEY, JSON.stringify(r.progress));
      return null;
    },
    setAdminCode: () => null,
    systemCheck: async () => {
      await wait(STEP_MS);
      return components();
    },
    install: async (r) => {
      const stages = ["downloading", "checking", "installing"] as const;
      await stages.reduce<Promise<void>>(
        (chain, stage) =>
          chain.then(() => {
            emit({ kind: "installProgress", installer: r.installer, stage, message: "" });
            return wait(STEP_MS).then(() => undefined);
          }),
        Promise.resolve(),
      );
      installed.add(r.installer);
      emit({ kind: "installProgress", installer: r.installer, stage: "done", message: "" });
      return { ok: true, message: "Installed." };
    },
    openDriverHelp: () => null,
    inputDevices: () => [
      { id: "keyboard", kind: "remote", name: "Remote or keyboard" },
      { id: "mouse", kind: "mouse", name: "Mouse" },
    ],
    inputTest: () => null,
    saveInputMap: () => null,
    weatherCountries: () => COUNTRIES,
    weatherPlaces: (r): Place[] =>
      (PLACES[r.country] ?? []).map(([name, region, latitude, longitude]) => ({
        name,
        region,
        country: r.country,
        latitude,
        longitude,
      })),
    setWeatherPlace: () => null,
    setLook: () => null,
    tvAccount: () => ({ exists: false }),
    jellyfinDiscover: async () => {
      await wait(STEP_MS * 2);
      return [{ name: "Living room server", address: "http://192.168.1.20:8096" }];
    },
    jellyfinCheck: async (r) => {
      await wait(STEP_MS);
      return /^https?:\/\/[\w.-]+(:\d+)?$/.test(r.address)
        ? { ok: true as const, server: { name: "Jellyfin", address: r.address } }
        : { ok: false as const, message: "No Jellyfin server answered at that address." };
    },
    selfTest: async (r) => {
      await wait(STEP_MS * 2);
      return { appId: r.appId, ok: true, message: "Opened and came back." };
    },
  };

  return {
    async call(request) {
      const handler = handlers[request.kind] as (r: typeof request) => unknown;
      return (await handler(request)) as never;
    },
    onEvent(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    saveApp() {},
    async openApp() {
      await wait(STEP_MS * 2);
      return { ok: true };
    },
    async autolaunch(action) {
      await wait(STEP_MS / 2);
      return { enabled: action === "enable", method: action === "enable" ? "scheduledTask" : "none", autoSignIn: false };
    },
  };
}
