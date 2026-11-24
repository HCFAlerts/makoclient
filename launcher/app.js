import { decorate } from "./icons.js";
import { startScene } from "./scene.js";

const $ = (selector) => document.querySelector(selector);
const invoke = window.__TAURI__?.core?.invoke;
const preview = !invoke;
const previewOptions = new URLSearchParams(location.search);
const appWindow = window.__TAURI__?.window?.getCurrentWindow?.();
const PAGES = ["play", "servers", "mods", "settings"];
const LOG_POLL = 1000;
const STATE_POLL = 1500;
let state;
let pending = null;
let settingsWrites = Promise.resolve();
let savingSettings = 0;
let settingsError = null;
let toastTimer;
let logTimer = null;
let stateVersion = 0;
let pollFailed = false;
let polling = false;
let updateNotice = null;
let sessionNotice = null;
let launchAfterSignIn = false;
let startAfterSignIn = null;
let savedServers = [];
const serverReach = new Map();
const SERVER_POLL = 60000;

const defaults = {
  player_name: "MakoDev",
  vsync: true,
  checker: false,
  auto_update: true,
  update_channel: "stable",
  game_version: "1.8.9",
  enabled_mods: [],
  graphics_api: null,
  start_server: null,
  keep_open: false,
};

const previewReleases = `
  26.3 26.2 26.1.2 26.1.1 26.1 1.21.11 1.21.10 1.21.9 1.21.8
  1.21.7 1.21.6 1.21.5 1.21.4 1.21.3 1.21.2 1.21.1 1.21 1.8.9
`
  .trim()
  .split(/\s+/);
const previewCatalogue = {
  versions: previewReleases.map((id) => ({
    id,
    name: `Minecraft ${id}`,
    summary: { "1.8.9": "Legacy PvP", "1.21.11": "Modern SMP" }[id] ?? "",
    available: id === "1.8.9",
  })),
  graphics_apis: ["dx12", "vulkan"],
};

decorate();
startScene(document.getElementById("scene"));

const ART = {
  ocean: [480, 270],
  breach: [240, 135],
  isle: [240, 135],
  dusk: [240, 135],
  storm: [240, 135],
};
function fitArt(element) {
  const size = ART[element.dataset.art];
  if (!size) return;
  const [width, height] = size;
  const ratio = window.devicePixelRatio || 1;
  const box = element.getBoundingClientRect();
  const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
  const least = Math.max(1, Math.round((rem / 16) * ratio));
  const cover = Math.max(box.width / width, box.height / height) * ratio;
  const pixel = Math.max(least, Math.ceil(cover - 0.001)) / ratio;
  const [fx, fy] = (element.dataset.focus ?? `${width / 2},${height / 2}`)
    .split(",")
    .map(Number);
  const top = Number(element.dataset.top ?? height);
  const place = (room, length, focus, keep = length) =>
    Math.round(
      Math.min(
        0,
        Math.max(
          room - length * pixel,
          room / 2 - focus * pixel,
          -keep * pixel,
        ),
      ) * ratio,
    ) / ratio;
  const artWidth = width * pixel;
  const artHeight = height * pixel;
  const left = place(box.width, width, fx);
  const artTop = place(box.height, height, fy, top);
  element.style.setProperty("background-size", `${artWidth}px ${artHeight}px`);
  element.style.setProperty("background-position", `${left}px ${artTop}px`);
  const scene = element.querySelector(":scope > .scene-clip > canvas");
  if (scene) {
    scene.style.width = `${artWidth}px`;
    scene.style.height = `${artHeight}px`;
    scene.style.transform = `translate(${left}px, ${artTop}px)`;
  }
}

const artObserver = new ResizeObserver((entries) => {
  for (const entry of entries) fitArt(entry.target);
});

document.querySelectorAll("[data-art]").forEach((element) => {
  artObserver.observe(element);
});

function notify(message, duration = 3500) {
  $("#toast-text").textContent = message;
  $("#toast").hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    $("#toast").hidden = true;
  }, duration);
}

function notice(message, error = false) {
  $("#notice").hidden = !message;
  $("#notice").textContent = message ?? "";
  $("#notice").classList.toggle("error", error);
}

function errorText(error) {
  return error instanceof Error ? error.message : String(error);
}

function page(name) {
  if (!PAGES.includes(name)) return;
  document.querySelectorAll(".page").forEach((section) => {
    section.hidden = section.id !== `page-${name}`;
  });
  document.querySelectorAll(".nav-item[data-page]").forEach((button) => {
    const active = button.dataset.page === name;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  });
  document.body.dataset.page = name;
  renderUpdate();
  $("main").scrollTo(0, 0);
}

function settingInputs() {
  return document.querySelectorAll(
    "#settings-form input, #version-settings input, #version-settings select",
  );
}

