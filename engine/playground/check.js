// Checks the built page (build.sh first) in headless Chromium on its software WebGPU: each look
// starts, answers the pointer and shows a picture, and nothing fails. Pictures of each go to
// build/playground/check. Run: node engine/playground/check.js [<look> ...]
const { chromium } = require("playwright");
const fs = require("fs");
const http = require("http");
const path = require("path");

const built = path.resolve(__dirname, "../../build/playground");
const page = path.join(built, "page"), out = path.join(built, "check");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const looks = process.argv.length > 2 ? process.argv.slice(2) : ["Swipely", "Oryx win", "Vinyl"];
fs.mkdirSync(out, { recursive: true });

const server = http.createServer((q, r) => {
  const file = path.join(page, path.basename(q.url === "/" ? "index.html" : q.url));
  if (!fs.existsSync(file)) return r.writeHead(404).end();
  r.writeHead(200, { "content-type": TYPES[path.extname(file)] }).end(fs.readFileSync(file));
});

// `seconds` of `f` as a WAV file.
function wav(seconds, f) {
  const RATE = 44100, n = RATE * seconds, b = Buffer.alloc(44 + 2 * n);
  b.write("RIFF", 0); b.writeUInt32LE(36 + 2 * n, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16);
  b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22); b.writeUInt32LE(RATE, 24); b.writeUInt32LE(2 * RATE, 28);
  b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(2 * n, 40);
  for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(32767 * f(i / RATE)), 44 + 2 * i);
  return b;
}

