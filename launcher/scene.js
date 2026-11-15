const W = 480;
const H = 270;
const HORIZON = 151;
const SEA = H - HORIZON;
const MOON = { x: 374, y: 62, r: 21 };
const LAMP = { x: 98, y: 115 };
const BOAT = { x: 214, y: HORIZON - 11 };
const FIN_Y = 172;
const IDLE_FPS = 12;
const ACTION_FPS = 30;
const FIN_SPEED = 2.5;

const rgba = (hex, alpha = 255) => {
  const n = parseInt(hex.slice(1), 16);
  return ((alpha << 24) | ((n & 0xff) << 16) | (n & 0xff00) | (n >> 16)) >>> 0;
};
const INK = {
  white: rgba("#eef4fa"),
  star: rgba("#9fb7d6"),
  dim: rgba("#4b6b96"),
  moon: rgba("#e4edf7"),
  light: rgba("#5aa2ff"),
  blue: rgba("#0772fe"),
  halo: rgba("#2a63ad"),
  trough: rgba("#05112a"),
  fin: rgba("#030812"),
  finShade: rgba("#0a1a33"),
  lamp: rgba("#ffe3a3"),
  beam: rgba("#ffe3a3", 46),
  beamCore: rgba("#ffe3a3", 92),
  cloud: rgba("#0f2647", 225),
  cloudLow: rgba("#0a1a34", 225),
  rim: rgba("#1f477d", 235),
  rimBright: rgba("#3b72bb", 240),
  rimMoon: rgba("#a9c3e6", 250),
};
const BAYER = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];
const threshold = (x, y) => (BAYER[(y & 3) * 4 + (x & 3)] + 0.5) / 16;