function fillSettings(includeName = true) {
  if (!state) return;
  const preferences = state.preferences;
  if (includeName) $("#player-name").value = preferences.player_name;
  $("#vsync").checked = preferences.vsync;
  $("#instance-vsync").checked = preferences.vsync;
  $("#checker").checked = preferences.checker;
  $("#instance-checker").checked = preferences.checker;
  $("#auto-update").checked = preferences.auto_update;
  fillLaunchSettings();
  const channel = preferences.update_channel ?? "stable";
  for (const radio of document.querySelectorAll("input[name=update-channel]"))
    radio.checked = radio.value === channel;
  syncStateLabels();
}

const API_NAMES = { dx12: "DirectX 12", vulkan: "Vulkan", gl: "OpenGL" };

function fillSelect(select, choices, value) {
  select.replaceChildren(
    ...choices.map(([choice, label]) => new Option(label, choice)),
  );
  select.value = value;
}

function fillLaunchSettings() {
  const { graphics_api, start_server, keep_open } = state.preferences;
  const apis = state.catalogue.graphics_apis;
  $("#graphics-api-row").hidden = apis.length === 0;
  fillSelect(
    $("#graphics-api"),
    [["", "Auto"], ...apis.map((api) => [api, API_NAMES[api]])],
    graphics_api ?? "",
  );
  const servers = savedServers.map(({ name, address }) => [
    address,
    name || address,
  ]);
  if (start_server && !servers.some(([address]) => address === start_server))
    servers.push([start_server, start_server]);
  fillSelect(
    $("#start-server"),
    [["", "Title screen"], ...servers],
    start_server ?? "",
  );
  $("#keep-open").value = keep_open ? "keep" : "hide";
}

function syncStateLabels() {
  for (const box of document.querySelectorAll(
    ".setting-control input[type=checkbox]",
  )) {
    const label = box.nextElementSibling;
    if (label?.classList.contains("state-label"))
      label.textContent = box.checked ? "On" : "Off";
  }
}

function settingsFeedback(message, tone = "") {
  for (const feedback of [$("#settings-feedback"), $("#instance-feedback")]) {
    feedback.textContent = message;
    feedback.dataset.tone = tone;
  }
}

function actionPending() {
  return pending !== null || savingSettings > 0;
}

function actionBusy() {
  return actionPending() || state?.update.phase === "installing";
}

function currentVersion() {
  return state.catalogue.versions.find(
    (version) => version.id === state.preferences.game_version,
  );
}

function exitMessage(session) {
  if (session.failed)
    return session.exit_code !== null
      ? `Game exited with code ${session.exit_code}. Open Client Log for details.`
      : "Game stopped unexpectedly. Open Client Log for details.";
  if (!state.client_available) return "Game executable not found.";
  return null;
}

function renderSessionNotice(session) {
  const message = session.running ? null : exitMessage(session);
  if (message === sessionNotice) return;
  if (message) notice(message, true);
  else if ($("#notice").textContent === sessionNotice) notice(null);
  sessionNotice = message;
}

function launchLabel(session) {
  if (session.running) return ["running", "Running"];
  if (pending === "launch" || launchAfterSignIn)
    return ["starting", "Launching..."];
  return ["idle", "Play"];
}

function updateSession() {
  if (!state) return;
  const session = state.session;
  const busy = actionBusy();
  const [phase, label] = launchLabel(session);
  const launch = $("#launch");
  launch.disabled =
    (busy && !launchAfterSignIn) || !state.client_available || session.running;
  launch.dataset.state = phase;
  $("#launch-label").textContent = label;
  $("#servers-launch").disabled = launch.disabled;
  $("#launch-status").hidden = !session.running;
  $("#session-status").textContent = `Running • ${state.preferences.game_version}`;
  $("#stop").disabled = busy;
  $("#game-version").disabled = busy || session.running;
  document.querySelectorAll(".quick-server").forEach((button) => {
    button.disabled = launch.disabled;
  });
  renderSessionNotice(session);
  renderUpdate();
  for (const input of settingInputs()) {
    const devOnly = ["player-name", "checker", "instance-checker"].includes(
      input.id,
    );
    input.disabled =
      pending !== null ||
      state.update.phase === "installing" ||
      (devOnly && !state.account?.dev_build);
  }
}

function percent(update) {
  return update.total
    ? Math.min(100, Math.floor((update.downloaded / update.total) * 100))
    : null;
}

function updateText(update) {
  switch (update.phase) {
    case "checking":
      return "Checking…";
    case "up_to_date":
      return "Up to date";
    case "available":
      return `${update.version} available`;
    case "downloading": {
      const done = percent(update);
      if (done === 100) return "Verifying…";
      return done === null ? "Downloading…" : `Downloading ${done}%`;
    }
    case "ready":
      if (state.preferences.auto_update)
        return state.session.running || pending === "launch"
          ? "After game closes"
          : "Restarting shortly…";
      return `${update.version} ready`;
    case "installing":
      return "Installing…";
    case "failed":
      return update.message;
    default:
      return "";
  }
}

function environment(version) {
  if (state.account?.dev_build)
    return ["DEV", "Dev build: no sign-in needed, no updates"];
  if (/^0\.|-/.test(version)) return ["BETA", "Beta build"];
  return null;
}

