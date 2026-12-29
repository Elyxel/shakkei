"use strict";

const COLOR = /^#[0-9a-f]{6}([0-9a-f]{2})?$/i;

/**
 * When to look, in milliseconds. Focus can return from a wallpaper picker before
 * the new colours are written, so there are two more looks after the first.
 */
const LOOKS = [100, 1000, 4000];

let timers = [];

function stop() {
  timers.forEach(clearTimeout);
  timers = [];
}

function plan() {
  stop();
  timers = LOOKS.map((delay) => setTimeout(look, delay));
}

/**
 * Starts `shakkei` for a moment, takes the colours and repaints only if they changed.
 * Says whether the program answered.
 */
async function look() {
  try {
    const { colors } = await browser.runtime.sendNativeMessage("shakkei", {});
    // Plain colours only. A theme could also carry addresses of images.
    const clean = Object.fromEntries(
      Object.entries(colors).filter(([, value]) => typeof value === "string" && COLOR.test(value)),
    );
    if (Object.keys(clean).length === 0) {
      throw new Error("no colours in the answer");
    }
    const current = (await browser.theme.getCurrent()).colors ?? {};
    if (!same(clean, current)) {
      await browser.theme.update({ colors: clean, properties: { color_scheme: "dark" } });
    }
    return true;
  } catch (error) {
    console.warn("Shakkei:", error.message);
    return false;
  }
}

/** Firefox fills the names that a theme leaves out with null. */
function same(colors, current) {
  const names = Object.keys(current).filter((name) => current[name] !== null);
  return (
    names.length === Object.keys(colors).length &&
    names.every((name) => current[name] === colors[name])
  );
}

// Without the program the add-on can do nothing, so say how to get it, once.
browser.runtime.onInstalled.addListener(async ({ reason }) => {
  if (reason === "install" && !(await look())) {
    await browser.tabs.create({ url: "setup.html" });
  }
});
browser.runtime.onStartup.addListener(plan);
browser.tabs.onActivated.addListener(plan);
browser.windows.onFocusChanged.addListener((window) =>
  window === browser.windows.WINDOW_ID_NONE ? stop() : plan(),
);
plan();
