import { decorate, icon } from "./icons.js";

const $ = (selector) => document.querySelector(selector);
const invoke = window.__TAURI__?.core?.invoke;
const preview = !invoke;
const appWindow = window.__TAURI__?.window?.getCurrentWindow?.();
let state;
let pending = false;
let editingIndex = null;
let deletingIndex = null;
let toastTimer;
let logAvailable = false;
let stateVersion = 0;
let pollFailed = false;
let manualCheck = false;

const defaults = {
  player_name: "MakoDev",
  vsync: true,
  checker: false,
  auto_update: true,
  update_channel: "stable",
  servers: [{ name: "Local test server", address: "localhost:25570" }],
};

decorate();

function fitScene() {
  const ratio = window.devicePixelRatio || 1;
  const scene = document.querySelector(".scene");
  const height = scene?.clientHeight || innerHeight;
  const cover = Math.max(innerWidth / 480, height / 270) * ratio;
  const pixel = Math.ceil(cover - 0.001) / ratio;
  document.documentElement.style.setProperty(
    "--art-size",
    `${480 * pixel}px ${270 * pixel}px`,
  );
}

const ART = {
  ocean: [480, 270],
  breach: [240, 135],
  isle: [240, 135],
  dusk: [240, 135],
  storm: [240, 135],
};
const SCENES = [
  ["breach", "176,44"],
  ["isle", "140,40"],
  ["dusk", "66,84"],
  ["storm", "152,58"],
];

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
  const place = (room, length, focus) =>
    Math.round(
      Math.min(0, Math.max(room - length * pixel, room / 2 - focus * pixel)) *
        ratio,
    ) / ratio;
  element.style.setProperty(
    "background-size",
    `${width * pixel}px ${height * pixel}px`,
  );
  element.style.setProperty(
    "background-position",
    `${place(box.width, width, fx)}px ${place(box.height, height, fy)}px`,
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

function sceneFor(element, index) {
  const [art, focus] = SCENES[index % SCENES.length];
  element.dataset.art = art;
  element.dataset.focus = focus;
}

fitScene();
watchArt();
window.addEventListener("resize", () => {
  fitScene();
  document.querySelectorAll("[data-art]").forEach(fitArt);
});

function notify(message) {
  $("#toast-text").textContent = message;
  $("#toast").hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    $("#toast").hidden = true;
  }, 3500);
}

function notice(message, error = false) {
  $("#notice").hidden = !message;
  $("#notice").textContent = message ?? "";
  $("#notice").classList.toggle("error", error);
}

function page(name) {
  if (!["play", "servers", "settings"].includes(name)) return;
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
  if (name === "settings") fillSettings();
  $("main").scrollTo(0, 0);
}

function fillSettings() {
  if (!state) return;
  $("#player-name").value = state.preferences.player_name;
  $("#vsync").checked = state.preferences.vsync;
  $("#checker").checked = state.preferences.checker;
  $("#auto-update").checked = state.preferences.auto_update;
  const channel = state.preferences.update_channel ?? "stable";
  for (const radio of document.querySelectorAll("input[name=update-channel]"))
    radio.checked = radio.value === channel;
  syncStateLabels();
  $("#settings-feedback").textContent = "";
  $("#settings-feedback").classList.remove("error");
}