function renderUpdate() {
  const update = state?.update;
  if (!update) return;
  const version = update.current_version;
  $("#about-version").textContent = version;
  $("#footer-version").textContent = `Mako Launcher ${version}`;
  $("#build-title").textContent = `Changelog · ${version}`;
  $("#news-release").textContent = `Mako Launcher ${version}`;
  const badge = environment(version);
  $("#env-badge").hidden = !badge;
  if (badge) {
    $("#env-badge").textContent = badge[0];
    $("#env-badge").title = badge[1];
    $("#env-badge").dataset.kind = badge[0].toLowerCase();
  }
  for (const element of document.querySelectorAll(
    "#update-section, [data-updates]",
  ))
    element.hidden = !update.enabled;
  if (!update.enabled) return;
  const phase =
    pending === "install"
      ? "installing"
      : pending === "check"
        ? "checking"
        : update.phase;
  $("#update-version").textContent = version;
  const status = $("#update-status");
  const detail = updateText({ ...update, phase });
  if (status.textContent !== detail) status.textContent = detail;
  status.title = detail;
  status.classList.toggle("error", phase === "failed");
  const ready = phase === "ready";
  const running = state.session.running;
  const auto = state.preferences.auto_update;
  const manualRestart = ready && !auto;
  $("#check-updates").hidden = manualRestart;
  $("#check-updates").disabled =
    actionBusy() || ready || phase === "checking" || phase === "downloading";
  $("#restart-update").hidden = !manualRestart;
  $("#restart-update").disabled = actionBusy() || running;
  $("#restart-update").title = running ? "Close the game first." : "";
  let message = null;
  if (document.body.dataset.page !== "settings") {
    if (ready && auto && !running && pending !== "launch")
      message = `Update ${update.version} ready. Restarting shortly…`;
    if (phase === "installing")
      message = "Installing update. Mako Launcher will reopen.";
  }
  if (message !== updateNotice) {
    updateNotice = message;
    if (message) notify(message, 8000);
  }
}

async function run(name, command, args, done) {
  if (preview || actionBusy()) return;
  pending = name;
  updateSession();
  try {
    state = await invoke(command, args);
    stateVersion += 1;
    done?.();
  } catch (error) {
    notice(errorText(error), true);
  } finally {
    pending = null;
    renderAccount();
    updateSession();
  }
}

$("#check-updates").addEventListener("click", () =>
  run("check", "check_for_updates"),
);
$("#restart-update").addEventListener("click", () =>
  run("install", "install_update"),
);

function popover(button, panel, allowed = () => true) {
  const items = () => [
    ...panel.querySelectorAll("[role=option], [role=menuitem]"),
  ];
  const close = (returnFocus = true) => {
    if (panel.hidden) return;
    panel.hidden = true;
    button.setAttribute("aria-expanded", "false");
    if (returnFocus) button.focus();
  };
  const open = (last = false) => {
    panel.classList.remove("up");
    panel.hidden = false;
    button.setAttribute("aria-expanded", "true");
    const room = $("main").getBoundingClientRect().bottom;
    if (
      panel.getBoundingClientRect().bottom > room &&
      button.getBoundingClientRect().top - panel.offsetHeight > 0
    )
      panel.classList.add("up");
    const list = items();
    const chosen = list.find(
      (item) => item.getAttribute("aria-selected") === "true",
    );
    (chosen ?? list[last ? list.length - 1 : 0])?.focus();
  };
  button.addEventListener("click", () => {
    if (!allowed()) return;
    if (panel.hidden) open();
    else close();
  });
  button.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    if (!allowed()) return;
    event.preventDefault();
    open(event.key === "ArrowUp");
  });
  panel.addEventListener("keydown", (event) => {
    const list = items();
    const at = list.indexOf(document.activeElement);
    const next = {
      ArrowDown: at + 1,
      ArrowUp: at - 1,
      Home: 0,
      End: list.length - 1,
    }[event.key];
    if (next !== undefined) {
      event.preventDefault();
      list[(next + list.length) % list.length]?.focus();
    } else if (event.key === "Escape") {
      event.preventDefault();
      close();
    } else if (event.key === "Tab") close(false);
    else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      document.activeElement?.click();
    }
  });
  document.addEventListener("pointerdown", (event) => {
    if (!panel.contains(event.target) && !button.contains(event.target))
      close(false);
  });
  return { close };
}

const versionDialog = $("#version-dialog");
$("#game-version").addEventListener("click", () => {
  showVersionLine(null);
  versionDialog.showModal();
  $("#version-list [aria-current=true]")?.focus();
});
$("#version-settings").addEventListener("submit", (event) =>
  event.preventDefault(),
);
$("#close-versions").addEventListener("click", () => versionDialog.close());
$("#version-back").addEventListener("click", () => {
  const line = $("#version-exact").dataset.line;
  showVersionLine(null);
  $(`#version-list [data-line="${line}"]`)?.focus();
});

const VERSION_ART = {
  1.8: ["breach", "128,62"],
  26: ["storm", "120,70"],
  1.21: ["isle", "124,70"],
};

