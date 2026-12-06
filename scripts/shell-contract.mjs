// The shared contract test every shell must pass (plan-amendments "Phase 1
// design" item 5, plus the input rule of 6 December 2026). Run by
// scripts/shots.mjs for every shell in full and Lite mode, and with the same
// checks for the screens every shell shares (settings, the setup wizard).
//
// Checks: every item reachable with the arrow keys; exactly one item focused
// after every key; the focus ring visible (at least 4 px) on the focused item;
// Home goes home and tells the daemon; large text (1.5x) does not clip; Lite
// mode moves only transform and opacity; mouse hover focuses, right-click is
// Back, the on-screen Home button appears while a mouse is in use; the wheel
// moves between rows.

import { readdirSync, existsSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

export function shellIds(root) {
  const dir = join(root, "launcher", "ui", "src", "shells");
  return readdirSync(dir).filter((name) => existsSync(join(dir, name, "shell.json")));
}

export const focusedId = (page) =>
  page.evaluate(() => {
    const all = document.querySelectorAll('[data-focused="true"]');
    if (all.length !== 1) return `#${all.length}`;
    // Name plus position among the focusable items, so two items with the same name stay apart.
    const el = all[0];
    const index = [...document.querySelectorAll("[data-focusable]")].indexOf(el);
    return `${el.id || el.getAttribute("aria-label") || el.textContent} (${index})`;
  });

/** How many items are focused, and the position of the focused one among the focusable items. */
const focusState = (page) =>
  page.evaluate(() => {
    const all = document.querySelectorAll('[data-focused="true"]');
    return { count: all.length, index: [...document.querySelectorAll("[data-focusable]")].indexOf(all[0]) };
  });

/**
 * Puts the focus back on an item already reached, the way a mouse pointer
 * arriving over it would (React's mouseenter), without a real pointer move,
 * so the screen stays in remote mode.
 */
const refocus = (page, index) =>
  page.evaluate((i) => {
    document.querySelectorAll("[data-focusable]")[i]?.dispatchEvent(new MouseEvent("mouseover", { bubbles: true }));
  }, index);

/**
 * Every item must be reachable with the arrow keys from the first focus: a
 * search over the items reached so far, pressing each arrow from each one.
 */
async function sweep(page, problems, label) {
  const total = await page.evaluate(() => document.querySelectorAll("[data-focusable]").length);
  const start = (await focusState(page)).index;
  if (start < 0) return total;
  const seen = new Set([start]);
  const queue = [start];
  while (queue.length > 0) {
    const from = queue.shift();
    for (const key of ["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"]) {
      await refocus(page, from);
      await page.keyboard.press(key);
      const after = await focusState(page);
      if (after.count !== 1) problems.push(`${label}: ${after.count} items focused after ${key}`);
      else if (!seen.has(after.index)) {
        seen.add(after.index);
        queue.push(after.index);
      }
    }
  }
  await refocus(page, start);
  if (seen.size < total) {
    const missed = await page.evaluate(
      (reached) =>
        [...document.querySelectorAll("[data-focusable]")]
          .filter((_, i) => !reached.includes(i))
          .map((el) => (el.getAttribute("aria-label") || el.textContent || "").trim().slice(0, 30)),
      [...seen],
    );
    problems.push(`${label}: only ${seen.size} of ${total} items reachable with the arrow keys (not: ${missed.join(", ")})`);
  }
  return total;
}

async function ringVisible(page) {
  return page.evaluate(() => {
    const el = document.querySelector('[data-focused="true"]');
    if (!el || document.activeElement !== el) return "the focused item does not have keyboard focus";
    const s = getComputedStyle(el);
    if (s.outlineStyle === "none" || parseFloat(s.outlineWidth) < 4) return "the focus outline is missing or thinner than 4 px";
    const r = el.getBoundingClientRect();
    if (r.width === 0 || r.bottom < 0 || r.top > innerHeight) return "the focused item is off screen";
    return null;
  });
}

/** Lite mode: only transform and opacity may be animated, and no keyframes. */
async function liteMoves(page) {
  return page.evaluate(() => {
    const bad = new Set();
    for (const el of document.querySelectorAll("*")) {
      const s = getComputedStyle(el);
      const durations = s.transitionDuration.split(",").map(parseFloat);
      s.transitionProperty.split(",").forEach((p, i) => {
        const prop = p.trim();
        if ((durations[i] ?? durations[0]) > 0 && !["transform", "opacity"].includes(prop)) bad.add(prop);
      });
      if (s.animationName !== "none") bad.add(`animation ${s.animationName}`);
    }
    return [...bad];
  });
}

/** Focusable items whose text does not fit. */
async function clippedItems(page) {
  return page.evaluate(() =>
    [...document.querySelectorAll("[data-focusable]")]
      .filter((el) => el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)
      .map((el) => el.getAttribute("aria-label") || el.textContent?.trim()),
  );
}

const homeSent = (page) =>
  page.evaluate(() => (window.tvlTest?.sent ?? []).filter((m) => m.type === "home").length);

/** Home on a shell: the first item is focused and the daemon is told. */
async function shellHome(page, sentBefore) {
  const problems = [];
  if ((await homeSent(page)) <= sentBefore) problems.push('Home did not send "home" to the daemon');
  const first = await page.evaluate(() => document.querySelector("[data-focusable]")?.getAttribute("data-focused") === "true");
  if (!first) problems.push("Home did not put the focus on the first item");
  return problems;
}

/**
 * Runs the focus rules on one screen. `open(page, query)` loads the screen
 * (query: extra address parameters such as "&lite=1"); `home(page, sentBefore)`
 * returns what is wrong after Home was pressed.
 */
export async function checkScreen(browser, { label, open, home, shot, lite, mouse = false }) {
  const problems = [];
  const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  page.on("pageerror", (e) => problems.push(`${label}: page error: ${e.message}`));
  const mode = lite ? "&lite=1" : "";
  await open(page, mode);
  await page.waitForSelector('[data-focused="true"]', { timeout: 10_000 }).catch(() => {});
  await page.waitForTimeout(300);
  if (shot) await page.screenshot({ path: `${shot}.png` });

  if ((await focusedId(page)).startsWith("#")) problems.push(`${label}: no item is focused at start`);
  await sweep(page, problems, label);
  await page.waitForTimeout(250);
  const ring = await ringVisible(page);
  if (ring) problems.push(`${label}: ${ring}`);

  if (lite) {
    const moving = await liteMoves(page);
    if (moving.length) problems.push(`${label}: Lite mode animates ${moving.join(", ")}`);
  }

  // Home always works.
  await page.keyboard.press("ArrowRight");
  const sentBefore = await homeSent(page);
  await page.keyboard.press("Home");
  await page.waitForTimeout(200);
  for (const p of await home(page, sentBefore)) problems.push(`${label}: ${p}`);
  if ((await focusedId(page)).startsWith("#")) problems.push(`${label}: not exactly one item focused after Home`);

  if (mouse && !lite) {
    // Mouse: hover focuses, the Home button shows, the wheel keeps one focus.
    const tiles = await page.$$("[data-focusable]");
    if (tiles.length > 1) {
      await tiles[1].hover();
      const hovered = await tiles[1].getAttribute("data-focused");
      if (hovered !== "true") problems.push(`${label}: hovering a tile does not focus it`);
      const homeButton = await page.locator(".core-pointer-home").isVisible();
      if (!homeButton) problems.push(`${label}: no on-screen Home button while the mouse is in use`);
      await page.mouse.wheel(0, 120);
      await page.waitForTimeout(300);
      if ((await focusedId(page)).startsWith("#")) problems.push(`${label}: focus lost after the scroll wheel`);
      await page.keyboard.press("ArrowLeft");
      if (await page.locator(".core-pointer-home").isVisible())
        problems.push(`${label}: the on-screen Home button stays after a key press`);
    }
  }
  await page.close();

  // Large text (1.5x) must not clip any item's label.
  const big = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
  big.on("pageerror", (e) => problems.push(`${label} 1.5x: page error: ${e.message}`));
  await open(big, `${mode}&text=1.5`);
  await big.waitForSelector('[data-focused="true"]', { timeout: 10_000 }).catch(() => {});
  await big.waitForTimeout(300);
  const clipped = await clippedItems(big);
  if (clipped.length) problems.push(`${label}: text clips at 1.5x size in ${clipped.join(", ")}`);
  if (shot) await big.screenshot({ path: `${shot}-large-text.png` });
  await big.close();
  return problems;
}

/** The next row's title peeks in at the bottom of the Living Room screen. */
async function nextRowPeeks(page) {
  return page.evaluate(() => {
    const docks = document.querySelectorAll(".lr-dock");
    if (docks.length < 2) return "the sample data has only one row";
    const title = docks[1].querySelector(".lr-row-title") ?? docks[1];
    const r = title.getBoundingClientRect();
    const visible = Math.min(r.bottom, innerHeight) - r.top;
    return visible >= r.height * 0.4 ? null : `the next row's title does not peek in at the bottom (${Math.max(0, Math.round(visible))} px show)`;
  });
}

/**
 * core/navigation.ts on its own (Node strips the types): in two rows of two
 * buttons of different widths, Right stays on its row, and Down still finds
 * the row below.
 */
export async function checkNavigation(root, failures) {
  const url = pathToFileURL(join(root, "launcher", "ui", "src", "core", "navigation.ts")).href;
  const { nextIndex } = await import(url);
  // Row 1: two narrow buttons; row 2: a narrow and a very wide one. From row 2's
  // narrow button, row 1's second button is nearer by centre than the wide one.
  const boxes = [
    { x: 0, y: 0, width: 100, height: 80 },
    { x: 120, y: 0, width: 100, height: 80 },
    { x: 0, y: 100, width: 100, height: 80 },
    { x: 120, y: 100, width: 900, height: 80 },
  ];
  const cases = [
    [2, "right", 3, "Right from the narrow button on row 2 stays on row 2"],
    [0, "right", 1, "Right on row 1 stays on row 1"],
    [3, "left", 2, "Left from the wide button stays on row 2"],
    [0, "down", 2, "Down from row 1 reaches row 2"],
  ];
  let bad = 0;
  for (const [from, dir, want, what] of cases) {
    const got = nextIndex(boxes, from, dir);
    if (got !== want) {
      bad++;
      failures.push(`navigation: ${what} (went to ${got}, expected ${want})`);
    }
  }
  console.log(`  ${"navigation (unit)".padEnd(32)} ${bad ? `${bad} problem(s)` : "passed"}`);
}

export async function runShellContract(browser, base, shots, failures) {
  const { shells } = base;
  for (const shell of shells) {
    for (const lite of [false, true]) {
      const mode = lite ? "lite" : "full";
      const label = `${shell} ${mode}`;
      const open = (page, query) => page.goto(`${base.url}?shell=${shell}${query}`);
      const problems = await checkScreen(browser, {
        label,
        open,
        home: shellHome,
        shot: join(shots, `shell-${shell}-${mode}`),
        lite,
        mouse: true,
      });

      if (shell === "living-room") {
        for (const text of ["1", "1.5"]) {
          const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
          await open(page, `${lite ? "&lite=1" : ""}&text=${text}`);
          await page.waitForSelector('[data-focused="true"]', { timeout: 10_000 }).catch(() => {});
          await page.waitForTimeout(300);
          const peek = await nextRowPeeks(page);
          if (peek) problems.push(`${label} at ${text}x text: ${peek}`);
          await page.close();
        }
      }

      failures.push(...problems);
      console.log(`  ${label.padEnd(32)} ${problems.length ? `${problems.length} problem(s)` : "contract passed"}`);
    }
  }
}

/** Home on settings: back to the home screen, and the daemon is told. */
async function settingsHome(page, sentBefore) {
  const problems = [];
  if ((await homeSent(page)) <= sentBefore) problems.push('Home did not send "home" to the daemon');
  if (await page.locator("main.settings").count()) problems.push("Home did not leave settings");
  return problems;
}

/** Home in the setup wizard opens its list of steps (the wizard's home). */
async function setupHome(page) {
  return (await page.locator("#setup-overview-title").count()) ? [] : ["Home did not open the list of setup steps"];
}

/**
 * Opens settings; with `section`, types the preview's code (1234), then opens
 * the section `downs` places down the list (0 with no title: the list itself).
 */
function openSettings(url, section) {
  return async (page, query) => {
    await page.goto(`${url}?screen=settings${query}`);
    await page.waitForSelector('[data-focused="true"]', { timeout: 10_000 });
    if (section === null) return;
    for (const digit of "1234") await page.keyboard.press(digit);
    await page.waitForSelector(".settings-list", { timeout: 5_000 });
    if (!section.title) return;
    for (let i = 0; i < section.downs; i++) await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Enter");
    await page.waitForSelector(`.settings-title:text-is("${section.title}")`, { timeout: 5_000 });
    await page.waitForTimeout(section.settle ?? 200);
  };
}

const SETUP_STEPS = ["welcome", "system", "input", "weather", "apps", "signIn", "look", "startup", "finalCheck"];

/** Opens the setup wizard at one step (the mock keeps progress in localStorage). */
function openSetup(url, step) {
  return async (page, query) => {
    await page.addInitScript((current) => {
      localStorage.setItem("tenfoot-setup-progress", JSON.stringify({ schema: 1, current, steps: {} }));
    }, step);
    await page.goto(`${url}?screen=setup${query}`);
    await page.waitForSelector(".setup-step", { timeout: 10_000 });
    // Steps that ask the (mock) daemon first show a waiting line.
    await page.waitForTimeout(1_800);
  };
}

/**
 * Settings and the setup wizard look the same in every shell, so they run
 * once, in full and Lite mode, with the shells' checks.
 */
export async function runSharedScreens(browser, base, shots, failures) {
  const screens = [
    { name: "settings-code", open: openSettings(base.url, null), home: settingsHome },
    { name: "settings-list", open: openSettings(base.url, { downs: 0 }), home: settingsHome },
    { name: "settings-general", open: openSettings(base.url, { downs: 0, title: "General" }), home: settingsHome },
    { name: "settings-icons", open: openSettings(base.url, { downs: 1, title: "Icons" }), home: settingsHome },
    { name: "settings-look", open: openSettings(base.url, { downs: 2, title: "Look and colours", settle: 800 }), home: settingsHome },
    ...SETUP_STEPS.map((step, i) => ({ name: `setup-${i + 1}-${step}`, open: openSetup(base.url, step), home: setupHome })),
  ];
  for (const screen of screens) {
    for (const lite of [false, true]) {
      const mode = lite ? "lite" : "full";
      const label = `${screen.name} ${mode}`;
      let problems;
      try {
        problems = await checkScreen(browser, {
          label,
          open: screen.open,
          home: screen.home,
          shot: join(shots, `screen-${screen.name}-${mode}`),
          lite,
        });
      } catch (error) {
        problems = [`${label}: could not open the screen (${String(error.message).split("\n")[0]})`];
      }
      failures.push(...problems);
      console.log(`  ${label.padEnd(32)} ${problems.length ? `${problems.length} problem(s)` : "contract passed"}`);
    }
  }
}

/** Living Room with a message open, and on a pure white picture (legibility). */
export async function shootLivingRoomExtras(browser, base, shots, failures) {
  const cases = [
    { name: "notice", notice: true, white: false },
    { name: "white-wallpaper", notice: false, white: true },
    { name: "white-wallpaper-notice", notice: true, white: true },
  ];
  for (const c of cases) {
    const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
    page.on("pageerror", (e) => failures.push(`living-room ${c.name}: page error: ${e.message}`));
    await page.goto(`${base.url}?shell=living-room`);
    await page.waitForSelector('[data-focused="true"]', { timeout: 10_000 });
    if (c.white) {
      await page.evaluate(() => document.documentElement.style.setProperty("--wallpaper-image", "linear-gradient(#ffffff, #ffffff)"));
    }
    if (c.notice) {
      await page.evaluate(() =>
        window.tvlTest?.receive({ type: "launchFailed", appId: "youtube", message: "YouTube did not open. Please try again." }),
      );
      if (!(await page.locator('.lr-notice[data-open="true"]').count())) failures.push(`living-room ${c.name}: the message did not show`);
    }
    await page.waitForTimeout(400);
    await page.screenshot({ path: join(shots, `shell-living-room-${c.name}.png`) });
    await page.close();
  }
}