function updateSession() {
  if (!state) return;
  const session = state.session;
  $("#add-server").disabled = pending || state.preferences.servers.length >= 32;
  $("#launch").disabled =
    preview || pending || !state.client_available || session.running;
  $("#launch-label").textContent = session.running
    ? "Running"
    : pending
      ? "Starting…"
      : "Launch";
  $("#launch").dataset.state = session.running
    ? "running"
    : pending
      ? "starting"
      : "idle";
  $("#stop").hidden = !session.running;
  $("#stop").disabled = pending;
  if (session.running || session.failed || session.exit_code !== null)
    logAvailable = true;
  $("#view-log").hidden = preview || !logAvailable;
  $("#session-dot").className =
    `status-dot ${session.failed ? "error" : session.running ? "running" : ""}`;
  let message = "";
  if (preview) message = "Browser preview";
  else if (session.running) message = "Game running";
  else if (session.failed)
    message =
      session.exit_code !== null
        ? `Game exited with code ${session.exit_code}`
        : "Game stopped unexpectedly";
  else if (!state.client_available) message = "Game executable not found";
  else if (session.exit_code === 0) message = "Game closed";
  $("#launch-status").hidden = !message && !logAvailable;
  renderUpdate();
  $("#session-status").textContent = message;
  document.querySelectorAll(".join-server").forEach((button) => {
    button.disabled =
      preview || pending || session.running || !state.client_available;
  });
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
      return `Downloading version ${update.version}${done === null ? "…" : ` (${done}%)`}`;
    }
    case "ready":
      return `Version ${update.version} is ready. Restart to update.`;
    case "failed":
      return update.message;
    default:
      return "";
  }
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
  const pill = $("#update-pill");
  if (!update.enabled) {
    pill.hidden = true;
    return;
  }
  $("#update-version").textContent = version;
  const status = $("#update-status");
  status.textContent = updateText(update);
  status.classList.toggle("error", update.phase === "failed");
  const busy = update.phase === "checking" || update.phase === "downloading";
  $("#check-updates").disabled = busy || update.phase === "ready";
  const ready = update.phase === "ready";
  const running = state.session.running;
  $("#restart-update").hidden = !ready;
  $("#restart-update").disabled = pending || running;
  $("#restart-update").title = running ? "Close the game first." : "";
  let text = "";
  if (ready) text = "Restart to update";
  else if (update.phase === "downloading") {
    const done = percent(update);
    text = `Updating${done === null ? "…" : ` ${done}%`}`;
  } else if (update.phase === "available")
    text = `Version ${update.version} available`;
  pill.hidden = !text;
  pill.textContent = text;
  pill.dataset.tone = ready ? "ready" : "";
  pill.disabled = ready && running;
  pill.title = ready && running ? "Close the game first." : "";
  if (manualCheck && !["checking", "downloading"].includes(update.phase)) {
    manualCheck = false;
    if (update.phase === "up_to_date") notify("Mako Client is up to date.");
    else if (update.phase === "ready")
      notify(`Version ${update.version} is ready.`);
    else if (update.phase === "failed") notify(update.message);
  }
}

async function checkUpdates() {
  if (preview) return;
  manualCheck = true;
  try {
    state = await invoke("check_for_updates");
    stateVersion += 1;
    renderPreferences();
  } catch (error) {
    manualCheck = false;
    notice(errorText(error), true);
  }
}

async function installUpdate() {
  if (preview || pending) return;
  pending = true;
  renderUpdate();
  try {
    await invoke("install_update");
  } catch (error) {
    notice(errorText(error), true);
  } finally {
    pending = false;
    updateSession();
  }
}

$("#check-updates").addEventListener("click", checkUpdates);
$("#restart-update").addEventListener("click", installUpdate);
$("#update-pill").addEventListener("click", () => {
  if (state.update.phase === "ready") installUpdate();
  else page("settings");
});