function artFor(line) {
  return VERSION_ART[line] ?? ["dusk", "120,70"];
}

function versionLine(id) {
  const [major, minor] = id.split(".");
  return major === "1" ? `1.${minor}` : major;
}

function lineName(line, versions) {
  return versions.length === 1 ? versions[0].id : `${line}.x`;
}

function versionLines() {
  const lines = new Map();
  for (const version of state.catalogue.versions) {
    const line = versionLine(version.id);
    if (!lines.has(line)) lines.set(line, []);
    lines.get(line).push(version);
  }
  const ready = ([, versions]) => versions.some(({ available }) => available);
  return new Map([...lines].sort((a, b) => ready(b) - ready(a)));
}

function span(className, textContent = "") {
  return Object.assign(document.createElement("span"), {
    className,
    textContent,
  });
}

function versionCard(line, versions, selected) {
  const ready = versions.some((version) => version.available);
  const item = document.createElement("li");
  const card = document.createElement("button");
  card.type = "button";
  card.className = "version-card";
  card.dataset.line = line;
  card.classList.toggle("soon", !ready);
  card.setAttribute("aria-current", String(versionLine(selected) === line));
  const picture = span("version-art");
  [picture.dataset.art, picture.dataset.focus] = artFor(line);
  const summary =
    versions.length === 1 ? versions[0].summary : `${versions.length} versions`;
  const info = span("version-info");
  info.append(
    span("option-name", `Mako ${lineName(line, versions)}`),
    span("option-summary", summary),
  );
  card.append(picture, info);
  if (!ready) card.append(span("version-soon", "Coming soon"));
  item.append(card);
  return item;
}

function versionOption(version, selected) {
  const item = document.createElement("li");
  item.className = "exact-option";
  item.setAttribute("role", "option");
  item.tabIndex = 0;
  item.dataset.value = version.id;
  item.setAttribute("aria-selected", String(version.id === selected));
  if (!version.available) item.setAttribute("aria-disabled", "true");
  item.append(span("option-name", version.id));
  if (version.available) {
    const mark = span("option-state");
    mark.dataset.icon = version.id === selected ? "check" : "play";
    item.append(mark);
  }
  return item;
}

function showVersionLine(line) {
  const exact = $("#version-exact");
  const versions = versionLines().get(line) ?? [];
  $("#version-title").textContent = line
    ? `Mako ${lineName(line, versions)}`
    : "Choose a version";
  $("#version-back").hidden = !line;
  $("#version-list").hidden = Boolean(line);
  $("#version-detail").hidden = !line;
  if (!line) return;
  const ready = versions.some((version) => version.available);
  const poster = $("#version-poster");
  [poster.dataset.art, poster.dataset.focus] = artFor(line);
  poster.classList.toggle("soon", !ready);
  fitArt(poster);
  exact.hidden = versions.length === 1;
  $("#version-settings").hidden = !ready;
  $("#version-detail").classList.toggle("upcoming", !ready);
  $("#version-note").hidden = ready;
  exact.dataset.line = line;
  exact.replaceChildren(
    ...versions.map((version) =>
      versionOption(version, state.preferences.game_version),
    ),
  );
  decorate(exact);
  settingsFeedback("");
  fillSettings(false);
}

function renderVersions() {
  const selected = state.preferences.game_version;
  $("#version-list").replaceChildren(
    ...[...versionLines()].map(([line, versions]) =>
      versionCard(line, versions, selected),
    ),
  );
  document
    .querySelectorAll("#version-list [data-art]")
    .forEach((art) => artObserver.observe(art));
  $("#game-version").dataset.value = selected;
  $("#launch-version").textContent = `Mako Client ${selected}`;
  $("#about-game").textContent = selected;
}

$("#version-list").addEventListener("click", (event) => {
  const card = event.target.closest("[data-line]");
  if (!card) return;
  const { line } = card.dataset;
  const versions = versionLines().get(line);
  showVersionLine(line);
  if (versions.length === 1) {
    if (versions[0].available) chooseVersion(versions[0].id);
    $("#version-back").focus();
    return;
  }
  (
    $("#version-exact [aria-selected=true]") ??
    $("#version-exact [role=option]")
  )?.focus();
});

$("#version-exact").addEventListener("keydown", (event) => {
  const options = [...$("#version-exact").children];
  const at = options.indexOf(document.activeElement);
  if (at < 0) return;
  if (event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    options[at].click();
    return;
  }
  const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[
    event.key
  ];
  if (!step) return;
  event.preventDefault();
  options[(at + step + options.length) % options.length].focus();
});

$("#version-exact").addEventListener("click", (event) => {
  const item = event.target.closest("[role=option]");
  if (!item || item.getAttribute("aria-disabled") === "true") return;
  chooseVersion(item.dataset.value);
});

