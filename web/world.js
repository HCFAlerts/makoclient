(function (global) {
  "use strict";

  const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

  const SKY = [
    "#02060f", "#030814", "#040c1c", "#061126",
    "#081732", "#0b1e40", "#0e264f", "#123060", "#163b72",
  ];
  const SURFACE_SEA = [
    "#133a72", "#0f3162", "#0c2852", "#092043", "#071836", "#051229",
  ];
  const DEPTH_WATER = [
    "#0e3164", "#0b2854", "#092146", "#071b3a", "#061630",
    "#051228", "#040e20", "#030b1a", "#020814", "#02060f",
  ];
  const CREST = ["#225aa0", "#1b4d8c", "#164078", "#123564", "#0e2a52"];
  const STAR = ["#eef4fa", "#a8c2e2", "#50709c"];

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
    return (BAYER[((y & 3) << 2) | (x & 3)] + 0.5) / 16;
  }

  function bayerBand(ctx, x, y, w, h, palette, yFrom, yTo) {
    const span = Math.max(1, yTo - yFrom);
    for (let row = y; row < y + h; row++) {
      const t = Math.max(0, Math.min(0.9999, (row - yFrom) / span)) * (palette.length - 1);
      const base = Math.floor(t);
      const frac = t - base;
      const a = palette[base];
      const b = palette[Math.min(palette.length - 1, base + 1)];
      ctx.fillStyle = a;
      ctx.fillRect(x, row, w, 1);
      if (frac > 0.12 && a !== b) {
        ctx.fillStyle = b;
        const rIdx = (row & 3) << 2;
        for (let col = x; col < x + w; col++) {
          if (frac > (BAYER[rIdx | (col & 3)] + 0.5) / 16) {
            ctx.fillRect(col, row, 1, 1);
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

  function drawSprite(ctx, sprite, x, y, map, flipX) {
    const h = sprite.length;
    const w = sprite[0].length;
    for (let r = 0; r < h; r++) {
      const row = sprite[r];
      for (let c = 0; c < w; c++) {
        const ch = row[c];
        const col = map[ch];
        if (!col) continue;
        const dx = flipX ? w - 1 - c : c;
        ctx.fillStyle = col;
        ctx.fillRect(x + dx, y + r, 1, 1);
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
    // Anchor ledge kelp onto actual cliff shelves in #why and #waitlist depths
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
    };
  }

  function drawMoon(ctx, m, camY) {
    const my = Math.round(m.y - camY * 0.45);
    const glowR = Math.round(m.r * 2.35);
    if (my + glowR < 0 || my - glowR > ctx.canvas.height) return;

    for (let y = -glowR; y <= glowR; y++) {
      for (let x = -glowR; x <= glowR; x++) {
        const d = Math.sqrt(x * x + y * y);
        if (d <= m.r || d > glowR) continue;
        const k = 1 - (d - m.r) / (glowR - m.r);
        const t = bayerVal(m.x + x, my + y);
        if (k * k * 0.88 > t) {
          ctx.fillStyle = k > 0.7 && k * 0.88 > t + 0.34 ? "#2760ab" : "#153d75";
          ctx.fillRect(m.x + x, my + y, 1, 1);
        }
      }
    }
    const off = m.r * 0.42;
    for (let y = -m.r; y <= m.r; y++) {
      for (let x = -m.r; x <= m.r; x++) {
        if (x * x + y * y <= m.r * m.r) {
          const lit = (x + off) * (x + off) + (y + off) * (y + off) <= m.r * m.r * 1.16;
          ctx.fillStyle = lit ? "#e6effa" : "#c0d2e8";
          ctx.fillRect(m.x + x, my + y, 1, 1);
        }
      }
    }
    ctx.fillStyle = "#b4c8e2";
    for (const [cx, cy, cr] of [[-0.34, -0.24, 0.17], [0.22, 0.16, 0.13], [-0.1, 0.38, 0.09]]) {
      const rr = Math.max(1, Math.round(m.r * cr));
      for (let y = -rr; y <= rr; y++) {
        for (let x = -rr; x <= rr; x++) {
          if (x * x + y * y <= rr * rr) {
            ctx.fillRect(m.x + Math.round(m.r * cx) + x, my + Math.round(m.r * cy) + y, 1, 1);
          }
        }
      }
    }
  }

  function drawSurfaceFin(ctx, s, time, camY) {
    const sy = Math.round(s.fin.y - camY);
    if (sy < -14 || sy > s.viewH + 14) return;
    const travel = s.w + 48;
    const fx = Math.round(((s.fin.x + time * s.fin.speed) % travel) - 24);
    const fy = sy + Math.round(Math.sin(time * 1.7) * 0.6);
    const rows = [[0, 1], [0, 2], [0, 2], [0, 3], [-1, 3], [-1, 4], [-2, 4], [-2, 5], [-3, 5], [-4, 6]];
    for (let i = 0; i < rows.length; i++) {
      const [a, b] = rows[i];
      ctx.fillStyle = "#030a18";
      ctx.fillRect(fx + a, fy - rows.length + i, b - a + 1, 1);
      ctx.fillStyle = "#0772fe";
      ctx.fillRect(fx + b, fy - rows.length + i, 1, 1);
    }
    const foam = Math.floor(time * 6) & 1;
    ctx.fillStyle = "#eef4fa";
    ctx.fillRect(fx + 7, fy, 2 + foam, 1);
    ctx.fillRect(fx - 5, fy, 2, 1);
    ctx.fillStyle = "#5aa2ff";
    ctx.fillRect(fx - 3, fy, 9, 1);
    ctx.fillRect(fx - 10 - foam, fy + 1, 5, 1);
    ctx.fillStyle = "#0772fe";
    ctx.fillRect(fx - 17 - foam, fy + 2, 5, 1);
  }

  // Natural continuous stepped rock cliffs with true upward-ledge moonlit highlights & subtle Bayer strata!
  function drawCliff(ctx, cliff, side, w, viewH, camY, parallax, body, shade, rim) {
    const py = Math.round(camY * parallax);
    const yStart = Math.max(0, cliff.startY - py);
    const yEnd = Math.min(viewH, cliff.endY - py);
    for (let sy = yStart; sy < yEnd; sy++) {
      const idx = sy + py - cliff.startY;
      const cw = cliff.widths[idx];
      if (cw <= 0) continue;
      const prevW = idx > 0 ? cliff.widths[idx - 1] : 0;
      const x0 = side < 0 ? 0 : w - cw;
      ctx.fillStyle = body;
      ctx.fillRect(x0, sy, cw, 1);

      // Subtle darker inner rock dither depth away from the cliff face
      const inner = Math.max(0, cw - 6);
      if (inner > 0) {
        ctx.fillStyle = shade;
        ctx.fillRect(side < 0 ? 0 : w - inner, sy, inner, 1);
      }

      // Crisp 1px rock edge highlight facing the open ocean
      ctx.fillStyle = rim;
      const edgeX = side < 0 ? cw - 1 : x0;
      ctx.fillRect(edgeX, sy, 1, 1);
      // Upward-facing horizontal rock shelf catches moonlight!
      if (cw > prevW) {
        const ledgeW = cw - prevW;
        const lx = side < 0 ? prevW : x0;
        ctx.fillRect(lx, sy, ledgeW, 1);
      }
    }
  }

  function drawCrystalGlow(ctx, cx, cy, r, intensity, viewH) {
    if (cy + r < 0 || cy - r > viewH) return;
    for (let dy = -r; dy <= r; dy++) {
      const py = cy + dy;
      if (py < 0 || py >= viewH) continue;
      for (let dx = -r; dx <= r; dx++) {
        const d = Math.sqrt(dx * dx + dy * dy);
        if (d > r) continue;
        const k = (1 - d / r) * intensity;
        if (k * k > bayerVal(cx + dx, py)) {
          ctx.fillStyle = k > 0.55 ? "#1b59c4" : "#0b275c";
          ctx.fillRect(cx + dx, py, 1, 1);
        }
      }
    }
  }

  function draw(ctx, s, time, scrollFrac) {
    const w = s.w;
    const vh = s.viewH;
    const maxCam = Math.max(0, s.worldH - vh);
    const camY = Math.round(Math.max(0, Math.min(1, scrollFrac)) * maxCam);

    const horScreen = s.horizon - camY;
    const surfEndScreen = s.surfaceEnd - camY;

    // 1. Night Sky
    if (horScreen > 0) {
      const y1 = Math.min(vh, horScreen);
      bayerBand(ctx, 0, 0, w, y1, SKY, -camY, horScreen);

      ctx.fillStyle = "#1d3a68";
      for (const d of s.dust) {
        const sy = Math.round(d.y - camY * 0.5);
        if (sy >= 0 && sy < y1) ctx.fillRect(d.x, sy, 1, 1);
      }
      for (const st of s.stars) {
        const sy = Math.round(st.y - camY * 0.55);
        if (sy < 0 || sy >= y1) continue;
        const fl = Math.sin(time * st.speed + st.phase);
        const lvl = Math.min(2, st.level + (fl < -0.6 ? 1 : 0));
        ctx.fillStyle = STAR[lvl];
        ctx.fillRect(st.x, sy, 1, 1);
        if (st.big && fl > -0.15) {
          ctx.fillStyle = STAR[2];
          ctx.fillRect(st.x - 1, sy, 1, 1);
          ctx.fillRect(st.x + 1, sy, 1, 1);
          ctx.fillRect(st.x, sy - 1, 1, 1);
          ctx.fillRect(st.x, sy + 1, 1, 1);
        }
      }

      drawMoon(ctx, s.moon, camY);

      const drawIslands = (tops, body, rim) => {
        for (let x = 0; x < w; x++) {
          if (tops[x] < 0) continue;
          const topS = tops[x] - camY;
          if (topS >= y1) continue;
          const drawTop = Math.max(0, topS);
          ctx.fillStyle = body;
          ctx.fillRect(x, drawTop, 1, y1 - drawTop);
          if (topS >= 0) {
            ctx.fillStyle = rim;
            ctx.fillRect(x, topS, 1, 1);
          }
        }
      };
      drawIslands(s.farIslands, "#091b36", "#143564");
      drawIslands(s.nearIslands, "#051126", "#0e2950");
    }

    // 2. Surface Sea
    if (surfEndScreen > 0 && horScreen < vh) {
      const y0 = Math.max(0, horScreen);
      const y1 = Math.min(vh, surfEndScreen);
      bayerBand(ctx, 0, y0, w, y1 - y0, SURFACE_SEA, horScreen, surfEndScreen);

      if (horScreen >= 0 && horScreen < vh) {
        ctx.fillStyle = "#1f5596";
        ctx.fillRect(0, horScreen, w, 1);
      }

      const surfH = s.surfaceEnd - s.horizon;
      for (const ln of s.waveLines) {
        const sy = ln.y - camY;
        if (sy < y0 || sy >= y1) continue;
        const freq = 0.52 / (1 + ln.depth * 5.5);
        const speed = (0.8 + ln.depth * 2.3) * ln.drift;
        const crest = CREST[Math.min(CREST.length - 1, Math.floor(ln.depth * CREST.length))];
        for (let x = 0; x < w; x++) {
          const v = Math.sin(x * freq + time * speed + ln.phase) + 0.5 * Math.sin(x * freq * 0.42 - time * speed * 0.65 + ln.phase2);
          if (v > 1.06) {
            ctx.fillStyle = v > 1.4 && ln.depth > 0.2 ? "#0772fe" : crest;
            ctx.fillRect(x, sy, 1, 1);
          }
        }
      }

      for (let sy = y0 + 1; sy < y1; sy++) {
        const worldY = sy + camY;
        const depth = (worldY - s.horizon) / Math.max(1, surfH);
        if (depth < 0.45 && (worldY & 1)) continue;
        const half = s.moon.r * (0.35 + depth * 1.85);
        const sway = Math.sin(worldY * 0.42 - time * 1.5) * (1 + depth * 2.8);
        const cx = s.moon.x + sway;
        const n = Math.sin(worldY * 91.7) * 437.5;
        const rowPhase = (n - Math.floor(n)) * 6.283;
        const rowSpeed = 1.4 + (rowPhase % 1.6);
        for (let x = Math.floor(cx - half); x <= Math.ceil(cx + half); x++) {
          if (x < 0 || x >= w) continue;
          const edge = Math.abs(x - cx) / half;
          const v = Math.sin(x * 0.42 + rowPhase - time * rowSpeed) + Math.sin(x * 0.17 - rowPhase * 1.3 + time * rowSpeed * 0.6);
          if (v > edge * 1.6 - 0.35) {
            ctx.fillStyle = v > 1.2 && edge < 0.48 ? "#e6effa" : v > 0.5 ? "#5aa2ff" : "#255ca6";
            ctx.fillRect(x, sy, 1, 1);
          }
        }
      }

      drawSurfaceFin(ctx, s, time, camY);
    }

    // 3. Continuous Underwater Ocean Dive
    if (surfEndScreen < vh) {
      const y0 = Math.max(0, surfEndScreen);
      bayerBand(ctx, 0, y0, w, vh - y0, DEPTH_WATER, surfEndScreen, s.worldH - camY);

      // Shimmering underside of ocean surface
      if (surfEndScreen >= -4 && surfEndScreen < vh + 4) {
        for (let x = 0; x < w; x++) {
          const waveOff = Math.round(Math.sin(x * 0.11 + time * 2.1) + Math.sin(x * 0.045 - time * 1.3));
          const sy = surfEndScreen + waveOff;
          if (sy >= 0 && sy < vh) {
            ctx.fillStyle = Math.sin(x * 0.18 - time * 2.8) > 0.4 ? "#5aa2ff" : "#1d56a3";
            ctx.fillRect(x, sy, 1, 1);
            if (sy + 1 < vh) {
              ctx.fillStyle = "#103468";
              ctx.fillRect(x, sy + 1, 1, 2);
            }
          }
        }
      }

      // Diagonal moonlight god-rays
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
          const x0 = Math.max(0, Math.floor(cx - half));
          const x1 = Math.min(w - 1, Math.ceil(cx + half));
          const rIdx = (sy & 3) << 2;
          for (let x = x0; x <= x1; x++) {
            const edge = 1 - Math.abs(x - cx) / Math.max(1, half);
            const k = fade * edge;
            if (k > (BAYER[rIdx | (x & 3)] + 0.5) / 16) {
              ctx.fillStyle = k > 0.25 ? "#1c529c" : "#123870";
              ctx.fillRect(x, sy, 1, 1);
            }
          }
        }
      }

      // Distant mid-depth twilight reef ridge (gives rich layered depth right behind #why!)
      const midBase = Math.round(s.midRidgeY - camY * 0.72);
      if (midBase - 65 < vh && midBase + 45 > 0) {
        for (let x = 0; x < w; x++) {
          const topY = midBase - s.midRidge[x];
          const botY = Math.min(vh, midBase + 38);
          if (topY >= vh || botY <= 0) continue;
          const drawTop = Math.max(0, topY);
          ctx.fillStyle = "#041126";
          ctx.fillRect(x, drawTop, 1, botY - drawTop);
          if (topY >= 0 && topY < vh) {
            ctx.fillStyle = "#11315f";
            ctx.fillRect(x, topY, 1, 1);
          }
          // Soft Bayer dissolve at bottom of distant ridge so it fades into misty water
          for (let fy = Math.max(0, midBase + 16); fy < botY; fy++) {
            const ft = (fy - (midBase + 16)) / 22;
            if (ft > bayerVal(x, fy)) {
              ctx.fillStyle = "#040f22";
              ctx.fillRect(x, fy, 1, 1);
            }
          }
        }
      }

      // Sleek distant cruising Mako shark silhouettes (readable moonlit dorsal rim!)
      const sharkPal = { r: "#245aa6", b: "#0d2852", d: "#061630" };
      for (const sh of s.deepSharks) {
        const sy = Math.round(sh.y - camY * 0.84);
        if (sy < -26 || sy > vh + 26) continue;
        const span = w + 100;
        let sx = (sh.x + time * sh.speed * sh.dir) % span;
        if (sx < 0) sx += span;
        sx = Math.round(sx - 50);
        const bob = Math.round(Math.sin(time * 1.1 + sh.y) * 1.4);
        drawSprite(ctx, SHARK_SPRITE, sx, sy + bob, sharkPal, sh.dir > 0);
      }

      // Distant pixel fish schools
      ctx.fillStyle = "#1d4e8e";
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
          ctx.fillRect(fx, fy, 3, 1);
          ctx.fillRect(fx + (sc.dir > 0 ? 1 : 0), fy - 1, 1, 1);
          ctx.fillRect(fx + (sc.dir > 0 ? -1 : 3), fy + ((Math.floor(time * 5 + o.dx) & 1) ? -1 : 1), 1, 1);
        }
      }

      // Far parallax organic basalt cliffs
      drawCliff(ctx, s.farLeftCliff, -1, w, vh, camY, 0.8, "#051126", "#030b19", "#102d59");
      drawCliff(ctx, s.farRightCliff, 1, w, vh, camY, 0.8, "#051126", "#030b19", "#102d59");

      // Far seabed reef range
      const farFloorBase = Math.round(s.seabedY - camY * 0.92);
      if (farFloorBase - 70 < vh) {
        for (let x = 0; x < w; x++) {
          const topY = farFloorBase - s.farReef[x];
          if (topY >= vh) continue;
          const drawTop = Math.max(0, topY);
          ctx.fillStyle = "#040d1e";
          ctx.fillRect(x, drawTop, 1, vh - drawTop);
          if (topY >= 0) {
            ctx.fillStyle = "#0f2b54";
            ctx.fillRect(x, topY, 1, 1);
          }
        }
      }

      // Near parallax organic basalt cliffs framing left & right
      drawCliff(ctx, s.nearLeftCliff, -1, w, vh, camY, 1.0, "#030a18", "#02060f", "#153a70");
      drawCliff(ctx, s.nearRightCliff, 1, w, vh, camY, 1.0, "#030a18", "#02060f", "#153a70");

      // Delicate glowing bioluminescent jellyfish pulsing gently on the flanks
      const jellyPal = { w: "#dcecff", l: "#5aa2ff", b: "#1862d4", d: "#0b3070" };
      for (const j of s.jellies) {
        const bob = Math.sin(time * j.speed + j.phase) * 3.5;
        const jy = Math.round(j.y - camY * 0.94 + bob);
        if (jy < -16 || jy > vh + 16) continue;
        const jx = Math.round(j.x + Math.sin(time * 0.5 + j.phase) * 2.2);
        drawCrystalGlow(ctx, jx + 3, jy + 3, 10, 0.45, vh);
        const frame = Math.sin(time * j.speed * 2 + j.phase) > 0 ? JELLY_A : JELLY_B;
        drawSprite(ctx, frame, jx, jy, jellyPal, false);
      }

      // Glowing Mako-blue deep-sea crystals with Bayer light halo
      const crystalPal = { w: "#eef4fa", l: "#5aa2ff", b: "#0772fe", d: "#0e3078" };
      for (const cr of s.crystals) {
        const cy = Math.round(cr.y - camY);
        if (cy < -30 || cy > vh + 30) continue;
        const pulse = 0.72 + 0.22 * Math.sin(time * 1.6 + cr.phase);
        drawCrystalGlow(ctx, cr.x + 3, cy + 4, cr.large ? 18 : 13, pulse, vh);
        drawSprite(ctx, cr.large ? CRYSTAL_LG : CRYSTAL_SM, cr.x, cy, crystalPal, false);
      }

      // Swaying pixel kelp anchored on rock shelves & seabed
      for (const k of s.kelps) {
        const by = Math.round(k.baseY - camY);
        if (by - k.h > vh || by < 0) continue;
        for (let seg = 0; seg < k.h; seg++) {
          const sy = by - seg;
          if (sy < 0 || sy >= vh) continue;
          const frac = seg / k.h;
          const sway = Math.round(Math.sin(time * k.speed + k.phase - seg * 0.22) * (1 + frac * 2.5));
          const sx = k.x + sway;
          ctx.fillStyle = seg % 5 === 0 ? "#16467d" : "#0c2b54";
          ctx.fillRect(sx, sy, 1, 1);
          if (seg > 3 && seg % 4 === 0) {
            const side = (seg / 4) % 2 === 0 ? 1 : -1;
            ctx.fillStyle = "#1b5594";
            ctx.fillRect(sx + side, sy, 2, 1);
          }
        }
      }

      // Seabed weathered stone pillars & sunken iron anchor
      for (const p of s.pillars) {
        const topY = Math.round(p.baseY - p.h - camY);
        const botY = Math.round(p.baseY - camY);
        if (botY < 0 || topY > vh) continue;
        ctx.fillStyle = "#081730";
        ctx.fillRect(p.x, topY, p.w, p.h);
        ctx.fillStyle = "#173c70";
        ctx.fillRect(p.x, topY, p.w, 2);
        ctx.fillRect(p.x, topY, 1, p.h);
        ctx.fillStyle = "#030a17";
        ctx.fillRect(p.x + 2, topY + 6, p.w - 3, 1);
        ctx.fillRect(p.x + 1, topY + 13, p.w - 4, 1);
      }

      const anchorSY = Math.round(s.anchorY - camY);
      if (anchorSY > -20 && anchorSY < vh + 20) {
        drawSprite(
          ctx,
          ANCHOR_SPRITE,
          s.anchorX,
          anchorSY,
          { O: "#02060f", d: "#13294a", l: "#2b5791" },
          false,
        );
      }

      // Foreground stepped basalt ocean seabed floor
      for (let x = 0; x < w; x++) {
        const fy = Math.round(s.floorNear[x] - camY);
        if (fy >= vh) continue;
        const drawY = Math.max(0, fy);
        ctx.fillStyle = "#02060f";
        ctx.fillRect(x, drawY, 1, vh - drawY);
        if (fy >= 0 && fy < vh) {
          ctx.fillStyle = "#153a70";
          ctx.fillRect(x, fy, 1, 1);
          if (fy + 1 < vh) {
            ctx.fillStyle = "#081933";
            ctx.fillRect(x, fy + 1, 1, 3);
          }
        }
      }

      // Bioluminescent drifting motes
      for (const m of s.motes) {
        const sy = Math.round(m.y - camY + Math.sin(time * 0.7 + m.phase) * 2.5);
        if (sy < y0 + 4 || sy >= vh) continue;
        const glow = Math.sin(time * m.speed + m.phase);
        if (glow < 0.15) continue;
        ctx.fillStyle = m.bright && glow > 0.72 ? "#8ec0ff" : "#0772fe";
        ctx.fillRect(m.x, sy, 1, 1);
      }

      // Crisp rising pixel air bubbles
      const waterDepth = Math.max(1, s.worldH - s.surfaceEnd);
      for (const b of s.bubbles) {
        let wy = b.y - time * b.speed;
        wy = s.surfaceEnd + (((wy - s.surfaceEnd) % waterDepth) + waterDepth) % waterDepth;
        const sy = Math.round(wy - camY);
        if (sy < y0 + 2 || sy >= vh) continue;
        const bx = Math.round(b.x + Math.sin(time * 1.8 + b.wobble) * 1.4);
        if (b.size === 1) {
          ctx.fillStyle = "#4d8be0";
          ctx.fillRect(bx, sy, 1, 1);
        } else {
          ctx.fillStyle = "#2b62b0";
          ctx.fillRect(bx, sy, 2, 2);
          ctx.fillStyle = "#d8ebff";
          ctx.fillRect(bx, sy, 1, 1);
        }
      }
    }
  }

  global.MakoWorld = { build, draw };
})(window);
