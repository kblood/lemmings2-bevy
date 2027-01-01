// Plays the page in a browser without a window and without sound, and fails if something does not work:
//
//   L2_DATA=<folder of the game> node crates/l2-app/web/test.mjs [folder for pictures] [folder of the page]
//
// Needs Playwright with Chromium (PLAYWRIGHT: where the module lies). It checks that the files are fetched,
// that the picture changes, that nothing sounds before the click and something after it, that the program
// follows mouse and keys, and that a saved game is there after the page has been loaded again, and that
// a page without the files takes them from a chosen folder. The pictures are the game's own: do not keep
// them in the repository.

import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdirSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const { chromium, firefox } = createRequire(import.meta.url)(process.env.PLAYWRIGHT ?? "playwright");
const [pictures, page_folder = join(here, "../../../target/web")] = process.argv.slice(2);
if (pictures) mkdirSync(pictures, { recursive: true });

const serve = env => spawn("python3", [join(here, "serve.py"), "0", page_folder], { env, stdio: ["ignore", "pipe", "inherit"] });
const address = async server => String((await once(server.stdout, "data"))[0]).trim();
const server = serve(process.env);
const { L2_DATA, ...without } = process.env;
const bare = serve(without);
// Also when the browser does not start.
process.on("exit", () => { server.kill(); bare.kill(); });
const [url, empty] = await Promise.all([address(server), address(bare)]);
const browser = process.env.BROWSER === "firefox"
  ? await firefox.launch({ firefoxUserPrefs: { "media.volume_scale": "0.0", "webgl.force-enabled": true } })
  : await chromium.launch({ args: ["--mute-audio", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
const context = await browser.newContext({ viewport: { width: 960, height: 600 } });

// Listens to what the program sends to the loudspeaker.
await context.addInitScript(() => {
  const connect = AudioNode.prototype.connect;
  AudioNode.prototype.connect = function (to, ...rest) {
    if (to instanceof AudioDestinationNode) {
      if (!to.context.ear) {
        to.context.ear = to.context.createAnalyser();
        (window.ears ??= []).push(to.context.ear);
      }
      connect.call(this, to.context.ear);
    }
    return connect.call(this, to, ...rest);
  };
  window.loudness = () => {
    let most = 0;
    for (const ear of window.ears ?? []) {
      const d = new Float32Array(ear.fftSize);
      ear.getFloatTimeDomainData(d);
      for (const v of d) most = Math.max(most, Math.abs(v));
    }
    return most;
  };
});

const problems = [];
let ok = true;
const check = (what, good, more = "") => {
  console.log(`${good ? "ok  " : "FAIL"} ${what}${more && " - " + more}`);
  ok &&= !!good;
};

function watch(page) {
  page.on("console", m => { if (m.type() === "error") problems.push(m.text()); });
  page.on("pageerror", e => { if (!String(e).includes("control flow")) problems.push(String(e)); });
  page.on("response", r => { if (r.status() >= 400) problems.push(`${r.status()} ${r.url()}`); });
}
async function open(query) {
  const page = await context.newPage();
  watch(page);
  await page.goto(url + query);
  await page.waitForSelector("#play:not([hidden])");
  return page;
}
let shots = 0;
async function shot(page, name) {
  const d = await page.screenshot();
  if (pictures) writeFileSync(join(pictures, `${++shots}-${name}.png`), d);
  return d;
}
/** Waits until `f` gives something true. */
async function until(f, seconds = 60) {
  for (const end = Date.now() + seconds * 1000; Date.now() < end;) {
    const v = await f();
    if (v) return v;
    await new Promise(r => setTimeout(r, 200));
  }
  return false;
}
const different = async (page, from, seconds) => until(async () => !(await page.screenshot()).equals(from), seconds);
const wait = s => new Promise(r => setTimeout(r, s * 1000));
/** A click at a place of the 320x200 picture. */
const click = async (page, x, y) => {
  await page.mouse.move(x * 3 + 1, y * 3 + 1);
  await wait(0.3);
  await page.mouse.down();
  await wait(0.2);
  await page.mouse.up();
};

try {
  // The intro, from the click on.
  let page = await open("");
  check("silent before the click", await page.evaluate(() => !window.ears));
  // One file is held back, so that the click below surely comes while the files are fetched.
  let release;
  const held = new Promise(r => { release = r; });
  await page.route(/assets\/game\/alemms\.comp$/i, async r => { await held; await r.continue(); });
  const begin = Date.now();
  await page.click("#play");
  await page.waitForSelector("#start", { state: "hidden", timeout: 120_000 });
  // A click now must not end the intro.
  await wait(1);
  await click(page, 100, 100);
  await wait(1);
  release();
  const black = await shot(page, "started");
  check("the intro has a picture", await different(page, black, 60), `after ${((Date.now() - begin) / 1000).toFixed(1)} s`);
  check("the intro sounds", await until(() => page.evaluate(() => window.loudness() > 0.01), 40));
  await wait(3);
  const intro = await shot(page, "intro");
  check("the intro moves", await different(page, intro, 20));
  // Had the click ended it, the menu would stand still by now.
  await wait(8);
  check("a click before it began has not ended it", await different(page, await shot(page, "later"), 20));
  await page.keyboard.press("Space");
  await wait(6);
  await shot(page, "menu");
  check("the menu sounds", await until(() => page.evaluate(() => window.loudness() > 0.01), 20));
  // Save, which writes the results so far.
  await click(page, 280, 185);
  const saved = await until(() => page.evaluate(() => localStorage.getItem("lemmings2-bevy/saved")), 20);
  check("a game is saved", String(saved).startsWith("l2-results 1"));
  check("the main tune ends with the first choice", await until(async () => {
    await wait(1);
    return page.evaluate(() => window.loudness() < 0.001);
  }, 20));
  // A better result, as if it had been played, read by the next visit.
  await page.evaluate(() => {
    const better = localStorage.getItem("lemmings2-bevy/saved").replace("0/0", "60/3");
    localStorage.setItem("lemmings2-bevy/saved", better);
  });
  await page.close();

  page = await open("?no-intro=1&level=999&from=elsewhere");
  await page.click("#play");
  await page.waitForSelector("#start", { state: "hidden", timeout: 120_000 });
  await wait(6);
  await click(page, 280, 150);
  const progress = await until(() => page.evaluate(() => localStorage.getItem("lemmings2-bevy/progress")), 20);
  check("the saved game is there at the next visit", String(progress).split("\n")[1]?.startsWith("60/3"));
  await click(page, 30, 150);
  await wait(3);
  await shot(page, "map");
  await page.close();

  page = await open("?level=0");
  await page.click("#play");
  await page.waitForSelector("#start", { state: "hidden", timeout: 120_000 });
  await wait(6);
  const level = await shot(page, "level");
  check("the level runs", await different(page, level, 20));
  check("the level sounds", await until(() => page.evaluate(() => window.loudness() > 0.01), 20));
  await page.keyboard.press("F2");
  await page.keyboard.press("p");
  await wait(2);
  const paused = await shot(page, "paused");
  await wait(2);
  check("P stops it", paused.equals(await page.screenshot()));
  // How often the page is drawn, for what it is worth without a graphics card.
  const rate = await page.evaluate(() => new Promise(done => {
    let n = 0;
    const t = performance.now();
    const step = () => (++n, performance.now() - t < 3000 ? requestAnimationFrame(step) : done(n / 3));
    requestAnimationFrame(step);
  }));
  console.log(`     ${rate.toFixed(0)} pictures a second in this browser`);
  await page.close();

  // A demo from the address, which keeps nothing.
  page = await open("?demo=1&demo=999");
  const kept = () => page.evaluate(() => JSON.stringify(Object.entries(localStorage).sort()));
  const before = await kept();
  await page.click("#play");
  await page.waitForSelector("#start", { state: "hidden", timeout: 120_000 });
  await wait(12);
  const demo = await shot(page, "demo");
  check("the demo runs", await different(page, demo, 20));
  await page.keyboard.press("Escape");
  await wait(3);
  await shot(page, "demo-left");
  check("the demo has kept nothing", before === await kept());
  await page.close();

  // A page without the files, given the player's folder.
  const picked = await context.newPage();
  // That the page looks for the files and does not find them is no fault, but all after that is.
  await picked.goto(empty + "?level=0");
  await picked.waitForSelector("#pick:not([hidden])");
  check("without the files the page asks for them", await picked.isHidden("#play"));
  watch(picked);
  await picked.setInputFiles("#folder", L2_DATA);
  await picked.click("#play");
  await picked.waitForSelector("#start", { state: "hidden", timeout: 120_000 });
  await wait(6);
  check("the level runs from the chosen folder", await different(picked, await shot(picked, "folder"), 20));
  await picked.close();
  check("nothing on the console", problems.length === 0, [...new Set(problems)].slice(0, 5).join(" | "));
} catch (e) {
  check("the test itself", false, e.stack);
  console.log([...new Set(problems)].slice(0, 5).join("\n"));
} finally {
  await browser.close();
}
process.exit(ok ? 0 : 1);
