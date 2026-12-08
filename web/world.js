(function (global) {
  "use strict";

  const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
  const LITTLE = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1;

  function pack(hex) {
    const r = parseInt(hex.slice(1, 3), 16);
    const g = parseInt(hex.slice(3, 5), 16);
    const b = parseInt(hex.slice(5, 7), 16);
    return (LITTLE ? (0xff000000 | (b << 16) | (g << 8) | r) : ((r << 24) | (g << 16) | (b << 8) | 0xff)) >>> 0;
  }

  const OPAQUE_BLACK = pack("#000000");

  const SKY = [
    "#02060f", "#030814", "#040c1c", "#061126",
    "#081732", "#0b1e40", "#0e264f", "#123060", "#163b72",
  ].map(pack);
  const SURFACE_SEA = [
    "#133a72", "#0f3162", "#0c2852", "#092043", "#071836", "#051229",
  ].map(pack);
  const DEPTH_WATER = [
    "#0e3164", "#0b2854", "#092146", "#071b3a", "#061630",
    "#051228", "#040e20", "#030b1a", "#020814", "#02060f",
  ].map(pack);
  const CREST = ["#225aa0", "#1b4d8c", "#164078", "#123564", "#0e2a52"].map(pack);
  const STAR = ["#eef4fa", "#a8c2e2", "#50709c"].map(pack);

  const C_DUST = pack("#1d3a68");
  const C_MOON_GLOW_HI = pack("#2760ab");
  const C_MOON_GLOW_LO = pack("#153d75");
  const C_MOON_LIT = pack("#e6effa");
  const C_MOON_DARK = pack("#c0d2e8");
  const C_CRATER = pack("#b4c8e2");
  const C_FIN_BODY = pack("#030a18");
  const C_MAKO = pack("#0772fe");
  const C_FOAM = pack("#eef4fa");
  const C_FIN_LIGHT = pack("#5aa2ff");
  const C_FAR_ISLAND = pack("#091b36");
  const C_FAR_ISLAND_RIM = pack("#143564");
  const C_NEAR_ISLAND = pack("#051126");
  const C_NEAR_ISLAND_RIM = pack("#0e2950");
  const C_HORIZON = pack("#1f5596");
  const C_REFLECT_HI = pack("#e6effa");
  const C_REFLECT_MID = pack("#5aa2ff");
  const C_REFLECT_LO = pack("#255ca6");
  const C_UNDER_HI = pack("#5aa2ff");
  const C_UNDER_LO = pack("#1d56a3");
  const C_UNDER_BODY = pack("#103468");
  const C_RAY_HI = pack("#1c529c");
  const C_RAY_LO = pack("#123870");
  const C_MID_RIDGE = pack("#041126");
  const C_MID_RIDGE_RIM = pack("#11315f");
  const C_MID_RIDGE_FADE = pack("#040f22");
  const C_FISH = pack("#1d4e8e");
  const C_FAR_CLIFF = [pack("#051126"), pack("#030b19"), pack("#102d59")];
  const C_NEAR_CLIFF = [pack("#030a18"), pack("#02060f"), pack("#153a70")];
  const C_FAR_REEF = pack("#040d1e");
  const C_FAR_REEF_RIM = pack("#0f2b54");
  const C_GLOW_HI = pack("#1b59c4");
  const C_GLOW_LO = pack("#0b275c");
  const C_KELP_A = pack("#16467d");
  const C_KELP_B = pack("#0c2b54");
  const C_KELP_LEAF = pack("#1b5594");
  const C_PILLAR = pack("#081730");
  const C_PILLAR_LIGHT = pack("#173c70");
  const C_PILLAR_CRACK = pack("#030a17");
  const C_FLOOR = pack("#02060f");
  const C_FLOOR_RIM = pack("#153a70");
  const C_FLOOR_SHADE = pack("#081933");
  const C_MOTE_HI = pack("#8ec0ff");
  const C_BUBBLE_SMALL = pack("#4d8be0");
  const C_BUBBLE_BIG = pack("#2b62b0");
  const C_BUBBLE_SHINE = pack("#d8ebff");

  const SHARK_PAL = { r: pack("#245aa6"), b: pack("#0d2852"), d: pack("#061630") };
  const JELLY_PAL = { w: pack("#dcecff"), l: pack("#5aa2ff"), b: pack("#1862d4"), d: pack("#0b3070") };
  const CRYSTAL_PAL = { w: pack("#eef4fa"), l: pack("#5aa2ff"), b: pack("#0772fe"), d: pack("#0e3078") };
  const ANCHOR_PAL = { O: pack("#02060f"), d: pack("#13294a"), l: pack("#2b5791") };

  const BAYER_T = new Float64Array(16);
  for (let i = 0; i < 16; i++) BAYER_T[i] = (BAYER[i] + 0.5) / 16;

  let fb = null;
  let FW = 0;
  let FH = 0;

  function fillR(x, y, w, h, c) {
    if (w < 0) { x += w; w = -w; }
    if (h < 0) { y += h; h = -h; }
    let x1 = x + w;
    let y1 = y + h;
    if (x < 0) x = 0;
    if (y < 0) y = 0;
    if (x1 > FW) x1 = FW;
    if (y1 > FH) y1 = FH;
    if (x >= x1 || y >= y1) return;
    if (x1 - x === 1) {
      for (let i = y * FW + x, end = y1 * FW + x; i < end; i += FW) fb[i] = c;
    } else {
      for (let yy = y; yy < y1; yy++) fb.fill(c, yy * FW + x, yy * FW + x1);
    }
  }

  function px(x, y, c) {
    if (x >= 0 && x < FW && y >= 0 && y < FH) fb[y * FW + x] = c;
  }

  function rng(seed) {
    let a = seed >>> 0;
    return function () {
      a = (a + 0x6d2b79f5) >>> 0;
      let t = a;
      t = Math.imul(t ^ (t >>> 15), t | 1);
      t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }

  function hash1(n) {
    n = Math.imul(n ^ 0x27d4eb2d, 0x9e3779b1);
    n ^= n >>> 15;
    n = Math.imul(n, 0x85ebca77);
    return ((n ^ (n >>> 13)) >>> 0) / 4294967296;
  }

  function vnoise1(x, seed) {
    const i = Math.floor(x);
    const f = x - i;
    const u = f * f * (3 - 2 * f);
    const a = hash1(i * 374761 + seed * 668265263);
    const b = hash1((i + 1) * 374761 + seed * 668265263);
    return a + (b - a) * u;
  }

  function fbm1(x, seed) {
    return (
      0.56 * vnoise1(x, seed) +
      0.29 * vnoise1(x * 2.13 + 7.1, seed + 13) +
      0.15 * vnoise1(x * 4.41 + 19.3, seed + 29)
    );
  }

  function bayerVal(x, y) {
    return BAYER_T[((y & 3) << 2) | (x & 3)];
  }

  function bayerBand(x, y, w, h, palette, yFrom, yTo) {
    const span = Math.max(1, yTo - yFrom);
    for (let row = y; row < y + h; row++) {
      const t = Math.max(0, Math.min(0.9999, (row - yFrom) / span)) * (palette.length - 1);
      const base = Math.floor(t);
      const frac = t - base;
      const a = palette[base];
      const b = palette[Math.min(palette.length - 1, base + 1)];
      fillR(x, row, w, 1, a);
      if (frac > 0.12 && a !== b) {
        const rIdx = (row & 3) << 2;
        for (let col = x; col < x + w; col++) {
          if (frac > BAYER_T[rIdx | (col & 3)]) {
            px(col, row, b);
          }
        }
      }
    }
  }

  // Hand-pixelled underwater sprites
  const ANCHOR_SPRITE = [
    "......OO......",
    ".....OllO.....",
    ".....O..O.....",
    "......OO......",
    "..OOOdllOOOO..",
    "..OddddddldO..",
    ".....OdlO.....",
    ".....OdlO.....",
    ".....OdlO.....",
    "O....OdlO....O",
    "Ol...OdlO...lO",
    "Oll..OdlO..llO",
    ".OdO.OdlO.OdO.",
    "..OdOOdlOOdO..",
    "...OddddldO...",
    "....OOddOO....",
    "......OO......",
  ];

  // Sleek distant Mako shark silhouette (gliding horizontally)
  const SHARK_SPRITE = [
    "....................................r...........",
    "...................................rb...........",
    "..................................rbb...........",
    ".................................rbbb...........",
    "................................rbbbb...........",
    ".................rrrrr.........rbbbbb...........",
    ".............rrrrbbbbbrrr.....rbbbbbb...........",
    "..........rrrbbbbbbbbbbbbrrr.rbbbbbbb...........",
    ".......rrrbbbbbbbbbbbbbbbbbbdbbbbbbbbb..........",
    "....rrrbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbd.........",
    "..rrbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbd........",
    ".rbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb........",
    "..ddddbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb.........",
    ".....ddddbbbbbbbbbbbbbbbbbbbbbbbbbbbb...........",
    ".........dddddddbbbbbbbbbbbbbbbbbbbb............",
    "..............dddddddbbbbbbbbbbb................",
    "..................dddd...ddddd..................",
    "...................ddd.....ddd..................",
    "....................dd......dd..................",
  ];

  const CRYSTAL_SM = [
    "...w...",
    "..lwl..",
    "..lbl..",
    ".lbbbl.",
    ".dbbbd.",
    ".ddbdd.",
  ];

  const CRYSTAL_LG = [
    "....w....",
    "...lwl...",
    "...lbl...",
    ".w.lbl...",
    "lwlbbbl..",
    "lbbbbbbl.",
    "dbbbbbbd.",
    "ddbbbbdd.",
    ".dddddd..",
  ];

  const JELLY_A = [
    "..lll..",
    ".lwwwl.",
    "lbbwbbl",
    "bbbbbbb",
    ".d.d.d.",
    ".b.d.b.",
    "..b.b..",
    ".d...d.",
  ];
  const JELLY_B = [
    "..lll..",
    ".lwwwl.",
    "lbbwbbl",
    ".bbbbb.",
    ".d.b.d.",
    "..d.d..",
    ".b.d.b.",
    "..b.b..",
  ];

  function drawSprite(sprite, x, y, map, flipX) {
    const h = sprite.length;
    const w = sprite[0].length;
    for (let r = 0; r < h; r++) {
      const row = sprite[r];
      for (let c = 0; c < w; c++) {
        const col = map[row[c]];
        if (!col) continue;
        px(x + (flipX ? w - 1 - c : c), y + r, col);
      }
    }
  }

  function build(w, viewH, seed) {
    const r = rng(seed || 17);
    const horizon = Math.round(viewH * 0.62);
    const surfaceEnd = Math.round(viewH * 1.04);
    const worldH = Math.round(viewH * 4.35);
    // Raise seabed slightly so anchor, pillars, kelp & crystals sit cleanly ABOVE the footer bar!
    const seabedY = worldH - Math.round(viewH * 0.3);

    const moon = {
      x: Math.round(w * (w / viewH < 1 ? 0.78 : 0.83)),
      y: Math.round(viewH * (w / viewH < 1 ? 0.17 : 0.24)),
      r: Math.max(8, Math.round(viewH * 0.072)),
    };

    // Sky stars + diagonal Milky Way dust
    const stars = [];
    const starCount = Math.round((w * horizon) / 145);
    for (let i = 0; i < starCount; i++) {
      const x = Math.floor(r() * w);
      const y = Math.floor(r() * (horizon - 5));
      const dx = x - moon.x, dy = y - moon.y;
      if (dx * dx + dy * dy < (moon.r * 2.5) ** 2) continue;
      const roll = r();
      stars.push({
        x, y,
        level: roll < 0.12 ? 0 : roll < 0.44 ? 1 : 2,
        big: roll < 0.022,
        phase: r() * 6.283,
        speed: 0.7 + r() * 1.8,
      });
    }
    const dust = [];
    for (let i = 0; i < Math.round(w * 0.45); i++) {
      const t = r();
      const x = Math.round(t * w);
      const bandY = Math.round((0.46 - t * 0.34) * horizon + (r() - 0.5) * 18);
      if (bandY > 4 && bandY < horizon - 8) {
        const dx = x - moon.x, dy = bandY - moon.y;
        if (dx * dx + dy * dy > (moon.r * 2.4) ** 2) dust.push({ x, y: bandY });
      }
    }

    // Horizon islands
    function buildIslands(count, minW, maxW, minP, maxP) {
      const heights = new Array(w).fill(0);
      for (let i = 0; i < count; i++) {
        const cx = r() * w;
        const half = (minW + r() * (maxW - minW)) / 2;
        const peak = minP + r() * (maxP - minP);
        const skew = 0.65 + r() * 0.7;
        let x = Math.floor(cx - half);
        while (x < cx + half) {
          const run = 2 + Math.floor(r() * 4);
          const dx = (x - cx) / half;
          const shape = dx < 0 ? 1 - Math.pow(-dx, skew) : 1 - Math.pow(dx, 2 - skew * 0.5);
          const step = Math.max(1, Math.round(peak * Math.max(0, shape) * (0.85 + r() * 0.3)));
          for (let k = 0; k < run; k++, x++) {
            if (x >= 0 && x < w) heights[x] = Math.max(heights[x], step);
          }
        }
      }
      return heights.map((v) => (v > 0 ? horizon - v : -1));
    }
    const farIslands = buildIslands(Math.max(3, Math.round(w / 95)), w * 0.08, w * 0.22, viewH * 0.04, viewH * 0.11);
    const nearIslands = buildIslands(Math.max(2, Math.round(w / 150)), w * 0.05, w * 0.14, viewH * 0.018, viewH * 0.05);

    const surfSeaH = surfaceEnd - horizon;
    const waveLines = [];
    let row = 1;
    while (row < surfSeaH) {
      const depth = row / surfSeaH;
      waveLines.push({
        y: horizon + row,
        depth,
        phase: r() * 6.283,
        phase2: r() * 6.283,
        drift: (r() < 0.5 ? -1 : 1) * (0.5 + r() * 0.5),
      });
      row += 1 + Math.floor(depth * depth * 5);
    }

    const fin = {
      x: w * 0.18,
      y: horizon + Math.round(surfSeaH * 0.44),
      speed: Math.max(4, w / 72),
    };

    // Diagonal moonlight shafts from waterline into twilight depth
    const rays = [0.14, 0.33, 0.54, 0.72, 0.87].map((pos) => ({
      x: Math.round(w * pos),
      topW: Math.round(w * (0.028 + r() * 0.03)),
      botW: Math.round(w * (0.08 + r() * 0.05)),
      len: Math.round(viewH * (1.25 + r() * 0.65)),
      slant: -0.24 - r() * 0.1,
      phase: r() * 6.283,
    }));

    // Organic continuous rock cliff contours (pixel-stepped 2px strata, NOT random bar-chart rectangles!)
    function buildCliffContour(seedVal, maxFrac, startY, endY) {
      const len = endY - startY;
      const widths = new Int16Array(len);
      for (let i = 0; i < len; i++) {
        const t = i / Math.max(1, len);
        // Smooth rock taper at top & widening into deep canyon walls
        const env = Math.min(1, t * 5.2) * (0.38 + 0.62 * Math.sin(t * Math.PI * 0.85));
        const n = fbm1(i / 28.0, seedVal);
        // Quantize gently to crisp 2-pixel rock ledges
        const raw = w * maxFrac * env * (0.38 + 0.95 * n);
        widths[i] = Math.max(0, Math.round(raw / 2) * 2);
      }
      return { startY, endY, widths };
    }
    const farLeftCliff = buildCliffContour(11, 0.14, surfaceEnd + 16, seabedY + 24);
    const farRightCliff = buildCliffContour(23, 0.14, surfaceEnd + 16, seabedY + 24);
    const nearLeftCliff = buildCliffContour(37, 0.095, surfaceEnd + 42, seabedY + 24);
    const nearRightCliff = buildCliffContour(53, 0.095, surfaceEnd + 42, seabedY + 24);

    // Mid-depth misty underwater ridge (gives depth behind #why instead of blank water!)
    const midRidgeY = surfaceEnd + Math.round(viewH * 1.85);
    const midRidge = new Int16Array(w);
    for (let x = 0; x < w; x++) {
      const n = fbm1(x / 42.0, 71);
      // Dip slightly in center so typography stays super calm, rise into majestic reef peaks on flanks
      const edge = Math.pow(Math.abs(x / w - 0.5) * 2, 1.4);
      const hVal = Math.round((14 + 34 * n) * (0.45 + 0.75 * edge));
      midRidge[x] = Math.round(hVal / 2) * 2;
    }

    // Far seabed mountain range
    const farReef = new Int16Array(w);
    for (let x = 0; x < w; x++) {
      const n = fbm1(x / 36.0, 97);
      farReef[x] = Math.round((12 + 42 * Math.pow(n, 1.15)) / 2) * 2;
    }

    // Organic stepped ocean seabed contour
    const floorNear = new Int16Array(w);
    for (let x = 0; x < w; x++) {
      const n = fbm1(x / 32.0, 131);
      const basin = Math.pow(Math.abs(x / w - 0.5) * 2, 2.0) * 16;
      floorNear[x] = seabedY - Math.round((8 + 18 * n + basin) / 2) * 2;
    }

    // Helper: get rock wall width at a world y for anchoring kelp & crystals accurately onto rock!
    function cliffX(cliff, side, y) {
      const idx = Math.max(0, Math.min(cliff.widths.length - 1, Math.round(y - cliff.startY)));
      const cw = cliff.widths[idx];
      return side < 0 ? cw : w - cw;
    }

    // Swaying pixel kelp anchored on BOTH ocean floor AND actual rock ledges!
    const kelps = [];
    for (const frac of [0.05, 0.09, 0.13, 0.19, 0.79, 0.85, 0.9, 0.95]) {
      const kx = Math.round(w * frac);
      const baseY = floorNear[Math.min(w - 1, Math.max(0, kx))] + 2;
      kelps.push({ x: kx, baseY, h: Math.round(24 + r() * 34), phase: r() * 6.283, speed: 1.1 + r() * 0.7 });
    }
    // Anchor ledge kelp onto actual cliff shelves in #why and #download depths
    for (let i = 0; i < 8; i++) {
      const side = i % 2 === 0 ? -1 : 1;
      const cliff = side < 0 ? nearLeftCliff : nearRightCliff;
      const ky = Math.round(surfaceEnd + viewH * (0.95 + i * 0.28));
      const edgeX = cliffX(cliff, side, ky);
      const kx = side < 0 ? Math.max(4, edgeX - 3) : Math.min(w - 5, edgeX + 3);
      kelps.push({ x: kx, baseY: ky, h: Math.round(20 + r() * 22), phase: r() * 6.283, speed: 1.0 + r() * 0.65 });
    }

    // Glowing Mako-blue crystals anchored cleanly ON rock ledges & seabed
    const crystals = [];
    for (let i = 0; i < 6; i++) {
      const side = i % 2 === 0 ? -1 : 1;
      const cliff = side < 0 ? nearLeftCliff : nearRightCliff;
      const cy = Math.round(surfaceEnd + viewH * (1.42 + i * 0.34));
      const edgeX = cliffX(cliff, side, cy);
      const cx = side < 0 ? Math.max(2, edgeX - 9) : Math.min(w - 10, edgeX - 1);
      crystals.push({ x: cx, y: cy - 4, large: i % 2 === 0, phase: r() * 6.283 });
    }
    for (const frac of [0.16, 0.34, 0.68, 0.84]) {
      const cx = Math.round(w * frac);
      const cy = floorNear[Math.min(w - 1, cx)] - 5;
      crystals.push({ x: cx, y: cy, large: frac === 0.16 || frac === 0.84, phase: r() * 6.283 });
    }

    // Delicate glowing bioluminescent pixel jellyfish drifting in open flank water
    const jellies = [
      { x: Math.round(w * 0.11), y: surfaceEnd + Math.round(viewH * 1.64), phase: 0.4, speed: 1.1 },
      { x: Math.round(w * 0.86), y: surfaceEnd + Math.round(viewH * 1.56), phase: 2.3, speed: 0.95 },
      { x: Math.round(w * 0.12), y: surfaceEnd + Math.round(viewH * 2.45), phase: 4.1, speed: 1.05 },
    ];

    // Rising pixel air bubbles
    const bubbles = [];
    for (let i = 0; i < Math.round(w * 0.2); i++) {
      bubbles.push({
        x: Math.round(r() * w),
        y: surfaceEnd + Math.round(r() * (worldH - surfaceEnd - 12)),
        size: r() < 0.28 ? 2 : 1,
        speed: 5 + r() * 9,
        wobble: r() * 6.283,
      });
    }

    // Bioluminescent plankton motes
    const motes = [];
    for (let i = 0; i < Math.round(w * 0.22); i++) {
      motes.push({
        x: Math.round(r() * w),
        y: surfaceEnd + Math.round(viewH * 0.3 + r() * (worldH - surfaceEnd - viewH * 0.35)),
        phase: r() * 6.283,
        speed: 1.2 + r() * 2.1,
        bright: r() < 0.38,
      });
    }

    // Schools of small pixel fish
    const schools = [
      { x: w * 0.22, y: surfaceEnd + Math.round(viewH * 0.42), speed: 6.5, dir: 1, offsets: [] },
      { x: w * 0.74, y: surfaceEnd + Math.round(viewH * 1.18), speed: 5.4, dir: -1, offsets: [] },
      { x: w * 0.35, y: surfaceEnd + Math.round(viewH * 1.68), speed: 4.8, dir: 1, offsets: [] },
    ];
    for (const sc of schools) {
      for (let i = 0; i < 6; i++) {
        sc.offsets.push({ dx: Math.round((r() - 0.5) * 28), dy: Math.round((r() - 0.5) * 10) });
      }
    }

    // Distant cruising Mako shark silhouettes (crisp twilight depth contrast, NOT jumping whale!)
    const deepSharks = [
      { x: w * 0.62, y: surfaceEnd + Math.round(viewH * 1.38), speed: 7.2, dir: -1 },
      { x: w * 0.22, y: surfaceEnd + Math.round(viewH * 2.38), speed: 5.5, dir: 1 },
    ];

    // Seabed sunken anchor & weathered stone pillars
    const anchorX = Math.round(w * 0.23);
    const anchorY = floorNear[Math.min(w - 1, anchorX)] - 12;
    const pillars = [
      { x: Math.round(w * 0.73), w: 9, h: 30, baseY: floorNear[Math.min(w - 1, Math.round(w * 0.73))] + 4 },
      { x: Math.round(w * 0.78), w: 8, h: 20, baseY: floorNear[Math.min(w - 1, Math.round(w * 0.78))] + 4 },
    ];

    return {
      w, viewH, worldH, horizon, surfaceEnd, seabedY,
      moon, stars, dust, farIslands, nearIslands, waveLines, fin,
      rays, farLeftCliff, farRightCliff, nearLeftCliff, nearRightCliff,
      midRidgeY, midRidge, farReef, floorNear, kelps, crystals, jellies,
      bubbles, motes, schools, deepSharks, anchorX, anchorY, pillars,
      px: new Uint32Array(w * viewH).fill(OPAQUE_BLACK), img: null,
      moonSprites: [null, null, null, null],
      seaRows: waveCache(w, surfSeaH, horizon, waveLines),
    };
  }

  function waveCache(w, rows, horizon, waveLines) {
    const lineAt = new Int32Array(rows).fill(-1);
    for (let i = 0; i < waveLines.length; i++) {
      const row = waveLines[i].y - horizon;
      if (row >= 0 && row < rows) lineAt[row] = i;
    }
    return {
      rows,
      lineAt,
      waves: new Uint32Array(w * rows),
      waveTime: new Float64Array(rows).fill(NaN),
      refl: new Uint32Array(w * rows),
      reflLo: new Int32Array(rows),
      reflHi: new Int32Array(rows),
      reflTime: new Float64Array(rows).fill(NaN),
    };
  }

  function moonSprite(s, key) {
    const m = s.moon;
    const glowR = Math.round(m.r * 2.35);
    const size = glowR * 2 + 1;
    const out = new Uint32Array(size * size);
    const at = (x, y) => (y + glowR) * size + x + glowR;
    for (let y = -glowR; y <= glowR; y++) {
      for (let x = -glowR; x <= glowR; x++) {
        const d = Math.sqrt(x * x + y * y);
        if (d <= m.r || d > glowR) continue;
        const k = 1 - (d - m.r) / (glowR - m.r);
        const t = bayerVal(m.x + x, key + y);
        if (k * k * 0.88 > t) {
          out[at(x, y)] = k > 0.7 && k * 0.88 > t + 0.34 ? C_MOON_GLOW_HI : C_MOON_GLOW_LO;
        }
      }
    }
    const off = m.r * 0.42;
    for (let y = -m.r; y <= m.r; y++) {
      for (let x = -m.r; x <= m.r; x++) {
        if (x * x + y * y <= m.r * m.r) {
          const lit = (x + off) * (x + off) + (y + off) * (y + off) <= m.r * m.r * 1.16;
          out[at(x, y)] = lit ? C_MOON_LIT : C_MOON_DARK;
        }
      }
    }
    for (const [cx, cy, cr] of [[-0.34, -0.24, 0.17], [0.22, 0.16, 0.13], [-0.1, 0.38, 0.09]]) {
      const rr = Math.max(1, Math.round(m.r * cr));
      for (let y = -rr; y <= rr; y++) {
        for (let x = -rr; x <= rr; x++) {
          if (x * x + y * y <= rr * rr) {
            out[at(Math.round(m.r * cx) + x, Math.round(m.r * cy) + y)] = C_CRATER;
          }
        }
      }
    }
    return { size, glowR, data: out };
  }

  function drawMoon(s, camY) {
    const m = s.moon;
    const my = Math.round(m.y - camY * 0.45);
    const glowR = Math.round(m.r * 2.35);
    if (my + glowR < 0 || my - glowR > FH) return;
    const key = my & 3;
    const sprite = s.moonSprites[key] || (s.moonSprites[key] = moonSprite(s, key));
    const size = sprite.size;
    const data = sprite.data;
    const x0 = m.x - glowR;
    const y0 = my - glowR;
    const xa = Math.max(0, -x0);
    const xb = Math.min(size, FW - x0);
    for (let sy = Math.max(0, -y0); sy < size && y0 + sy < FH; sy++) {
      const src = sy * size;
      const dst = (y0 + sy) * FW + x0;
      for (let sx = xa; sx < xb; sx++) {
        const c = data[src + sx];
        if (c !== 0) fb[dst + sx] = c;
      }
    }
  }

  const FIN_ROWS = [[0, 1], [0, 2], [0, 2], [0, 3], [-1, 3], [-1, 4], [-2, 4], [-2, 5], [-3, 5], [-4, 6]];

  function drawSurfaceFin(s, time, camY) {
    const sy = Math.round(s.fin.y - camY);
    if (sy < -14 || sy > s.viewH + 14) return;
    const travel = s.w + 48;
    const fx = Math.round(((s.fin.x + time * s.fin.speed) % travel) - 24);
    const fy = sy + Math.round(Math.sin(time * 1.7) * 0.6);
    for (let i = 0; i < FIN_ROWS.length; i++) {
      const a = FIN_ROWS[i][0];
      const b = FIN_ROWS[i][1];
      fillR(fx + a, fy - FIN_ROWS.length + i, b - a + 1, 1, C_FIN_BODY);
      fillR(fx + b, fy - FIN_ROWS.length + i, 1, 1, C_MAKO);
    }
    const foam = Math.floor(time * 6) & 1;
    fillR(fx + 7, fy, 2 + foam, 1, C_FOAM);
    fillR(fx - 5, fy, 2, 1, C_FOAM);
    fillR(fx - 3, fy, 9, 1, C_FIN_LIGHT);
    fillR(fx - 10 - foam, fy + 1, 5, 1, C_FIN_LIGHT);
    fillR(fx - 17 - foam, fy + 2, 5, 1, C_MAKO);
  }

  function drawCliff(cliff, side, w, viewH, camY, parallax, pal) {
    const body = pal[0];
    const shade = pal[1];
    const rim = pal[2];
    const py = Math.round(camY * parallax);
    const yStart = Math.max(0, cliff.startY - py);
    const yEnd = Math.min(viewH, cliff.endY - py);
    for (let sy = yStart; sy < yEnd; sy++) {
      const idx = sy + py - cliff.startY;
      const cw = cliff.widths[idx];
      if (cw <= 0) continue;
      const prevW = idx > 0 ? cliff.widths[idx - 1] : 0;
      const x0 = side < 0 ? 0 : w - cw;
      fillR(x0, sy, cw, 1, body);

      const inner = Math.max(0, cw - 6);
      if (inner > 0) {
        fillR(side < 0 ? 0 : w - inner, sy, inner, 1, shade);
      }

      const edgeX = side < 0 ? cw - 1 : x0;
      fillR(edgeX, sy, 1, 1, rim);
      if (cw > prevW) {
        const ledgeW = cw - prevW;
        const lx = side < 0 ? prevW : x0;
        fillR(lx, sy, ledgeW, 1, rim);
      }
    }
  }

  function drawCrystalGlow(cx, cy, r, intensity, viewH) {
    if (cy + r < 0 || cy - r > viewH) return;
    for (let dy = -r; dy <= r; dy++) {
      const py = cy + dy;
      if (py < 0 || py >= viewH) continue;
      for (let dx = -r; dx <= r; dx++) {
        const d = Math.sqrt(dx * dx + dy * dy);
        if (d > r) continue;
        const k = (1 - d / r) * intensity;
        if (k * k > bayerVal(cx + dx, py)) {
          px(cx + dx, py, k > 0.55 ? C_GLOW_HI : C_GLOW_LO);
        }
      }
    }
  }

  function drawIslands(tops, body, rim, w, camY, y1) {
    for (let x = 0; x < w; x++) {
      if (tops[x] < 0) continue;
      const topS = tops[x] - camY;
      if (topS >= y1) continue;
      const drawTop = Math.max(0, topS);
      fillR(x, drawTop, 1, y1 - drawTop, body);
      if (topS >= 0) {
        px(x, topS, rim);
      }
    }
  }

  function computeWaveRow(s, sea, ln, row, time) {
    const w = s.w;
    const freq = 0.52 / (1 + ln.depth * 5.5);
    const speed = (0.8 + ln.depth * 2.3) * ln.drift;
    const crest = CREST[Math.min(CREST.length - 1, Math.floor(ln.depth * CREST.length))];
    const strong = ln.depth > 0.2;
    const out = sea.waves;
    const base = row * w;
    for (let x = 0; x < w; x++) {
      const v = Math.sin(x * freq + time * speed + ln.phase) + 0.5 * Math.sin(x * freq * 0.42 - time * speed * 0.65 + ln.phase2);
      out[base + x] = v > 1.06 ? (v > 1.4 && strong ? C_MAKO : crest) : 0;
    }
  }

  function computeReflectionRow(s, sea, row, time) {
    const w = s.w;
    const worldY = row + s.horizon;
    const surfH = s.surfaceEnd - s.horizon;
    const depth = (worldY - s.horizon) / Math.max(1, surfH);
    sea.reflLo[row] = 0;
    sea.reflHi[row] = -1;
    if (depth < 0.45 && (worldY & 1)) return;
    const half = s.moon.r * (0.35 + depth * 1.85);
    const sway = Math.sin(worldY * 0.42 - time * 1.5) * (1 + depth * 2.8);
    const cx = s.moon.x + sway;
    const n = Math.sin(worldY * 91.7) * 437.5;
    const rowPhase = (n - Math.floor(n)) * 6.283;
    const rowSpeed = 1.4 + (rowPhase % 1.6);
    const lo = Math.max(0, Math.floor(cx - half));
    const hi = Math.min(w - 1, Math.ceil(cx + half));
    sea.reflLo[row] = lo;
    sea.reflHi[row] = hi;
    const out = sea.refl;
    const base = row * w;
    for (let x = lo; x <= hi; x++) {
      const edge = Math.abs(x - cx) / half;
      const v = Math.sin(x * 0.42 + rowPhase - time * rowSpeed) + Math.sin(x * 0.17 - rowPhase * 1.3 + time * rowSpeed * 0.6);
      out[base + x] = v > edge * 1.6 - 0.35 ? (v > 1.2 && edge < 0.48 ? C_REFLECT_HI : v > 0.5 ? C_REFLECT_MID : C_REFLECT_LO) : 0;
    }
  }

  function drawRays(s, time, camY) {
    const w = s.w;
    const vh = s.viewH;
    for (const ray of s.rays) {
      const topS = s.surfaceEnd - camY;
      const botS = s.surfaceEnd + ray.len - camY;
      if (botS < 0 || topS > vh) continue;
      const sway = Math.sin(time * 0.55 + ray.phase) * 3.5;
      const rStart = Math.max(0, topS);
      const rEnd = Math.min(vh, botS);
      for (let sy = rStart; sy < rEnd; sy++) {
        const t = (sy - topS) / Math.max(1, ray.len);
        const fade = Math.pow(1 - t, 1.35) * 0.44;
        if (fade < 0.04) continue;
        const cx = ray.x + sway + (sy - topS) * ray.slant;
        const half = (ray.topW + (ray.botW - ray.topW) * t) * 0.5;
        const x0 = Math.max(0, Math.floor(cx - half)) | 0;
        const x1 = Math.min(w - 1, Math.ceil(cx + half)) | 0;
        const rIdx = (sy & 3) << 2;
        const invHalf = Math.max(1, half);
        const rowBase = (sy | 0) * w;
        for (let x = x0; x <= x1; x++) {
          const edge = 1 - Math.abs(x - cx) / invHalf;
          const k = fade * edge;
          if (k > BAYER_T[rIdx | (x & 3)]) {
            fb[rowBase + x] = k > 0.25 ? C_RAY_HI : C_RAY_LO;
          }
        }
      }
    }
  }

  function draw(ctx, s, time, scrollFrac) {
    const w = s.w;
    const vh = s.viewH;
    fb = s.px;
    FW = w;
    FH = vh;
    const maxCam = Math.max(0, s.worldH - vh);
    const camY = Math.round(Math.max(0, Math.min(1, scrollFrac)) * maxCam);

    const horScreen = s.horizon - camY;
    const surfEndScreen = s.surfaceEnd - camY;

    if (horScreen > 0) {
      const y1 = Math.min(vh, horScreen);
      bayerBand(0, 0, w, y1, SKY, -camY, horScreen);

      for (const d of s.dust) {
        const sy = Math.round(d.y - camY * 0.5);
        if (sy >= 0 && sy < y1) px(d.x, sy, C_DUST);
      }
      for (const st of s.stars) {
        const sy = Math.round(st.y - camY * 0.55);
        if (sy < 0 || sy >= y1) continue;
        const fl = Math.sin(time * st.speed + st.phase);
        const lvl = Math.min(2, st.level + (fl < -0.6 ? 1 : 0));
        px(st.x, sy, STAR[lvl]);
        if (st.big && fl > -0.15) {
          px(st.x - 1, sy, STAR[2]);
          px(st.x + 1, sy, STAR[2]);
          px(st.x, sy - 1, STAR[2]);
          px(st.x, sy + 1, STAR[2]);
        }
      }

      drawMoon(s, camY);

      drawIslands(s.farIslands, C_FAR_ISLAND, C_FAR_ISLAND_RIM, w, camY, y1);
      drawIslands(s.nearIslands, C_NEAR_ISLAND, C_NEAR_ISLAND_RIM, w, camY, y1);
    }

    if (surfEndScreen > 0 && horScreen < vh) {
      const y0 = Math.max(0, horScreen);
      const y1 = Math.min(vh, surfEndScreen);
      bayerBand(0, y0, w, y1 - y0, SURFACE_SEA, horScreen, surfEndScreen);

      if (horScreen >= 0 && horScreen < vh) {
        fillR(0, horScreen, w, 1, C_HORIZON);
      }

      const sea = s.seaRows;
      for (let sy = y0; sy < y1; sy++) {
        const row = sy + camY - s.horizon;
        if (row < 0 || row >= sea.rows) continue;
        const li = sea.lineAt[row];
        if (li >= 0) {
          if (sea.waveTime[row] !== time) {
            computeWaveRow(s, sea, s.waveLines[li], row, time);
            sea.waveTime[row] = time;
          }
          const base = row * w;
          const dst = sy * w;
          for (let x = 0; x < w; x++) {
            const c = sea.waves[base + x];
            if (c !== 0) fb[dst + x] = c;
          }
        }
        if (sy > y0) {
          if (sea.reflTime[row] !== time) {
            computeReflectionRow(s, sea, row, time);
            sea.reflTime[row] = time;
          }
          const base = row * w;
          const dst = sy * w;
          for (let x = sea.reflLo[row], hi = sea.reflHi[row]; x <= hi; x++) {
            const c = sea.refl[base + x];
            if (c !== 0) fb[dst + x] = c;
          }
        }
      }

      drawSurfaceFin(s, time, camY);
    }

    if (surfEndScreen < vh) {
      const y0 = Math.max(0, surfEndScreen);
      bayerBand(0, y0, w, vh - y0, DEPTH_WATER, surfEndScreen, s.worldH - camY);

      if (surfEndScreen >= -4 && surfEndScreen < vh + 4) {
        for (let x = 0; x < w; x++) {
          const waveOff = Math.round(Math.sin(x * 0.11 + time * 2.1) + Math.sin(x * 0.045 - time * 1.3));
          const sy = surfEndScreen + waveOff;
          if (sy >= 0 && sy < vh) {
            px(x, sy, Math.sin(x * 0.18 - time * 2.8) > 0.4 ? C_UNDER_HI : C_UNDER_LO);
            if (sy + 1 < vh) {
              fillR(x, sy + 1, 1, 2, C_UNDER_BODY);
            }
          }
        }
      }

      drawRays(s, time, camY);

      const midBase = Math.round(s.midRidgeY - camY * 0.72);
      if (midBase - 65 < vh && midBase + 45 > 0) {
        for (let x = 0; x < w; x++) {
          const topY = midBase - s.midRidge[x];
          const botY = Math.min(vh, midBase + 38);
          if (topY >= vh || botY <= 0) continue;
          const drawTop = Math.max(0, topY);
          fillR(x, drawTop, 1, botY - drawTop, C_MID_RIDGE);
          if (topY >= 0 && topY < vh) {
            px(x, topY, C_MID_RIDGE_RIM);
          }
          for (let fy = Math.max(0, midBase + 16); fy < botY; fy++) {
            const ft = (fy - (midBase + 16)) / 22;
            if (ft > bayerVal(x, fy)) {
              px(x, fy, C_MID_RIDGE_FADE);
            }
          }
        }
      }

      for (const sh of s.deepSharks) {
        const sy = Math.round(sh.y - camY * 0.84);
        if (sy < -26 || sy > vh + 26) continue;
        const span = w + 100;
        let sx = (sh.x + time * sh.speed * sh.dir) % span;
        if (sx < 0) sx += span;
        sx = Math.round(sx - 50);
        const bob = Math.round(Math.sin(time * 1.1 + sh.y) * 1.4);
        drawSprite(SHARK_SPRITE, sx, sy + bob, SHARK_PAL, sh.dir > 0);
      }

      for (const sc of s.schools) {
        const sy = Math.round(sc.y - camY * 0.88);
        if (sy < -16 || sy > vh + 16) continue;
        const span = w + 70;
        let bx = (sc.x + time * sc.speed * sc.dir) % span;
        if (bx < 0) bx += span;
        bx = Math.round(bx - 35);
        for (const o of sc.offsets) {
          const fx = bx + o.dx;
          const fy = sy + o.dy + Math.round(Math.sin(time * 2.2 + o.dx) * 0.5);
          if (fy < 0 || fy >= vh) continue;
          fillR(fx, fy, 3, 1, C_FISH);
          px(fx + (sc.dir > 0 ? 1 : 0), fy - 1, C_FISH);
          px(fx + (sc.dir > 0 ? -1 : 3), fy + ((Math.floor(time * 5 + o.dx) & 1) ? -1 : 1), C_FISH);
        }
      }

      drawCliff(s.farLeftCliff, -1, w, vh, camY, 0.8, C_FAR_CLIFF);
      drawCliff(s.farRightCliff, 1, w, vh, camY, 0.8, C_FAR_CLIFF);

      const farFloorBase = Math.round(s.seabedY - camY * 0.92);
      if (farFloorBase - 70 < vh) {
        for (let x = 0; x < w; x++) {
          const topY = farFloorBase - s.farReef[x];
          if (topY >= vh) continue;
          const drawTop = Math.max(0, topY);
          fillR(x, drawTop, 1, vh - drawTop, C_FAR_REEF);
          if (topY >= 0) {
            px(x, topY, C_FAR_REEF_RIM);
          }
        }
      }

      drawCliff(s.nearLeftCliff, -1, w, vh, camY, 1.0, C_NEAR_CLIFF);
      drawCliff(s.nearRightCliff, 1, w, vh, camY, 1.0, C_NEAR_CLIFF);

      for (const j of s.jellies) {
        const bob = Math.sin(time * j.speed + j.phase) * 3.5;
        const jy = Math.round(j.y - camY * 0.94 + bob);
        if (jy < -16 || jy > vh + 16) continue;
        const jx = Math.round(j.x + Math.sin(time * 0.5 + j.phase) * 2.2);
        drawCrystalGlow(jx + 3, jy + 3, 10, 0.45, vh);
        const frame = Math.sin(time * j.speed * 2 + j.phase) > 0 ? JELLY_A : JELLY_B;
        drawSprite(frame, jx, jy, JELLY_PAL, false);
      }

      for (const cr of s.crystals) {
        const cy = Math.round(cr.y - camY);
        if (cy < -30 || cy > vh + 30) continue;
        const pulse = 0.72 + 0.22 * Math.sin(time * 1.6 + cr.phase);
        drawCrystalGlow(cr.x + 3, cy + 4, cr.large ? 18 : 13, pulse, vh);
        drawSprite(cr.large ? CRYSTAL_LG : CRYSTAL_SM, cr.x, cy, CRYSTAL_PAL, false);
      }

      for (const k of s.kelps) {
        const by = Math.round(k.baseY - camY);
        if (by - k.h > vh || by < 0) continue;
        for (let seg = 0; seg < k.h; seg++) {
          const sy = by - seg;
          if (sy < 0 || sy >= vh) continue;
          const frac = seg / k.h;
          const sway = Math.round(Math.sin(time * k.speed + k.phase - seg * 0.22) * (1 + frac * 2.5));
          const sx = k.x + sway;
          px(sx, sy, seg % 5 === 0 ? C_KELP_A : C_KELP_B);
          if (seg > 3 && seg % 4 === 0) {
            const side = (seg / 4) % 2 === 0 ? 1 : -1;
            fillR(sx + side, sy, 2, 1, C_KELP_LEAF);
          }
        }
      }

      for (const p of s.pillars) {
        const topY = Math.round(p.baseY - p.h - camY);
        const botY = Math.round(p.baseY - camY);
        if (botY < 0 || topY > vh) continue;
        fillR(p.x, topY, p.w, p.h, C_PILLAR);
        fillR(p.x, topY, p.w, 2, C_PILLAR_LIGHT);
        fillR(p.x, topY, 1, p.h, C_PILLAR_LIGHT);
        fillR(p.x + 2, topY + 6, p.w - 3, 1, C_PILLAR_CRACK);
        fillR(p.x + 1, topY + 13, p.w - 4, 1, C_PILLAR_CRACK);
      }

      const anchorSY = Math.round(s.anchorY - camY);
      if (anchorSY > -20 && anchorSY < vh + 20) {
        drawSprite(ANCHOR_SPRITE, s.anchorX, anchorSY, ANCHOR_PAL, false);
      }

      for (let x = 0; x < w; x++) {
        const fy = Math.round(s.floorNear[x] - camY);
        if (fy >= vh) continue;
        const drawY = Math.max(0, fy);
        fillR(x, drawY, 1, vh - drawY, C_FLOOR);
        if (fy >= 0 && fy < vh) {
          px(x, fy, C_FLOOR_RIM);
          if (fy + 1 < vh) {
            fillR(x, fy + 1, 1, 3, C_FLOOR_SHADE);
          }
        }
      }

      for (const m of s.motes) {
        const sy = Math.round(m.y - camY + Math.sin(time * 0.7 + m.phase) * 2.5);
        if (sy < y0 + 4 || sy >= vh) continue;
        const glow = Math.sin(time * m.speed + m.phase);
        if (glow < 0.15) continue;
        px(m.x, sy, m.bright && glow > 0.72 ? C_MOTE_HI : C_MAKO);
      }

      const waterDepth = Math.max(1, s.worldH - s.surfaceEnd);
      for (const b of s.bubbles) {
        let wy = b.y - time * b.speed;
        wy = s.surfaceEnd + (((wy - s.surfaceEnd) % waterDepth) + waterDepth) % waterDepth;
        const sy = Math.round(wy - camY);
        if (sy < y0 + 2 || sy >= vh) continue;
        const bx = Math.round(b.x + Math.sin(time * 1.8 + b.wobble) * 1.4);
        if (b.size === 1) {
          px(bx, sy, C_BUBBLE_SMALL);
        } else {
          fillR(bx, sy, 2, 2, C_BUBBLE_BIG);
          px(bx, sy, C_BUBBLE_SHINE);
        }
      }
    }

    if (!s.img) s.img = new ImageData(new Uint8ClampedArray(s.px.buffer), w, vh);
    ctx.putImageData(s.img, 0, 0);
  }

  global.MakoWorld = { build, draw };
})(window);