function renderPreferences() {
  const preferences = state.preferences;
  $("#profile-name").textContent = preferences.player_name;
  const destination = $("#destination");
  const selected = destination.value;
  destination.replaceChildren(new Option("Main menu", "demo"));
  preferences.servers.forEach((server, index) => {
    destination.add(new Option(server.name, String(index)));
  });
  if ([...destination.options].some((option) => option.value === selected))
    destination.value = selected;
  const list = $("#server-list");
  list.replaceChildren();
  const count = preferences.servers.length;
  $("#empty-servers").hidden = count > 0;
  list.hidden = count === 0;
  $("#server-count").textContent = `${count} of 32 saved`;
  preferences.servers.forEach((server, index) => {
    const card = document.createElement("article");
    card.className = "server-card";
    card.innerHTML = `<div class="server-avatar" aria-hidden="true"></div><div class="server-details"><h2></h2><p></p></div><div class="server-tools"><button class="icon-button edit-server">${icon("edit")}</button><button class="icon-button danger remove-server">${icon("trash")}</button></div><button class="btn accent join-server">${icon("play")}<span>Join</span></button>`;
    card
      .querySelector(".join-server")
      .setAttribute("aria-label", `Join ${server.name}`);
    sceneFor(card.querySelector(".server-avatar"), index);
    card.querySelector("h2").textContent = server.name;
    card.querySelector("p").textContent = server.address;
    const edit = card.querySelector(".edit-server");
    edit.setAttribute("aria-label", `Edit ${server.name}`);
    edit.title = "Edit server";
    edit.addEventListener("click", () => openServer(index));
    const remove = card.querySelector(".remove-server");
    remove.setAttribute("aria-label", `Remove ${server.name}`);
    remove.title = "Remove server";
    remove.addEventListener("click", () => {
      deletingIndex = index;
      $("#delete-description").textContent =
        `Remove “${server.name}” from this device? You can add it again at any time.`;
      $("#delete-dialog").showModal();
    });
    card
      .querySelector(".join-server")
      .addEventListener("click", () => launch({ mode: "server", index }));
    list.append(card);
  });
  watchArt(list);
  const shortcuts = $("#quick-server-list");
  shortcuts.replaceChildren();
  if (preferences.servers.length === 0) {
    const empty = document.createElement("div");
    empty.className = "quick-server quick-empty";
    empty.innerHTML = `<span class="quick-art" aria-hidden="true"></span><div class="quick-info"><strong>No servers yet</strong><small>Save one to join it in one click</small></div><button class="link accent">Add <span data-icon="arrow">${icon("arrow")}</span></button>`;
    sceneFor(empty.querySelector(".quick-art"), 3);
    empty.querySelector("button").addEventListener("click", () => {
      page("servers");
      openServer();
    });
    shortcuts.append(empty);
  }
  preferences.servers.slice(0, 3).forEach((server, index) => {
    const shortcut = document.createElement("div");
    shortcut.className = "quick-server";
    shortcut.innerHTML = `<span class="quick-art" aria-hidden="true"></span><div class="quick-info"><strong></strong><small></small></div><button class="link accent quick-join join-server">Join <span data-icon="arrow">${icon("arrow")}</span></button>`;
    sceneFor(shortcut.querySelector(".quick-art"), index);
    shortcut.querySelector("strong").textContent = server.name;
    shortcut.querySelector("small").textContent = server.address;
    const join = shortcut.querySelector("button");
    join.setAttribute("aria-label", `Join ${server.name}`);
    join.addEventListener("click", () => launch({ mode: "server", index }));
    shortcuts.append(shortcut);
  });
  watchArt(shortcuts);
  updateSession();
}