(async () => {
  await new Promise((go) => server.listen(0, "127.0.0.1", go));
  const browser = await chromium.launch({ args: ["--enable-unsafe-webgpu", "--ignore-gpu-blocklist", ...(process.env.CHECK_ARGS || "--use-webgpu-adapter=swiftshader --enable-features=Vulkan").split(" ")] });
  const problems = { list: [], push(m) { this.list.push(m); console.log(m); } };
  const frames = (p, n) => p.evaluate(() => window.frames_drawn || 0).then((had) => p.waitForFunction((to) => window.frames_drawn >= to, had + n, { timeout: 90000, polling: 50 }));
  for (const look of looks) {
    const p = await browser.newPage({ viewport: { width: 700, height: 420 }, hasTouch: true });
    p.on("pageerror", (e) => problems.push(`${look}: ${e.message}`));
    p.on("console", (m) => { if (m.type() === "error" && !/Failed to load resource/.test(m.text())) problems.push(`${look}: ${m.text()}`); });
    await p.route(/googleapis|gstatic/, (r) => r.abort());
    // With no screen, showing a canvas loses the graphics card: the page draws into a texture of its
    // own instead, and no further ahead than a screen would let it.
    await p.addInitScript(() => {
      const get = HTMLCanvasElement.prototype.getContext;
      HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
        if (kind !== "webgpu") return get.call(this, kind, ...rest);
        let set, texture;
        return this.fake ??= {
          canvas: this,
          configure: (c) => { set = c; texture = c.device.createTexture({ size: [this.width, this.height], format: c.format, usage: c.usage | GPUTextureUsage.RENDER_ATTACHMENT }); },
          unconfigure() {},
          getConfiguration: () => set,
          getCurrentTexture: () => { window.frames_drawn = (window.frames_drawn || 0) + 1; return texture; },
        };
      };
      const next = window.requestAnimationFrame.bind(window);
      let busy = 0;
      const submit = GPUQueue.prototype.submit;
      GPUQueue.prototype.submit = function (list) {
        submit.call(this, list);
        busy++;
        this.onSubmittedWorkDone().finally(() => busy--);
      };
      window.requestAnimationFrame = (f) => next(function wait(now) { if (busy > 6) next(wait); else f(now); });
    });
    // The software graphics card draws a frame in seconds: the coarsest level is enough here.
    await p.addInitScript((look) => localStorage.setItem("goo-lab", JSON.stringify({ look, changed: { [look]: { power: 4, light_detail: 8, ...(look === "Vinyl" && { rim_light: 400, rim_uneven: 80, rim_reach: 20, gas_bloom: 50 }) } }, jets: true })), look);
    const t0 = Date.now();
    await p.goto(`http://127.0.0.1:${server.address().port}/`);
    await p.waitForFunction(() => window.gooLab || !/Starting|Getting/.test(document.getElementById("note").textContent), null, { timeout: 60000, polling: 50 });
    // (The first frames wait for the shaders.)
    await p.waitForFunction(() => document.getElementById("note").hidden, null, { timeout: 90000, polling: 50 });
    console.log(`${look}: first picture after ${Date.now() - t0} ms`);
    // A finger that scrolls over a slider, or taps its line, sets nothing; one that drags its handle does.
    const touch = await p.context().newCDPSession(p);
    const finger = async (...at) => {
      for (const [k, [x, y]] of at.entries()) await touch.send("Input.dispatchTouchEvent", { type: k ? "touchMove" : "touchStart", touchPoints: [{ x, y }] });
      await touch.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    };
    const slider = () => p.evaluate(() => {
      const slide = [...document.querySelectorAll("input[type=range]")].filter((s) => s.checkVisibility())[3], box = slide.getBoundingClientRect();
      const grip = slide.parentNode.querySelector(".grip").getBoundingClientRect();
      return { value: +slide.value, most: +slide.max, grip: grip.x + grip.width / 2, x: box.x, wide: box.width, y: box.y + box.height / 2, scrolled: document.getElementById("scroll").scrollTop };
    });
    await p.evaluate(() => [...document.querySelectorAll("input[type=range]")].filter((s) => s.checkVisibility())[3].scrollIntoView({ block: "center" }));
    const was = await slider();
    const line = was.grip > was.x + was.wide / 2 ? was.x + 20 : was.x + was.wide - 20;
    await finger([line, was.y]);
    if ((await slider()).value !== was.value) problems.push(`${look}: a tap on a slider's line moved it`);
    for (const x of [line, was.grip]) {
      const now = await slider();
      await finger(...[0, 1, 2, 3, 4, 5].map((k) => [x + k, now.y - 12 * k]));
      // (The software graphics card holds the page up: the scrolling comes late.)
      await p.waitForFunction((y) => document.getElementById("scroll").scrollTop > y, now.scrolled, { timeout: 10000, polling: 50 }).catch(() => {});
      let then = await slider();
      for (let before; before !== then.scrolled; then = await slider()) { before = then.scrolled; await p.waitForTimeout(500); }
      if (then.value !== was.value) problems.push(`${look}: scrolling over a slider moved it`);
      if (then.scrolled <= now.scrolled) problems.push(`${look}: a finger on a slider doesn't scroll`);
      await p.evaluate((y) => { document.getElementById("scroll").scrollTop = y; }, was.scrolled);
    }
    const way = was.grip > was.x + was.wide / 2 ? -1 : 1;
    await finger(...[0, 1, 2, 3, 4, 5].map((k) => [was.grip + way * 0.14 * k * was.wide, was.y]));
    await p.waitForFunction((v) => +[...document.querySelectorAll("input[type=range]")].filter((s) => s.checkVisibility())[3].value !== v, was.value, { timeout: 10000, polling: 50 }).catch(() => {});
    const dragged = await slider();
    if (way * (dragged.value - was.value) < 0.05 * was.most) problems.push(`${look}: dragging a slider's handle didn't move it (${was.value} to ${dragged.value})`);
    await p.evaluate(() => { document.getElementById("scroll").scrollTop = 0; });
    await p.mouse.move(180, 200);
    await p.mouse.down();
    for (let i = 1; i <= 4; i++) { await p.mouse.move(180 + i * 12, 200); await frames(p, 1); }
    await p.mouse.up();
    await p.mouse.move(120, 200);
    await p.mouse.down({ button: "right" });
    for (let i = 1; i <= 6; i++) { await p.mouse.move(120 + i * 20, 200 + (i % 4) * 5); await frames(p, 1); }
    await p.mouse.up({ button: "right" });
    await frames(p, 6);
    await p.waitForFunction(() => document.getElementById("stats").textContent, null, { timeout: 60000, polling: 50 });
    if (look === "Vinyl") {
      // Music played, by the page's tune and by a file: its samples reach the engine and its jets are on.
      const tone = wav(2, (t) => 0.5 * Math.sin(2 * Math.PI * 60 * t));
      for (const [id, start] of [["tune", () => p.click("#tune")], ["song", () => p.setInputFiles("#file", { name: "bass.wav", mimeType: "audio/wav", buffer: tone })]]) {
        await p.evaluate(() => { const lab = window.gooLab, hear = Object.getPrototypeOf(lab).hear; window.loudest = 0; lab.hear = (rate, s) => { window.loudest = Math.max(window.loudest, ...s); hear.call(lab, rate, s); }; });
        await start();
        await p.waitForFunction((id) => document.getElementById(id).getAttribute("aria-pressed") === "true" && window.loudest > 0.1, id, { timeout: 60000, polling: 50 }).catch(() => problems.push(`${look}: ${id} isn't heard`));
      }
      await p.waitForFunction(() => document.getElementById("note").hidden, null, { timeout: 90000, polling: 50 });
      await frames(p, 25);
      // (Its jets follow the lows as the look has them.)
      if (!(await p.evaluate(() => [...document.querySelectorAll(".row.follows [aria-checked=true]")].some((b) => b.textContent !== "None")))) problems.push(`${look}: music plays and nothing follows it`);
    }
    const said = await p.evaluate(() => ({ note: document.getElementById("note").hidden ? "" : document.getElementById("note").textContent, stats: document.getElementById("stats").textContent }));
    const lost = await p.evaluate(() => window.gooLab.lost());
    if (lost) problems.push(`${look}: the graphics card went: ${lost}`);
    if (said.note) problems.push(`${look}: ${said.note}`);
    if (!/[1-9]\d* × [1-9]/.test(said.stats)) problems.push(`${look}: no grid (${said.stats})`);
    // (With no screen the canvas stays blank: the picture is asked for, and laid under the page.)
    const lit = await p.evaluate(async () => {
      document.getElementById("play").click();
      const c = document.getElementById("view"), rgba = await window.gooLab.picture();
      const copy = document.createElement("canvas");
      Object.assign(copy, { width: c.width, height: c.height });
      copy.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(rgba), c.width, c.height), 0, 0);
      copy.style.cssText = c.style.cssText;
      c.replaceWith(copy);
      let n = 0;
      for (let i = 0; i < rgba.length; i += 4) n += Math.max(rgba[i], rgba[i + 1], rgba[i + 2]) > 60;
      return n / (rgba.length / 4);
    });
    const held = await p.evaluate(() => {
      const button = document.getElementById("play"), at = () => `${button.textContent}, ${window.gooLab.playing()}`, paused = at();
      button.click();
      return [paused, at()].join("; ");
    });
    if (held !== `Go on, ${look !== "Vinyl"}; Pause, true`) problems.push(`${look}: Pause doesn't pause the record (${held})`);
    // The settings fold down to a bar at the bottom, and the fluid goes on as it is.
    const folds = await p.evaluate(() => {
      const aside = document.querySelector("aside"), stage = document.getElementById("stage"), at = () => [aside.offsetHeight, stage.offsetHeight], open = at();
      document.getElementById("fold").click();
      const folded = at();
      document.getElementById("fold").click();
      return { open, folded, bottom: aside.getBoundingClientRect().bottom - innerHeight };
    });
    if (folds.folded[0] > 64 || folds.open[0] < 150 || folds.folded[1] !== folds.open[1] || folds.bottom) problems.push(`${look}: the settings don't fold (${JSON.stringify(folds)})`);
    if (lit < 0.01) problems.push(`${look}: a dark picture (${(100 * lit).toFixed(2)} % lit)`);
    await p.screenshot({ path: path.join(out, `${look.replace(" ", "-")}.png`) });
    console.log(`${look}: ${said.stats} (${Date.now() - t0} ms)`);
    await p.close();
  }
  await browser.close();
  server.close();
  console.log(problems.list.length ? "FAIL" : "ok");
  process.exit(problems.list.length ? 1 : 0);
})();
