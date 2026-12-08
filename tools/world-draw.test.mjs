import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const OLD_SOURCE = readFileSync(new URL("./fixtures/world-old.js", import.meta.url), "utf8");
const NEW_SOURCE = readFileSync(new URL("../web/world.js", import.meta.url), "utf8");

class ImageDataMock {
  constructor(data, width, height) {
    this.data = data;
    this.width = width;
    this.height = height;
  }
}

function parseColor(value) {
  assert.match(value, /^#[0-9a-f]{6}$/, `unsupported fillStyle ${value}`);
  return [1, 3, 5].map((i) => parseInt(value.slice(i, i + 2), 16));
}

function createContext(width, height) {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let i = 3; i < data.length; i += 4) data[i] = 255;
  let color = [0, 0, 0];
  const ctx = {
    canvas: { width, height },
    data,
    fillRects: 0,
    get fillStyle() {
      return color;
    },
    set fillStyle(value) {
      color = parseColor(value);
    },
    fillRect(x, y, w, h) {
      for (const n of [x, y, w, h]) assert.ok(Number.isInteger(n), `non-integer rect ${[x, y, w, h]}`);
      ctx.fillRects++;
      if (w < 0) { x += w; w = -w; }
      if (h < 0) { y += h; h = -h; }
      const x0 = Math.max(0, x);
      const y0 = Math.max(0, y);
      const x1 = Math.min(width, x + w);
      const y1 = Math.min(height, y + h);
      for (let yy = y0; yy < y1; yy++) {
        for (let xx = x0; xx < x1; xx++) {
          const i = (yy * width + xx) * 4;
          data[i] = color[0];
          data[i + 1] = color[1];
          data[i + 2] = color[2];
          data[i + 3] = 255;
        }
      }
    },
    putImageData(image, dx, dy) {
      assert.equal(dx, 0);
      assert.equal(dy, 0);
      assert.equal(image.width, width);
      assert.equal(image.height, height);
      data.set(image.data);
    },
  };
  return ctx;
}

function load(source) {
  globalThis.ImageData = ImageDataMock;
  globalThis.window = {};
  vm.runInThisContext(source);
  return globalThis.window.MakoWorld;
}

const sizes = [[200, 209], [320, 180], [640, 420]];
const seeds = [17, 1, 99];
const times = [0, 0.5, 2.4, 13.7];
const fractions = [0, 0.25, 0.5, 0.99, 1];

test("new world.js draws exactly the same pixels as the old one", () => {
  const oldWorld = load(OLD_SOURCE);
  const newWorld = load(NEW_SOURCE);
  let frames = 0;
  for (const [w, h] of sizes) {
    for (const seed of seeds) {
      const a = oldWorld.build(w, h, seed);
      const b = newWorld.build(w, h, seed);
      const ca = createContext(w, h);
      const cb = createContext(w, h);
      for (const time of times) {
        for (const frac of fractions) {
          oldWorld.draw(ca, a, time, frac);
          newWorld.draw(cb, b, time, frac);
          assert.ok(
            Buffer.from(ca.data.buffer).equals(Buffer.from(cb.data.buffer)),
            `pixels differ at ${w}x${h} seed ${seed} time ${time} scroll ${frac}`,
          );
          frames++;
        }
      }
    }
  }
  console.log(`compared ${frames} frames, all identical`);
});

test("draw timing (informational)", () => {
  const oldWorld = load(OLD_SOURCE);
  const newWorld = load(NEW_SOURCE);
  for (const [w, h] of sizes) {
    const a = oldWorld.build(w, h, 17);
    const b = newWorld.build(w, h, 17);
    const ca = createContext(w, h);
    const cb = createContext(w, h);
    const run = (world, state, ctx, rounds) => {
      const start = process.hrtime.bigint();
      for (let i = 0; i < rounds; i++) world.draw(ctx, state, i * 0.083, (i % 20) / 20);
      return Number(process.hrtime.bigint() - start) / 1e6 / rounds;
    };
    run(oldWorld, a, ca, 3);
    run(newWorld, b, cb, 50);
    const oldMs = run(oldWorld, a, ca, 20);
    const newMs = run(newWorld, b, cb, 200);
    console.log(`${w}x${h}: old ${oldMs.toFixed(2)} ms (mock fillRect), new ${newMs.toFixed(3)} ms per draw`);
  }
});
