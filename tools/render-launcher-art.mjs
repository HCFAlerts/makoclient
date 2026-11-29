import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const outputDir = resolve(process.argv[2] ?? join(root, "launcher", "assets"));

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const threshold = (x, y) => (BAYER[(y & 3) * 4 + (x & 3)] + 0.5) / 16;
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));
const smooth = (t) => t * t * (3 - 2 * t);

function band(colors, t, x, y) {
  const v = Math.max(0, Math.min(colors.length - 1, t * (colors.length - 1)));
  const base = Math.floor(v);
  const frac = v - base;
  const mix = frac < 0.5 ? 0 : frac < 0.75 ? 0.25 : 0.5;
  const next = Math.min(colors.length - 1, base + 1);
  return mix > threshold(x, y) ? colors[next] : colors[base];
}

function distance(x, y, px, py) {
  return Math.sqrt((x - px) * (x - px) + (y - py) * (y - py));
}

function hash(n) {
  n = Math.imul(n ^ (n >>> 16), 0x45d9f3b);
  n = Math.imul(n ^ (n >>> 16), 0x45d9f3b);
  return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
}

function noise(x, y, seed) {
  const xi = Math.floor(x);
  const yi = Math.floor(y);
  const corner = (a, b) =>
    hash(Math.imul(a, 73856093) ^ Math.imul(b, 19349663) ^ seed);
  const u = smooth(x - xi);
  const v = smooth(y - yi);
  const a = corner(xi, yi);
  const b = corner(xi + 1, yi);
  const c = corner(xi, yi + 1);
  const d = corner(xi + 1, yi + 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function canvas(width, height, seed) {
  const palette = [];
  const paletteIndex = new Map();
  const pixels = new Uint8Array(width * height);
  function ink(hex) {
    if (!paletteIndex.has(hex)) {
      paletteIndex.set(hex, palette.length);
      palette.push(hex);
    }
    return paletteIndex.get(hex);
  }
  function put(x, y, c) {
    x = Math.round(x);
    y = Math.round(y);
    if (x >= 0 && y >= 0 && x < width && y < height) pixels[y * width + x] = c;
  }
  function span(x0, x1, y, c) {
    for (let x = Math.round(x0); x <= Math.round(x1); x++) put(x, y, c);
  }
  function get(x, y) {
    x = Math.round(x);
    y = Math.round(y);
    return x >= 0 && y >= 0 && x < width && y < height
      ? pixels[y * width + x]
      : -1;
  }
  return {
    W: width,
    H: height,
    palette,
    pixels,
    ink,
    inks: (list) => list.map(ink),
    put,
    span,
    get,
    random: mulberry32(seed),
  };
}

function ocean() {
  const art = canvas(480, 270, 1811);
  const { W, H, ink, inks, put, span, get, random } = art;
  const HORIZON = 151;
  const SEA = H - HORIZON;
  const MOON = { x: 374, y: 62, r: 21 };
  const LIGHTHOUSE = { x: 98, base: 131 };
  const BOAT_X = 214;

  const SKY = inks([
    "#02060f",
    "#030913",
    "#050d1c",
    "#071226",
    "#091831",
    "#0b1f3d",
    "#0e274b",
    "#11305a",
    "#153a6a",
    "#1a4479",
    "#215089",
  ]);
  const WATER = inks([
    "#0f3060",
    "#0c2851",
    "#0a2143",
    "#081a37",
    "#06142b",
    "#040e20",
    "#030a17",
  ]);
  const CREST = inks(["#1d4f8f", "#18467f", "#143c6f", "#11335f", "#0e2b52"]);
  const STAR = inks(["#eef4fa", "#9fb7d6", "#4b6b96"]);
  const C = {
    white: ink("#eef4fa"),
    moon: ink("#e4edf7"),
    moonShade: ink("#c3d3e7"),
    moonDeep: ink("#a7bcd9"),
    halo: ink("#2a63ad"),
    haloOuter: ink("#1b4a8a"),
    haloFaint: ink("#143a6e"),
    blue: ink("#0772fe"),
    blueLight: ink("#5aa2ff"),
    far: ink("#0a1d3a"),
    farRim: ink("#18396a"),
    near: ink("#06132a"),
    nearRim: ink("#11305c"),
    line: ink("#1a4a86"),
    reflectFar: ink("#0b2550"),
    reflectNear: ink("#071a36"),
    trough: ink("#05112a"),
    haze: ink("#0d2346"),
    hazeRim: ink("#1a3d70"),
  };

  function drawSky() {
    for (let y = 0; y < HORIZON; y++) {
      const v = y / HORIZON;
      for (let x = 0; x < W; x++) {
        const glow = Math.max(0, 1 - distance(x, y, MOON.x, MOON.y) / 130);
        const horizon = Math.exp(-(HORIZON - y) / 16) * 0.2;
        const base = Math.pow(v, 1.25) * 0.8;
        put(x, y, band(SKY, base + horizon + glow * glow * 0.16, x, y));
      }
    }
  }

  function drawStars() {
    const clear = MOON.r * 2.7;
    const bright = [];
    for (let i = 0; i < 230; i++) {
      const x = Math.floor(random() * W);
      const y = Math.floor((1 - Math.sqrt(random())) * (HORIZON - 14));
      const roll = random();
      if (distance(x, y, MOON.x, MOON.y) < clear) continue;
      const top = y < 24;
      const level = roll < 0.1 && !top ? 0 : roll < 0.36 && !top ? 1 : 2;
      put(x, y, STAR[level]);
      const open = x > W * 0.5 && x < W * 0.97 && y > 30 && y < HORIZON - 30;
      if (level === 0 && open) bright.push([x, y]);
    }
    bright.slice(0, 6).forEach(([x, y], i) => {
      put(x - 1, y, STAR[2]);
      put(x + 1, y, STAR[2]);
      put(x, y - 1, STAR[2]);
      put(x, y + 1, STAR[2]);
      if (i < 3) {
        put(x - 2, y, STAR[2]);
        put(x + 2, y, STAR[2]);
        put(x, y - 2, STAR[2]);
        put(x, y + 2, STAR[2]);
        put(x - 1, y, STAR[1]);
        put(x + 1, y, STAR[1]);
        put(x, y - 1, STAR[1]);
        put(x, y + 1, STAR[1]);
      }
    });
  }

  function drawMoon() {
    const { x: mx, y: my, r } = MOON;
    const outer = Math.round(r * 2.5);
    for (let y = -outer; y <= outer; y++) {
      for (let x = -outer; x <= outer; x++) {
        const d = Math.sqrt(x * x + y * y);
        if (d <= r || d > outer) continue;
        const k = 1 - (d - r) / (outer - r);
        const t = threshold(x + 64, y + 64);
        if (k > 0.66 && k * k > t + 0.18) put(mx + x, my + y, C.halo);
        else if (k * k * 1.1 > t) put(mx + x, my + y, C.haloOuter);
        else if (k * 1.2 > t + 0.55) put(mx + x, my + y, C.haloFaint);
      }
    }
    const off = r * 0.42;
    for (let y = -r; y <= r; y++) {
      for (let x = -r; x <= r; x++) {
        const d = x * x + y * y;
        if (d > r * r + r * 0.4) continue;
        const lit = (x + off) * (x + off) + (y + off) * (y + off);
        const edge = r * r * 1.22;
        let c = lit <= edge ? C.moon : C.moonShade;
        if (Math.abs(lit - edge) < r * 1.6 && (x + y) & 1) c = C.moonShade;
        if (lit > edge * 1.85) c = C.moonDeep;
        put(mx + x, my + y, c);
      }
    }
    const craters = [
      [-0.36, -0.22, 0.2],
      [0.18, 0.2, 0.16],
      [-0.06, 0.5, 0.11],
      [0.42, -0.34, 0.09],
      [-0.52, 0.28, 0.08],
    ];
    for (const [cx, cy, cr] of craters) {
      const rr = Math.max(1, Math.round(r * cr));
      const ox = mx + Math.round(r * cx);
      const oy = my + Math.round(r * cy);
      for (let y = -rr; y <= rr; y++) {
        for (let x = -rr; x <= rr; x++) {
          if (x * x + y * y > rr * rr + rr * 0.5) continue;
          const lit = get(ox + x, oy + y) === C.moon;
          put(ox + x, oy + y, lit ? C.moonShade : C.moonDeep);
        }
      }
      for (let x = -rr + 1; x <= rr - 1; x++) {
        if (get(ox + x, oy + rr + 1) !== C.haloOuter) {
          put(ox + x, oy + rr, C.moon);
        }
      }
    }
  }

  function ridge(list) {
    const tops = new Int16Array(W).fill(-1);
    for (const [cx, half, peak, lean] of list) {
      let x = Math.floor(cx - half);
      while (x < cx + half) {
        const run = 2 + Math.floor(random() * 4);
        const u = (x + run / 2 - cx) / half;
        const side = Math.abs(u);
        const mix = u < 0 ? lean : 1 - lean;
        const shape = 1 - (mix * side + (1 - mix) * side * side);
        const jitter = 0.86 + random() * 0.28;
        let height = Math.round(peak * Math.max(0, shape) * jitter);
        if (height > 4 && random() < 0.1)
          height += 1 + Math.floor(random() * 2);
        for (let k = 0; k < run; k++, x++) {
          if (x >= 0 && x < W && height > 0) {
            const top = HORIZON - height;
            tops[x] = tops[x] < 0 ? top : Math.min(tops[x], top);
          }
        }
      }
    }
    return tops;
  }

  function drawRidge(tops, body, rim) {
    for (let x = 0; x < W; x++) {
      if (tops[x] < 0) continue;
      for (let y = tops[x]; y < HORIZON; y++) put(x, y, body);
      put(x, tops[x], rim);
      const toward = x < MOON.x ? x + 1 : x - 1;
      const next = tops[toward] >= 0 ? tops[toward] : HORIZON;
      for (let y = tops[x]; y < next; y++) put(x, y, rim);
    }
  }

  function drawReflection(tops, c) {
    for (let x = 0; x < W; x++) {
      if (tops[x] < 0) continue;
      const length = Math.round((HORIZON - tops[x]) * 0.8);
      for (let j = 1; j <= length; j += 2) {
        const h = hash(x * 131 + j * 977);
        const sway = j > 3 && h < 0.3 ? (h < 0.15 ? -1 : 1) : 0;
        if (hash(x * 7 + j * 31) < 0.12 + j / length / 3) continue;
        put(x + sway, HORIZON + j, c);
      }
    }
  }

  function pathHalf(d) {
    return MOON.r * (0.34 + d * 2.3);
  }

  function drawWater() {
    for (let y = HORIZON + 1; y < H; y++) {
      const d = (y - HORIZON) / SEA;
      for (let x = 0; x < W; x++) {
        const reach = MOON.r * (2.6 + d * 4);
        const near = Math.max(0, 1 - Math.abs(x - MOON.x) / reach);
        put(x, y, band(WATER, d * 1.02 - near * (1 - d) * 0.3, x, y));
      }
    }
    span(0, W - 1, HORIZON, C.line);
  }

  function drawWaves() {
    let y = HORIZON + 2;
    while (y < H) {
      const d = (y - HORIZON) / SEA;
      const crest = CREST[Math.min(4, Math.floor(d * CREST.length))];
      const length = 1.5 + d * 10;
      let x = Math.floor(random() * 16);
      while (x < W) {
        const run = Math.max(1, Math.round(length * (0.4 + random())));
        const offset = Math.abs(x + run / 2 - MOON.x) / pathHalf(d);
        if (offset > 1.1) {
          const accent = d > 0.3 && random() < 0.02 + d * 0.07;
          const lit = offset < 2 && random() < 0.45;
          span(x, x + run - 1, y, accent ? C.blue : lit ? C.halo : crest);
          if (d > 0.5 && run > 3 && !accent) {
            span(x + 1, x + run - 2, y + 1, C.trough);
          }
        }
        x += run + Math.round((7 + random() * 24) * (1 + d * 1.6));
      }
      y += 1 + Math.floor(d * 3.2 + d * d * 3);
    }
  }

  function drawMoonPath() {
    for (let y = HORIZON + 1; y < H; y++) {
      const d = (y - HORIZON) / SEA;
      if (d < 0.3 && (y - HORIZON) % 2 === 0) continue;
      const half = pathHalf(d);
      const fade = d > 0.62 ? Math.max(0.25, 1 - (d - 0.62) / 0.38) : 1;
      const count = Math.round((2.5 + d * 7) * fade);
      for (let i = 0; i < count; i++) {
        const u = (random() + random() + random()) / 1.5 - 1;
        const run = 1 + Math.round(random() * (1 + d * 6));
        const cx = MOON.x + u * half;
        const e = Math.abs(u);
        const c =
          e < 0.32 && random() < 0.8 * fade
            ? C.moon
            : e < 0.7 && random() < 0.4 + fade * 0.5
              ? C.blueLight
              : C.halo;
        span(cx - run / 2, cx + run / 2 - 1, y, c);
      }
    }
    span(MOON.x - 4, MOON.x + 3, HORIZON + 1, C.moon);
    span(MOON.x - 7, MOON.x + 6, HORIZON + 3, C.blueLight);
  }

  function drawSparkles() {
    for (let i = 0; i < 26; i++) {
      const nearPath = i < 14;
      const d = 0.08 + random() * 0.8;
      const x = nearPath
        ? MOON.x + (random() * 2 - 1) * pathHalf(d) * 2.2
        : random() * W;
      const y = HORIZON + 2 + Math.round(d * (SEA - 4));
      put(x, y, random() < 0.5 ? C.white : C.blueLight);
    }
  }

  function drawMilkyWay() {
    for (let y = 0; y < HORIZON - 20; y++) {
      const v = y / HORIZON;
      for (let x = 0; x < W; x++) {
        const center = 118 - x * 0.34 + (noise(x / 44, 0.5, 77) - 0.5) * 14;
        const off = Math.abs(y - center) / 20;
        if (off > 1) continue;
        const moon = distance(x, y, MOON.x, MOON.y) / (MOON.r * 3.4);
        if (moon < 1) continue;
        const fade = Math.min(1, (330 - x) / 90) * Math.min(1, moon - 1 + 0.3);
        if (fade <= 0) continue;
        const cloud = noise(x / 22, y / 12, 501);
        const k = smooth(1 - off) * cloud * fade;
        if (k < 0.2) continue;
        const glow = Math.max(0, 1 - distance(x, y, MOON.x, MOON.y) / 130);
        const horizon = Math.exp(-(HORIZON - y) / 16) * 0.2;
        const base = Math.pow(v, 1.25) * 0.8 + horizon + glow * glow * 0.16;
        put(x, y, band(SKY, base + k * 0.2, x, y));
      }
    }
    for (let i = 0; i < 90; i++) {
      const x = Math.floor(random() * 330);
      const center = 118 - x * 0.34 + (noise(x / 44, 0.5, 77) - 0.5) * 14;
      const y = Math.round(center + (random() + random() - 1) * 16);
      if (y < 0 || y > HORIZON - 20) continue;
      put(x, y, STAR[2]);
    }
  }

  function drawLighthouse() {
    const { x: cx, base } = LIGHTHOUSE;
    const LIT = ["#b4c6de", "#21436f"];
    const SHADE = ["#6c84a6", "#142c50"];
    const lit = inks(LIT);
    const shade = inks(SHADE);
    for (let y = base; y >= base - 13; y--) {
      const half = y > base - 7 ? 3 : 2;
      const stripe = Math.floor((base - y) / 4) % 2;
      for (let x = cx - half; x <= cx + half; x++) {
        put(x, y, x >= cx ? lit[stripe] : shade[stripe]);
      }
    }
    const frame = ink("#0a1830");
    const lamp = ink("#ffe3a3");
    span(cx - 3, cx + 3, base - 14, frame);
    for (let y = base - 17; y <= base - 15; y++) {
      put(cx - 2, y, frame);
      put(cx + 2, y, frame);
      span(cx - 1, cx + 1, y, lamp);
    }
    span(cx - 2, cx + 2, base - 18, frame);
    span(cx - 1, cx + 1, base - 19, frame);
    put(cx, base - 20, frame);
    put(cx + 1, base - 19, C.farRim);
    span(cx - 6, cx + 6, base + 1, C.near);
  }

  function drawBoat(bx) {
    const hull = ink("#040b18");
    const sail = ink("#0b1a34");
    const lamp = ink("#ffd98a");
    span(bx - 4, bx + 4, HORIZON - 1, hull);
    span(bx - 3, bx + 3, HORIZON - 2, hull);
    for (let y = HORIZON - 10; y <= HORIZON - 3; y++) put(bx, y, hull);
    for (let y = HORIZON - 9; y <= HORIZON - 4; y++) {
      span(bx - Math.round((y - HORIZON + 10) * 0.55), bx - 1, y, sail);
      span(bx + 1, bx + Math.round((y - HORIZON + 10) * 0.3), y, sail);
    }
    put(bx, HORIZON - 11, lamp);
    put(bx, HORIZON + 3, C.reflectFar);
    put(bx, HORIZON + 5, C.halo);
  }

  drawSky();
  drawMilkyWay();
  drawStars();
  drawMoon();
  const haze = ridge([
    [196, 72, 11, 0.5],
    [300, 58, 8, 0.4],
    [404, 52, 15, 0.6],
  ]);
  const far = ridge([
    [66, 76, 36, 0.25],
    [140, 46, 18, 0.6],
    [226, 34, 10, 0.5],
    [462, 62, 26, 0.8],
  ]);
  const near = ridge([
    [26, 44, 21, 0.45],
    [112, 24, 9, 0.5],
    [100, 22, 17, 0.5],
    [476, 30, 13, 0.6],
  ]);
  for (let x = LIGHTHOUSE.x - 6; x <= LIGHTHOUSE.x + 6; x++) {
    near[x] = LIGHTHOUSE.base + 1;
  }
  drawRidge(haze, C.haze, C.hazeRim);
  drawRidge(far, C.far, C.farRim);
  drawRidge(near, C.near, C.nearRim);
  drawLighthouse();
  drawWater();
  drawBoat(BOAT_X);
  drawReflection(haze, C.reflectFar);
  drawReflection(far, C.reflectFar);
  drawReflection(near, C.reflectNear);
  drawWaves();
  drawMoonPath();
  drawSparkles();
  return art;
}

function gradient(art, y0, y1, colors, shade) {
  for (let y = y0; y < y1; y++) {
    for (let x = 0; x < art.W; x++) {
      art.put(x, y, band(colors, shade(x, y), x, y));
    }
  }
}

function stars(art, count, bottom, levels, keepOut) {
  for (let i = 0; i < count; i++) {
    const x = Math.floor(art.random() * art.W);
    const y = Math.floor((1 - Math.sqrt(art.random())) * bottom);
    const roll = art.random();
    if (keepOut(x, y)) continue;
    art.put(x, y, levels[roll < 0.12 ? 0 : roll < 0.4 ? 1 : 2]);
  }
}

function orb(art, cx, cy, r, colors) {
  const outer = Math.round(r * 2.3);
  for (let y = -outer; y <= outer; y++) {
    for (let x = -outer; x <= outer; x++) {
      const d = Math.sqrt(x * x + y * y);
      if (d <= r || d > outer) continue;
      const k = 1 - (d - r) / (outer - r);
      const t = threshold(x + 64, y + 64);
      if (k > 0.62 && k * k > t + 0.18) art.put(cx + x, cy + y, colors.halo);
      else if (k * k * 1.1 > t) art.put(cx + x, cy + y, colors.haloOuter);
    }
  }
  const off = r * 0.42;
  for (let y = -r; y <= r; y++) {
    for (let x = -r; x <= r; x++) {
      if (x * x + y * y > r * r + r * 0.4) continue;
      const lit = (x + off) * (x + off) + (y + off) * (y + off);
      const edge = r * r * 1.22;
      let c = lit <= edge ? colors.core : colors.shade;
      if (Math.abs(lit - edge) < r * 1.6 && (x + y) & 1) c = colors.shade;
      if (lit > edge * 1.85) c = colors.deep;
      art.put(cx + x, cy + y, c);
    }
  }
}

function crests(art, top, colors, avoid) {
  const { W, H, random, span } = art;
  const sea = H - top;
  let y = top + 2;
  while (y < H) {
    const d = (y - top) / sea;
    const crest =
      colors[Math.min(colors.length - 1, Math.floor(d * colors.length))];
    const length = 1.5 + d * 8;
    let x = Math.floor(random() * 12);
    while (x < W) {
      const run = Math.max(1, Math.round(length * (0.4 + random())));
      if (!avoid(x + run / 2, y, d)) span(x, x + run - 1, y, crest);
      x += run + Math.round((6 + random() * 18) * (1 + d * 1.4));
    }
    y += 1 + Math.floor(d * 3 + d * d * 2);
  }
}

function glitter(art, cx, top, half, palette) {
  const { H, random, span } = art;
  const sea = H - top;
  for (let y = top + 1; y < H; y++) {
    const d = (y - top) / sea;
    if (d < 0.25 && (y - top) % 2 === 0) continue;
    const width = half(d);
    const count = Math.round(2 + d * 5);
    for (let i = 0; i < count; i++) {
      const u = (random() + random() + random()) / 1.5 - 1;
      const run = 1 + Math.round(random() * (1 + d * 4));
      const x = cx + u * width;
      const e = Math.abs(u);
      const c = e < 0.3 ? palette[0] : e < 0.65 ? palette[1] : palette[2];
      span(x - run / 2, x + run / 2 - 1, y, c);
    }
  }
}

function silhouette(art, base, peaks) {
  const tops = new Int16Array(art.W).fill(-1);
  for (const [cx, half, peak] of peaks) {
    let x = Math.floor(cx - half);
    while (x < cx + half) {
      const run = 2 + Math.floor(art.random() * 3);
      const u = Math.abs((x + run / 2 - cx) / half);
      const h = Math.round(
        peak * Math.max(0, 1 - u * u) * (0.88 + art.random() * 0.24),
      );
      for (let k = 0; k < run; k++, x++) {
        if (x >= 0 && x < art.W && h > 0) {
          const top = base - h;
          tops[x] = tops[x] < 0 ? top : Math.min(tops[x], top);
        }
      }
    }
  }
  return tops;
}

function dusk() {
  const art = canvas(240, 135, 2207);
  const { W, H, ink, inks, put, span, random } = art;
  const HORIZON = 86;
  const SUN = { x: 66, y: HORIZON + 2, r: 13 };
  const SKY = inks([
    "#040b18",
    "#061021",
    "#08172d",
    "#0b1f3d",
    "#10295a",
    "#173775",
    "#22478d",
    "#3157a0",
    "#4867b0",
    "#6b7fc2",
    "#9a9fd4",
  ]);
  const SEA = inks([
    "#33539c",
    "#253f80",
    "#1a3168",
    "#122653",
    "#0c1c40",
    "#08142f",
    "#050e20",
  ]);
  const STAR = inks(["#eef4fa", "#9fb7d6", "#4b6b96"]);
  const C = {
    sun: ink("#f4f6fc"),
    sunShade: ink("#dfe3f6"),
    sunDeep: ink("#c6cdee"),
    halo: ink("#b4b9e4"),
    haloOuter: ink("#8a93cf"),
    cloud: ink("#0d2147"),
    cloudMid: ink("#1a3168"),
    cloudLit: ink("#6b7fc2"),
    cloudBright: ink("#b4b9e4"),
    land: ink("#07122a"),
    landRim: ink("#26407e"),
    reflect: ink("#0c1c40"),
    crestNear: ink("#4867b0"),
    crestMid: ink("#3a5aa6"),
    crestFar: ink("#2d4c95"),
    bird: ink("#0a1733"),
    fin: ink("#050c1c"),
    finRim: ink("#9a9fd4"),
  };

  gradient(art, 0, HORIZON, SKY, (x, y) => {
    const v = y / HORIZON;
    const glow = Math.max(
      0,
      1 - distance(x, y * 1.6, SUN.x, SUN.y * 1.6) / 150,
    );
    return Math.pow(v, 1.6) * 0.8 + glow * glow * 0.42;
  });
  stars(art, 70, 34, STAR, (x, y) => distance(x, y, SUN.x, SUN.y) < 60);

  orb(art, SUN.x, SUN.y, SUN.r, {
    core: C.sun,
    shade: C.sunShade,
    deep: C.sunDeep,
    halo: C.halo,
    haloOuter: C.haloOuter,
  });

  const clouds = [
    [156, 20, 40, 2],
    [210, 30, 30, 1],
    [40, 34, 34, 1],
    [122, 44, 58, 2],
    [206, 56, 46, 2],
    [22, 58, 40, 1],
    [104, 66, 64, 1],
    [168, 74, 34, 0],
  ];
  for (const [cx, cy, length, thick] of clouds) {
    const near = Math.max(0, 1 - distance(cx, cy, SUN.x, SUN.y) / 120);
    const lit = near > 0.35 ? C.cloudBright : C.cloudLit;
    const body = cy > 60 ? C.cloudMid : C.cloud;
    const rows = thick + 2;
    for (let row = 0; row <= rows; row++) {
      const k = row / rows;
      const half = (length / 2) * (0.35 + 0.65 * Math.sqrt(k));
      const lean = (hash(cx * 7 + row) - 0.5) * 5 + (1 - k) * length * 0.12;
      span(cx - half + lean, cx + half + lean * 0.4, cy - rows + row, body);
    }
    span(cx - length / 2 + 2, cx + length / 2 - 3, cy + 1, lit);
    if (near > 0.2)
      span(cx - length / 4, cx + length / 5, cy + 1, C.cloudBright);
    span(cx - length / 2 + 7, cx + length / 2 - 9, cy + 2, lit);
  }

  const land = silhouette(art, HORIZON, [
    [206, 40, 13],
    [236, 16, 8],
    [170, 16, 4],
  ]);
  for (let x = 0; x < W; x++) {
    if (land[x] < 0) continue;
    for (let y = land[x]; y < HORIZON; y++) put(x, y, C.land);
    if (x > 0 && land[x - 1] >= 0 && land[x - 1] > land[x])
      put(x, land[x], C.landRim);
    else put(x, land[x], C.landRim);
  }

  gradient(art, HORIZON, H, SEA, (x, y) => {
    const d = (y - HORIZON) / (H - HORIZON);
    const near = Math.max(0, 1 - Math.abs(x - SUN.x) / (30 + d * 40));
    return d * 1.05 - near * (1 - d) * 0.35;
  });
  span(0, W - 1, HORIZON, C.crestFar);
  span(SUN.x - 30, SUN.x + 30, HORIZON, C.haloOuter);
  span(SUN.x - 14, SUN.x + 14, HORIZON, C.halo);
  for (let x = 0; x < W; x++) {
    if (land[x] < 0) continue;
    const length = Math.round((HORIZON - land[x]) * 0.7);
    for (let j = 1; j <= length; j += 2) {
      if (hash(x * 13 + j * 71) < 0.15 + j / length / 3) continue;
      put(x + (hash(x + j * 5) < 0.2 ? 1 : 0), HORIZON + j, C.reflect);
    }
  }
  crests(
    art,
    HORIZON,
    [C.crestFar, C.crestMid, C.crestNear],
    (x, y, d) => Math.abs(x - SUN.x) < 10 + d * 30,
  );
  glitter(art, SUN.x, HORIZON, (d) => 8 + d * 26, [C.sun, C.halo, C.haloOuter]);

  const fx = 124;
  const fy = 104;
  const fin = [
    [0, 0],
    [0, 1],
    [0, 1],
    [0, 2],
    [0, 3],
    [-1, 3],
    [-2, 4],
  ];
  fin.forEach(([a, b], i) => {
    const y = fy - fin.length + i;
    span(fx + a, fx + b, y, C.fin);
    put(fx + b, y, C.finRim);
  });
  span(fx - 6, fx + 6, fy, C.haloOuter);
  span(fx - 3, fx + 2, fy, C.halo);

  const birds = [
    [118, 30],
    [127, 26],
    [134, 33],
    [110, 36],
  ];
  for (const [bx, by] of birds) {
    put(bx - 2, by - 1, C.bird);
    put(bx - 1, by, C.bird);
    put(bx, by + 1, C.bird);
    put(bx + 1, by, C.bird);
    put(bx + 2, by - 1, C.bird);
  }
  for (let i = 0; i < 12; i++) {
    const x = SUN.x + (random() * 2 - 1) * 60;
    const y = HORIZON + 3 + Math.floor(random() * (H - HORIZON - 6));
    put(x, y, random() < 0.5 ? C.sun : C.halo);
  }
  return art;
}

function breach() {
  const art = canvas(240, 135, 4409);
  const { W, H, ink, inks, put, span, get, random } = art;
  const HORIZON = 74;
  const SURFACE = 106;
  const MOON = { x: 38, y: 26, r: 11 };
  const SKY = inks([
    "#02060f",
    "#030913",
    "#050d1c",
    "#071226",
    "#091831",
    "#0b1f3d",
    "#0e274b",
    "#11305a",
  ]);
  const WATER = inks([
    "#0f3060",
    "#0c2851",
    "#0a2143",
    "#081a37",
    "#06142b",
    "#040e20",
  ]);
  const STAR = inks(["#eef4fa", "#9fb7d6", "#4b6b96"]);
  const C = {
    moon: ink("#e4edf7"),
    moonShade: ink("#c3d3e7"),
    moonDeep: ink("#a7bcd9"),
    halo: ink("#2a63ad"),
    haloOuter: ink("#1b4a8a"),
    far: ink("#0a1d3a"),
    farRim: ink("#18396a"),
    crest: ink("#1d4f8f"),
    crestFar: ink("#143c6f"),
    white: ink("#eef4fa"),
    foam: ink("#9fb7d6"),
    blueLight: ink("#5aa2ff"),
    back: ink("#153a6a"),
    sheen: ink("#1d4f8f"),
    lateral: ink("#0e274b"),
    belly: ink("#c3d3e7"),
    bellyShade: ink("#8ea6c9"),
    bellyEdge: ink("#5d79a6"),
    rim: ink("#5aa2ff"),
    eye: ink("#02060f"),
    gill: ink("#0a1f3d"),
    deep: ink("#06142b"),
    deepBelly: ink("#123766"),
    ripple: ink("#18467f"),
  };

  gradient(art, 0, HORIZON, SKY, (x, y) => {
    const v = y / HORIZON;
    const glow = Math.max(0, 1 - distance(x, y, MOON.x, MOON.y) / 90);
    return v * (0.6 + 0.4 * v) + glow * glow * 0.2;
  });
  stars(
    art,
    120,
    HORIZON - 10,
    STAR,
    (x, y) => distance(x, y, MOON.x, MOON.y) < 28,
  );
  orb(art, MOON.x, MOON.y, MOON.r, {
    core: C.moon,
    shade: C.moonShade,
    deep: C.moonDeep,
    halo: C.halo,
    haloOuter: C.haloOuter,
  });
  const land = silhouette(art, HORIZON, [
    [212, 30, 9],
    [180, 14, 4],
  ]);
  for (let x = 0; x < W; x++) {
    if (land[x] < 0) continue;
    for (let y = land[x]; y < HORIZON; y++) put(x, y, C.far);
    put(x, land[x], C.farRim);
  }
  gradient(art, HORIZON, H, WATER, (x, y) => {
    const d = (y - HORIZON) / (H - HORIZON);
    const near = Math.max(0, 1 - Math.abs(x - MOON.x) / (24 + d * 30));
    return d - near * (1 - d) * 0.3;
  });
  span(0, W - 1, HORIZON, C.crestFar);
  crests(art, HORIZON, [C.crestFar, C.crest, C.crest], () => false);
  glitter(art, MOON.x, HORIZON, (d) => 5 + d * 18, [
    C.moon,
    C.blueLight,
    C.halo,
  ]);

  const P0 = [60, 152];
  const P1 = [92, 42];
  const P2 = [190, 30];
  const at = (t) => [
    (1 - t) * (1 - t) * P0[0] + 2 * t * (1 - t) * P1[0] + t * t * P2[0],
    (1 - t) * (1 - t) * P0[1] + 2 * t * (1 - t) * P1[1] + t * t * P2[1],
  ];
  const frame = (t) => {
    const dx = 2 * (1 - t) * (P1[0] - P0[0]) + 2 * t * (P2[0] - P1[0]);
    const dy = 2 * (1 - t) * (P1[1] - P0[1]) + 2 * t * (P2[1] - P1[1]);
    const length = Math.hypot(dx, dy);
    return {
      tx: dx / length,
      ty: dy / length,
      nx: dy / length,
      ny: -dx / length,
    };
  };
  const half = (t) =>
    t < 0.55
      ? 2.5 + 11.5 * smooth(t / 0.55)
      : 14 * Math.pow(Math.max(0, 1 - Math.pow((t - 0.55) / 0.45, 1.7)), 0.62);
  const point = (t, s) => {
    const [x, y] = at(t);
    const f = frame(t);
    return [x + f.nx * s, y + f.ny * s];
  };
  const waterline = (x) => SURFACE + Math.round(Math.sin(x * 0.21) * 1.2);

  const best = new Float32Array(W * H).fill(9);
  const body = new Float32Array(W * H).fill(NaN);
  const along = new Float32Array(W * H);
  for (let t = 0; t <= 1; t += 0.0015) {
    const w = half(t);
    for (let s = -w; s <= w; s += 0.35) {
      const [x, y] = point(t, s);
      const px = Math.round(x);
      const py = Math.round(y);
      if (px < 0 || py < 0 || px >= W || py >= H) continue;
      const d = Math.hypot(x - px, y - py);
      const i = py * W + px;
      if (d < best[i]) {
        best[i] = d;
        body[i] = s / Math.max(w, 0.5);
        along[i] = t;
      }
    }
  }

  const fins = [
    [
      point(0.47, half(0.47) - 1),
      point(0.62, half(0.62) - 1),
      point(0.5, half(0.5) + 17),
    ],
    [
      point(0.62, -half(0.62) + 2),
      point(0.71, -half(0.71) + 2),
      point(0.6, -half(0.6) - 15),
    ],
  ];
  const finApex = fins.map(([a, b, apex]) => {
    const f = frame(0.55);
    return [apex[0] - f.tx * 7, apex[1] - f.ty * 7];
  });
  function inside(px, py, a, b, c) {
    const s = (p, q, r) =>
      (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    const p = [px, py];
    const d1 = s(a, b, p);
    const d2 = s(b, c, p);
    const d3 = s(c, a, p);
    return !((d1 < 0 || d2 < 0 || d3 < 0) && (d1 > 0 || d2 > 0 || d3 > 0));
  }
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      for (let k = 0; k < fins.length; k++) {
        const [a, b] = fins[k];
        if (!Number.isNaN(body[i]) && Math.abs(body[i]) < 0.9) continue;
        if (inside(x, y, a, b, finApex[k])) {
          body[i] = k === 0 ? 2 : -2;
          along[i] = 0.55;
        }
      }
    }
  }

  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      const u = body[i];
      if (Number.isNaN(u)) continue;
      const under = y > waterline(x);
      let c;
      if (u === 2) c = C.back;
      else if (u === -2) c = C.back;
      else {
        const w = half(along[i]);
        if (u > 1 - 1.3 / Math.max(w, 1)) c = C.rim;
        else if (u > 0.5) c = (x + y) & 1 ? C.sheen : C.back;
        else if (u > 0.05) c = C.back;
        else if (u > -0.12) c = C.lateral;
        else if (u > -0.7) c = C.belly;
        else if (u > -1 + 1.3 / Math.max(w, 1)) c = C.bellyShade;
        else c = C.bellyEdge;
      }
      if (under) {
        if ((x + y) & 1 || y > waterline(x) + 10 + hash(x) * 6) continue;
        c = u > -0.12 ? C.deep : C.deepBelly;
      }
      put(x, y, c);
    }
  }
  for (let y = 0; y < H; y++) {
    for (let x = 0; x < W; x++) {
      const i = y * W + x;
      if (Math.abs(body[i]) !== 2 || y > waterline(x)) continue;
      const left = body[i - 1];
      const up = body[i - W];
      if (body[i] === 2 && (Number.isNaN(left) || Number.isNaN(up)))
        put(x, y, C.rim);
      if (body[i] === -2 && Number.isNaN(body[i + W])) put(x, y, C.sheen);
    }
  }

  const [ex, ey] = point(0.9, half(0.9) * 0.22);
  span(ex - 1, ex, ey, C.eye);
  span(ex - 1, ex, ey + 1, C.eye);
  put(ex - 1, ey, C.white);
  for (const t of [0.74, 0.765, 0.79, 0.815]) {
    const w = half(t);
    for (let s = -0.08 * w; s <= 0.42 * w; s += 0.5) {
      const [x, y] = point(t, s);
      put(x, y, C.gill);
    }
  }
  for (let t = 0.86; t <= 0.985; t += 0.006) {
    const w = half(t);
    const [x, y] = point(t, -0.34 * w);
    put(x, y, C.eye);
    if (Math.round(t * 1000) % 18 < 6) {
      const [tx, ty] = point(t, -0.34 * w - 1);
      put(tx, ty, C.white);
    }
  }

  const entry = at(0.235);
  for (const [rx, ry, c] of [
    [46, 7, C.ripple],
    [32, 5, C.crest],
    [64, 9, C.crestFar],
  ]) {
    for (let a = 0; a < Math.PI * 2; a += 0.012) {
      const x = entry[0] + Math.cos(a) * rx;
      const y = SURFACE + 2 + Math.sin(a) * ry;
      if (Math.sin(a) < -0.2) continue;
      if (hash(Math.round(a * 400) + rx) < 0.3) continue;
      if (
        Number.isNaN(body[Math.round(y) * W + Math.round(x)]) ||
        y > waterline(x)
      )
        put(x, y, c);
    }
  }
  for (let x = entry[0] - 30; x <= entry[0] + 30; x++) {
    const e = Math.abs(x - entry[0]) / 30;
    const lift = Math.round((1 - e) * 4 * hash(Math.round(x) * 17));
    const y = waterline(x) - lift;
    for (let k = 0; k <= lift; k++) {
      const c =
        k === lift ? (e < 0.6 ? C.white : C.foam) : e < 0.5 ? C.foam : C.crest;
      if (hash(Math.round(x) * 3 + k) < 0.2 + e * 0.5) continue;
      put(x, y + k, c);
    }
  }
  for (let i = 0; i < 110; i++) {
    const a = -Math.PI * (0.08 + random() * 0.84);
    const r = 5 + Math.pow(random(), 0.7) * 34;
    const x = entry[0] + Math.cos(a) * r * 1.2;
    const y = SURFACE - 2 + Math.sin(a) * r * 0.9;
    if (!Number.isNaN(body[Math.round(y) * W + Math.round(x)])) continue;
    const roll = random();
    const c = roll < 0.35 ? C.white : roll < 0.7 ? C.foam : C.blueLight;
    put(x, y, c);
    if (r < 18 && random() < 0.35) put(x + 1, y, c);
  }
  for (let t = 0.26; t < 0.5; t += 0.012) {
    const w = half(t);
    const [x, y] = point(t, -w - 1 - random() * 2);
    const drop = 1 + Math.floor(random() * 6);
    if (random() < 0.5) put(x, y + drop, random() < 0.5 ? C.white : C.foam);
  }
  for (let i = 0; i < 20; i++) {
    const x = MOON.x + (random() * 2 - 1) * 26;
    const y = HORIZON + 3 + Math.floor(random() * (SURFACE - HORIZON - 4));
    if (get(x, y) === C.back) continue;
    put(x, y, random() < 0.5 ? C.white : C.blueLight);
  }
  return art;
}

