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
          if (!tex || tex.width !== canvas.width || tex.height !== canvas.height) {
            tex = dev.createTexture({ size: [canvas.width, canvas.height], format: fmt, usage: GPUTextureUsage.RENDER_ATTACHMENT | GPUTextureUsage.COPY_SRC });
          }
          return tex;
        },
      };
    };
  });
  await p.goto("file://" + page);
  await p.waitForTimeout(1500);
  // The pool sits in the middle of the 584 x 320 stage: stir across it, then pour a colour.
  await p.mouse.click(300, 130);
  await p.mouse.move(200, 130);
  await p.mouse.down();
  for (let i = 0; i < 40; i++) { await p.mouse.move(200 + i * 5, 130 + Math.sin(i / 4) * 40); await p.waitForTimeout(20); }
  await p.mouse.up();
  await p.mouse.click(320, 160);
  await p.waitForTimeout(1500);
  await p.click("#play");
  await p.waitForTimeout(300);
  const d = await p.evaluate(async () => {
    const X = window.goo.engine;
    const n = X.pg_uniforms_len();
    const u = Array.from(new Float32Array(X.memory.buffer, X.pg_uniforms(), n));
    const maps = [0, 1, 2, 3].map((k) => ({ w: X.pg_map_w(k), h: X.pg_map_h(k), d: Array.from(new Uint8Array(X.memory.buffer, X.pg_map(k), X.pg_map_w(k) * X.pg_map_h(k) * 4)) }));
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
  if (d.flow < 16) problems.push(`the drag didn't stir it (flow at most ${d.flow} off still)`);
  console.log(problems.length ? "FAIL: " + problems.join("; ") : `ok: stirred (flow ${d.flow}), poured (dye ${d.ink}), ${d.w}x${d.h} drawn`);
  process.exit(problems.length ? 1 : 0);
})();
