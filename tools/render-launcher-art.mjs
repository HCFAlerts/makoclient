import { deflateSync } from "node:zlib";
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const W = 480;
const H = 270;
const HORIZON = 151;
const SEA = H - HORIZON;
const MOON = { x: 374, y: 62, r: 21 };

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const output = resolve(
  process.argv[2] ?? join(root, "launcher", "assets", "ocean.png"),
);
const scale = Number(process.argv[3] ?? 8);
if (!Number.isInteger(scale) || scale < 1 || scale > 16) {
  throw new Error("Scale must be an integer from 1 to 16.");
}

const palette = [];
const paletteIndex = new Map();
function ink(hex) {
  if (!paletteIndex.has(hex)) {
    paletteIndex.set(hex, palette.length);
    palette.push(hex);
  }
  return paletteIndex.get(hex);
}
const inks = (list) => list.map(ink);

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
  fin: ink("#030812"),
  finShade: ink("#0a1a33"),
};

const pixels = new Uint8Array(W * H);

function put(x, y, c) {
  x = Math.round(x);
  y = Math.round(y);
  if (x >= 0 && y >= 0 && x < W && y < H) pixels[y * W + x] = c;
}
function span(x0, x1, y, c) {
  for (let x = Math.round(x0); x <= Math.round(x1); x++) put(x, y, c);
}
function get(x, y) {
  return pixels[y * W + x];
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
const random = mulberry32(1811);

const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const threshold = (x, y) => (BAYER[(y & 3) * 4 + (x & 3)] + 0.5) / 16;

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

function drawSky() {
  for (let y = 0; y < HORIZON; y++) {
    const v = y / HORIZON;
    for (let x = 0; x < W; x++) {
      const glow = Math.max(0, 1 - distance(x, y, MOON.x, MOON.y) / 130);
      put(x, y, band(SKY, v * (0.62 + 0.38 * v) + glow * glow * 0.16, x, y));
    }
  }
}

function drawStars() {
  const clear = MOON.r * 2.7;
  const bright = [];
  for (let i = 0; i < 340; i++) {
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
  const meteor = [
    [262, 24, C.white],
    [261, 24, STAR[1]],
    [260, 25, STAR[1]],
    [259, 25, STAR[2]],
    [258, 26, STAR[2]],
    [257, 26, STAR[2]],
    [255, 27, STAR[2]],
    [253, 28, C.haloFaint],
  ];
  meteor.forEach(([x, y, c]) => put(x, y, c));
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
      if (Math.abs(lit - edge) < r * 1.6 && ((x + y) & 1)) c = C.moonShade;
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
      if (height > 4 && random() < 0.1) height += 1 + Math.floor(random() * 2);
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

function hash(n) {
  n = Math.imul(n ^ (n >>> 16), 0x45d9f3b);
  n = Math.imul(n ^ (n >>> 16), 0x45d9f3b);
  return ((n ^ (n >>> 16)) >>> 0) / 4294967296;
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

function drawFin(fx, fy) {
  const rows = [
    [-1, -1],
    [-1, 0],
    [0, 1],
    [0, 2],
    [0, 3],
    [0, 3],
    [0, 4],
    [0, 5],
    [0, 5],
    [0, 6],
    [0, 6],
    [-1, 7],
    [-2, 7],
    [-4, 8],
  ];
  for (let y = 1; y <= 3; y++) {
    span(fx - 6 + y, fx + 8 - y * 2, fy + y, C.trough);
  }
  rows.forEach(([a, b], i) => {
    const y = fy - rows.length + i;
    span(fx + a, fx + b, y, C.fin);
    if (i > 2) put(fx + a, y, C.finShade);
    put(fx + b, y, i < 4 ? C.blueLight : C.blue);
  });
  span(fx - 4, fx + 7, fy, C.blueLight);
  span(fx + 8, fx + 10, fy, C.white);
  span(fx - 8, fx - 6, fy, C.white);
  span(fx - 13, fx - 10, fy, C.blueLight);
  span(fx - 19, fx - 15, fy + 1, C.blueLight);
  span(fx - 26, fx - 22, fy + 1, C.halo);
  span(fx - 33, fx - 30, fy + 2, C.halo);
  span(fx + 10, fx + 12, fy + 1, C.blueLight);
  span(fx + 13, fx + 15, fy + 2, C.halo);
}

drawSky();
drawStars();
drawMoon();
const far = ridge([
  [66, 76, 36, 0.25],
  [140, 46, 18, 0.6],
  [226, 34, 10, 0.5],
  [462, 62, 26, 0.8],
]);
const near = ridge([
  [26, 44, 21, 0.45],
  [112, 24, 9, 0.5],
  [476, 30, 13, 0.6],
]);
drawRidge(far, C.far, C.farRim);
drawRidge(near, C.near, C.nearRim);
drawWater();
drawReflection(far, C.reflectFar);
drawReflection(near, C.reflectNear);
drawWaves();
drawMoonPath();
drawSparkles();
drawFin(368, 172);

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

const width = W * scale;
const height = H * scale;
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
mkdirSync(dirname(output), { recursive: true });
writeFileSync(
  output,
  Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("PLTE", plte),
    chunk("IDAT", deflateSync(raw, { level: 9 })),
    chunk("IEND", Buffer.alloc(0)),
  ]),
);
console.log(`${output} ${width}x${height}, ${palette.length} colours`);