async function chooseVersion(id) {
  if (actionBusy() || id === state.preferences.game_version) return;
  pending = "version";
  updateSession();
  try {
    await save({ ...state.preferences, game_version: id });
    showVersionLine(versionLine(id));
    notify(`${currentVersion().name} selected.`);
  } catch (error) {
    notice(errorText(error), true);
    renderVersions();
  } finally {
    pending = null;
    updateSession();
  }
}

let lastAccountError = null;
const accountDrawer = $("#account-drawer");

function account() {
  return (
    state?.account ?? {
      available: false,
      dev_build: false,
      phase: "signed_out",
    }
  );
}

function accountList() {
  return account().accounts ?? [];
}

function hasAccounts() {
  return accountList().length > 0;
}

function signedIn() {
  return account().phase === "signed_in";
}

function offlineOnly() {
  const current = account();
  return current.dev_build && !current.available;
}

function needsSignIn() {
  const current = account();
  return !current.dev_build && current.available && !signedIn();
}

const accountMenu = popover(
  $("#account-button"),
  $("#account-menu"),
  hasAccounts,
);

function setHead(image, url) {
  image.hidden = !url;
  if (url && image.getAttribute("src") !== url) image.src = url;
}

function renderAccountList() {
  const rows = accountList().map((entry) => {
    const row = document.createElement("div");
    row.className = "account-entry";
    const pick = document.createElement("button");
    pick.type = "button";
    pick.className = "menu-item";
    pick.setAttribute("role", "menuitem");
    pick.tabIndex = -1;
    pick.dataset.uuid = entry.uuid;
    pick.dataset.action = "switch";
    if (entry.active) pick.setAttribute("aria-current", "true");
    const name = document.createElement("span");
    name.className = "account-entry-name";
    name.textContent = entry.name;
    pick.append(name);
    if (entry.active) {
      const mark = document.createElement("span");
      mark.dataset.icon = "check";
      pick.append(mark);
    }
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "account-remove";
    remove.setAttribute("role", "menuitem");
    remove.tabIndex = -1;
    remove.dataset.uuid = entry.uuid;
    remove.dataset.action = "remove";
    remove.setAttribute("aria-label", `Remove ${entry.name}`);
    remove.title = "Remove account";
    const cross = document.createElement("span");
    cross.dataset.icon = "close";
    remove.append(cross);
    row.append(pick, remove);
    decorate(row);
    return row;
  });
  $("#account-list").replaceChildren(...rows);
}

function accountLabel(current) {
  if (current.phase === "signed_in") return current.name;
  if (offlineOnly()) return state.preferences.player_name;
  if (
    pending === "sign_in" ||
    ["starting", "checking", "waiting", "browser"].includes(current.phase)
  )
    return "Signing in…";
  return "Sign in";
}

function resumeLaunch(current) {
  if (!launchAfterSignIn || pending !== null) return;
  if (current.phase === "signed_in") {
    launchAfterSignIn = false;
    const next = startAfterSignIn ?? { command: "launch_client" };
    startAfterSignIn = null;
    if (accountDrawer.open) accountDrawer.close();
    setTimeout(() => launch(next.command, next.args));
  } else if (["signed_out", "failed"].includes(current.phase)) {
    launchAfterSignIn = false;
  }
}

function renderAccount() {
  const current = account();
  const isSignedIn = current.phase === "signed_in";
  const waiting = current.phase === "waiting";
  const browser = current.phase === "browser";
  const busy =
    pending === "sign_in" || ["starting", "checking"].includes(current.phase);
  $("#checker-setting").hidden = !current.dev_build;
  $("#instance-checker-setting").hidden = !current.dev_build;
  $("#player-name-setting").hidden = !current.dev_build;

  const button = $("#account-button");
  button.hidden = !current.available && !current.dev_build;
  button.dataset.signedIn = String(isSignedIn);
  $("#account-name").textContent = accountLabel(current);
  button.setAttribute(
    "aria-label",
    isSignedIn
      ? `Account: ${current.name}`
      : offlineOnly()
        ? "Player settings"
        : "Sign in",
  );
  button.setAttribute(
    "aria-haspopup",
    hasAccounts() ? "menu" : offlineOnly() ? "false" : "dialog",
  );
  $("#account-logo").hidden = isSignedIn || offlineOnly();
  $("#account-chevron").hidden = !hasAccounts();
  setHead($("#account-head"), isSignedIn ? current.head : null);
  renderAccountList();
  if (!hasAccounts()) accountMenu.close(false);

  $("#account").hidden = !current.available;
  $("#account-empty").hidden = waiting;
  const signIn = $("#account-sign-in");
  signIn.hidden = waiting;
  signIn.disabled = busy || browser;
  $("#account-sign-in-label").textContent = browser
    ? "Finish in your browser"
    : busy
      ? "Signing in…"
      : "Sign in with Microsoft";
  $("#account-sign-in-link").hidden = waiting || busy || browser;
  $("#account-cancel").hidden = !waiting && !browser;
  $("#account-cancel").disabled = pending === "cancel_sign_in";
  $("#account-cancel").textContent =
    pending === "cancel_sign_in" ? "Canceling…" : "Cancel";
  const code = $("#account-code");
  code.hidden = !waiting;
  if (waiting) {
    code.replaceChildren(
      "Enter ",
      Object.assign(document.createElement("strong"), {
        textContent: current.user_code,
      }),
      ` at ${current.verification_uri.replace(/^https:\/\/(www\.)?/, "")}`,
    );
  }
  if (isSignedIn && accountDrawer.open && !launchAfterSignIn)
    accountDrawer.close();
  const error = current.phase === "failed" ? current.message : current.warning;
  if (error && error !== lastAccountError) notice(error, true);
  lastAccountError = error ?? null;
  resumeLaunch(current);
}

