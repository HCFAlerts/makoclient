const GAP = 8;
const MARGIN = 12;

let tip = null;
let active = null;
let pinned = false;

function ensureTip() {
  if (tip) return tip;
  tip = document.createElement("div");
  tip.id = "info-tip";
  tip.className = "info-tip-bubble";
  tip.setAttribute("role", "tooltip");
  tip.hidden = true;
  return tip;
}

function place(button) {
  const host = button.closest("dialog") ?? document.body;
  const inDialog = host !== document.body;
  host.append(tip);
  tip.style.position = inDialog ? "absolute" : "fixed";
  tip.style.left = "0";
  tip.style.top = "0";
  const rect = button.getBoundingClientRect();
  const box = inDialog
    ? host.getBoundingClientRect()
    : { left: 0, top: 0, width: innerWidth };
  const width = tip.offsetWidth;
  const height = tip.offsetHeight;
  const room = inDialog ? box.width : innerWidth;
  let left = rect.left + rect.width / 2 - width / 2 - box.left;
  left = Math.max(MARGIN, Math.min(left, room - width - MARGIN));
  let top = rect.bottom + GAP - box.top;
  if (rect.bottom + GAP + height > innerHeight - MARGIN)
    top = rect.top - GAP - height - box.top;
  if (inDialog) {
    left += host.scrollLeft;
    top += host.scrollTop;
  }
  tip.style.left = `${Math.round(left)}px`;
  tip.style.top = `${Math.round(top)}px`;
}

function show(button) {
  ensureTip();
  if (active && active !== button) active.removeAttribute("aria-describedby");
  active = button;
  tip.textContent = button.dataset.info;
  tip.hidden = false;
  button.setAttribute("aria-describedby", tip.id);
  place(button);
}

function hide() {
  if (!tip || tip.hidden) return;
  tip.hidden = true;
  if (active) {
    active.removeAttribute("aria-describedby");
    active.setAttribute("aria-expanded", "false");
  }
  active = null;
  pinned = false;
}

function target(event) {
  return event.target instanceof Element
    ? event.target.closest("button.info-tip[data-info]")
    : null;
}

export function startInfoTips() {
  document.addEventListener("mouseover", (event) => {
    const button = target(event);
    if (button && !pinned) show(button);
  });
  document.addEventListener("mouseout", (event) => {
    if (target(event) && !pinned) hide();
  });
  document.addEventListener("focusin", (event) => {
    const button = target(event);
    if (button && !pinned) show(button);
  });
  document.addEventListener("focusout", (event) => {
    if (target(event) && !pinned) hide();
  });
  document.addEventListener("click", (event) => {
    const button = target(event);
    if (button) {
      event.preventDefault();
      event.stopPropagation();
      if (pinned && active === button) {
        hide();
        return;
      }
      show(button);
      pinned = true;
      button.setAttribute("aria-expanded", "true");
      return;
    }
    if (pinned && !(event.target instanceof Element && event.target.closest("#info-tip")))
      hide();
  }, true);
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && active) {
      hide();
      event.stopPropagation();
    }
  }, true);
  document.addEventListener("scroll", hide, true);
  addEventListener("resize", hide);
}
