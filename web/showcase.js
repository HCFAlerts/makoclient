(function () {
  const MODS = [
    { id: "keystrokes", name: "Keystrokes", description: "Shows your movement keys and mouse buttons.", on: true },
    { id: "cps", name: "CPS", description: "Shows your clicks per second.", on: true },
    { id: "fps", name: "FPS", description: "Shows your frames per second.", on: true },
    { id: "custom_crosshair", name: "Custom crosshair", description: "Customize the aiming mark at the center of your screen.", on: true },
    { id: "zoom", name: "Zoom", description: "Magnifies your view while you hold the zoom key.", on: true },
    { id: "toggle_sprint", name: "Toggle sprint", description: "Press sprint once to keep sprinting.", on: false },
    { id: "direction", name: "Direction", description: "Shows your heading as a direction, compass point or degrees.", on: false },
    { id: "clock", name: "Clock", description: "Shows the local time.", on: false },
  ];
  const REASON = "Not allowed in ranked games.";
  const COLORS = { White: "#ffffff", Red: "#ff5555", Green: "#55ff55", Cyan: "#55ffff", Yellow: "#ffff55" };
  const POINTS = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];

  function rule(id) {
    return { id, reason: REASON };
  }

  function messages(blocked, everything, allowed = []) {
    const list = [{ v: 1, type: "reset" }];
    if (everything) {
      list.push({ v: 1, type: "disable", mods: [rule("*")] });
      if (allowed.length) {
        list.push({ v: 1, type: "allow", mods: allowed });
      }
    } else if (blocked.length) {
      list.push({ v: 1, type: "disable", mods: blocked.map(rule) });
    }
    return list;
  }

  if (typeof module !== "undefined") {
    module.exports = { MODS, messages };
    return;
  }

  const demo = document.getElementById("demo");
  if (!demo) {
    return;
  }
  const $ = (selector) => demo.querySelector(selector);
  const stage = $(".stage");
  const canvas = $("canvas");
  const context = canvas.getContext("2d");
  const list = $(".mods");
  const still = window.matchMedia("(prefers-reduced-motion: reduce)");
  const enabled = new Set(MODS.filter((mod) => mod.on).map((mod) => mod.id));
  const blocked = new Set();
  const allowed = new Set();
  const crosshair = { shape: "Cross", size: 6, thickness: 2, gap: 2, color: "White" };
  const clicks = { left: [], right: [] };
  const held = new Set();
  let everything = false;
  let view = "player";
  let editing = false;
  let sprint = false;
  let heading = 0.5;
  let zoomed = false;
  let pointerKey = null;
  let zoomHeld = false;
  let scene = null;
  let visible = false;
  let frames = [];
  let drawn = 0;

  const isBlocked = (id) => everything ? !allowed.has(id) : blocked.has(id);
  const active = (id) => enabled.has(id) && !isBlocked(id);

  function renderList() {
    list.replaceChildren(...MODS.map((mod) => {
      const row = document.createElement("button");
      const locked = isBlocked(mod.id);
      const checked = view === "server" ? !locked : active(mod.id);
      row.type = "button";
      row.className = "mod";
      row.dataset.id = mod.id;
      row.setAttribute("role", "switch");
      row.setAttribute("aria-checked", String(checked));
      row.setAttribute("aria-disabled", String(view === "player" && locked));
      const text = document.createElement("span");
      const name = document.createElement("strong");
      const note = document.createElement("small");
      name.textContent = mod.name;
      note.textContent = view === "player" && locked ? "Disabled by server. " + REASON
        : view === "server" ? (locked ? "Turned off for your players" : "Allowed on your server")
        : mod.description;
      text.append(name, note);
      const knob = document.createElement("i");
      row.append(text, knob);
      return row;
    }));
  }

  function renderView() {
    for (const tab of demo.querySelectorAll("[data-view]")) {
      tab.setAttribute("aria-pressed", String(tab.dataset.view === view));
    }
    $(".server-tools").hidden = view !== "server";
    $(".crosshair-tools").hidden = view !== "player" || !active("custom_crosshair");
    $(".wire").textContent = messages([...blocked], everything, [...allowed]).map((entry) => JSON.stringify(entry)).join("\n");
  }

  function renderHud() {
    for (const widget of stage.querySelectorAll("[data-mod]")) {
      widget.hidden = !active(widget.dataset.mod);
      widget.tabIndex = editing ? 0 : -1;
    }
    stage.classList.toggle("editing", editing);
    $(".edit").setAttribute("aria-pressed", String(editing));
    $(".zoom").hidden = !active("zoom");
    if (!active("zoom")) {
      setZoom(false);
    }
    if (!active("toggle_sprint")) {
      sprint = false;
    }
    renderCrosshair();
    renderKeys();
  }

  function renderCrosshair() {
    const svg = $(".aim");
    const custom = active("custom_crosshair");
    const { shape, size, thickness, gap, color } = custom ? crosshair : { shape: "Cross", size: 5, thickness: 1, gap: 0, color: "White" };
    const from = shape === "Gapped cross" ? gap : 0;
    const bars = shape === "Dot"
      ? `<circle r="${thickness * 1.5}"/>`
      : [[0, 1], [0, -1], [1, 0], [-1, 0]].map(([x, y]) => `<path d="M${x * from} ${y * from}L${x * (from + size)} ${y * (from + size)}"/>`).join("");
    svg.setAttribute("stroke-width", thickness);
    svg.style.color = COLORS[color];
    svg.innerHTML = bars;
  }

  function renderKeys() {
    for (const key of stage.querySelectorAll("[data-key]")) {
      key.classList.toggle("down", held.has(key.dataset.key));
    }
    $(".sprint").textContent = sprint ? "Sprinting (toggled)" : "Press Ctrl or tap here to sprint";
  }

  function renderNumbers(now) {
    for (const side of ["left", "right"]) {
      clicks[side] = clicks[side].filter((at) => now - at < 1000);
    }
    frames = frames.filter((at) => now - at < 1000);
    $(".cps b").textContent = clicks.left.length + " | " + clicks.right.length;
    $(".fps b").textContent = frames.length;
    $(".clock").textContent = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    const degrees = Math.round(heading * 360) % 360;
    $(".direction").textContent = POINTS[Math.round(degrees / 45) % 8] + " " + degrees + "°";
  }

  function setZoom(on) {
    zoomed = on && active("zoom");
    stage.classList.toggle("zoomed", zoomed);
  }

  function press(key, down) {
    if (down === held.has(key)) {
      return;
    }
    held[down ? "add" : "delete"](key);
    if (down && (key === "left" || key === "right")) {
      clicks[key].push(performance.now());
    }
    renderKeys();
  }

  function toggleSprint() {
    if (active("toggle_sprint")) {
      sprint = !sprint;
      renderKeys();
    }
  }

  function resize() {
    const ratio = stage.clientWidth / stage.clientHeight;
    if (!(ratio > 0)) {
      return;
    }
    canvas.height = 150;
    canvas.width = Math.ceil(150 * ratio);
    scene = MakoScene.build(canvas.width, canvas.height, 21, { moonX: 0.78, moonY: 0.16 });
    MakoScene.draw(context, scene, performance.now() / 1000);
  }

  function loop(now) {
    if (visible && !document.hidden) {
      frames.push(now);
      if (now - drawn > 83) {
        drawn = now;
        if (scene && !still.matches) {
          MakoScene.draw(context, scene, now / 1000);
        }
        renderNumbers(now);
      }
    }
    requestAnimationFrame(loop);
  }

  function update() {
    renderList();
    renderView();
    renderHud();
  }

  list.addEventListener("click", (event) => {
    const row = event.target.closest(".mod");
    if (!row) {
      return;
    }
    const id = row.dataset.id;
    if (view === "server") {
      const changed = everything ? allowed : blocked;
      changed[changed.has(id) ? "delete" : "add"](id);
    } else if (!isBlocked(id)) {
      enabled[enabled.has(id) ? "delete" : "add"](id);
    }
    update();
    list.querySelector(`[data-id="${id}"]`).focus();
  });

  demo.addEventListener("click", (event) => {
    const tab = event.target.closest("[data-view]");
    if (tab) {
      view = tab.dataset.view;
      update();
    } else if (event.target.closest(".all-off")) {
      everything = true;
      blocked.clear();
      allowed.clear();
      update();
    } else if (event.target.closest(".reset")) {
      everything = false;
      blocked.clear();
      allowed.clear();
      update();
    } else if (event.target.closest(".edit")) {
      editing = !editing;
      renderHud();
    }
  });

  for (const input of demo.querySelectorAll("[data-crosshair]")) {
    input.addEventListener("input", () => {
      const key = input.dataset.crosshair;
      crosshair[key] = input.type === "range" ? Number(input.value) : input.value;
      renderCrosshair();
    });
  }

  function inBounds(widget, x, y) {
    const maxX = stage.clientWidth - widget.offsetWidth;
    const maxY = stage.clientHeight - widget.offsetHeight;
    widget.style.left = (Math.min(Math.max(x, 0), maxX) / stage.clientWidth) * 100 + "%";
    widget.style.top = (Math.min(Math.max(y, 0), maxY) / stage.clientHeight) * 100 + "%";
    widget.style.right = widget.style.bottom = "auto";
    widget.style.transform = "none";
  }

  function place(widget) {
    const box = widget.getBoundingClientRect();
    const area = stage.getBoundingClientRect();
    return { x: box.left - area.left, y: box.top - area.top };
  }

  stage.addEventListener("pointerdown", (event) => {
    const widget = event.target.closest("[data-mod]");
    if (editing && widget) {
      event.preventDefault();
      const start = place(widget);
      const dx = event.clientX - start.x;
      const dy = event.clientY - start.y;
      widget.setPointerCapture(event.pointerId);
      const move = (next) => inBounds(widget, next.clientX - dx, next.clientY - dy);
      const stop = () => {
        widget.removeEventListener("pointermove", move);
        widget.removeEventListener("pointerup", stop);
        widget.removeEventListener("pointercancel", stop);
      };
      widget.addEventListener("pointermove", move);
      widget.addEventListener("pointerup", stop);
      widget.addEventListener("pointercancel", stop);
      return;
    }
    if (editing || event.target.closest(".zoom")) {
      return;
    }
    const key = event.target.closest("[data-key]");
    if (event.target.closest(".sprint")) {
      toggleSprint();
    } else if (key) {
      pointerKey = key.dataset.key;
    } else {
      pointerKey = event.button === 2 ? "right" : "left";
    }
    if (pointerKey) {
      press(pointerKey, true);
    }
  });

  stage.addEventListener("keydown", (event) => {
    const widget = event.target.closest("[data-mod]");
    const step = { ArrowLeft: [-8, 0], ArrowRight: [8, 0], ArrowUp: [0, -8], ArrowDown: [0, 8] }[event.key];
    if (editing && widget && step) {
      event.preventDefault();
      const at = place(widget);
      inBounds(widget, at.x + step[0], at.y + step[1]);
    }
  });

  stage.addEventListener("contextmenu", (event) => event.preventDefault());
  stage.addEventListener("pointermove", (event) => {
    const area = stage.getBoundingClientRect();
    heading = Math.min(Math.max((event.clientX - area.left) / area.width, 0), 1);
    stage.style.setProperty("--pan", (0.5 - heading) * 3 + "%");
  });

  function release() {
    held.clear();
    setZoom(false);
    renderKeys();
  }

  function pointerEnd() {
    if (pointerKey) {
      press(pointerKey, false);
      pointerKey = null;
    }
    if (zoomHeld) {
      zoomHeld = false;
      setZoom(false);
    }
  }
  window.addEventListener("pointerup", pointerEnd);
  window.addEventListener("pointercancel", pointerEnd);
  window.addEventListener("blur", release);

  const zoom = $(".zoom");
  zoom.addEventListener("pointerdown", () => {
    zoomHeld = true;
    setZoom(true);
  });
  zoom.addEventListener("keydown", (event) => {
    if (event.key === " " || event.key === "Enter") {
      event.preventDefault();
      setZoom(true);
    }
  });
  zoom.addEventListener("keyup", () => setZoom(false));
  zoom.addEventListener("blur", () => setZoom(false));

  const KEYS = { KeyW: "w", KeyA: "a", KeyS: "s", KeyD: "d", Space: "space" };
  window.addEventListener("keydown", (event) => {
    if (!visible || event.altKey || event.metaKey || event.target.closest("input, select, textarea")) {
      return;
    }
    if (event.code === "Space" && document.activeElement === stage && !event.ctrlKey) {
      event.preventDefault();
    }
    if (event.repeat) {
      return;
    }
    if (event.code.startsWith("Control")) {
      toggleSprint();
    } else if (event.ctrlKey) {
      return;
    } else if (event.code === "KeyC") {
      setZoom(true);
    } else if (KEYS[event.code]) {
      press(KEYS[event.code], true);
    }
  });
  window.addEventListener("keyup", (event) => {
    if (event.code === "KeyC") {
      setZoom(false);
    } else if (KEYS[event.code]) {
      press(KEYS[event.code], false);
    }
  });

  new IntersectionObserver((entries) => {
    visible = entries[0].isIntersecting;
    if (!visible) {
      release();
    }
  }).observe(stage);
  new ResizeObserver(resize).observe(stage);
  resize();
  update();
  renderNumbers(performance.now());
  requestAnimationFrame(loop);
})();
