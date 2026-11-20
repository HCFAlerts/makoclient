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
let shownCrash = null;
let launchAfterSignIn = false;
let startAfterSignIn = "launch_client";
let startAfterDownload = null;

const defaults = {
  player_name: "MakoDev",
  vsync: true,
  checker: false,
  auto_update: true,
  update_channel: "stable",
  game_version: "1.8.9",
  enabled_mods: [],
  analytics: null,
  crash_reports: true,
  graphics_api: null,
  graphics_failures: 0,
  quick_setup_offered: false,
  import_hint: "open",
};

const API_NAMES = { dx12: "DirectX 12", vulkan: "Vulkan", gl: "OpenGL" };

const previewCatalogue = {
  versions: [
    {
      id: "1.8.9",
      name: "Minecraft 1.8.9",
      summary: "Legacy PvP",
      protocol: 47,
      available: true,
    },
    {
      id: "1.21.11",
      name: "Minecraft 1.21.11",
      summary: "Modern SMP",
      protocol: 774,
      available: false,
    },
  ],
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
  return document.querySelectorAll("#settings-form input, #instance-dialog input");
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
  $("#crash-reports").checked = preferences.crash_reports ?? true;
  $("#analytics").checked = preferences.analytics === true;
  $("#graphics-api").value = preferences.graphics_api ?? "";
  const channel = preferences.update_channel ?? "stable";
  for (const radio of document.querySelectorAll("input[name=update-channel]"))
    radio.checked = radio.value === channel;
  syncStateLabels();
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

const MISSING_FILES_EXIT_CODE = 78;

function exitMessage(session) {
  if (session.failed && session.exit_code === MISSING_FILES_EXIT_CODE)
    return "The Minecraft 1.8.9 files are missing. Press Play to download them.";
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

function betaState() {
  const current = account();
  if (current.dev_build || current.phase !== "signed_in") return "open";
  return current.beta?.state ?? "open";
}

function renderBetaGate() {
  const gate = betaState();
  const locked = gate === "locked";
  $("#beta-gate").hidden = !locked;
  $(".launch-main").hidden = locked;
  $(".launch-row").hidden = locked;
  $("#servers-launch").hidden = locked;
  $("#beta-gate-text").textContent = account().beta?.offline
    ? "Could not reach the beta server. Check your connection."
    : "Beta access is needed to play right now.";
}

function gameFiles() {
  return state?.game_files ?? { ready: false, progress: { state: "idle" } };
}

function filesRunning() {
  return gameFiles().progress.state === "running";
}

function filesFailed() {
  return !gameFiles().ready && gameFiles().progress.state === "failed";
}

function filesText() {
  const progress = gameFiles().progress;
  if (progress.state === "failed")
    return `Could not download the Minecraft files. ${progress.message}`;
  if (progress.state !== "running") return "";
  const head = "Downloading Minecraft 1.8.9 files";
  return progress.phase === "asset_objects"
    ? `${head}… ${progress.percent}%`
    : `${head}…`;
}

function renderGameFiles() {
  const running = filesRunning();
  const failed = filesFailed() && !state.session.running;
  $("#files-status").hidden = !(running || failed);
  $("#files-text").textContent = filesText();
  $("#files-retry").hidden = !failed;
  $("#files-cancel").hidden = !running;
}

function launchLabel(session) {
  if (session.running) return ["running", "Running"];
  if (filesRunning()) {
    const { phase, percent } = gameFiles().progress;
    return [
      "starting",
      phase === "asset_objects" ? `Downloading… ${percent}%` : "Downloading…",
    ];
  }
  if (betaState() === "checking") return ["starting", "Checking beta access..."];
  if (pending === "launch" || pending === "files" || launchAfterSignIn)
    return ["starting", "Launching..."];
  return ["idle", "Play"];
}

function updateSession() {
  if (!state) return;
  const session = state.session;
  const busy = actionBusy();
  const [phase, label] = launchLabel(session);
  const launch = $("#launch");
  renderBetaGate();
  launch.disabled =
    (busy && !launchAfterSignIn) ||
    !state.client_available ||
    session.running ||
    filesRunning() ||
    betaState() === "checking";
  launch.dataset.state = phase;
  $("#launch-label").textContent = label;
  $("#servers-launch").disabled = launch.disabled;
  $("#singleplayer").disabled = launch.disabled;
  $("#launch-status").hidden = !session.running;
  renderGameFiles();
  $("#session-status").textContent = `Running • ${state.preferences.game_version}`;
  $("#stop").disabled = busy;
  $("#game-version").disabled = busy || session.running || filesRunning();
  renderSessionNotice(session);
  maybeShowCrash();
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

const versionMenu = popover($("#game-version"), $("#version-list"));

function versionOption(version, selected) {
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
}

function renderVersions() {
  const selected = state.preferences.game_version;
  $("#version-list").replaceChildren(
    ...state.catalogue.versions.map((version) =>
      versionOption(version, selected),
    ),
  );
  decorate($("#version-list"));
  const name = currentVersion()?.name ?? `Minecraft ${selected}`;
  $("#game-version").dataset.value = selected;
  $("#version-name").textContent = name;
  $("#launch-version").textContent = name;
  $("#instance-version").textContent = name;
  $("#about-game").textContent = selected;
}

$("#version-list").addEventListener("click", async (event) => {
  const item = event.target.closest("[role=option]");
  if (!item) return;
  if (item.getAttribute("aria-disabled") === "true") {
    notify(`${item.querySelector(".option-name").textContent} is coming soon.`);
    return;
  }
  versionMenu.close();
  if (actionBusy() || item.dataset.value === state.preferences.game_version)
    return;
  pending = "version";
  updateSession();
  try {
    await save({ ...state.preferences, game_version: item.dataset.value });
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
    const start = startAfterSignIn;
    startAfterSignIn = "launch_client";
    if (accountDrawer.open) accountDrawer.close();
    setTimeout(() => launch(start));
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

async function launch(start = "launch_client") {
  if (state.session.running) return;
  if (needsSignIn()) {
    launchAfterSignIn = true;
    startAfterSignIn = start;
    openAccountDrawer();
    updateSession();
    if (["signed_out", "failed"].includes(account().phase))
      await accountAction("sign_in");
    return;
  }
  if (actionBusy() || betaState() !== "open") return;
  if (preview) {
    state.session = {
      running: true,
      exit_code: null,
      failed: false,
      crash: null,
    };
    updateSession();
    return;
  }
  if (!(await prepareGameFiles(start))) return;
  await run(
    "launch",
    start,
    undefined,
    () => notice(null),
  );
}

async function prepareGameFiles(start) {
  let checked = false;
  await run("files", "ensure_game_files", undefined, () => {
    checked = true;
  });
  if (!checked) return false;
  if (gameFiles().ready) {
    startAfterDownload = null;
    return true;
  }
  startAfterDownload = start;
  notice(null);
  return false;
}

$("#files-retry").addEventListener("click", () =>
  launch(startAfterDownload ?? "launch_client"),
);
$("#files-cancel").addEventListener("click", () => {
  startAfterDownload = null;
  run("cancel", "cancel_download");
});

$("#launch").addEventListener("click", () => launch("launch_client"));
$("#servers-launch").addEventListener("click", () => launch("launch_client"));
$("#singleplayer").addEventListener("click", () => launch("launch_singleplayer"));

async function openBetaPage(target) {
  if (preview) {
    notify("The browser preview cannot open pages.");
    return;
  }
  try {
    await invoke("open_beta_page", { page: target });
  } catch (error) {
    notice(errorText(error), true);
  }
}

$("#beta-buy").addEventListener("click", () => openBetaPage("beta"));
$("#beta-waitlist").addEventListener("click", () => openBetaPage("waitlist"));
$("#beta-recheck").addEventListener("click", async () => {
  if (preview) {
    notify("The browser preview has no beta server.");
    return;
  }
  try {
    await invoke("recheck_beta");
  } catch (error) {
    notice(errorText(error), true);
  }
});

$("#stop").addEventListener("click", async () => {
  if (preview) {
    state.session = {
      running: false,
      exit_code: 0,
      failed: false,
      crash: null,
    };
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

const previewCrash = {
  name: "crash-2026-11-18_12.00.00-client.txt",
  text: "---- Mako Client crash report ----\nMessage: preview",
  sharing: previewOptions.has("sharing"),
};
const crashDialog = $("#crash-dialog");
let crashView = null;

async function showCrash(name) {
  shownCrash = name;
  crashStatus("");
  try {
    crashView = preview ? previewCrash : await invoke("read_crash_report");
  } catch (error) {
    notice(errorText(error), true);
    return;
  }
  $("#crash-file").textContent = `Report: ${crashView.name}`;
  $("#crash-sharing").textContent = crashView.sharing
    ? "The error text and stack trace are sent to us at the next start, because Send crash reports automatically is on in Settings. We receive no name, account or IP address."
    : "This report is not sent to us. You can turn on Send crash reports automatically in Settings.";
  crashDialog.showModal();
}

function maybeShowCrash() {
  const name = state?.session.crash;
  if (name && name !== shownCrash && !crashDialog.open) showCrash(name);
}

function copyText(text) {
  const area = document.createElement("textarea");
  area.value = text;
  area.style.position = "fixed";
  area.style.opacity = "0";
  document.body.append(area);
  area.select();
  const copied = document.execCommand("copy");
  area.remove();
  if (!copied) throw new Error("Copy is not available.");
}

function crashStatus(message) {
  $("#crash-status").textContent = message;
}

$("#crash-copy").addEventListener("click", async () => {
  if (!crashView) return;
  try {
    if (navigator.clipboard?.writeText)
      await navigator.clipboard.writeText(crashView.text);
    else copyText(crashView.text);
    crashStatus("Crash report copied.");
  } catch {
    try {
      copyText(crashView.text);
      crashStatus("Crash report copied.");
    } catch (error) {
      crashStatus(errorText(error));
    }
  }
});
$("#crash-open").addEventListener("click", async () => {
  if (preview) {
    crashStatus("The browser preview cannot open files.");
    return;
  }
  try {
    await invoke("open_crash_report");
    crashStatus("");
  } catch (error) {
    crashStatus(errorText(error));
  }
});
$("#close-crash").addEventListener("click", () => crashDialog.close());

$("#instance-settings").addEventListener("click", () => {
  fillSettings(false);
  $("#instance-dialog").showModal();
});
$("#close-instance").addEventListener("click", () =>
  $("#instance-dialog").close(),
);

for (const dialog of document.querySelectorAll("dialog")) {
  if (
    dialog === accountDrawer ||
    dialog.id === "consent-dialog" ||
    dialog.id === "quick-setup-dialog"
  )
    continue;
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) dialog.close();
  });
}

const MODS = [
  ["Keystrokes", "PvP HUD", "Shows your movement keys and mouse buttons."],
  ["CPS", "PvP HUD", "Shows your clicks per second."],
  ["FPS", "PvP HUD", "Shows your frames per second."],
  ["Armor status", "PvP HUD", "Shows your armor and its durability."],
  ["Potion status", "PvP HUD", "Shows active potion effects and their time left."],
  ["Coordinates", "PvP HUD", "Shows your position and facing direction."],
  ["Toggle sprint", "PvP HUD", "Press sprint once to keep sprinting."],
  ["Freelook", "Visual", "Look around without turning your player."],
  ["Ping", "PvP HUD", "Shows your server-reported latency."],
  ["Direction", "PvP HUD", "Shows your heading as a direction, compass point or degrees."],
  ["Custom crosshair", "Visual", "Customize the aiming mark at the center of your screen."],
  ["Zoom", "Visual", "Magnifies your view while you hold the zoom key."],
  ["Creative fly boost", "PvP HUD", "Flies faster in creative when you hold sprint."],
  ["Item counter", "PvP HUD", "Counts one item across your inventory and hotbar."],
  ["Playtime", "PvP HUD", "Shows how long you have been in this session."],
  ["Day counter", "PvP HUD", "Shows the in-game day, counted like the F3 screen."],
  ["Stopwatch", "PvP HUD", "A stopwatch on a key: press to start, again to stop, again to reset."],
  ["Combo counter", "PvP HUD", "Counts your hits on players in a row without taking damage."],
  ["Health indicator", "PvP HUD", "Shows the health of other players under their name tag and above mobs."],
  ["Cooldowns", "PvP HUD", "Shows a timer after you throw an ender pearl or eat a golden apple."],
  ["Clock", "PvP HUD", "Shows the local time."],
  ["Server address", "PvP HUD", "Shows the address of the server you joined."],
  ["Memory", "Performance", "Shows how much memory the game process uses."],
  ["Toggle sneak", "PvP HUD", "Press sneak once to keep sneaking."],
  ["Hurt cam", "Visual", "Scales the camera tilt when you take damage."],
  ["Block outline", "Visual", "Changes the colour, thickness and fill of the block selection outline."],
  ["FOV changer", "Visual", "Stops sprinting and speed effects from changing your field of view."],
  ["Hit colour", "Visual", "Changes the colour and strength of the red flash on hurt entities."],
  ["Nick hider", "Visual", "Replaces your own name with a custom text on your screen. Servers never see it."],
  ["Glint color", "Visual", "Changes the color of the enchantment glint."],
  ["Motion blur", "Visual", "Blends each frame of the world with the one before it."],
  ["Fullbright", "Visual", "Lights up dark caves and nights so you can see everything."],
  ["1.7 animations", "Visual", "Brings back the 1.7 look of blocking, held items and eating. Drawing only."],
];
const modGrid = $("#mod-grid");
const modFilters = document.querySelectorAll(".filter-button");

function renderMods(filter) {
  modGrid.replaceChildren(
    ...MODS.filter(([, category]) => filter === "all" || category === filter).map(
      ([name, category, description]) => {
        const item = document.createElement("li");
        item.className = "mod-card";
        const tag = document.createElement("span");
        tag.className = "mod-category";
        tag.textContent = category;
        const title = document.createElement("h3");
        title.textContent = name;
        const text = document.createElement("p");
        text.textContent = description;
        item.append(tag, title, text);
        return item;
      },
    ),
  );
}

for (const button of modFilters) {
  const count = button.dataset.filter === "all"
    ? MODS.length
    : MODS.filter(([, category]) => category === button.dataset.filter).length;
  button.querySelector("span").textContent = count;
  button.addEventListener("click", () => {
    for (const other of modFilters) other.setAttribute("aria-pressed", String(other === button));
    renderMods(button.dataset.filter);
  });
}
renderMods("all");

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
$("#close-build").addEventListener("click", () => $("#build-dialog").close());
$("#build-done").addEventListener("click", () => $("#build-dialog").close());

const consent = $("#consent-dialog");
function answerConsent(analytics) {
  consent.close();
  saveSetting("analytics", analytics, "usage statistics and benchmark results");
  if (!state.preferences.quick_setup_offered && state.client_available)
    openQuickSetup();
}
$("#consent-allow").addEventListener("click", () => answerConsent(true));
$("#consent-decline").addEventListener("click", () => answerConsent(false));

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
  "crash-reports": ["crash_reports", "crash reports"],
  analytics: ["analytics", "usage statistics and benchmark results"],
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

function quickSetup() {
  return (
    state?.quick_setup ?? {
      progress: { state: "idle" },
      can_undo: false,
      on_battery: false,
      apis: ["vulkan", "gl"],
      targets: [240, 500, 1000],
    }
  );
}

function quickSetupRunning() {
  return quickSetup().progress.state === "running";
}

const quickDialog = $("#quick-setup-dialog");
let quickStage = "intro";

function setQuickStage(stage) {
  quickStage = stage;
  quickDialog.dataset.stage = stage;
  for (const section of quickDialog.querySelectorAll("section[data-stage]"))
    section.hidden = section.dataset.stage !== stage;
}

function fillQuickSetupChoices() {
  const info = quickSetup();
  const api = $("#graphics-api");
  for (const option of [...api.options].slice(1)) option.remove();
  for (const id of info.apis) api.add(new Option(API_NAMES[id] ?? id, id));
  api.value = state?.preferences.graphics_api ?? "";
  const target = $("#quick-setup-target");
  for (const option of [...target.options].slice(1)) option.remove();
  for (const fps of info.targets) target.add(new Option(`${fps} FPS`, fps));
}

function describeVideo(video) {
  const parts = [
    `render distance ${video.render_distance}`,
    video.fancy ? "Fancy" : "Fast",
  ];
  parts.push(
    ["smooth lighting off", "smooth lighting min", "smooth lighting max"][
      video.smooth_lighting
    ] ?? "",
  );
  return parts.filter(Boolean).join(", ");
}

function renderQuickSetup() {
  const info = quickSetup();
  const progress = info.progress;
  $("#quick-setup-not-working").hidden = !info.can_undo;
  $("#open-quick-setup").disabled =
    quickSetupRunning() || state?.session.running || !state?.client_available;
  $("#quick-setup-battery").hidden = !info.on_battery;
  if (!quickDialog.open) return;
  if (progress.state === "running") {
    setQuickStage("running");
    const total = Math.max(progress.total, 1);
    $("#quick-setup-fill").style.width = `${Math.round((progress.done / total) * 100)}%`;
    $("#quick-setup-step").textContent =
      `Testing ${API_NAMES[progress.api] ?? progress.api}… step ${progress.done + 1} of ${total}`;
  } else if (progress.state === "finished" && quickStage === "running") {
    renderQuickResult(progress);
    setQuickStage("done");
  } else if (progress.state === "failed" && quickStage === "running") {
    showQuickError(`Quick setup failed. ${progress.message}`);
  } else if (progress.state === "cancelled" && quickStage === "running") {
    setQuickStage("intro");
  }
}

function renderQuickResult(report) {
  const list = $("#quick-setup-apis");
  list.replaceChildren();
  const best = new Map();
  for (const run of report.runs) {
    const current = best.get(run.api);
    if (!current || (run.outcome === "ok" && run.fps > current.fps))
      best.set(run.api, run);
  }
  for (const [api, run] of best) {
    const item = document.createElement("li");
    const name = document.createElement("span");
    name.textContent = API_NAMES[api] ?? api;
    const value = document.createElement("span");
    value.textContent =
      run.outcome === "ok"
        ? `${Math.round(run.fps)} FPS`
        : { crashed: "Crashed", timeout: "Did not start", failed: "Not working" }[
            run.outcome
          ];
    if (run.outcome !== "ok") item.dataset.failed = "";
    if (report.choice?.api === api) item.dataset.best = "";
    item.append(name, value);
    list.append(item);
  }
  const choice = report.choice;
  $("#quick-setup-choice").textContent = !choice
    ? "No graphics API worked on this PC. Nothing was changed."
    : report.applied
      ? `Set to ${API_NAMES[choice.api] ?? choice.api}, ${describeVideo(choice.video)}. Target ${report.target_fps} FPS.`
      : "The settings could not be saved. Nothing was changed.";
  $("#quick-setup-undo").hidden = !report.applied;
}

function openQuickSetup() {
  if (!state) return;
  fillQuickSetupChoices();
  setQuickStage(quickSetupRunning() ? "running" : "intro");
  renderQuickSetup();
  quickDialog.showModal();
}

function showQuickError(message) {
  $("#quick-setup-error").textContent = message;
  setQuickStage("error");
  if (!quickDialog.open) quickDialog.showModal();
}

async function quickAction(command, args = {}) {
  if (preview) return true;
  try {
    state = await invoke(command, args);
    stateVersion += 1;
    fillSettings(false);
    renderQuickSetup();
    return true;
  } catch (error) {
    const text = errorText(error);
    showQuickError(/[.!?]$/.test(text) ? text : `${text}.`);
    return false;
  }
}

function markQuickSetupOffered() {
  if (state && !state.preferences.quick_setup_offered)
    saveSetting("quick_setup_offered", true, "the Quick setup choice");
}

$("#open-quick-setup").addEventListener("click", openQuickSetup);
$("#quick-setup-later").addEventListener("click", () => {
  markQuickSetupOffered();
  quickDialog.close();
});
$("#quick-setup-start").addEventListener("click", async () => {
  markQuickSetupOffered();
  await settingsWrites;
  const target = Number($("#quick-setup-target").value) || null;
  setQuickStage("running");
  $("#quick-setup-fill").style.width = "0";
  $("#quick-setup-step").textContent = "Starting…";
  const started = await quickAction("start_quick_setup", { target });
  if (
    started &&
    quickStage === "running" &&
    !quickSetupRunning() &&
    quickSetup().progress.state !== "finished"
  )
    setQuickStage("intro");
});
$("#quick-setup-retry").addEventListener("click", () =>
  $("#quick-setup-start").click(),
);
$("#quick-setup-close").addEventListener("click", () => quickDialog.close());
$("#quick-setup-cancel").addEventListener("click", () =>
  quickAction("cancel_quick_setup"),
);
$("#quick-setup-done").addEventListener("click", () => quickDialog.close());
$("#quick-setup-undo").addEventListener("click", async () => {
  if (!(await quickAction("undo_quick_setup"))) return;
  quickDialog.close();
  notify("Your previous graphics settings are back.");
});
$("#quick-setup-not-working").addEventListener("click", async () => {
  if (await quickAction("undo_quick_setup"))
    notify("Your previous graphics settings are back.");
});
quickDialog.addEventListener("cancel", (event) => {
  if (quickSetupRunning()) event.preventDefault();
  else markQuickSetupOffered();
});
$("#graphics-api").addEventListener("change", (event) => {
  saveSetting("graphics_api", event.target.value || null, "the graphics API");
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
    const wasRunning = quickSetupRunning();
    state.quick_setup = fresh.quick_setup;
    const downloading = filesRunning();
    state.game_files = fresh.game_files;
    if (downloading && !filesRunning() && startAfterDownload) {
      const next = startAfterDownload;
      const outcome = gameFiles().progress.state;
      if (outcome === "finished") {
        startAfterDownload = null;
        setTimeout(() => launch(next));
      } else if (outcome === "cancelled") {
        startAfterDownload = null;
      }
    }
    if (wasRunning && !quickSetupRunning() && !savingSettings) {
      state.preferences = fresh.preferences;
      fillSettings(false);
    }
    if (fresh.warning && fresh.warning !== state.warning) {
      state.warning = fresh.warning;
      notice(fresh.warning, true);
    }
    renderQuickSetup();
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

function previewGameFiles(mode) {
  if (mode === "downloading")
    return {
      ready: false,
      progress: {
        state: "running",
        version: "1.8.9",
        phase: "asset_objects",
        done: 420,
        total: 1000,
        bytes_done: 42,
        bytes_total: 100,
        percent: 45,
      },
    };
  if (mode === "failed")
    return {
      ready: false,
      progress: {
        state: "failed",
        version: "1.8.9",
        message: "network error while downloading: connection refused",
      },
    };
  return { ready: true, progress: { state: "idle" } };
}

function previewState() {
  const session = previewOptions.get("session");
  return {
    preferences: structuredClone(defaults),
    catalogue: previewCatalogue,
    client_available: true,
    session: {
      running: session === "running",
      exit_code: ["failed", "crashed"].includes(session) ? 1 : null,
      failed: ["failed", "crashed"].includes(session),
      crash: session === "crashed" ? previewCrash.name : null,
    },
    warning: null,
    game_files: previewGameFiles(previewOptions.get("files")),
    quick_setup: {
      progress: { state: "idle" },
      can_undo: false,
      on_battery: previewOptions.has("battery"),
      apis: ["vulkan", "gl"],
      targets: [240, 500, 1000],
    },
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
      beta: {
        state: ["locked", "checking"].includes(previewOptions.get("beta"))
          ? previewOptions.get("beta")
          : "open",
        offline: previewOptions.has("offline"),
      },
      ...previewAccount(
        { "signed-in": "sign_in", waiting: "waiting" }[
          previewOptions.get("account")
        ],
      ),
    },
  };
}

const IMPORT_GROUPS = {
  video: ["Video", "monitor"],
  controls: ["Controls", "keyboard"],
  mods: ["Mods", "blocks"],
  hud: ["HUD", "layout"],
};
const IMPORT_CLIENTS = {
  lunar: ["Lunar", "moon"],
  feather: ["Feather", "quill"],
  dawn: ["Dawn", "sunrise"],
  badlion: ["Badlion", "shield"],
  vanilla: ["Minecraft", "cube"],
};
const IMPORT_REASONS = {
  no_mako_mod: "No Mako mod yet",
  no_equivalent: "Mako has no matching setting",
  not_allowed: "Not allowed in Mako",
  needs_check: "Needs a check before we can import it",
  key_codes_unknown: "The key could not be read",
  key_binds_skipped: "Keybinds from this client are not imported yet",
  reserved_key: "That key is used by Mako",
  not_supported_yet: "Not supported yet",
  too_large: "The file is too large",
  unreadable: "The file could not be read",
  refused: "Skipped to keep your account safe",
  bad_format: "The file format is not known",
};
const KEY_NAMES = (() => {
  const names = {
    1: "Esc", 12: "-", 13: "=", 14: "Backspace", 15: "Tab", 26: "[", 27: "]",
    28: "Enter", 29: "Left Ctrl", 39: ";", 40: "'", 41: "`", 42: "Left Shift",
    43: "\\", 51: ",", 52: ".", 53: "/", 54: "Right Shift", 55: "Numpad *",
    56: "Left Alt", 57: "Space", 58: "Caps Lock", 69: "Num Lock",
    70: "Scroll Lock", 74: "Numpad -", 78: "Numpad +", 83: "Numpad .",
    87: "F11", 88: "F12", 156: "Numpad Enter", 157: "Right Ctrl",
    181: "Numpad /", 184: "Right Alt", 199: "Home", 200: "Up", 201: "Page Up",
    203: "Left", 205: "Right", 207: "End", 208: "Down", 209: "Page Down",
    210: "Insert", 211: "Delete", 219: "Left Meta", 220: "Right Meta",
    [-100]: "Left click", [-99]: "Right click", [-98]: "Middle click",
  };
  [..."1234567890"].forEach((key, index) => (names[2 + index] = key));
  for (const [start, row] of [[16, "QWERTYUIOP"], [30, "ASDFGHJKL"], [44, "ZXCVBNM"]])
    [...row].forEach((key, index) => (names[start + index] = key));
  for (let index = 0; index < 10; index += 1) names[59 + index] = `F${index + 1}`;
  for (const [code, key] of [[71, 7], [72, 8], [73, 9], [75, 4], [76, 5], [77, 6], [79, 1], [80, 2], [81, 3], [82, 0]])
    names[code] = `Numpad ${key}`;
  return names;
})();
const importView = {
  sources: null,
  source: null,
  plan: null,
  selected: new Set(),
  open: new Set(),
  showUnchanged: false,
  showUnmapped: false,
  busy: false,
  applying: false,
  backups: [],
  lastBackup: null,
  undoTarget: null,
};
const previewImport = {
  applied: new Set(),
  backups: [],
  sources() {
    if (previewOptions.get("import") === "none") return [];
    return [
      { source: "lunar", label: "Lunar Client", profile: "default", minecraft_version: "1.8.9", supported: true },
      { source: "badlion", label: "Badlion Client", profile: null, minecraft_version: null, supported: false },
      { source: "vanilla", label: "Minecraft", profile: null, minecraft_version: "1.8.9", supported: true },
    ];
  },
  plan(source) {
    const item = (id, group, label, current, imported, best_effort = false) => {
      const done = previewImport.applied.has(id);
      return {
        id, group, label, imported, best_effort, selected: true,
        current: done ? imported : current,
        unchanged: done || JSON.stringify(current) === JSON.stringify(imported),
      };
    };
    const text = (value, shown) => ({ kind: "text", text: value, shown });
    const key = (...codes) => ({ kind: "key", codes });
    const place = (x, y, scale) => ({ kind: "placement", x, y, scale });
    const groups = [
      ["video", [
        item("option:fov", "video", "FOV", text("70.0", "70°"), text("95.0", "95°")),
        item("option:renderDistance", "video", "Render distance", text("12", "12 chunks"), text("8", "8 chunks")),
        item("option:gamma", "video", "Brightness", null, text("1.0", "Bright")),
        item("option:enableVsync", "video", "VSync", text("true", "On"), text("true", "On")),
      ]],
      ["controls", [
        item("key:key.drop", "controls", "key.drop", key(16), key(45)),
        item("key:key.jump", "controls", "key.jump", key(57), key(57)),
        item("option:mouseSensitivity", "controls", "Mouse sensitivity", text("0.5", "100%"), text("0.42", "84%")),
        item("mod:zoom:key", "controls", "Zoom: Key", key(46), key(29)),
      ]],
      ["mods", [
        item("mod:keystrokes", "mods", "Keystrokes", { kind: "switch", on: false }, { kind: "switch", on: true }),
        item("mod:block_outline:color", "mods", "Block outline: Color", { kind: "color", rgba: "#000000ff" }, { kind: "color", rgba: "#ff3355cc" }),
        item("mod:direction:style", "mods", "Direction: Style", { kind: "choice", index: 0, name: "Compass" }, { kind: "choice", index: 2, name: "Degrees" }),
      ]],
      ["hud", [
        item("hud:keystrokes", "hud", "Keystrokes", null, place(0.02, 0.1, 1), true),
        item("hud:cps", "hud", "CPS", place(0.5, 0.5, 1), place(0.02, 0.24, 1.25), true),
      ]],
    ];
    return {
      source,
      label: source === "vanilla" ? "Minecraft" : "Lunar Client",
      profile: source === "vanilla" ? null : "default",
      minecraft_version: "1.8.9",
      groups: groups.map(([group, items]) => ({ group, items })),
      unmapped: [
        { item: "Hitboxes", reason: { kind: "not_allowed" } },
        { item: "Waypoints", reason: { kind: "no_mako_mod" } },
        { item: "Custom crosshair", reason: { kind: "needs_check", mod: "crosshair" } },
        { item: "accounts.json", reason: { kind: "refused" } },
      ],
    };
  },
  call(command, args = {}) {
    const fail = previewOptions.get("import");
    if (command === "import_detect") return this.sources();
    if (command === "import_backups") return [...this.backups];
    if (command === "import_hint") return previewOptions.get("hint") ?? "open";
    if (command === "import_hint_mark") return null;
    if (command === "import_preview") {
      if (fail === "signin")
        throw "Sign in first, so the import knows which player to set up.";
      return this.plan(args.source);
    }
    if (fail === "running") throw "Mako Client is running. Close it first.";
    if (command === "import_apply") {
      const plan = this.plan(args.source);
      const created = new Date().toISOString();
      const backup = {
        id: `${created.replace(/[-:]|\.\d+/g, "")}-${args.source}`,
        source: args.source,
        label: plan.label,
        profile: plan.profile,
        created,
        files: ["options.txt"],
        items: [...args.selectedIds],
      };
      args.selectedIds.forEach((id) => this.applied.add(id));
      this.backups.unshift(backup);
      return { backup, applied: [...args.selectedIds] };
    }
    if (command === "import_undo") {
      const backup = this.backups.find((entry) => entry.id === args.backupId);
      if (!backup) throw "the backup does not exist";
      this.backups = this.backups.filter((entry) => entry !== backup);
      backup.items.forEach((id) => this.applied.delete(id));
      return backup;
    }
    throw `Unknown command ${command}`;
  },
};

function importNode(tag, className = "", text = null) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== null) node.textContent = text;
  return node;
}

function importIcon(name, className = "") {
  const node = importNode("span", className);
  node.dataset.icon = name;
  return node;
}

async function importCall(command, args) {
  if (preview) return previewImport.call(command, args);
  return invoke(command, args);
}

function importError(error) {
  const text = errorText(error);
  if (/another settings import/i.test(text))
    return "Another import is still running. Wait for it to finish.";
  if (/is running\. close it first/i.test(text)) return "Close the game first.";
  if (/^sign in first/i.test(text)) return "Sign in first.";
  if (/backup does not exist/i.test(text)) return "That backup is gone.";
  if (/backup is damaged/i.test(text))
    return "That backup is damaged and cannot be restored.";
  const sentence = text.charAt(0).toUpperCase() + text.slice(1);
  return /[.!?]$/.test(sentence) ? sentence : `${sentence}.`;
}

function importStatus(message, tone = "", backup = null) {
  $("#import-status").textContent = message;
  $("#import-status").dataset.tone = tone;
  importView.lastBackup = backup;
  $("#import-undo-last").hidden = !backup;
}

function plural(count, word) {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}

function importTime(created) {
  const date = new Date(created);
  return Number.isNaN(date.getTime())
    ? created
    : date.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

function roundNumber(number) {
  return String(Math.round(number * 100) / 100);
}

function keyName(code) {
  return KEY_NAMES[code] ?? (code < 0 ? `Mouse ${code + 101}` : `Key ${code}`);
}

function placementText({ x, y, scale }) {
  const third = (value) => (value < 1 / 3 ? 0 : value < 2 / 3 ? 1 : 2);
  const row = ["Top", "Middle", "Bottom"][third(y)];
  const column = ["left", "center", "right"][third(x)];
  const place =
    row === "Middle" && column === "center" ? "Center" : `${row} ${column}`;
  return Math.abs(scale - 1) < 0.005
    ? place
    : `${place} · ${roundNumber(scale)}×`;
}

function valueNodes(value) {
  if (!value) return ["default"];
  switch (value.kind) {
    case "text":
      return [value.shown ?? value.text];
    case "switch":
      return [value.on ? "On" : "Off"];
    case "number":
      return [roundNumber(value.number)];
    case "choice":
      return [value.name ?? `Option ${value.index + 1}`];
    case "key":
      return [value.codes.length ? value.codes.map(keyName).join(" + ") : "None"];
    case "color": {
      const swatch = importNode("span", "import-swatch");
      swatch.style.background = value.rgba;
      const alpha = parseInt(value.rgba.slice(7, 9) || "ff", 16);
      const hex = value.rgba.slice(0, 7).toUpperCase();
      return [
        swatch,
        alpha < 255 ? `${hex} ${Math.round((alpha / 255) * 100)}%` : hex,
      ];
    }
    case "placement":
      return [placementText(value)];
    default:
      return [""];
  }
}

function itemLabel(item) {
  if (!item.id.startsWith("key:")) return item.label;
  const words = item.label
    .replace(/^key\./, "")
    .replace(/([a-z])([A-Z])/g, "$1 $2")
    .replace(/\./g, " ")
    .toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

function planItems() {
  return importView.plan?.groups.flatMap((group) => group.items) ?? [];
}

function selectedImportIds() {
  return planItems()
    .filter((item) => !item.unchanged && importView.selected.has(item.id))
    .map((item) => item.id);
}

function syncImportBusy() {
  for (const control of document.querySelectorAll(
    "#import-section button, #import-section input",
  ))
    control.disabled = importView.busy || control.dataset.fixed === "true";
}

function sourceRow(source) {
  const item = importNode("li", "import-row import-source");
  item.setAttribute(
    "aria-current",
    String(importView.source === source.source),
  );
  const text = importNode("span", "option-text entry-text");
  const details = [
    source.profile && `Profile ${source.profile}`,
    source.minecraft_version && `Minecraft ${source.minecraft_version}`,
  ].filter(Boolean);
  text.append(
    importNode("span", "option-name", source.label),
    importNode("span", "option-summary", details.join(" · ") || "Settings found"),
  );
  item.append(
    importIcon(IMPORT_CLIENTS[source.source]?.[1] ?? "cube", "entry-icon"),
    text,
  );
  if (!source.supported) {
    item.append(importNode("span", "option-state", "Not supported yet"));
    return item;
  }
  const choose = importNode("button", "link", "Choose what to import");
  choose.type = "button";
  choose.dataset.choose = source.source;
  choose.setAttribute("aria-label", `Choose what to import from ${source.label}`);
  const quick = importNode("button", "btn accent", "Import settings");
  quick.type = "button";
  quick.dataset.quick = source.source;
  quick.setAttribute("aria-label", `Import settings from ${source.label}`);
  item.append(choose, quick);
  return item;
}

function renderImportSources() {
  const sources = importView.sources ?? [];
  $("#import-empty").hidden = importView.sources === null || sources.length > 0;
  $("#import-sources").replaceChildren(...sources.map(sourceRow));
  decorate($("#import-sources"));
  syncImportBusy();
}

function itemRow(item) {
  const row = document.createElement("li");
  row.dataset.unchanged = String(item.unchanged);
  row.hidden = item.unchanged && !importView.showUnchanged;
  const label = importNode("label", "import-row");
  const box = document.createElement("input");
  box.type = "checkbox";
  box.dataset.id = item.id;
  box.dataset.fixed = String(item.unchanged);
  box.checked = !item.unchanged && importView.selected.has(item.id);
  box.setAttribute("aria-label", itemLabel(item));
  const text = importNode("span", "option-text entry-text");
  text.append(importNode("span", "", itemLabel(item)));
  if (item.unchanged)
    text.append(importNode("span", "option-summary", "Already the same"));
  else if (item.best_effort)
    text.append(
      importNode(
        "span",
        "option-summary",
        "Best effort. Fine-tune it in the HUD editor",
      ),
    );
  const value = importNode("span", "import-value");
  if (item.unchanged) value.append(...valueNodes(item.imported));
  else {
    const after = document.createElement("b");
    after.append(...valueNodes(item.imported));
    value.append(...valueNodes(item.current), " → ", after);
  }
  label.append(box, text, value);
  row.append(label);
  return row;
}

function groupBlock(group) {
  const [name, icon] = IMPORT_GROUPS[group.group] ?? [group.group, "info"];
  const open = importView.open.has(group.group);
  const block = document.createElement("div");
  const head = importNode("div", "import-row");
  const all = document.createElement("input");
  all.type = "checkbox";
  all.dataset.groupAll = group.group;
  all.setAttribute("aria-label", `Import all ${name} changes`);
  const toggle = importNode("button", "import-toggle");
  toggle.type = "button";
  toggle.dataset.toggle = group.group;
  toggle.setAttribute("aria-controls", `import-group-${group.group}`);
  toggle.setAttribute("aria-expanded", String(open));
  const count = importNode("span", "option-summary");
  count.dataset.count = group.group;
  toggle.append(
    importIcon(icon, "entry-icon"),
    importNode("span", "entry-text", name),
    count,
    importIcon("chevron"),
  );
  head.append(all, toggle);
  const list = importNode("ul", "import-list");
  list.id = `import-group-${group.group}`;
  list.hidden = !open;
  list.append(...group.items.map(itemRow));
  block.append(head, list);
  return block;
}

function unmappedRow(entry) {
  const row = importNode("li", "import-row");
  const text = importNode("span", "option-text entry-text");
  text.append(
    importNode("span", "", entry.item),
    importNode(
      "span",
      "option-summary",
      IMPORT_REASONS[entry.reason?.kind] ?? "Not imported",
    ),
  );
  row.append(importIcon("info", "entry-icon"), text);
  return row;
}

function buildImportPlan() {
  const plan = importView.plan;
  $("#import-preview").hidden = !plan;
  if (!plan) return;
  $("#import-groups").replaceChildren(...plan.groups.map(groupBlock));
  $("#import-unmapped").replaceChildren(...plan.unmapped.map(unmappedRow));
  decorate($("#import-preview"));
  syncImportPlan();
}

function syncImportPlan() {
  const plan = importView.plan;
  if (plan) {
    for (const group of plan.groups) {
      const changed = group.items.filter((item) => !item.unchanged);
      const picked = changed.filter((item) =>
        importView.selected.has(item.id),
      ).length;
      const all = document.querySelector(`[data-group-all="${group.group}"]`);
      all.checked = changed.length > 0 && picked === changed.length;
      all.indeterminate = picked > 0 && picked < changed.length;
      all.dataset.fixed = String(changed.length === 0);
      const count = changed.length
        ? `${picked} of ${changed.length}`
        : "No changes";
      document.querySelector(`[data-count="${group.group}"]`).textContent =
        count;
      document
        .querySelector(`[data-toggle="${group.group}"]`)
        .setAttribute(
          "aria-label",
          `${IMPORT_GROUPS[group.group]?.[0] ?? group.group}, ${count}`,
        );
    }
    const unchanged = planItems().filter((item) => item.unchanged).length;
    const showUnchanged = $("#import-unchanged");
    showUnchanged.hidden = unchanged === 0;
    showUnchanged.textContent = `${importView.showUnchanged ? "Hide" : "Show"} unchanged (${unchanged})`;
    showUnchanged.setAttribute("aria-expanded", String(importView.showUnchanged));
    const unmapped = plan.unmapped.length;
    const showUnmapped = $("#import-unmapped-toggle");
    showUnmapped.hidden = unmapped === 0;
    showUnmapped.textContent = `Not imported (${unmapped})`;
    showUnmapped.setAttribute("aria-expanded", String(importView.showUnmapped));
    $("#import-unmapped").hidden = !importView.showUnmapped || unmapped === 0;
    const total = selectedImportIds().length;
    const apply = $("#import-apply");
    apply.dataset.fixed = String(total === 0);
    apply.textContent = importView.applying
      ? "Importing…"
      : total
        ? `Apply ${plural(total, "change")}`
        : "Nothing to apply";
  }
  syncImportBusy();
}

function renderImportBackups() {
  const backups = importView.backups;
  $("#import-backups-section").hidden = backups.length === 0;
  $("#import-backups").replaceChildren(
    ...backups.map((backup) => {
      const row = importNode("li", "import-row");
      const time = importTime(backup.created);
      const text = importNode("span", "option-text entry-text");
      text.append(
        importNode(
          "span",
          "",
          backup.profile ? `${backup.label} · ${backup.profile}` : backup.label,
        ),
        importNode(
          "span",
          "option-summary",
          `${time} · ${plural(backup.items.length, "setting")}`,
        ),
      );
      const undo = importNode("button", "link");
      undo.type = "button";
      undo.dataset.backup = backup.id;
      undo.setAttribute(
        "aria-label",
        `Undo the ${backup.label} import from ${time}`,
      );
      undo.append(importIcon("undo"), "Undo");
      row.append(
        importIcon(IMPORT_CLIENTS[backup.source]?.[1] ?? "cube", "entry-icon"),
        text,
        undo,
      );
      return row;
    }),
  );
  decorate($("#import-backups"));
  syncImportBusy();
}

const importHint = {
  result: null,
  backup: null,
  source: null,
  shown: false,
  closed: false,
  checking: false,
  signedIn: null,
};

function importHintBlocked() {
  return (
    !state ||
    document.body.dataset.page !== "play" ||
    Boolean(document.querySelector("dialog[open]")) ||
    pending === "launch" ||
    launchAfterSignIn ||
    state.session.running
  );
}

function renderImportHint() {
  const source = importHint.source;
  const result = importHint.result;
  const show =
    (Boolean(result) || (Boolean(source) && !importHint.closed)) &&
    !importHintBlocked();
  $("#import-hint").hidden = !show;
  if (!show) return;
  const working = Boolean(result) && !result.error && !result.backup && importView.busy;
  $("#import-hint").classList.toggle("error", Boolean(result?.error));
  $("#import-hint-text").textContent = result
    ? result.message
    : `Coming from ${source.label}? Import your settings and play like you always do, with better FPS.`;
  $("#import-hint-open").hidden = Boolean(result);
  $("#import-hint-choose").hidden = Boolean(result);
  $("#import-hint-undo").hidden = !importHint.backup;
  $("#import-hint-dismiss").textContent = result ? "Done" : "Not now";
  for (const button of $("#import-hint").querySelectorAll("button"))
    button.disabled = working;
  if (result) return;
  if (!importHint.shown) {
    importHint.shown = true;
    markImportHint("shown");
  }
}

async function evaluateImportHint() {
  if (importHint.source || importHint.closed || importHint.checking || !state)
    return;
  importHint.signedIn = signedIn();
  if (state.preferences.import_hint !== "open") return;
  const candidate = (importView.sources ?? []).find(
    (source) => source.supported && source.source !== "vanilla",
  );
  if (!candidate) return;
  importHint.checking = true;
  try {
    const saved = await importCall("import_hint");
    if (saved !== "open") {
      importHint.closed = true;
      markImportHint(saved);
      return;
    }
    const plan = await importCall("import_preview", { source: candidate.source });
    if (plan.groups.some((group) => group.items.some((item) => !item.unchanged)))
      importHint.source = candidate;
  } catch {
    importHint.source = null;
  } finally {
    importHint.checking = false;
  }
  renderImportHint();
}

function markImportHint(value) {
  if (value !== "shown") {
    importHint.closed = true;
    $("#import-hint").hidden = true;
  }
  if (!state) return;
  const current = state.preferences.import_hint;
  if (current === value || current === "imported" || value === "open") return;
  importCall("import_hint_mark", { state: value }).catch(() => {});
  settingsWrites = settingsWrites
    .then(() => save({ ...state.preferences, import_hint: value }))
    .catch((error) => notice(errorText(error), true));
}

async function loadImportSources() {
  if (importView.busy) return;
  importView.busy = true;
  syncImportBusy();
  if (importView.sources === null) importStatus("Looking for other clients…");
  try {
    importView.sources = await importCall("import_detect");
    if (importView.sources.length === 0 || !importView.plan) importStatus("");
  } catch (error) {
    importView.sources = importView.sources ?? [];
    importStatus(importError(error), "error");
  } finally {
    importView.busy = false;
    renderImportSources();
    evaluateImportHint();
    syncImportPlan();
  }
}

async function loadImportBackups() {
  try {
    importView.backups = await importCall("import_backups");
  } catch {
    importView.backups = [];
  }
  renderImportBackups();
}

function setImportPlan(plan) {
  importView.plan = plan;
  importView.selected = new Set(
    plan.groups
      .flatMap((group) => group.items)
      .filter((item) => item.selected && !item.unchanged)
      .map((item) => item.id),
  );
  if (importView.open.size === 0 && plan.groups[0])
    importView.open.add(plan.groups[0].group);
}

async function openImportPreview(source) {
  if (importView.busy) return;
  if (importView.source !== source) {
    importView.open.clear();
    importView.showUnchanged = false;
    importView.showUnmapped = false;
  }
  importView.source = source;
  importView.plan = null;
  importView.busy = true;
  importStatus("Reading settings…");
  buildImportPlan();
  renderImportSources();
  try {
    setImportPlan(await importCall("import_preview", { source }));
    importStatus("");
  } catch (error) {
    importStatus(importError(error), "error");
  } finally {
    importView.busy = false;
    buildImportPlan();
    renderImportSources();
  }
}

async function reloadImport() {
  const source = importView.source;
  const [plan] = await Promise.allSettled([
    source ? importCall("import_preview", { source }) : null,
    loadImportBackups(),
  ]);
  if (plan.status === "fulfilled" && plan.value) {
    setImportPlan(plan.value);
    buildImportPlan();
  }
}

function appliedSummary(plan, ids) {
  const counts = plan.groups
    .map((group) => [
      IMPORT_GROUPS[group.group]?.[0] ?? group.group,
      group.items.filter((item) => ids.includes(item.id)).length,
    ])
    .filter(([, count]) => count > 0)
    .map(([name, count]) => `${count} ${name === "HUD" ? name : name.toLowerCase()}`);
  return `Imported ${plural(ids.length, "setting")} from ${plan.label}: ${counts.join(", ")}.`;
}

$("#import-sources").addEventListener("click", (event) => {
  const choose = event.target.closest("[data-choose]");
  const quick = event.target.closest("[data-quick]");
  if (choose && !choose.disabled) openImportPreview(choose.dataset.choose);
  else if (quick && !quick.disabled) runImport(quick.dataset.quick);
});
$("#import-groups").addEventListener("change", (event) => {
  const target = event.target;
  if (target.dataset.id) {
    if (target.checked) importView.selected.add(target.dataset.id);
    else importView.selected.delete(target.dataset.id);
  } else if (target.dataset.groupAll) {
    const group = importView.plan.groups.find(
      (entry) => entry.group === target.dataset.groupAll,
    );
    for (const item of group.items.filter((entry) => !entry.unchanged)) {
      if (target.checked) importView.selected.add(item.id);
      else importView.selected.delete(item.id);
      const box = document.querySelector(`[data-id="${CSS.escape(item.id)}"]`);
      if (box) box.checked = target.checked;
    }
  }
  syncImportPlan();
});
$("#import-groups").addEventListener("click", (event) => {
  const toggle = event.target.closest("[data-toggle]");
  if (!toggle) return;
  const group = toggle.dataset.toggle;
  const open = !importView.open.has(group);
  if (open) importView.open.add(group);
  else importView.open.delete(group);
  toggle.setAttribute("aria-expanded", String(open));
  $(`#import-group-${group}`).hidden = !open;
});
$("#import-unchanged").addEventListener("click", () => {
  importView.showUnchanged = !importView.showUnchanged;
  for (const row of document.querySelectorAll(
    '#import-groups li[data-unchanged="true"]',
  ))
    row.hidden = !importView.showUnchanged;
  syncImportPlan();
});
$("#import-unmapped-toggle").addEventListener("click", () => {
  importView.showUnmapped = !importView.showUnmapped;
  syncImportPlan();
});
function changedIds(plan) {
  return plan.groups
    .flatMap((group) => group.items)
    .filter((item) => item.selected && !item.unchanged)
    .map((item) => item.id);
}

async function runImport(source, chosen = null) {
  if (importView.busy) return null;
  importView.busy = true;
  importView.applying = true;
  importStatus("Importing…");
  syncImportPlan();
  try {
    const plan =
      chosen ?? (await importCall("import_preview", { source }));
    const selectedIds = chosen ? selectedImportIds() : changedIds(plan);
    if (selectedIds.length === 0) {
      importStatus("Nothing to import. Your settings already match.", "saved");
      return { message: "Nothing to import. Your settings already match." };
    }
    const result = await importCall("import_apply", { source, selectedIds });
    const message = result.applied.length
      ? appliedSummary(plan, result.applied)
      : "Nothing changed. Your settings already match.";
    importStatus(message, "saved", result.backup);
    markImportHint("imported");
    await reloadImport();
    return { message, backup: result.backup };
  } catch (error) {
    const message = importError(error);
    importStatus(message, "error");
    return { message, error: true };
  } finally {
    importView.busy = false;
    importView.applying = false;
    syncImportPlan();
  }
}

$("#import-apply").addEventListener("click", () => {
  if (importView.plan) runImport(importView.plan.source, importView.plan);
});
$("#import-rescan").addEventListener("click", () => {
  loadImportSources();
  loadImportBackups();
});

const importUndoDialog = $("#import-undo-dialog");
function confirmImportUndo(backup) {
  if (!backup || importView.busy) return;
  importView.undoTarget = backup;
  $("#import-undo-text").textContent = `This puts back the settings you had before the ${backup.label} import on ${importTime(backup.created)}. Changes made after it are lost.`;
  importUndoDialog.showModal();
}
async function runImportUndo(backup) {
  if (importView.busy) return null;
  importView.busy = true;
  importStatus("Undoing…");
  syncImportPlan();
  let message = "Import undone. Your old settings are back.";
  let error = false;
  try {
    await importCall("import_undo", { backupId: backup.id });
    importStatus(message, "saved");
  } catch (failure) {
    message = importError(failure);
    error = true;
    importStatus(message, "error");
  } finally {
    await reloadImport();
    importView.busy = false;
    syncImportPlan();
  }
  return { message, error };
}
$("#import-undo-last").addEventListener("click", () => {
  if (importView.lastBackup) runImportUndo(importView.lastBackup);
});
$("#import-backups").addEventListener("click", (event) => {
  const button = event.target.closest("[data-backup]");
  if (button)
    confirmImportUndo(
      importView.backups.find((backup) => backup.id === button.dataset.backup),
    );
});
$("#import-undo-cancel").addEventListener("click", () =>
  importUndoDialog.close(),
);
$("#import-undo-confirm").addEventListener("click", () => {
  const backup = importView.undoTarget;
  importUndoDialog.close();
  importView.undoTarget = null;
  if (backup) runImportUndo(backup);
});
function showHintResult(result, backup = null) {
  importHint.result = result;
  importHint.backup = backup;
  renderImportHint();
}
$("#import-hint-open").addEventListener("click", async () => {
  const source = importHint.source;
  if (!source) return;
  markImportHint("dismissed");
  showHintResult({ message: "Importing…" });
  const result = (await runImport(source.source)) ?? {
    message: "Another import is still running. Wait for it to finish.",
    error: true,
  };
  showHintResult(result, result.backup ?? null);
});
$("#import-hint-undo").addEventListener("click", async () => {
  const backup = importHint.backup;
  if (!backup) return;
  showHintResult({ message: "Undoing…" });
  const result = (await runImportUndo(backup)) ?? {
    message: "Another import is still running. Wait for it to finish.",
    error: true,
  };
  showHintResult(result, result.error ? backup : null);
});
$("#import-hint-dismiss").addEventListener("click", () => {
  if (importHint.result) showHintResult(null);
  markImportHint("dismissed");
});
$("#import-hint-choose").addEventListener("click", () => {
  const source = importHint.source;
  showHintResult(null);
  markImportHint("dismissed");
  page("settings");
  $("#import-section").scrollIntoView({ block: "start" });
  if (source && importView.source !== source.source)
    openImportPreview(source.source);
});
for (const button of document.querySelectorAll('[data-page="settings"]'))
  button.addEventListener("click", () => {
    const found = (importView.sources ?? []).some(
      (source) => source.supported && source.source !== "vanilla",
    );
    if (found || importHint.shown) markImportHint("dismissed");
    loadImportSources();
    loadImportBackups();
  });
for (const dialog of document.querySelectorAll("dialog"))
  dialog.addEventListener("close", () => setTimeout(renderImportHint));
for (const button of document.querySelectorAll('[data-page="play"]'))
  button.addEventListener("click", () => setTimeout(renderImportHint));

function startImport() {
  loadImportSources();
  loadImportBackups();
  setInterval(() => {
    if (document.hidden) return;
    renderImportHint();
    if (!importHint.source && importHint.signedIn !== signedIn())
      evaluateImportHint();
  }, STATE_POLL);
}

try {
  state = preview ? previewState() : await invoke("get_state");
  if (state.warning) notice(state.warning, true);
  renderPreferences();
  fillSettings();
  fillQuickSetupChoices();
  fillSettings();
  renderQuickSetup();
  startImport();
  if (state.preferences.analytics == null) consent.showModal();
  else if (!state.preferences.quick_setup_offered && state.client_available)
    openQuickSetup();
  if (state.updated_to)
    notify(`Updated to Mako Launcher ${state.updated_to}.`, 8000);
  document.body.dataset.ready = "true";
  setInterval(() => {
    if (!document.hidden) refresh();
  }, STATE_POLL);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) return;
    refresh();
    if (betaState() === "locked" && !preview)
      invoke("recheck_beta").catch(() => {});
  });
} catch (error) {
  notice(`Launcher could not initialize: ${errorText(error)}`, true);
}