function random(seed) {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function makeCloud(rand, width, depth) {
  const cells = [];
  const streaks = Array.from({ length: 3 + Math.floor(rand() * 3) }, (_, i) => ({
    from: Math.floor(rand() * width * 0.35),
    length: Math.floor(width * (0.45 + rand() * 0.5)),
    base: i * 3 + Math.floor(rand() * 2),
    height: 2 + rand() * depth,
  }));
  const seen = new Set();
  for (const s of streaks) {
    for (let i = 0; i < s.length; i++) {
      const x = s.from + i;
      if (x >= width) break;
      const u = i / s.length;
      const h = Math.round(s.height * Math.sin(Math.PI * u) ** 0.7);
      for (let k = -h; k <= Math.ceil(h * 0.35); k++) {
        const y = s.base + k + depth;
        const key = y * width + x;
        if (seen.has(key)) continue;
        seen.add(key);
        cells.push([x, y, k === -h ? 1 : k > 0 ? 2 : 0]);
      }
    }
  }
  return { cells, width };
}

export function startScene(canvas) {
  const context = canvas.getContext("2d", { alpha: true });
  canvas.width = W;
  canvas.height = H;
  const image = context.createImageData(W, H);
  const buffer = new Uint32Array(image.data.buffer);
  const rand = random(4021);
  const plot = (x, y, c) => {
    x = Math.round(x);
    y = Math.round(y);
    if (x >= 0 && y >= 0 && x < W && y < H) buffer[y * W + x] = c;
  };
  const span = (x0, x1, y, c) => {
    for (let x = Math.round(x0); x <= Math.round(x1); x++) plot(x, y, c);
  };

  const twinkles = [];
  while (twinkles.length < 36) {
    const x = Math.floor(rand() * W);
    const y = Math.floor((1 - Math.sqrt(rand())) * (HORIZON - 30));
    if (Math.hypot(x - MOON.x, y - MOON.y) < MOON.r * 2.8) continue;
    twinkles.push({
      x,
      y,
      speed: 0.15 + rand() * 0.45,
      phase: rand() * Math.PI * 2,
      big: twinkles.length < 4,
    });
  }
  const clouds = [
    { ...makeCloud(rand, 130, 4), y: 20, speed: 0.35, offset: 40 },
    { ...makeCloud(rand, 170, 5), y: 70, speed: 0.55, offset: 400 },
    { ...makeCloud(rand, 110, 3), y: 94, speed: 0.8, offset: 230 },
  ];
  const glints = [];
  let meteor = null;
  let nextMeteor = 15 + rand() * 20;

  function drawTwinkles(t) {
    for (const s of twinkles) {
      const v = Math.sin(t * s.speed + s.phase);
      if (v < 0.35) continue;
      plot(s.x, s.y, v > 0.85 ? INK.white : v > 0.6 ? INK.star : INK.dim);
      if (s.big && v > 0.8) {
        const arm = v > 0.95 ? 2 : 1;
        for (let k = 1; k <= arm; k++) {
          const c = k === 1 ? INK.star : INK.dim;
          plot(s.x - k, s.y, c);
          plot(s.x + k, s.y, c);
          plot(s.x, s.y - k, c);
          plot(s.x, s.y + k, c);
        }
      }
    }
  }

  function drawClouds(t) {
    for (const cloud of clouds) {
      const span = W + cloud.width;
      const left =
        Math.round((cloud.offset + t * cloud.speed) % span) - cloud.width;
      for (const [cx, cy, kind] of cloud.cells) {
        const x = left + cx;
        const y = cloud.y + cy;
        if (x < 0 || x >= W) continue;
        let c = kind === 2 ? INK.cloudLow : INK.cloud;
        if (kind === 1) {
          const d = Math.hypot(x - MOON.x, y - MOON.y);
          c = d < MOON.r * 2.2 ? INK.rimMoon : d < 110 ? INK.rimBright : INK.rim;
        } else if (kind === 0 && Math.hypot(x - MOON.x, y - MOON.y) < MOON.r) {
          c = (x + y) & 1 ? INK.cloud : INK.halo;
        }
        plot(x, y, c);
      }
    }
  }

  function drawMeteor(t, dt) {
    nextMeteor -= dt;
    if (!meteor && nextMeteor <= 0) {
      const left = rand() < 0.5;
      meteor = {
        x: left ? 60 + rand() * 160 : 200 + rand() * 120,
        y: 6 + rand() * 40,
        dx: left ? 1 : -1,
        age: 0,
      };
      nextMeteor = 25 + rand() * 35;
    }
    if (!meteor) return;
    meteor.age += dt;
    const life = 0.75;
    if (meteor.age > life) {
      meteor = null;
      return;
    }
    const travel = meteor.age * 150;
    const hx = meteor.x + meteor.dx * travel;
    const hy = meteor.y + travel * 0.42;
    const tail = Math.min(18, travel);
    const fading = meteor.age > life * 0.7;
    for (let i = 0; i <= tail; i++) {
      const c =
        i === 0 ? (fading ? INK.star : INK.white) : i < 5 ? INK.star : i < 11 ? INK.light : INK.halo;
      plot(hx - meteor.dx * i, hy - i * 0.42, c);
    }
  }

  function pathHalf(d) {
    return MOON.r * (0.34 + d * 2.3);
  }

  function drawGlints(dt) {
    while (glints.length < 14) {
      const d = 0.04 + rand() * 0.8;
      const u = (rand() + rand() + rand()) / 1.5 - 1;
      glints.push({
        x: MOON.x + u * pathHalf(d) * 1.4,
        y: HORIZON + 2 + Math.round(d * (SEA - 4)),
        run: 1 + Math.round(rand() * (1 + d * 5)),
        life: 1.5 + rand() * 2.5,
        bright: Math.abs(u) < 0.4,
      });
    }
    for (let i = glints.length - 1; i >= 0; i--) {
      const g = glints[i];
      g.life -= dt;
      if (g.life <= 0) {
        glints.splice(i, 1);
        continue;
      }
      span(g.x, g.x + g.run - 1, g.y, g.bright ? INK.moon : INK.light);
    }
  }

  function drawBeam(t) {
    const angle = t * 0.22;
    const facing = Math.cos(angle);
    const side = Math.sin(angle) >= 0 ? 1 : -1;
    const reach = Math.round(Math.abs(facing) * 150) + 6;
    for (let i = 3; i < reach; i++) {
      const spread = 1 + i * 0.085;
      const strength = 1 - i / reach;
      const x = LAMP.x + side * i;
      for (let y = Math.floor(LAMP.y - spread); y <= Math.ceil(LAMP.y + spread); y++) {
        const edge = Math.abs(y - LAMP.y) / spread;
        const k = strength * (1 - edge * 0.7);
        if (k > threshold(x, y) + 0.12) {
          plot(x, y, edge < 0.3 && k > 0.5 ? INK.beamCore : INK.beam);
        }
      }
    }
    span(LAMP.x - 1, LAMP.x + 1, LAMP.y - 1, INK.lamp);
    span(LAMP.x - 1, LAMP.x + 1, LAMP.y + 1, INK.lamp);
    if (Math.abs(facing) < 0.25) {
      span(LAMP.x - 3, LAMP.x + 3, LAMP.y, INK.lamp);
      plot(LAMP.x, LAMP.y - 3, INK.beamCore);
      plot(LAMP.x, LAMP.y + 3, INK.beamCore);
    }
  }

  function drawBoat(t) {
    if (Math.sin(t * 0.8) > 0.3) {
      plot(BOAT.x, BOAT.y, INK.lamp);
      plot(BOAT.x, HORIZON + 3, INK.beamCore);
    }
  }

  const BELLY = rgba("#9fb7d6");
  const BACK = rgba("#040b18");
  const SIDE = rgba("#0b1f3d");
  const EYE = rgba("#9fb7d6");
  const SCALE = 1.7;
  const FOAM = rgba("#eef4fa", 200);
  const inTriangle = (x, y, [ax, ay], [bx, by], [cx, cy]) => {
    const d1 = (x - bx) * (ay - by) - (ax - bx) * (y - by);
    const d2 = (x - cx) * (by - cy) - (bx - cx) * (y - cy);
    const d3 = (x - ax) * (cy - ay) - (cx - ax) * (y - ay);
    return !((d1 < 0 || d2 < 0 || d3 < 0) && (d1 > 0 || d2 > 0 || d3 > 0));
  };
  function sharkPart(lx, ly) {
    if (lx >= -11 && lx <= 15) {
      const h =
        lx > 8 ? 4 * Math.sqrt((15 - lx) / 7) : lx < -2 ? 4 - (-2 - lx) * 0.3 : 4;
      if (ly >= -h && ly <= h * 0.85) {
        if (Math.abs(lx - 11) < 0.8 && Math.abs(ly + 1) < 0.8) return EYE;
        if (ly > h * 0.2) return BELLY;
        return ly < -h * 0.45 ? BACK : SIDE;
      }
    }
    if (inTriangle(lx, ly, [3.5, -2.5], [-4, -2.5], [-2.5, -9])) return BACK;
    if (inTriangle(lx, ly, [-9, -2.5], [-11, 1], [-17.5, -9])) return BACK;
    if (inTriangle(lx, ly, [-9, -2.5], [-14, -2.5], [-17.5, -9])) return BACK;
    if (inTriangle(lx, ly, [-9, 0], [-11.5, 1.5], [-16, 6])) return SIDE;
    if (inTriangle(lx, ly, [5, 2], [1, 2], [-1.5, 6.5])) return SIDE;
    return 0;
  }

  let finX = 300;
  let jump = null;
  let nextJump = 40 + rand() * 30;
  const drops = [];
  const rings = [];

  function splash(x, y, dir, count) {
    for (let i = 0; i < count; i++) {
      drops.push({
        x,
        y,
        vx: (rand() * 2 - 1) * 22 + dir * 8,
        vy: -(25 + rand() * 45),
      });
    }
    rings.push({ x, y, age: 0 });
  }

  function startJump(x, dir) {
    if (jump) return;
    jump = { x, dir, age: 0, landed: false };
    splash(x, FIN_Y, dir, 12);
  }

  const JUMP_TIME = 2.6;
  const JUMP_RISE = 40;
  const JUMP_TRAVEL = 84;

  function drawJump(dt) {
    if (!jump) return;
    jump.age += dt;
    const u = jump.age / JUMP_TIME;
    const lift = JUMP_RISE + 8;
    const cx = jump.x + jump.dir * JUMP_TRAVEL * u;
    const cy = FIN_Y + 8 - lift * 4 * u * (1 - u);
    if (u >= 0.97 && !jump.landed) {
      jump.landed = true;
      splash(jump.x + jump.dir * JUMP_TRAVEL, FIN_Y, jump.dir, 16);
    }
    if (u >= 1.25) {
      finX = jump.x + jump.dir * JUMP_TRAVEL;
      jump = null;
      return;
    }
    if (u > 1) return;
    const angle = Math.atan2(-lift * 4 * (1 - 2 * u), JUMP_TRAVEL);
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const part = (px, py) => {
      const dx = ((px - cx) * jump.dir) / SCALE;
      const dy = (py - cy) / SCALE;
      return sharkPart(dx * cos + dy * sin, -dx * sin + dy * cos);
    };
    for (let py = Math.floor(cy - 32); py <= Math.ceil(cy + 32); py++) {
      if (py >= FIN_Y) continue;
      for (let px = Math.floor(cx - 32); px <= Math.ceil(cx + 32); px++) {
        const c = part(px, py);
        if (!c) continue;
        plot(px, py, part(px, py - 1) || c === BELLY ? c : INK.light);
      }
    }
  }

  function drawSplash(dt) {
    for (let i = drops.length - 1; i >= 0; i--) {
      const d = drops[i];
      d.vy += 110 * dt;
      d.x += d.vx * dt;
      d.y += d.vy * dt;
      if (d.y > FIN_Y) {
        drops.splice(i, 1);
        continue;
      }
      plot(d.x, d.y, d.vy < 0 ? INK.white : INK.light);
    }
    for (let i = rings.length - 1; i >= 0; i--) {
      const r = rings[i];
      r.age += dt;
      if (r.age > 2.5) {
        rings.splice(i, 1);
        continue;
      }
      const w = 3 + r.age * 7;
      const c = r.age < 0.8 ? FOAM : r.age < 1.6 ? INK.light : INK.halo;
      span(r.x - w, r.x - w + 2, r.y, c);
      span(r.x + w - 2, r.x + w, r.y, c);
      if (r.age < 1) span(r.x - 2, r.x + 2, r.y, FOAM);
    }
  }

  function drawFin(t, dt, still) {
    if (!still) {
      if (!jump) finX += FIN_SPEED * dt;
      if (finX > W + 60) finX = -60;
      nextJump -= dt;
      if (nextJump <= 0 && !jump && finX > 150 && finX < 330) {
        startJump(finX + 6, 1);
        nextJump = 70 + rand() * 70;
      }
    }
    if (jump) return;
    const fx = Math.round(still ? 368 : finX);
    const fy = FIN_Y + (still ? 0 : Math.round(Math.sin(t * 0.6) * 0.6));
    const rows = [
      [-1, -1], [-1, 0], [0, 1], [0, 2], [0, 3], [0, 3], [0, 4],
      [0, 5], [0, 5], [0, 6], [0, 6], [-1, 7], [-2, 7], [-4, 8],
    ];
    for (let y = 1; y <= 3; y++) span(fx - 6 + y, fx + 8 - y * 2, fy + y, INK.trough);
    const lit = fx < MOON.x + 20;
    rows.forEach(([a, b], i) => {
      const y = fy - rows.length + i;
      span(fx + a, fx + b, y, INK.fin);
      if (i > 2) plot(fx + a, y, lit ? INK.finShade : INK.light);
      plot(fx + b, y, lit ? (i < 4 ? INK.light : INK.blue) : INK.finShade);
    });
    const ripple = still ? 0 : Math.floor(t * 1.5) % 3;
    span(fx - 4, fx + 7, fy, INK.light);
    span(fx + 8, fx + 10, fy, INK.white);
    span(fx - 8, fx - 6, fy, INK.white);
    span(fx - 13 - ripple, fx - 10 - ripple, fy, INK.light);
    span(fx - 19 - ripple, fx - 15 - ripple, fy + 1, INK.light);
    span(fx - 26 - ripple, fx - 22 - ripple, fy + 1, INK.halo);
    span(fx - 33 - ripple, fx - 30 - ripple, fy + 2, INK.halo);
    span(fx + 10, fx + 12, fy + 1, INK.light);
    span(fx + 13, fx + 15, fy + 2, INK.halo);
  }

  const still = matchMedia("(prefers-reduced-motion: reduce)");
  let last = 0;
  let previous = 0;
  let visible = true;
  let frame = 0;

  function draw(now) {
    const t = now / 1000;
    const dt = previous ? Math.min(0.1, t - previous) : 0;
    previous = t;
    buffer.fill(0);
    const calm = still.matches;
    if (!calm) drawTwinkles(t);
    drawClouds(calm ? 0 : t);
    if (!calm) drawMeteor(t, dt);
    if (!calm) drawGlints(dt);
    drawBeam(calm ? Math.PI / 2 : t);
    if (!calm) drawBoat(t);
    drawFin(t, dt, calm);
    if (!calm) {
      drawJump(dt);
      drawSplash(dt);
    }
    context.putImageData(image, 0, 0);
  }

  function tick(now) {
    frame = 0;
    if (!visible || document.hidden) return;
    frame = requestAnimationFrame(tick);
    if (still.matches) return;
    const busy = jump || meteor || drops.length || rings.length;
    if (now - last < 1000 / (busy ? ACTION_FPS : IDLE_FPS) - 2) return;
    last = now;
    draw(now);
  }

  function resume() {
    if (!frame && visible && !document.hidden) frame = requestAnimationFrame(tick);
  }

  new IntersectionObserver((entries) => {
    visible = entries.some((e) => e.isIntersecting);
    resume();
  }).observe(canvas.parentElement);
  document.addEventListener("visibilitychange", resume);
  still.addEventListener("change", () => draw(performance.now()));
  canvas.closest("[data-art]").addEventListener("click", (event) => {
    if (still.matches || event.target.closest("button, a, [role=listbox]")) return;
    const box = canvas.getBoundingClientRect();
    const x = ((event.clientX - box.left) / box.width) * W;
    const y = ((event.clientY - box.top) / box.height) * H;
    if (y < HORIZON + 6) return;
    startJump(x, x < finX ? 1 : -1);
    resume();
  });
  draw(performance.now());
  resume();
}