function isle() {
  const art = canvas(240, 135, 6007);
  const { W, H, ink, inks, put, span, get, random } = art;
  const HORIZON = 114;
  const MOON = { x: 202, y: 24, r: 8 };
  const SKY = inks([
    "#02060f",
    "#030913",
    "#050d1c",
    "#071226",
    "#091831",
    "#0b1f3d",
    "#0e274b",
    "#11305a",
    "#153a6a",
  ]);
  const WATER = inks(["#0c2851", "#0a2143", "#081a37", "#06142b", "#040e20"]);
  const STAR = inks(["#eef4fa", "#9fb7d6", "#4b6b96"]);
  const C = {
    moon: ink("#e4edf7"),
    moonShade: ink("#c3d3e7"),
    moonDeep: ink("#a7bcd9"),
    halo: ink("#2a63ad"),
    haloOuter: ink("#1b4a8a"),
    top: ink("#2a63ad"),
    topLit: ink("#5aa2ff"),
    topDark: ink("#1b4a8a"),
    rock: ink("#0a1d3a"),
    rockLit: ink("#18396a"),
    rockDark: ink("#06132a"),
    strata: ink("#0e274b"),
    tree: ink("#0b2550"),
    treeLit: ink("#1d4f8f"),
    trunk: ink("#06132a"),
    tower: ink("#0e274b"),
    towerLit: ink("#18467f"),
    lamp: ink("#eef4fa"),
    beam: ink("#143c6f"),
    fall: ink("#9fb7d6"),
    fallBlue: ink("#5aa2ff"),
    mist: ink("#1b4a8a"),
    cloud: ink("#0c2245"),
    cloudLit: ink("#18467f"),
    crest: ink("#1d4f8f"),
    reflect: ink("#071a36"),
  };

  gradient(art, 0, HORIZON, SKY, (x, y) => {
    const v = y / HORIZON;
    const glow = Math.max(0, 1 - distance(x, y, 118, 64) / 120);
    return v * (0.55 + 0.4 * v) + glow * glow * 0.22;
  });
  stars(
    art,
    150,
    HORIZON - 20,
    STAR,
    (x, y) => distance(x, y, MOON.x, MOON.y) < 22,
  );
  orb(art, MOON.x, MOON.y, MOON.r, {
    core: C.moon,
    shade: C.moonShade,
    deep: C.moonDeep,
    halo: C.halo,
    haloOuter: C.haloOuter,
  });

  const LAMP = [148, 24];
  for (let y = 0; y < 60; y++) {
    for (let x = 0; x < LAMP[0] - 3; x++) {
      const dx = LAMP[0] - x;
      const off = Math.abs(y - LAMP[1] + dx * 0.06) / (1 + dx * 0.14);
      if (off > 1) continue;
      const fade = (1 - dx / 150) * (1 - off * off) * 0.75;
      if (fade > threshold(x, y) && get(x, y) !== STAR[0]) put(x, y, C.beam);
    }
  }

  const left = 84;
  const right = 162;
  const surface = new Int16Array(W).fill(-1);
  const bottom = new Int16Array(W).fill(-1);
  let x = left;
  while (x <= right) {
    const run = 2 + Math.floor(random() * 4);
    const u = (x + run / 2 - (left + right) / 2) / ((right - left) / 2);
    const top = 46 + Math.round(Math.pow(Math.abs(u), 4) * 4 + random() * 1.4);
    const depth = Math.round(
      46 *
        Math.pow(Math.max(0, 1 - Math.abs(u) * 1.02), 1.25) *
        (0.85 + random() * 0.3),
    );
    for (let k = 0; k < run && x <= right; k++, x++) {
      surface[x] = top;
      bottom[x] = top + 4 + depth;
    }
  }
  for (let col = left; col <= right; col++) {
    for (let y = surface[col]; y <= bottom[col]; y++) {
      const down = y - surface[col];
      let c = down < 7 ? C.strata : C.rock;
      if (y > bottom[col] - 3) c = C.rockDark;
      if (col > right - 3 + down * 0.12) c = C.rockLit;
      if (down > 9 && hash(col * 17 + y * 3) < 0.04) c = C.strata;
      put(col, y, c);
    }
    put(col, surface[col], C.topLit);
    put(col, surface[col] + 1, C.top);
    put(col, surface[col] + 2, col & 1 ? C.top : C.topDark);
    if (hash(col * 31) < 0.4) put(col, surface[col] + 3, C.topDark);
    put(col, bottom[col], C.rockDark);
  }

  function tree(tx, ty, height) {
    for (let y = 0; y < height; y++) {
      const w = Math.floor((y + 2) / 2) - (y % 3 === 0 && y > 2 ? 1 : 0);
      span(tx - w, tx + w, ty - height + y, C.tree);
      put(tx + w, ty - height + y, C.treeLit);
    }
    span(tx, tx, ty, C.trunk);
    put(tx, ty + 1, C.trunk);
  }
  tree(95, surface[95] - 1, 19);
  tree(104, surface[104] - 1, 14);
  tree(113, surface[113] - 1, 10);
  tree(126, surface[126] - 1, 8);

  const base = surface[148];
  for (let y = LAMP[1] + 3; y < base; y++) {
    const w = y < LAMP[1] + 6 ? 1 : 2;
    span(LAMP[0] - w, LAMP[0] + w, y, C.tower);
    put(LAMP[0] + w, y, C.towerLit);
    if ((y - LAMP[1]) % 6 === 0) span(LAMP[0] - w, LAMP[0] + w, y, C.towerLit);
  }
  span(LAMP[0] - 2, LAMP[0] + 2, LAMP[1] + 2, C.towerLit);
  span(LAMP[0] - 1, LAMP[0] + 1, LAMP[1], C.lamp);
  span(LAMP[0] - 1, LAMP[0] + 1, LAMP[1] + 1, C.lamp);
  put(LAMP[0], LAMP[1] - 1, C.towerLit);
  put(LAMP[0], LAMP[1] - 2, C.tower);
  put(LAMP[0] - 2, LAMP[1], C.halo);
  put(LAMP[0] - 2, LAMP[1] + 1, C.halo);
  put(LAMP[0] + 2, LAMP[1], C.halo);
  put(LAMP[0] + 2, LAMP[1] + 1, C.halo);

  const fall = right + 1;
  for (let y = surface[right] + 1; y < HORIZON; y++) {
    for (let k = 0; k < 3; k++) {
      const h = hash(y * 7 + k * 131);
      const c = (y + k * 3) % 5 === 0 ? C.lamp : h < 0.5 ? C.fall : C.fallBlue;
      if (y > HORIZON - 30 && h < (y - HORIZON + 30) / 40) continue;
      put(fall + k + (y > surface[right] + 3 ? 0 : -1), y, c);
    }
  }
  for (let y = HORIZON - 8; y < HORIZON + 6; y++) {
    for (let x2 = fall - 10; x2 < fall + 14; x2++) {
      const d = distance(x2, y, fall + 1, HORIZON) / 11;
      if (d < 1 && 1 - d > threshold(x2, y) + 0.15)
        put(x2, y, d < 0.45 ? C.fall : C.mist);
    }
  }

  for (const [rx, ry, rw, rh] of [
    [58, 70, 10, 6],
    [184, 84, 7, 4],
    [70, 96, 5, 3],
    [200, 56, 4, 3],
  ]) {
    for (let y = 0; y < rh; y++) {
      const inset = Math.floor((y * y) / rh) + (y > 0 ? 1 : 0);
      span(rx + inset, rx + rw - inset, ry + y, y === 0 ? C.top : C.rock);
      if (y > 0) put(rx + rw - inset, ry + y, C.rockLit);
    }
    span(rx, rx + rw, ry - 1, C.topLit);
  }

  for (const [cx, cy, length] of [
    [64, 104, 60],
    [182, 100, 50],
    [126, 108, 40],
  ]) {
    span(cx - length / 2 + 4, cx + length / 2 - 6, cy - 1, C.cloudLit);
    span(cx - length / 2, cx + length / 2, cy, C.cloud);
    span(cx - length / 2 + 6, cx + length / 2 - 4, cy + 1, C.cloud);
  }

  gradient(art, HORIZON, H, WATER, (x2, y) => {
    const d = (y - HORIZON) / (H - HORIZON);
    const near = Math.max(0, 1 - Math.abs(x2 - MOON.x) / 30);
    return d - near * (1 - d) * 0.3;
  });
  span(0, W - 1, HORIZON, C.crest);
  for (let col = left; col <= right; col++) {
    for (let j = 2; j < H - HORIZON; j += 2) {
      if (hash(col * 11 + j * 37) < 0.35 + j / 30) continue;
      put(col, HORIZON + j, C.reflect);
    }
  }
  crests(art, HORIZON, [C.crest], () => false);
  glitter(art, MOON.x, HORIZON, (d) => 4 + d * 10, [
    C.moon,
    C.fallBlue,
    C.halo,
  ]);
  return art;
}