function openAccountDrawer() {
  if (!accountDrawer.open) accountDrawer.showModal();
  $("#account-button").setAttribute("aria-expanded", "true");
}

accountDrawer.addEventListener("close", () =>
  $("#account-button").setAttribute("aria-expanded", "false"),
);
accountDrawer.addEventListener("click", (event) => {
  if (event.target === accountDrawer) accountDrawer.close();
});
$("#account-button").addEventListener("click", () => {
  if (hasAccounts()) return;
  if (offlineOnly()) page("settings");
  else openAccountDrawer();
});
$("#close-account-drawer").addEventListener("click", () =>
  accountDrawer.close(),
);

function previewHead() {
  const colors = {
    1: "#0b2b5c",
    2: "#1554a8",
    3: "#d9a57f",
    4: "#1e3a8a",
    5: "#9a5b47",
  };
  const rows = [
    "11111111",
    "12222221",
    "23333332",
    "34433443",
    "33333333",
    "33355333",
    "33333333",
    "33333333",
  ];
  const canvas = Object.assign(document.createElement("canvas"), {
    width: 8,
    height: 8,
  });
  const context = canvas.getContext("2d");
  rows.forEach((row, y) =>
    [...row].forEach((cell, x) => {
      context.fillStyle = colors[cell];
      context.fillRect(x, y, 1, 1);
    }),
  );
  return canvas.toDataURL();
}

function previewAccount(command) {
  if (command === "sign_in")
    return {
      phase: "signed_in",
      name: "MakoPlayer",
      head: previewHead(),
      accounts: [{ uuid: "preview", name: "MakoPlayer", active: true }],
    };
  if (command === "waiting")
    return {
      phase: "waiting",
      user_code: "ABCD-1234",
      verification_uri: "https://www.microsoft.com/link",
    };
  return { phase: "signed_out", accounts: [] };
}

const accountNotes = {
  cancel_sign_in: "Sign-in canceled.",
  switch_account: "Account changed.",
  remove_account: "Account removed.",
};

async function accountAction(command, viaLink = false, uuid = null) {
  if (actionBusy()) return;
  if (preview) {
    state.account = {
      ...state.account,
      ...previewAccount(
        viaLink ? "waiting" : command === "remove_account" ? "" : "sign_in",
      ),
    };
    renderAccount();
    updateSession();
    return;
  }
  await run(
    command,
    command,
    command === "sign_in"
      ? { viaLink }
      : uuid
        ? { uuid }
        : undefined,
    () => accountNotes[command] && notify(accountNotes[command]),
  );
}

$("#account-sign-in").addEventListener("click", () => accountAction("sign_in"));
$("#account-sign-in-link").addEventListener("click", () =>
  accountAction("sign_in", true),
);
$("#account-cancel").addEventListener("click", () =>
  accountAction("cancel_sign_in"),
);
$("#account-list").addEventListener("click", (event) => {
  const target = event.target.closest("[data-action]");
  if (!target) return;
  accountMenu.close(false);
  if (target.dataset.action === "remove")
    accountAction("remove_account", false, target.dataset.uuid);
  else if (target.getAttribute("aria-current") !== "true")
    accountAction("switch_account", false, target.dataset.uuid);
});
$("#account-add").addEventListener("click", async () => {
  accountMenu.close(false);
  await accountAction("sign_in");
  openAccountDrawer();
});

function renderPreferences() {
  renderAccount();
  renderVersions();
  updateSession();
}

async function save(preferences) {
  if (preview) {
    state.preferences = structuredClone(preferences);
  } else {
    state = await invoke("save_preferences", { preferences });
    stateVersion += 1;
  }
  renderPreferences();
  if (!state.warning && !preview) notice(null);
}

async function launch(command = "launch_client", args = undefined) {
  if (state.session.running) return;
  if (needsSignIn()) {
    launchAfterSignIn = true;
    startAfterSignIn = { command, args };
    openAccountDrawer();
    updateSession();
    if (["signed_out", "failed"].includes(account().phase))
      await accountAction("sign_in");
    return;
  }
  if (actionBusy()) return;
  if (preview) {
    state.session = { running: true, exit_code: null, failed: false };
    updateSession();
    return;
  }
  await run("launch", command, args, () => notice(null));
}

const previewServers = [
  { name: "Local test server", address: "127.0.0.1:25570", icon: null },
  { name: "Practice", address: "practice.example", icon: null },
  { name: "Bridge duels", address: "duels.example", icon: null },
];

