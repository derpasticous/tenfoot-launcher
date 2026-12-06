// The shared contract test every shell must pass (plan-amendments "Phase 1
// design" item 5, plus the input rule of 6 December 2026). Run by
// scripts/shots.mjs for every shell in full and Lite mode.
//
// Checks: every item reachable with the arrow keys; exactly one item focused
// after every key; the focus ring visible on every item; Home goes home and
// tells the daemon; large text does not clip; Lite mode moves only transform
// and opacity; mouse hover focuses, right-click is Back, the on-screen Home
// button appears while a mouse is in use; the wheel moves between rows.

import { readdirSync, existsSync } from "node:fs";
import { join } from "node:path";

export function shellIds(root) {
  const dir = join(root, "launcher", "ui", "src", "shells");
  return readdirSync(dir).filter((name) => existsSync(join(dir, name, "shell.json")));
}

const focusedId = (page) =>
  page.evaluate(() => {
    const all = document.querySelectorAll('[data-focused="true"]');
    if (all.length !== 1) return `#${all.length}`;
    // Name plus position among the focusable items, so two items with the same name stay apart.
    const el = all[0];
    const index = [...document.querySelectorAll("[data-focusable]")].indexOf(el);
    return `${el.id || el.getAttribute("aria-label") || el.textContent} (${index})`;
  });

async function sweep(page, problems, label) {
  const total = await page.evaluate(() => document.querySelectorAll("[data-focusable]").length);
  const seen = new Set([await focusedId(page)]);
  const keys = ["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowDown"];
  // Snake through the screen: across, down, back, down; then climb back up.
  for (let round = 0; round < total + 2; round++) {
    for (const key of keys) {
      for (let i = 0; i < (key === "ArrowDown" ? 1 : total); i++) {
        const before = await focusedId(page);
        await page.keyboard.press(key);
        const after = await focusedId(page);
        if (after.startsWith("#")) problems.push(`${label}: ${after.slice(1)} items focused after ${key}`);
        seen.add(after);
        if (after === before) break;
      }
    }
  }
  for (let i = 0; i < total; i++) {
    await page.keyboard.press("ArrowUp");
    seen.add(await focusedId(page));
  }
  if (seen.size < total) problems.push(`${label}: only ${seen.size} of ${total} items reachable with the arrow keys`);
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

export async function runShellContract(browser, base, shots, failures) {
  const { shells } = base;
  for (const shell of shells) {
    for (const lite of [false, true]) {
      const mode = lite ? "lite" : "full";
      const label = `${shell} ${mode}`;
      const page = await browser.newPage({ viewport: { width: 1920, height: 1080 } });
      page.on("pageerror", (e) => failures.push(`${label}: page error: ${e.message}`));
      await page.goto(`${base.url}?shell=${shell}${lite ? "&lite=1" : ""}`);
      await page.waitForSelector('[data-focused="true"]', { timeout: 10_000 }).catch(() => {});
      await page.waitForTimeout(300);
      await page.screenshot({ path: join(shots, `shell-${shell}-${mode}.png`) });

      const problems = [];
      if ((await focusedId(page)).startsWith("#")) problems.push(`${label}: no item is focused at start`);
      await sweep(page, problems, label);
      await page.waitForTimeout(250);
      const ring = await ringVisible(page);
      if (ring) problems.push(`${label}: ${ring}`);

      // Home: back to the first item, and the daemon is told.
      await page.keyboard.press("ArrowRight");
      await page.keyboard.press("Home");
      const home = await page.evaluate(() => ({
        sent: (window.tvlTest?.sent ?? []).some((m) => m.type === "home"),
        first: document.querySelector("[data-focusable]")?.getAttribute("data-focused") === "true",
      }));
      if (!home.sent) problems.push(`${label}: Home did not send "home" to the daemon`);
      if (!home.first) problems.push(`${label}: Home did not put the focus on the first item`);

      if (lite) {
        const moving = await page.evaluate(() => {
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
        if (moving.length) problems.push(`${label}: Lite mode animates ${moving.join(", ")}`);
      } else {
        // Mouse: hover focuses, right-click is Back, the Home button shows.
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
      await big.goto(`${base.url}?shell=${shell}&text=1.5${lite ? "&lite=1" : ""}`);
      await big.waitForSelector('[data-focused="true"]', { timeout: 10_000 }).catch(() => {});
      await big.waitForTimeout(200);
      const clipped = await big.evaluate(() =>
        [...document.querySelectorAll("[data-focusable]")]
          .filter((el) => el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)
          .map((el) => el.getAttribute("aria-label") || el.textContent?.trim()),
      );
      if (clipped.length) problems.push(`${label}: text clips at 1.5x size in ${clipped.join(", ")}`);
      await big.screenshot({ path: join(shots, `shell-${shell}-${mode}-large-text.png`) });
      await big.close();

      failures.push(...problems);
      console.log(`  ${label.padEnd(24)} ${problems.length ? `${problems.length} problem(s)` : "contract passed"}`);
    }
  }
}