function storm() {
  const art = canvas(240, 135, 8111);
  const { W, H, ink, inks, put, span, get, random } = art;
  const HORIZON = 92;
  const SKY = inks([
    "#02060f",
    "#030913",
    "#050d1c",
    "#071226",
    "#091831",
    "#0b1f3d",
    "#0e274b",
  ]);
  const CLOUD = inks(["#050d1c", "#081530", "#0b1f3d", "#11305a", "#1b4a8a"]);
  const WATER = inks(["#0a2143", "#081a37", "#06142b", "#040e20", "#030a17"]);
  const C = {
    bolt: ink("#eef4fa"),
    boltGlow: ink("#5aa2ff"),
    rain: ink("#18467f"),
    rainLit: ink("#2a63ad"),
    wave: ink("#0c2851"),
    waveLit: ink("#1d4f8f"),
    foam: ink("#9fb7d6"),
    white: ink("#eef4fa"),
    fin: ink("#030812"),
    finRim: ink("#5aa2ff"),
    trough: ink("#05112a"),
  };
  const BOLT_X = 156;

  gradient(art, 0, HORIZON, SKY, (x, y) => {
    const glow = Math.max(0, 1 - distance(x, y * 1.5, BOLT_X, 96) / 110);
    return (y / HORIZON) * 0.55 + glow * glow * 0.75;
  });

  const bolt = [];
  let bx = BOLT_X;
  let by = 20;
  while (by < HORIZON) {
    const step = 3 + Math.floor(random() * 4);
    const drift = Math.round((random() - 0.6) * 5);
    for (let k = 0; k < step; k++)
      bolt.push([Math.round(bx + (drift * k) / step), by + k]);
    bx += drift;
    by += step;
  }
  const branch = [];
  let cx = bolt[30][0];
  let cy = bolt[30][1];
  for (let k = 0; k < 16; k++) {
    cx += random() < 0.7 ? 1 : 0;
    cy += 1;
    branch.push([cx, cy]);
  }
  for (const [x, y] of [...bolt, ...branch]) {
    put(x - 1, y, C.boltGlow);
    put(x + 1, y, C.boltGlow);
  }
  for (const [x, y] of bolt) put(x, y, C.bolt);
  for (const [x, y] of branch) put(x, y, C.bolt);

  const cover = (x, y) =>
    noise(x / 26, y / 10, 11) * 0.6 +
    noise(x / 9, y / 5, 23) * 0.3 +
    noise(x / 4, y / 3, 37) * 0.1 +
    0.2 -
    Math.max(0, (y - 34 - noise(x / 14, 0.5, 51) * 12) / 14) * 0.6;
  for (let y = 0; y < 64; y++) {
    for (let x = 0; x < W; x++) {
      const v = cover(x, y);
      if (v < 0.42) continue;
      const glow = Math.max(0, 1 - distance(x, y, BOLT_X, 44) / 80);
      const edge = cover(x, y + 3) < 0.42;
      const level =
        (v - 0.42) * 1.6 + glow * glow * 0.7 + (edge ? 0.15 + glow * 0.9 : 0);
      put(x, y, band(CLOUD, clamp(level, 0, 1), x, y));
    }
  }

  gradient(art, HORIZON, H, WATER, (x, y) => {
    const d = (y - HORIZON) / (H - HORIZON);
    const near = Math.max(0, 1 - Math.abs(x - bx) / 40);
    return d - near * (1 - d) * 0.4;
  });
  span(0, W - 1, HORIZON, C.waveLit);
  span(bx - 8, bx + 8, HORIZON, C.boltGlow);
  span(bx - 3, bx + 3, HORIZON, C.white);
  for (let y = HORIZON + 1; y < H; y += 2) {
    const d = (y - HORIZON) / (H - HORIZON);
    for (let i = 0; i < 3; i++) {
      const x = bx + (random() * 2 - 1) * (4 + d * 20);
      span(
        x,
        x + 1 + Math.floor(random() * 3),
        y,
        random() < 0.4 ? C.white : C.boltGlow,
      );
    }
  }

  const rows = [
    [98, 3, 22, 0.2],
    [106, 4, 30, 1.7],
    [117, 6, 40, 3.1],
    [130, 8, 52, 0.9],
  ];
  for (const [base, amp, period, phase] of rows) {
    for (let x = 0; x < W; x++) {
      const s = Math.sin((x / period) * Math.PI * 2 + phase);
      const h = Math.round(amp * Math.pow((s + 1) / 2, 2.2));
      const top = base - h;
      for (let y = top; y < Math.min(H, base + amp); y++) {
        put(x, y, y === top ? C.waveLit : y < top + 2 ? C.wave : get(x, y));
      }
      const near = Math.max(0, 1 - Math.abs(x - bx) / 70);
      if (h >= amp - 1 && hash(x * 29 + base) < 0.55 + near * 0.4) {
        put(x, top, near > 0.4 ? C.white : C.foam);
        if (hash(x + base * 3) < 0.35) put(x, top - 1, C.foam);
      }
      if (s < -0.6 && hash(x * 3 + base) < 0.4) put(x, base + 1, C.trough);
    }
  }

  const fx = 86;
  const fy = 118;
  const fin = [
    [0, 0],
    [0, 1],
    [0, 2],
    [0, 2],
    [0, 3],
    [0, 4],
    [0, 4],
    [-1, 5],
    [-2, 5],
    [-3, 6],
  ];
  fin.forEach(([a, b], i) => {
    const y = fy - fin.length + i;
    span(fx + a, fx + b, y, C.fin);
    put(fx + b, y, C.finRim);
  });
  span(fx - 7, fx + 7, fy, C.foam);
  span(fx - 2, fx + 3, fy, C.white);

  for (let i = 0; i < 260; i++) {
    const x = random() * (W + 40);
    const y = random() * H;
    const length = 3 + Math.floor(random() * 3);
    const lit = Math.abs(x - bx) < 50 && random() < 0.6;
    for (let k = 0; k < length; k++) {
      const px = Math.round(x - k * 0.5);
      const py = Math.round(y + k);
      const under = get(px, py);
      if (under === C.bolt || under === C.boltGlow) continue;
      put(px, py, lit ? C.rainLit : C.rain);
    }
  }
  return art;
}