function reachText(reach) {
  if (reach === undefined) return ["checking", "Checking…"];
  if (reach === null) return ["offline", "Offline"];
  const players = reach.online.toLocaleString("en-US");
  return ["online", `${players} online`];
}

function serverButton(server) {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "quick-server";
  const reach = serverReach.get(server.address);
  button.title = reach
    ? `Join ${server.address} · ${reach.latency_ms} ms`
    : `Join ${server.address}`;
  button.dataset.address = server.address;
  const icon = document.createElement(server.icon ? "img" : "span");
  icon.className = "server-icon";
  if (server.icon) {
    icon.src = server.icon;
    icon.alt = "";
  } else icon.dataset.icon = "server";
  const name = document.createElement("span");
  name.className = "server-name";
  name.textContent = server.name || server.address;
  const meta = document.createElement("span");
  meta.className = "server-meta";
  const [phase, label] = reachText(reach);
  meta.dataset.state = phase;
  meta.textContent = label;
  button.append(icon, name, meta);
  button.addEventListener("click", () =>
    launch("join_server", { address: server.address }),
  );
  return button;
}

function renderServers() {
  const box = $("#quick-servers");
  if (savedServers.length === 0) {
    const empty = document.createElement("button");
    empty.type = "button";
    empty.className = "quick-empty";
    empty.textContent = "No saved servers yet";
    empty.title = "Save servers in the game's Multiplayer screen to join them from here";
    empty.addEventListener("click", () => page("servers"));
    box.replaceChildren(empty);
  } else box.replaceChildren(...savedServers.map(serverButton));
  decorate(box);
  box.hidden = false;
  $("#servers-note").textContent = savedServers.length
    ? `${savedServers.length} saved`
    : "";
  updateSession();
}

async function pingServers() {
  await Promise.all(
    savedServers.map(async ({ address }) => {
      try {
        serverReach.set(
          address,
          preview
            ? { online: 3 + address.length * 37, max: 500, latency_ms: 24 }
            : await invoke("ping_server", { address }),
        );
      } catch {
        serverReach.set(address, null);
      }
    }),
  );
  renderServers();
}

async function loadServers() {
  try {
    savedServers = preview
      ? previewOptions.has("servers")
        ? previewServers
        : []
      : await invoke("saved_servers");
  } catch {
    savedServers = [];
  }
  renderServers();
  await pingServers();
}

$("#launch").addEventListener("click", () => launch("launch_client"));
$("#servers-launch").addEventListener("click", () => launch("launch_client"));

$("#stop").addEventListener("click", async () => {
  if (preview) {
    state.session = { running: false, exit_code: 0, failed: false };
    updateSession();
    return;
  }
  await run("stop", "stop_client", undefined, () => notify("Game stopped."));
});

async function readLog(manual = false) {
  const output = $("#client-log");
  if (preview) {
    output.textContent = "The browser preview has no client log.";
    return;
  }
  if (manual) $("#refresh-log").disabled = true;
  const following =
    output.scrollHeight - output.scrollTop - output.clientHeight < 24;
  try {
    const text = (await invoke("read_client_log")) || "No output yet.";
    if (output.textContent !== text) output.textContent = text;
  } catch (error) {
    output.textContent = errorText(error);
  } finally {
    if (manual) $("#refresh-log").disabled = false;
    if (following) output.scrollTop = output.scrollHeight;
  }
}

function stopLogPolling() {
  clearInterval(logTimer);
  logTimer = null;
}

$("#view-log").addEventListener("click", () => {
  $("#log-dialog").showModal();
  readLog(true);
  stopLogPolling();
  logTimer = setInterval(() => {
    if (!document.hidden) readLog();
  }, LOG_POLL);
});
$("#log-dialog").addEventListener("close", stopLogPolling);
$("#close-log").addEventListener("click", () => $("#log-dialog").close());
$("#refresh-log").addEventListener("click", () => readLog(true));

$("#instance-settings").addEventListener("click", () => {
  showVersionLine(versionLine(state.preferences.game_version));
  versionDialog.showModal();
});

for (const dialog of document.querySelectorAll("dialog")) {
  if (dialog === accountDrawer) continue;
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
}

document.querySelectorAll("[data-page]").forEach((button) => {
  button.addEventListener("click", () => page(button.dataset.page));
});
$(".brand").addEventListener("click", (event) => {
  event.preventDefault();
  page("play");
});
if (appWindow) {
  document.body.dataset.frame = "custom";
  $("#window-controls").hidden = false;
  $("#window-minimize").addEventListener("click", () => appWindow.minimize());
  $("#window-maximize").addEventListener("click", () =>
    appWindow.toggleMaximize(),
  );
  $("#window-close").addEventListener("click", () => appWindow.close());
}
$("#whats-new").addEventListener("click", () => $("#build-dialog").showModal());
$("[data-news=changelog]").addEventListener("click", () =>
  $("#build-dialog").showModal(),
);
$("#close-build").addEventListener("click", () => $("#build-dialog").close());
$("#build-done").addEventListener("click", () => $("#build-dialog").close());

