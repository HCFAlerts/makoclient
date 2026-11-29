(function () {
  const canvas = document.getElementById("world");
  const ctx = canvas.getContext("2d");
  const low = document.createElement("canvas");
  const lctx = low.getContext("2d");
  const reduce = window.matchMedia("(prefers-reduced-motion: reduce)");
  let world = null;
  let last = 0;
  let dirty = true;

  function scrollFrac() {
    const maxScroll = Math.max(1, document.documentElement.scrollHeight - window.innerHeight);
    return Math.max(0, Math.min(1, window.scrollY / maxScroll));
  }

  function resize() {
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const w = Math.ceil(window.innerWidth * dpr);
    const h = Math.ceil(window.innerHeight * dpr);
    if (!w || !h) return;
    const scale = Math.max(3, Math.round(h / 210));
    low.width = Math.ceil(w / scale);
    low.height = Math.ceil(h / scale);
    canvas.width = low.width * scale;
    canvas.height = low.height * scale;
    world = MakoWorld.build(low.width, low.height, 17);
    dirty = true;
    render(performance.now());
  }

  function render(now) {
    if (!world) return;
    MakoWorld.draw(lctx, world, reduce.matches ? 2.4 : now / 1000, scrollFrac());
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(low, 0, 0, canvas.width, canvas.height);
    dirty = false;
  }

  function loop(now) {
    if (!document.hidden && (dirty || (!reduce.matches && now - last > 83))) {
      last = now;
      render(now);
    }
    requestAnimationFrame(loop);
  }

  window.addEventListener("scroll", function () { dirty = true; }, { passive: true });
  window.addEventListener("resize", resize);
  resize();
  requestAnimationFrame(loop);
})();