function peaks() {
  const art = canvas(240, 135, 4242);
  const { W, H, ink, inks, put } = art;
  const SKY = inks([
    "#02060f",
    "#040b18",
    "#061021",
    "#08172d",
    "#0b1f3d",
    "#0e274b",
  ]);
  const C = {
    star: ink("#eef4fa"),
    starDim: ink("#5aa2ff"),
    starFaint: ink("#1d4f8f"),
    far: ink("#0a1830"),
    farLit: ink("#0f2242"),
    mid: ink("#121f37"),
    midLit: ink("#1b2d4d"),
    stone: ink("#4a5670"),
    stoneDark: ink("#323c52"),
    stoneDeep: ink("#232b3d"),
    snow: ink("#dfe6f0"),
    snowShade: ink("#8a9ab3"),
    flag: ink("#3b6cf0"),
    flagDark: ink("#2447b8"),
    pole: ink("#dfe3ea"),
  };
  const SUMMIT = { x: 172, y: 30 };

  gradient(art, 0, H, SKY, (x, y) => {
    const glow = Math.max(0, 1 - distance(x, y * 1.4, SUMMIT.x, 60) / 120);
    return (y / H) * 0.7 + glow * glow * 0.45;
  });
  stars(art, 150, 90, [C.star, C.starDim, C.starFaint], (x, y) => distance(x, y, 46, 26) < 14);
  orb(art, 46, 26, 6, {
    core: ink("#eef4fa"),
    shade: ink("#9fb7d6"),
    deep: ink("#5a7aa6"),
    halo: ink("#0e274b"),
    haloOuter: ink("#0b1f3d"),
  });

  const range = (base, height, freq, seed, body, lit) => {
    for (let x = 0; x < W; x++) {
      const n = noise(x * freq, 0, seed) * 0.7 + noise(x * freq * 2.7, 1, seed + 1) * 0.3;
      const top = Math.round(base - n * height);
      for (let y = top; y < H; y++) put(x, y, y - top < 2 && (x + y) % 2 === 0 ? lit : body);
    }
  };
  range(104, 44, 0.035, 21, C.far, C.farLit);
  range(122, 34, 0.05, 57, C.mid, C.midLit);

  const mountain = (sx, sy, left, right, snowLine, seed) => {
    for (let x = 0; x < W; x++) {
      const slope = x < sx ? left : right;
      const jag = Math.round((noise(x * 0.3, 0, seed) - 0.5) * 5);
      const top = x === sx ? sy : Math.max(sy + 1, Math.round(sy + Math.abs(x - sx) * slope) + jag);
      if (top >= H) continue;
      for (let y = top; y < H; y++) {
        const ridge = sx + (y - sy) * 0.32 + (noise(0, y * 0.2, seed + 7) - 0.5) * 7;
        const lit = x < ridge;
        const snowEdge = sy + snowLine + Math.round((noise(x * 0.45, 3, seed + 3) - 0.5) * 10);
        let c;
        if (y < snowEdge) c = lit ? C.snow : C.snowShade;
        else {
          const crack = noise(x * 0.18 + y * 0.12, y * 0.35, seed + 11) > 0.8;
          c = lit ? (crack ? C.stoneDark : C.stone) : crack ? C.stoneDeep : C.stoneDark;
          if (y < snowEdge + 2 && (x + y) % 2 === 0) c = lit ? C.snowShade : C.stoneDark;
        }
        put(x, y, c);
      }
    }
  };
  mountain(116, 62, 1.05, 0.95, 10, 91);
  mountain(SUMMIT.x, SUMMIT.y, 0.95, 1.1, 18, 37);

  for (let y = SUMMIT.y - 13; y < SUMMIT.y; y++) put(SUMMIT.x, y, C.pole);
  [6, 8, 9, 8, 6].forEach((len, dy) => {
    for (let i = 0; i < len; i++) {
      put(SUMMIT.x + 1 + i, SUMMIT.y - 13 + dy, i > len - 3 || dy === 4 ? C.flagDark : C.flag);
    }
  });
  return art;
}

