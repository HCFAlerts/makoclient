(function (global) {
  "use strict";

  const PALETTE = {
    sky: ["#02060f", "#030913", "#050d1c", "#071226", "#091831", "#0b1f3d", "#0e274b", "#11305a", "#153a6a"],
    sea: ["#0f3060", "#0c2851", "#0a2143", "#081a37", "#06142b", "#040e20", "#030a17"],
    crest: ["#1d4f8f", "#18467f", "#143c6f", "#11335f", "#0e2b52"],
    trough: "#05112a",
    far: "#0a1d3a",
    farTop: "#143462",
    near: "#06132a",
    nearTop: "#0f2a52",
    moon: "#e4edf7",
    moonShade: "#c3d3e7",
    moonGlow: "#1b4a8a",
    star: ["#eef4fa", "#9fb7d6", "#4b6b96"],
    blue: "#0772fe",
    blueLight: "#5aa2ff",
    white: "#eef4fa",
    fin: "#040b18",
  };

  const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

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

  function build(w, h, seed, opts) {
    const o = opts || {};
    const r = rng(seed);
    const horizon = Math.round(h * (o.horizon || 0.6));
    const moon = { x: Math.round(w * (o.moonX || 0.74)), y: Math.round(h * (o.moonY || 0.2)), r: Math.max(6, Math.round(h * 0.075)) };

    const stars = [];
    const starCount = Math.round((w * horizon) / 160);
    for (let i = 0; i < starCount; i++) {
      const x = Math.floor(r() * w);
      const y = Math.floor(r() * (horizon - 6));
      const dx = x - moon.x;
      const dy = y - moon.y;
      if (dx * dx + dy * dy < (moon.r * 2.6) ** 2) continue;
      const roll = r();
      stars.push({ x, y, level: roll < 0.12 ? 0 : roll < 0.45 ? 1 : 2, big: roll < 0.025, phase: r() * 6.283, speed: 0.6 + r() * 1.8 });
    }

    function islands(count, minW, maxW, minPeak, maxPeak) {
      const heights = new Array(w).fill(0);
      for (let i = 0; i < count; i++) {
        const cx = r() * w;
        const half = (minW + r() * (maxW - minW)) / 2;
        const peak = minPeak + r() * (maxPeak - minPeak);
        const skew = 0.6 + r() * 0.8;
        let x = Math.floor(cx - half);
        while (x < cx + half) {
          const run = 2 + Math.floor(r() * 4);
          const dx = (x - cx) / half;
          const shape = dx < 0 ? 1 - Math.pow(-dx, skew) : 1 - Math.pow(dx, 2 - skew * 0.5);
          const step = Math.max(1, Math.round(peak * Math.max(0, shape) * (0.85 + r() * 0.3)));
          for (let k = 0; k < run; k++, x++) if (x >= 0 && x < w) heights[x] = Math.max(heights[x], step);
        }
      }
      return heights.map((v) => (v > 0 ? horizon - v : -1));
    }

    const far = islands(Math.max(2, Math.round(w / 90)), w * 0.08, w * 0.22, h * 0.04, h * 0.12);
    const near = islands(Math.max(1, Math.round(w / 160)), w * 0.05, w * 0.14, h * 0.015, h * 0.05);

    const seaH = h - horizon;
    const lines = [];
    let row = 1;
    while (row < seaH) {
      const depth = row / seaH;
      lines.push({ y: horizon + row, depth, phase: r() * 6.283, phase2: r() * 6.283, drift: (r() < 0.5 ? -1 : 1) * (0.5 + r() * 0.5) });
      row += 1 + Math.floor(depth * depth * 6);
    }

    const sparkles = [];
    for (let i = 0; i < Math.round(w / 12); i++) sparkles.push({ x: r(), y: r(), phase: r() * 6.283, speed: 1.5 + r() * 3 });

    const fin = { x: o.finX !== undefined ? o.finX * w : r() * w, y: horizon + Math.round(seaH * 0.45), speed: Math.max(3, w / 80) };

    return { w, h, horizon, moon, stars, far, near, lines, sparkles, fin };
  }

  function fillDithered(ctx, x, y, w, h, colors, from, to) {
    for (let row = y; row < y + h; row++) {
      const t = (row - from) / Math.max(1, to - from);
      const idx = t * colors.length;
      const base = Math.floor(idx);
      const frac = idx - base;
      const a = colors[Math.min(colors.length - 1, Math.max(0, base))];
      const b = colors[Math.min(colors.length - 1, Math.max(0, base + 1))];
      ctx.fillStyle = a;
      ctx.fillRect(x, row, w, 1);
      if (frac >= 0.75 && a !== b) {
        ctx.fillStyle = b;
        for (let col = x + (row & 1); col < x + w; col += 2) ctx.fillRect(col, row, 1, 1);
      }
    }
  }

  function drawMoon(ctx, m) {
    const glowR = Math.round(m.r * 2.4);
    for (let y = -glowR; y <= glowR; y++) {
      for (let x = -glowR; x <= glowR; x++) {
        const d = Math.sqrt(x * x + y * y);
        if (d <= m.r || d > glowR) continue;
        const k = 1 - (d - m.r) / (glowR - m.r);
        const t = (BAYER[((y + 64) & 3) * 4 + ((x + 64) & 3)] + 0.5) / 16;
        if (k * k * 0.9 > t) {
          ctx.fillStyle = k > 0.72 && k * 0.9 > t + 0.35 ? "#2a63ad" : PALETTE.moonGlow;
          ctx.fillRect(m.x + x, m.y + y, 1, 1);
        }
      }
    }
    const off = m.r * 0.45;
    for (let y = -m.r; y <= m.r; y++) {
      for (let x = -m.r; x <= m.r; x++) {
        if (x * x + y * y <= m.r * m.r) {
          const lit = (x + off) * (x + off) + (y + off) * (y + off) <= m.r * m.r * 1.15;
          ctx.fillStyle = lit ? PALETTE.moon : PALETTE.moonShade;
          ctx.fillRect(m.x + x, m.y + y, 1, 1);
        }
      }
    }
    ctx.fillStyle = PALETTE.moonShade;
    const craters = [[-0.35, -0.25, 0.18], [0.2, 0.15, 0.14], [-0.1, 0.4, 0.1]];
    for (const [cx, cy, cr] of craters) {
      const rr = Math.max(1, Math.round(m.r * cr));
      for (let y = -rr; y <= rr; y++)
        for (let x = -rr; x <= rr; x++)
          if (x * x + y * y <= rr * rr) ctx.fillRect(m.x + Math.round(m.r * cx) + x, m.y + Math.round(m.r * cy) + y, 1, 1);
    }
  }

  function drawRidge(ctx, s, tops, body, top) {
    for (let x = 0; x < s.w; x++) {
      if (tops[x] < 0) continue;
      ctx.fillStyle = body;
      ctx.fillRect(x, tops[x], 1, s.horizon - tops[x]);
      ctx.fillStyle = top;
      ctx.fillRect(x, tops[x], 1, 1);
      if (x > 0 && tops[x - 1] > tops[x]) ctx.fillRect(x, tops[x], 1, Math.min(tops[x - 1], s.horizon) - tops[x]);
    }
  }

  function drawReflection(ctx, s, tops, color, time) {
    ctx.fillStyle = color;
    for (let x = 0; x < s.w; x++) {
      if (tops[x] < 0) continue;
      const height = Math.round((s.horizon - tops[x]) * 0.8);
      for (let y = 1; y <= height; y += 2) {
        const sway = Math.round(Math.sin(y * 0.9 + time * 2.4) * (y / 8));
        ctx.fillRect(x + sway, s.horizon + y, 1, 1);
      }
    }
  }

  function drawWaves(ctx, s, time) {
    for (const ln of s.lines) {
      const freq = 0.55 / (1 + ln.depth * 6);
      const speed = (0.8 + ln.depth * 2.5) * ln.drift;
      const crest = PALETTE.crest[Math.min(PALETTE.crest.length - 1, Math.floor(ln.depth * PALETTE.crest.length))];
      const thick = ln.depth > 0.55 ? 2 : 1;
      for (let x = 0; x < s.w; x++) {
        const v = Math.sin(x * freq + time * speed + ln.phase) + 0.55 * Math.sin(x * freq * 0.41 - time * speed * 0.7 + ln.phase2);
        if (v > 1.05) {
          ctx.fillStyle = v > 1.42 && ln.depth > 0.2 ? PALETTE.blue : crest;
          ctx.fillRect(x, ln.y, 1, 1);
          if (thick === 2 && v > 1.2) {
            ctx.fillStyle = PALETTE.trough;
            ctx.fillRect(x, ln.y + 1, 1, 1);
          }
        }
      }
    }
  }

  function drawMoonPath(ctx, s, time) {
    const seaH = s.h - s.horizon;
    for (let y = s.horizon + 1; y < s.h; y++) {
      const depth = (y - s.horizon) / seaH;
      if (depth < 0.5 && (y & 1)) continue;
      const half = s.moon.r * (0.35 + depth * 1.9);
      const sway = Math.sin(y * 0.45 - time * 1.6) * (1 + depth * 3);
      const cx = s.moon.x + sway;
      const n = Math.sin(y * 91.7) * 437.5;
      const rowPhase = (n - Math.floor(n)) * 6.283;
      const rowSpeed = 1.5 + (rowPhase % 1.7);
      for (let x = Math.floor(cx - half); x <= Math.ceil(cx + half); x++) {
        const edge = Math.abs(x - cx) / half;
        const v = Math.sin(x * 0.42 + rowPhase - time * rowSpeed) + Math.sin(x * 0.17 - rowPhase * 1.3 + time * rowSpeed * 0.6);
        if (v > edge * 1.6 - 0.4) {
          ctx.fillStyle = v > 1.2 && edge < 0.5 ? PALETTE.moon : v > 0.5 ? PALETTE.blueLight : "#2a63ad";
          ctx.fillRect(x, y, 1, 1);
        }
      }
    }
  }

  function drawSparkles(ctx, s, time) {
    const seaH = s.h - s.horizon;
    for (const sp of s.sparkles) {
      const on = Math.sin(time * sp.speed + sp.phase);
      if (on < 0.85) continue;
      const x = Math.round(sp.x * s.w);
      const y = s.horizon + 2 + Math.round(sp.y * (seaH - 3));
      ctx.fillStyle = PALETTE.white;
      ctx.fillRect(x, y, 1, 1);
      if (on > 0.97) {
        ctx.fillStyle = PALETTE.blueLight;
        ctx.fillRect(x - 1, y, 1, 1);
        ctx.fillRect(x + 1, y, 1, 1);
      }
    }
  }

  function drawFin(ctx, s, time) {
    const travel = s.w + 40;
    const fx = Math.round(((s.fin.x + time * s.fin.speed) % travel) - 20);
    const fy = s.fin.y + Math.round(Math.sin(time * 1.7) * 0.6);
    const rows = [[0, 1], [0, 2], [0, 2], [0, 3], [-1, 3], [-1, 4], [-2, 4], [-2, 5], [-3, 5], [-4, 6]];
    rows.forEach(([a, b], i) => {
      ctx.fillStyle = PALETTE.fin;
      ctx.fillRect(fx + a, fy - rows.length + i, b - a + 1, 1);
      ctx.fillStyle = PALETTE.blue;
      ctx.fillRect(fx + b, fy - rows.length + i, 1, 1);
    });
    const foam = Math.floor(time * 6) & 1;
    ctx.fillStyle = PALETTE.white;
    ctx.fillRect(fx + 7, fy, 2 + foam, 1);
    ctx.fillRect(fx - 5, fy, 2, 1);
    ctx.fillStyle = PALETTE.blueLight;
    ctx.fillRect(fx - 3, fy, 9, 1);
    ctx.fillRect(fx - 10 - foam, fy + 1, 5, 1);
    ctx.fillStyle = PALETTE.blue;
    ctx.fillRect(fx - 18 - foam, fy + 2, 5, 1);
    ctx.fillRect(fx - 27, fy + 3, 4, 1);
  }

  function draw(ctx, s, time) {
    fillDithered(ctx, 0, 0, s.w, s.horizon, PALETTE.sky, 0, s.horizon);

    for (const st of s.stars) {
      const flicker = Math.sin(time * st.speed + st.phase);
      const level = Math.min(2, st.level + (flicker < -0.6 ? 1 : 0));
      ctx.fillStyle = PALETTE.star[level];
      ctx.fillRect(st.x, st.y, 1, 1);
      if (st.big && flicker > -0.2) {
        ctx.fillStyle = PALETTE.star[2];
        ctx.fillRect(st.x - 1, st.y, 1, 1);
        ctx.fillRect(st.x + 1, st.y, 1, 1);
        ctx.fillRect(st.x, st.y - 1, 1, 1);
        ctx.fillRect(st.x, st.y + 1, 1, 1);
      }
    }

    drawMoon(ctx, s.moon);
    drawRidge(ctx, s, s.far, PALETTE.far, PALETTE.farTop);
    drawRidge(ctx, s, s.near, PALETTE.near, PALETTE.nearTop);

    fillDithered(ctx, 0, s.horizon, s.w, s.h - s.horizon, PALETTE.sea, s.horizon, s.h);
    ctx.fillStyle = "#1a4a86";
    ctx.fillRect(0, s.horizon, s.w, 1);
    drawReflection(ctx, s, s.far, "#0b2550", time);
    drawReflection(ctx, s, s.near, "#071a36", time);
    drawWaves(ctx, s, time);
    drawMoonPath(ctx, s, time);
    drawSparkles(ctx, s, time);
    drawFin(ctx, s, time);
  }

  global.MakoScene = { build, draw, PALETTE };
})(window);
