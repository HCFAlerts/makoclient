import { decorate } from "./icons.js";

const $ = (selector) => document.querySelector(selector);
const invoke = window.__TAURI__?.core?.invoke;
const preview = !invoke;
const previewOptions = new URLSearchParams(location.search);
const appWindow = window.__TAURI__?.window?.getCurrentWindow?.();
let state;
let pending = null;
let settingsWrites = Promise.resolve();
let savingSettings = 0;
let settingsError = null;
let toastTimer;
let logAvailable = false;
let stateVersion = 0;
let pollFailed = false;
let polling = false;
let manualCheck = false;

const defaults = {
  player_name: "MakoDev",
  vsync: true,
  checker: false,
  auto_update: true,
  update_channel: "stable",
  game_version: "1.8.9",
  enabled_mods: [],
};

const previewCatalogue = {
  versions: [
    {
      id: "1.8.9",
      name: "Minecraft 1.8.9",
      summary: "PvP",
      protocol: 47,
      available: true,
    },
    {
      id: "1.21.11",
      name: "Minecraft 1.21.11",
      summary: "Latest release",
      protocol: 774,
      available: false,
    },
  ],
};

decorate();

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
  element.style.setProperty(
    "background-size",
    `${width * pixel}px ${height * pixel}px`,
  );
  element.style.setProperty(
    "background-position",
    `${place(box.width, width, fx)}px ${place(box.height, height, fy, top)}px`,
  );
}

const artObserver = new ResizeObserver((entries) => {
  for (const entry of entries) fitArt(entry.target);
});

function watchArt(root = document) {
  root.querySelectorAll("[data-art]").forEach((element) => {
    artObserver.observe(element);
  });
}