function crcTable() {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
}
const CRC = crcTable();
function crc32(buffer) {
  let c = 0xffffffff;
  for (const byte of buffer) c = CRC[(c ^ byte) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function chunk(type, data) {
  const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function writePng(art, name, scale) {
  const { W, pixels, palette } = art;
  const width = W * scale;
  const height = art.H * scale;
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header[8] = 8;
  header[9] = 3;
  const plte = Buffer.alloc(palette.length * 3);
  palette.forEach((hex, i) => {
    plte[i * 3] = parseInt(hex.slice(1, 3), 16);
    plte[i * 3 + 1] = parseInt(hex.slice(3, 5), 16);
    plte[i * 3 + 2] = parseInt(hex.slice(5, 7), 16);
  });
  const stride = width + 1;
  const raw = Buffer.alloc(stride * height);
  for (let y = 0; y < height; y++) {
    const row = y * stride;
    if (y % scale !== 0) {
      raw[row] = 2;
      continue;
    }
    raw[row] = 1;
    const source = (y / scale) * W;
    let previous = 0;
    for (let x = 0; x < width; x++) {
      const value = pixels[source + Math.floor(x / scale)];
      raw[row + 1 + x] = (value - previous) & 0xff;
      previous = value;
    }
  }
  const output = join(outputDir, name);
  mkdirSync(dirname(output), { recursive: true });
  const png = Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("PLTE", plte),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]);
  writeFileSync(output, png);
  console.log(
    `${output} ${width}x${height}, ${palette.length} colours, ${png.length} bytes`,
  );
}

writePng(ocean(), "ocean.png", 8);
writePng(dusk(), "dusk.png", 4);
writePng(breach(), "breach.png", 4);
writePng(isle(), "isle.png", 4);
writePng(storm(), "storm.png", 4);
writePng(peaks(), "peaks.png", 4);