function saveSetting(key, value, label) {
  if (!state || pending !== null) return;
  if (!savingSettings) {
    if (state.preferences[key] === value) return;
    settingsError = null;
  }
  savingSettings += 1;
  settingsFeedback("Saving…");
  updateSession();
  settingsWrites = settingsWrites.then(async () => {
    try {
      if (state.preferences[key] !== value) {
        await save({ ...state.preferences, [key]: value });
      }
    } catch (error) {
      settingsError = `Could not save ${label}. ${errorText(error)}`;
    } finally {
      savingSettings -= 1;
      if (!savingSettings) {
        fillSettings(false);
        if (settingsError) settingsFeedback(settingsError, "error");
        else
          settingsFeedback(
            preview ? "Saved for this preview." : "Saved.",
            "saved",
          );
        updateSession();
      }
    }
  });
}

const settings = {
  vsync: ["vsync", "vertical sync"],
  "instance-vsync": ["vsync", "vertical sync"],
  checker: ["checker", "checker textures"],
  "instance-checker": ["checker", "checker textures"],
  "auto-update": ["auto_update", "automatic updates"],
};
for (const [id, [key, label]] of Object.entries(settings)) {
  const control = document.getElementById(id);
  control.addEventListener("change", () => {
    syncStateLabels();
    saveSetting(key, control.checked, label);
  });
}
for (const [id, key, label, read] of [
  ["graphics-api", "graphics_api", "the graphics API", (v) => v || null],
  ["start-server", "start_server", "where PLAY starts", (v) => v || null],
  ["keep-open", "keep_open", "the launcher window", (v) => v === "keep"],
]) {
  const control = document.getElementById(id);
  control.addEventListener("change", () =>
    saveSetting(key, read(control.value), label),
  );
}
for (const radio of document.querySelectorAll("input[name=update-channel]")) {
  radio.addEventListener("change", () => {
    if (radio.checked)
      saveSetting("update_channel", radio.value, "the update channel");
  });
}

const playerName = $("#player-name");
function savePlayerName() {
  if (playerName.disabled) return;
  playerName.value = playerName.value.trim();
  if (!playerName.validity.valid) {
    playerName.setAttribute("aria-invalid", "true");
    settingsFeedback(
      "Use 3–16 letters, numbers or underscores for the player name.",
      "error",
    );
    return;
  }
  if (playerName.hasAttribute("aria-invalid")) settingsFeedback("");
  playerName.removeAttribute("aria-invalid");
  saveSetting("player_name", playerName.value, "the player name");
}
playerName.addEventListener("change", savePlayerName);
$("#settings-form").addEventListener("submit", (event) => {
  event.preventDefault();
  savePlayerName();
});

async function refresh() {
  if (preview || actionPending() || polling) return;
  polling = true;
  const version = stateVersion;
  const presentedUpdate =
    !document.hidden &&
    !$("dialog[open]") &&
    !state.session.running &&
    state.preferences.auto_update &&
    state.update.phase === "ready"
      ? state.update.version
      : null;
  try {
    const fresh = await invoke("get_state", { presentedUpdate });
    if (actionPending() || version !== stateVersion) return;
    state.session = fresh.session;
    state.client_available = fresh.client_available;
    state.update = fresh.update;
    state.account = fresh.account;
    if (pollFailed) {
      pollFailed = false;
      notice(state.warning, Boolean(state.warning));
    }
    renderAccount();
    updateSession();
  } catch (error) {
    if (actionPending() || version !== stateVersion) return;
    pollFailed = true;
    notice(errorText(error), true);
    $("#launch").disabled = true;
  } finally {
    polling = false;
  }
}

function previewState() {
  const session = previewOptions.get("session");
  return {
    preferences: structuredClone(defaults),
    catalogue: previewCatalogue,
    client_available: true,
    session: {
      running: session === "running",
      exit_code: session === "failed" ? 1 : null,
      failed: session === "failed",
    },
    warning: null,
    update: {
      enabled: false,
      can_install: false,
      current_version: "0.1.0",
      phase: "idle",
    },
    account: {
      available: true,
      dev_build: previewOptions.has("dev"),
      warning: null,
      ...previewAccount(
        { "signed-in": "sign_in", waiting: "waiting" }[
          previewOptions.get("account")
        ],
      ),
    },
  };
}

try {
  state = preview ? previewState() : await invoke("get_state");
  if (state.warning) notice(state.warning, true);
  renderPreferences();
  fillSettings();
  if (state.updated_to)
    notify(`Updated to Mako Launcher ${state.updated_to}.`, 8000);
  document.body.dataset.ready = "true";
  loadServers();
  setInterval(() => {
    if (!document.hidden && document.body.dataset.page === "play") loadServers();
  }, SERVER_POLL);
  setInterval(() => {
    if (!document.hidden) refresh();
  }, STATE_POLL);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) refresh();
  });
} catch (error) {
  notice(`Launcher could not initialize: ${errorText(error)}`, true);
}