function openServer(index = null) {
  if (pending || !state) return;
  editingIndex = index;
  const server = index !== null ? state.preferences.servers[index] : null;
  $("#server-dialog-title").textContent = server
    ? "Edit server"
    : "Add a server";
  $("#server-name").value = server?.name ?? "";
  $("#server-address").value = server?.address ?? "";
  $("#server-error").textContent = "";
  $("#server-dialog").showModal();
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

async function launch(target) {
  if (preview || pending || state.session.running) return;
  pending = true;
  updateSession();
  try {
    state = await invoke("launch_client", { target });
    stateVersion += 1;
    notice(null);
  } catch (error) {
    notice(String(error), true);
  } finally {
    pending = false;
    updateSession();
  }
}

function errorText(error) {
  return error instanceof Error ? error.message : String(error);
}

async function readLog() {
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
$("#launch").addEventListener("click", () => {
  const value = $("#destination").value;
  launch(
    value === "demo"
      ? { mode: "demo" }
      : { mode: "server", index: Number(value) },
  );
});
$("#stop").addEventListener("click", async () => {
  if (pending) return;
  pending = true;
  updateSession();
  try {
    state = await invoke("stop_client");
    stateVersion += 1;
  } catch (error) {
    notice(errorText(error), true);
  } finally {
    pending = false;
    updateSession();
  }
});
$("#add-server").addEventListener("click", () => openServer());
$("#add-first-server").addEventListener("click", () => openServer());
$("#close-server-dialog").addEventListener("click", () =>
  $("#server-dialog").close(),
);
$("#cancel-server").addEventListener("click", () =>
  $("#server-dialog").close(),
);
$("#cancel-delete").addEventListener("click", () =>
  $("#delete-dialog").close(),
);
$("#whats-new").addEventListener("click", () => $("#build-dialog").showModal());
$("#close-build").addEventListener("click", () => $("#build-dialog").close());
$("#build-done").addEventListener("click", () => $("#build-dialog").close());

$("#server-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (pending) return;
  const preferences = structuredClone(state.preferences);
  const server = {
    name: $("#server-name").value.trim(),
    address: $("#server-address").value.trim(),
  };
  if (editingIndex === null) preferences.servers.push(server);
  else preferences.servers[editingIndex] = server;
  pending = true;
  $("#save-server").disabled = true;
  try {
    await save(preferences);
    $("#server-dialog").close();
    notify(editingIndex === null ? "Server added." : "Server updated.");
  } catch (error) {
    $("#server-error").textContent = errorText(error);
  } finally {
    pending = false;
    $("#save-server").disabled = false;
    updateSession();
  }
});

$("#confirm-delete").addEventListener("click", async () => {
  if (pending || deletingIndex === null) return;
  const preferences = structuredClone(state.preferences);
  preferences.servers.splice(deletingIndex, 1);
  const selected = $("#destination").value;
  pending = true;
  $("#confirm-delete").disabled = true;
  try {
    await save(preferences);
    if (selected !== "demo") {
      const index = Number(selected);
      $("#destination").value =
        index === deletingIndex
          ? "demo"
          : String(index > deletingIndex ? index - 1 : index);
    }
    $("#delete-dialog").close();
    notify("Server removed.");
  } catch (error) {
    $("#delete-dialog").close();
    notice(errorText(error), true);
  } finally {
    pending = false;
    $("#confirm-delete").disabled = false;
    updateSession();
  }
});

$("#settings-form").addEventListener("submit", async (event) => {
  event.preventDefault();
  if (pending) return;
  const preferences = {
    ...structuredClone(state.preferences),
    player_name: $("#player-name").value.trim(),
    vsync: $("#vsync").checked,
    checker: $("#checker").checked,
    auto_update: $("#auto-update").checked,
    update_channel:
      document.querySelector("input[name=update-channel]:checked")?.value ??
      "stable",
  };
  pending = true;
  $("#save-settings").disabled = true;
  try {
    await save(preferences);
    $("#settings-feedback").textContent = preview
      ? "Preview only — settings reset when reloaded."
      : "Saved.";
    $("#settings-feedback").classList.remove("error");
  } catch (error) {
    $("#settings-feedback").textContent = errorText(error);
    $("#settings-feedback").classList.add("error");
  } finally {
    pending = false;
    $("#save-settings").disabled = false;
    updateSession();
  }
});

async function refresh() {
  if (preview || pending) return;
  const version = stateVersion;
  try {
    const fresh = await invoke("get_state");
    if (pending || version !== stateVersion) return;
    state.session = fresh.session;
    state.client_available = fresh.client_available;
    state.update = fresh.update;
    if (pollFailed) {
      pollFailed = false;
      notice(state.warning, Boolean(state.warning));
    }
    updateSession();
  } catch (error) {
    pollFailed = true;
    notice(errorText(error), true);
    $("#launch").disabled = true;
  }
}

try {
  state = preview
    ? {
        preferences: structuredClone(defaults),
        client_available: false,
        session: { running: false, exit_code: null, failed: false },
        warning: null,
        update: {
          enabled: false,
          can_install: false,
          current_version: "0.1.0",
          phase: "idle",
        },
      }
    : await invoke("get_state");
  if (state.warning) notice(state.warning, true);
  renderPreferences();
  fillSettings();
  renderUpdate();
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
  $("#session-dot").className = "status-dot error";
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
document.addEventListener("change", (event) => {
  if (event.target.matches?.(".setting-control input[type=checkbox]"))
    syncStateLabels();
});
