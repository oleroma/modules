// Checks the built page (build/playground/index.html) in headless Chromium: it loads, a drag stirs
// the liquid, a tap pours a colour, and what the graphics card draws matches the processor's
// picture from the same uniforms and maps (examples/compare.rs). Run after build.sh:
//   node engine/playground/check.js && cargo run --release --example compare -- build/playground/check
// (from the repo root; the second command from engine/playground with ../../build/playground/check).
// Headless Chromium's canvas loses its WebGPU device when it presents, so the check draws into an
// offscreen texture in its place; the page itself is unchanged.
const { chromium } = require("playwright");
const fs = require("fs");
const path = require("path");

const repo = path.resolve(__dirname, "../..");
const out = path.join(repo, "build/playground/check");
fs.mkdirSync(out, { recursive: true });
const page = path.join(out, "page.html");
fs.writeFileSync(page, '<!doctype html><html><head><meta charset="utf-8"></head><body>' +
  fs.readFileSync(path.join(repo, "build/playground/index.html"), "utf8") + "</body></html>");

(async () => {
  const b = await chromium.launch({ args: ["--enable-unsafe-webgpu", "--use-webgpu-adapter=swiftshader"] });
  const p = await b.newPage({ viewport: { width: 600, height: 400 } });
  const errors = [];
  p.on("pageerror", (e) => errors.push(e.message));
  await p.addInitScript(() => {
    const orig = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = function (kind, ...rest) {
      if (kind !== "webgpu") return orig.call(this, kind, ...rest);
      const canvas = this;
      let dev, fmt, tex;
      return {
        configure(c) { dev = c.device; fmt = c.format; },
        unconfigure() {},
        getCurrentTexture() {
          window.__frame = true;
          if (!tex || tex.width !== canvas.width || tex.height !== canvas.height) {
            tex = dev.createTexture({ size: [canvas.width, canvas.height], format: fmt, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC });
          }
          return tex;
        },
      };
    };
  });
  // With no screen to present to, nothing holds the page back: frames would pile up on the
  // (software) graphics card faster than it draws them, and a picture read back would wait behind
  // them all. A frame is dropped while two are still being drawn, as a screen would hold it back.
  await p.addInitScript(() => {
    const submit = GPUQueue.prototype.submit;
    let busy = 0;
    GPUQueue.prototype.submit = function (list) {
      const frame = window.__frame;
      window.__frame = false;
      if (frame && busy > 1) return;
      busy++;
      submit.call(this, list);
      this.onSubmittedWorkDone().then(() => busy--, () => busy--);
    };
  });
  await p.goto("file://" + page);
  await p.waitForTimeout(1500);
  // The shape (Oryx's input, 680 x 56) sits in the middle of the 584 x 320 stage: tap to pour a colour, drag it aside
  // (a picture while held), let go, then a right-button stream of ink across it.
  const raw = async (name) => {
    const t0 = Date.now();
    const s = await p.evaluate(async () => {
      const s = await window.goo.snapshot();
      let bin = "";
      for (let i = 0; i < s.rgba.length; i += 0x8000) bin += String.fromCharCode.apply(null, s.rgba.subarray(i, i + 0x8000));
      return { w: s.w, h: s.h, b64: btoa(bin) };
    });
    fs.writeFileSync(path.join(out, name + ".raw"), Buffer.from(s.b64, "base64"));
    fs.writeFileSync(path.join(out, name + ".dim"), `${s.w} ${s.h}`);
    console.error(name, Date.now() - t0, "ms");
  };
  // (Clear of the text box in the shape's middle.)
  await p.mouse.click(200, 160);
  await p.waitForTimeout(400);
  await p.mouse.move(192, 160);
  await p.mouse.down();
  for (let i = 0; i < 30; i++) { await p.mouse.move(192 + i * 4, 160 + Math.sin(i / 5) * 30); await p.waitForTimeout(16); }
  const held = await p.evaluate(() => window.goo.engine.pg_steps());
  await raw("drag");
  await p.mouse.up();
  await p.waitForTimeout(500);
  await p.mouse.move(180, 160);
  await p.mouse.down({ button: "right" });
  for (let i = 0; i < 40; i++) { await p.mouse.move(230 + i * 3, 160 + Math.sin(i / 4) * 40); await p.waitForTimeout(20); }
  await raw("stream");
  await p.mouse.up({ button: "right" });
  await p.waitForTimeout(1500);
  await p.click("#play");
  await p.waitForTimeout(300);
  const d = await p.evaluate(async () => {
    const X = window.goo.engine;
    const n = X.pg_uniforms_len();
    const u = Array.from(new Float32Array(X.memory.buffer, X.pg_uniforms(), n));
    const maps = [0, 1, 2, 3, 4, 5].map((k) => ({ w: X.pg_map_w(k), h: X.pg_map_h(k), d: Array.from(new Uint8Array(X.memory.buffer, X.pg_map(k), X.pg_map_w(k) * X.pg_map_h(k) * 4)) }));
    const s = await window.goo.snapshot();
    let ink = 0, flow = 0;
    for (let i = 3; i < maps[1].d.length; i += 4) ink = Math.max(ink, maps[1].d[i]);
    for (let i = 0; i < maps[0].d.length; i += 4) flow = Math.max(flow, Math.abs(maps[0].d[i] - 128));
    return { u, maps, w: s.w, h: s.h, rgba: Array.from(s.rgba), ink, flow, nogpu: document.getElementById("nogpu").hidden ? "" : document.getElementById("nogpu").textContent };
  });
  await b.close();
  fs.writeFileSync(path.join(out, "u.f32"), Buffer.from(new Float32Array(d.u).buffer));
  d.maps.forEach((m, k) => fs.writeFileSync(path.join(out, `map${k}.rgba`), Buffer.concat([Buffer.from(new Uint32Array([m.w, m.h]).buffer), Buffer.from(m.d)])));
  fs.writeFileSync(path.join(out, "gpu.raw"), Buffer.from(d.rgba));
  fs.writeFileSync(path.join(out, "gpu.dim"), `${d.w} ${d.h}`);
  const problems = [...errors];
  if (d.nogpu) problems.push(d.nogpu);
  if (d.ink < 200) problems.push(`no colour poured (dye alpha at most ${d.ink})`);
  if (d.flow < 16) problems.push(`the drag and stream didn't stir it (flow at most ${d.flow} off still)`);
  if (!(held > 0)) problems.push("the liquid didn't step while dragged");
  console.log(problems.length ? "FAIL: " + problems.join("; ") : `ok: stirred (flow ${d.flow}), poured (dye ${d.ink}), ${d.w}x${d.h} drawn`);
  process.exit(problems.length ? 1 : 0);
})();