watchArt();
window.addEventListener("resize", () => {
  document.querySelectorAll("[data-art]").forEach(fitArt);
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

function page(name) {
  if (!["play", "mods", "settings"].includes(name)) return;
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
  $("main").scrollTo(0, 0);
}

function fillSettings(includeName = true) {
  if (!state) return;
  if (includeName) $("#player-name").value = state.preferences.player_name;
  $("#vsync").checked = state.preferences.vsync;
  $("#checker").checked = state.preferences.checker;
  $("#auto-update").checked = state.preferences.auto_update;
  const channel = state.preferences.update_channel ?? "stable";
  for (const radio of document.querySelectorAll("input[name=update-channel]"))
    radio.checked = radio.value === channel;
  syncStateLabels();
}

function settingsFeedback(message, tone = "") {
  const feedback = $("#settings-feedback");
  feedback.textContent = message;
  feedback.dataset.tone = tone;
}

function actionPending() {
  return pending !== null || savingSettings > 0;
}

function actionBusy() {
  return actionPending() || state?.update.phase === "installing";
}

function sessionMessage(session) {
  if (session.failed)
    return session.exit_code !== null
      ? `Game exited with code ${session.exit_code}`
      : "Game stopped unexpectedly";
  if (!state.client_available) return "Game executable not found";
  if (session.exit_code === 0) return "Game closed";
  return "";
}

function updateSession() {
  if (!state) return;
  const session = state.session;
  const launching = pending === "launch";
  const stopping = pending === "stop";
  const busy = actionBusy();
  $("#launch").disabled = busy || !state.client_available || session.running;
  $("#launch-label").textContent = session.running
    ? "Running"
    : launching
      ? "Starting…"
      : "Launch";
  $("#launch").dataset.state = session.running
    ? "running"
    : launching
      ? "starting"
      : "idle";
  $("#stop").hidden = !session.running;
  $("#stop").disabled = busy;
  $("#stop-label").textContent = stopping ? "Stopping…" : "Stop game";
  if (session.running || session.failed || session.exit_code !== null)
    logAvailable = true;
  $("#view-log").hidden = !logAvailable;
  const message = session.running ? "" : sessionMessage(session);
  $("#launch-status").hidden = !message && !logAvailable;
  $("#launch-status").dataset.tone = session.failed ? "error" : "";
  renderUpdate();
  $("#session-status").textContent = message;
  $("#session-status").hidden = !message;
  $("#game-version").disabled = busy;
  for (const input of $("#settings-form").querySelectorAll("input")) {
    const devOnly = input.id === "player-name" || input.id === "checker";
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
      return "Checking for updates…";
    case "up_to_date":
      return "You have the latest version.";
    case "available":
      return `Version ${update.version} is available. Download it from the Mako Client website.`;
    case "downloading": {
      const done = percent(update);
      if (done === 100) return "Verifying the update…";
      return `Downloading version ${update.version}${done === null ? "…" : ` (${done}%)`}`;
    }
    case "ready":
      if (state.preferences.auto_update)
        return state.session.running || pending === "launch"
          ? `Version ${update.version} will install when the game closes.`
          : `Version ${update.version} is ready. Restarting shortly…`;
      return `Version ${update.version} is ready. Restart to update.`;
    case "installing":
      return "Mako Client will reopen when the installation finishes.";
    case "failed":
      return update.message;
    default:
      return "";
  }
}

function renderUpdateBanner(update, phase) {
  const banner = $("#update-banner");
  const heading = $("#update-banner-title");
  const status = $("#update-banner-status");
  const progress = $("#update-progress");
  let title = "Launcher updates";
  let detail = updateText(update);
  const downloading = phase === "downloading";
  if (downloading) {
    title = `Downloading Mako Client ${update.version}`;
    const done = percent(update);
    if (done !== null && done < 100) detail = `${done}% downloaded`;
  } else if (phase === "installing") {
    title = `Installing Mako Client ${update.version}`;
    detail = "Mako Client will reopen when the installation finishes.";
  } else if (phase === "checking") detail = "Checking for updates…";
  else if (phase === "ready") title = "Launcher update ready";
  else if (phase === "failed") title = "Launcher update failed";
  banner.hidden = !update.enabled || ["idle", "up_to_date"].includes(phase);
  banner.dataset.phase = phase;
  if (banner.hidden) return;
  if (heading.textContent !== title) heading.textContent = title;
  if (status.textContent !== detail) status.textContent = detail;
  progress.hidden = !downloading && phase !== "installing";
  const done = downloading ? percent(update) : null;
  if (done === null || done === 100) progress.removeAttribute("value");
  else progress.value = done;
}

function renderUpdate() {
  const update = state?.update;
  if (!update) return;
  const version = update.current_version;
  $("#about-version").textContent = version;
  $("#footer-version").textContent = `Mako Client ${version}`;
  $(".release-version").textContent = version;
  $("#build-title").textContent = `Changelog · ${version}`;
  for (const element of document.querySelectorAll(
    "#update-section, [data-updates]",
  ))
    element.hidden = !update.enabled;
  const phase =
    pending === "install" ? "installing" : pending === "check" ? "checking" : update.phase;
  renderUpdateBanner(update, phase);
  const pill = $("#update-pill");
  if (!update.enabled) {
    pill.hidden = true;
    return;
  }
  $("#update-version").textContent = version;
  const status = $("#update-status");
  status.textContent =
    pending === "install"
      ? "Restarting to update…"
      : pending === "check"
        ? "Checking for updates…"
        : updateText(update);
  status.classList.toggle("error", update.phase === "failed");
  const busy = update.phase === "checking" || update.phase === "downloading";
  $("#check-updates").disabled =
    actionBusy() || busy || update.phase === "ready";
  const ready = update.phase === "ready";
  const running = state.session.running;
  const auto = state.preferences.auto_update;
  $("#restart-update").hidden = !ready || auto;
  $("#restart-update").disabled = actionBusy() || running;
  $("#restart-update").title = running ? "Close the game first." : "";
  let text = "";
  if (phase === "installing") text = "Installing update…";
  else if (ready && auto)
    text = running || pending === "launch" ? "Update after game" : "Restarting shortly…";
  else if (ready) text = "Restart to update";
  else if (pending === "check" || update.phase === "checking") text = "Checking…";
  else if (update.phase === "downloading") {
    const done = percent(update);
    text =
      done === 100 ? "Verifying update…" : `Updating${done === null ? "…" : ` ${done}%`}`;
  } else if (update.phase === "available")
    text = `Version ${update.version} available`;
  pill.hidden = !text;
  pill.textContent = text;
  pill.dataset.tone = ready ? "ready" : "";
  pill.disabled =
    phase === "installing" || (ready && !auto && (running || actionBusy()));
  pill.title = ready && running && !auto ? "Close the game first." : "";
  if (
    manualCheck &&
    pending !== "check" &&
    !["checking", "downloading"].includes(update.phase)
  ) {
    manualCheck = false;
    if (update.phase === "up_to_date") notify("Mako Client is up to date.");
    else if (update.phase === "ready" && !auto)
      notify(`Version ${update.version} is ready.`);
    else if (update.phase === "failed") notify(update.message);
  }
}

async function checkUpdates() {
  if (preview || actionBusy()) return;
  pending = "check";
  manualCheck = true;
  updateSession();
  try {
    state = await invoke("check_for_updates");
    stateVersion += 1;
  } catch (error) {
    manualCheck = false;
    notice(errorText(error), true);
  } finally {
    pending = null;
    updateSession();
  }
}

async function installUpdate() {
  if (preview || actionBusy()) return;
  pending = "install";
  updateSession();
  try {
    state = await invoke("install_update");
    stateVersion += 1;
  } catch (error) {
    notice(errorText(error), true);
  } finally {
    pending = null;
    updateSession();
  }
}

$("#check-updates").addEventListener("click", checkUpdates);
$("#restart-update").addEventListener("click", installUpdate);
$("#update-pill").addEventListener("click", () => {
  if (state.update.phase === "ready" && !state.preferences.auto_update)
    installUpdate();
  else page("settings");
});

function currentVersion() {
  return state.catalogue.versions.find(
    (version) => version.id === state.preferences.game_version,
  );
}

function popover(button, panel) {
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
  button.addEventListener("click", () => (panel.hidden ? open() : close()));
  button.addEventListener("keydown", (event) => {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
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

const versionMenu = popover($("#game-version"), $("#version-list"));

function renderVersions() {
  const selected = state.preferences.game_version;
  $("#version-list").replaceChildren(
    ...state.catalogue.versions.map((version) => {
      const item = document.createElement("li");
      item.className = "menu-item version-option";
      item.setAttribute("role", "option");
      item.tabIndex = -1;
      item.dataset.value = version.id;
      item.setAttribute("aria-selected", String(version.id === selected));
      if (!version.available) item.setAttribute("aria-disabled", "true");
      const text = document.createElement("span");
      text.className = "option-text";
      text.append(
        Object.assign(document.createElement("span"), {
          className: "option-name",
          textContent: version.name,
        }),
        Object.assign(document.createElement("span"), {
          className: "option-summary",
          textContent: version.summary,
        }),
      );
      const mark = document.createElement("span");
      mark.className = "option-state";
      if (!version.available) mark.textContent = "Coming soon";
      else if (version.id === selected) mark.dataset.icon = "check";
      item.append(text, mark);
      return item;
    }),
  );
  decorate($("#version-list"));
  const current = currentVersion();
  const name = current?.name ?? selected;
  $("#game-version").dataset.value = selected;
  $("#version-name").textContent = name;
  $("#version-title").textContent = name;
}

$("#version-list").addEventListener("click", async (event) => {
  const item = event.target.closest("[role=option]");
  if (!item) return;
  if (item.getAttribute("aria-disabled") === "true") {
    notify(`${item.querySelector(".option-name").textContent} is coming soon.`);
    return;
  }
  versionMenu.close();
  if (actionBusy() || item.dataset.value === state.preferences.game_version) return;
  const preferences = {
    ...structuredClone(state.preferences),
    game_version: item.dataset.value,
  };
  pending = "version";
  updateSession();
  try {
    await save(preferences);
    notify(`${currentVersion().name} selected.`);
  } catch (error) {
    notice(errorText(error), true);
    renderVersions();
  } finally {
    pending = null;
    updateSession();
  }
});

let lastAccountError = null;
const accountMenu = popover($("#account-button"), $("#account-menu"));

function renderAccount() {
  const account = state.account ?? {
    available: false,
    dev_build: false,
    phase: "signed_out",
  };
  const signedIn = account.phase === "signed_in";
  const waiting = account.phase === "waiting";
  const busy =
    pending === "sign_in" || ["starting", "checking"].includes(account.phase);
  $("#dev-mark").hidden = !account.dev_build;
  $("#checker-setting").hidden = !account.dev_build;
  $("#player-name-setting").hidden = !account.dev_build;
  $("#account").hidden = !account.available;
  const signIn = $("#account-sign-in");
  signIn.hidden = signedIn || waiting;
  signIn.disabled = busy;
  $("#account-sign-in-label").textContent = busy
    ? "Signing in…"
    : "Sign in with Microsoft";
  $("#account-cancel").hidden = !waiting;
  $("#account-cancel").disabled = pending === "cancel_sign_in";
  $("#account-cancel").textContent =
    pending === "cancel_sign_in" ? "Canceling…" : "Cancel";
  if (!signedIn) accountMenu.close(false);
  $("#account-profile").hidden = !signedIn;
  const code = $("#account-code");
  code.hidden = !waiting;
  if (waiting) {
    code.replaceChildren(
      "Enter ",
      Object.assign(document.createElement("strong"), {
        textContent: account.user_code,
      }),
      ` at ${account.verification_uri.replace(/^https:\/\/(www\.)?/, "")}`,
    );
  }
  const head = $("#account-head");
  head.hidden = !(signedIn && account.head);
  if (signedIn && account.head && head.getAttribute("src") !== account.head)
    head.src = account.head;
  $("#account-head-empty").hidden = !head.hidden;
  $("#account-name").textContent = signedIn ? account.name : "";
  $("#account-button").setAttribute(
    "aria-label",
    signedIn ? `Account: ${account.name}` : "Account",
  );
  $("#dev-profile").hidden = !account.dev_build || signedIn;
  $("#profile-name").textContent = state.preferences.player_name;
  const error = account.phase === "failed" ? account.message : account.warning;
  if (error && error !== lastAccountError) notice(error, true);
  lastAccountError = error ?? null;
}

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
    return { phase: "signed_in", name: "MakoPlayer", head: previewHead() };
  if (command === "waiting")
    return {
      phase: "waiting",
      user_code: "ABCD-1234",
      verification_uri: "https://www.microsoft.com/link",
    };
  return { phase: "signed_out" };
}

async function accountAction(command) {
  if (actionBusy()) return;
  if (preview) {
    state.account = { ...state.account, ...previewAccount(command) };
    renderAccount();
    return;
  }
  pending = command;
  renderAccount();
  updateSession();
  try {
    state = await invoke(command);
    stateVersion += 1;
    if (command === "cancel_sign_in") notify("Sign-in canceled.");
    if (command === "sign_out") notify("Signed out.");
  } catch (error) {
    notice(errorText(error), true);
  } finally {
    pending = null;
    renderAccount();
    updateSession();
  }
}

$("#account-sign-in").addEventListener("click", () => accountAction("sign_in"));
$("#account-cancel").addEventListener("click", () =>
  accountAction("cancel_sign_in"),
);
$("#account-sign-out").addEventListener("click", () => {
  accountMenu.close(false);
  accountAction("sign_out");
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

async function launch() {
  if (actionBusy() || state.session.running) return;
  if (preview) {
    state.session = { running: true, exit_code: null, failed: false };
    updateSession();
    return;
  }
  pending = "launch";
  updateSession();
  try {
    state = await invoke("launch_client");
    stateVersion += 1;
    notice(null);
  } catch (error) {
    notice(String(error), true);
  } finally {
    pending = null;
    updateSession();
  }
}

function errorText(error) {
  return error instanceof Error ? error.message : String(error);
}

async function readLog() {
  if (preview) {
    $("#client-log").textContent = "The browser preview has no client log.";
    return;
  }
  $("#refresh-log").disabled = true;
  try {
    $("#client-log").textContent =
      (await invoke("read_client_log")) || "No output yet.";
  } catch (error) {
    $("#client-log").textContent = errorText(error);
  } finally {
    $("#refresh-log").disabled = false;
  }
}

$("#view-log").addEventListener("click", () => {
  $("#log-dialog").showModal();
  readLog();
});
$("#close-log").addEventListener("click", () => $("#log-dialog").close());
$("#refresh-log").addEventListener("click", readLog);

document.querySelectorAll("[data-page]").forEach((button) => {
  button.addEventListener("click", () => page(button.dataset.page));
});
$(".brand").addEventListener("click", (event) => {
  event.preventDefault();
  page("play");
});
if (appWindow) {
  $("#window-controls").hidden = false;
  $("#window-minimize").addEventListener("click", () => appWindow.minimize());
  $("#window-maximize").addEventListener("click", () =>
    appWindow.toggleMaximize(),
  );
  $("#window-close").addEventListener("click", () => appWindow.close());
}
$("#launch").addEventListener("click", launch);
$("#stop").addEventListener("click", async () => {
  if (actionBusy()) return;
  if (preview) {
    state.session = { running: false, exit_code: 0, failed: false };
    updateSession();
    return;
  }
  pending = "stop";
  updateSession();
  try {
    state = await invoke("stop_client");
    stateVersion += 1;
    notify("Game stopped.");
  } catch (error) {
    notice(errorText(error), true);
  } finally {
    pending = null;
    updateSession();
  }
});
$("#whats-new").addEventListener("click", () => $("#build-dialog").showModal());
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
          settingsFeedback(preview ? "Saved for this preview." : "Saved.", "saved");
        updateSession();
      }
    }
  });
}

const settings = {
  vsync: ["vsync", "vertical sync"],
  checker: ["checker", "checker textures"],
  "auto-update": ["auto_update", "automatic updates"],
};
for (const [id, [key, label]] of Object.entries(settings)) {
  const control = document.getElementById(id);
  control.addEventListener("change", () => {
    syncStateLabels();
    saveSetting(key, control.checked, label);
  });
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
    renderAccount();
    if (pollFailed) {
      pollFailed = false;
      notice(state.warning, Boolean(state.warning));
    }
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

try {
  state = preview
    ? {
        preferences: structuredClone(defaults),
        catalogue: previewCatalogue,
        client_available: true,
        session: {
          running: previewOptions.get("session") === "running",
          exit_code: previewOptions.get("session") === "failed" ? 1 : null,
          failed: previewOptions.get("session") === "failed",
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
      }
    : await invoke("get_state");
  if (state.warning) notice(state.warning, true);
  renderPreferences();
  fillSettings();
  renderUpdate();
  if (state.updated_to) notify(`Updated to Mako Client ${state.updated_to}.`, 8000);
  document.body.dataset.ready = "true";
  setInterval(() => {
    if (!document.hidden) refresh();
  }, 1500);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) refresh();
  });
} catch (error) {
  notice(`Launcher could not initialize: ${errorText(error)}`, true);
  $("#session-status").textContent = "Launcher unavailable";
  $("#session-status").hidden = false;
  $("#launch-status").dataset.tone = "error";
  $("#launch-status").hidden = false;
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
