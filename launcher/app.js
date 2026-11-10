import { decorate, icon } from "./icons.js";

const $ = (selector) => document.querySelector(selector);
const invoke = window.__TAURI__?.core?.invoke;
const preview = !invoke;
let state;
let pending = false;
let editingIndex = null;
let deletingIndex = null;
let toastTimer;
let lastSession;
let logAvailable = false;

const defaults = {
  player_name: "MakoDev",
  vsync: true,
  checker: false,
  servers: [{ name: "Local test server", address: "localhost:25570" }],
};

decorate();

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
  document.querySelectorAll("[data-page]").forEach((button) => {
    const active = button.dataset.page === name;
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  });
  if (name === "settings") fillSettings();
  window.scrollTo(0, 0);
}

function fillSettings() {
  if (!state) return;
  $("#player-name").value = state.preferences.player_name;
  $("#vsync").checked = state.preferences.vsync;
  $("#checker").checked = state.preferences.checker;
  $("#settings-feedback").textContent =
    "Changes apply the next time you launch.";
  $("#settings-feedback").classList.remove("error");
}

function updateSession() {
  if (!state) return;
  const session = state.session;
  $("#add-server").disabled = pending || state.preferences.servers.length >= 32;
  $("#launch").disabled =
    preview || pending || !state.client_available || session.running;
  $("#launch-label").textContent = session.running
    ? "Client is running"
    : pending
      ? "Starting…"
      : "Launch client";
  $("#stop").hidden = !session.running;
  $("#stop").disabled = pending;
  if (session.running || session.failed || session.exit_code !== null)
    logAvailable = true;
  $("#view-log").hidden = preview || !logAvailable;
  $("#session-dot").className =
    `status-dot ${session.failed ? "error" : session.running ? "running" : preview || !state.client_available ? "waiting" : ""}`;
  let message = "Ready to launch · Minecraft 1.8.9";
  if (preview) message = "Browser preview · Launch from the desktop app";
  else if (session.running) message = "Client is running · Have a good session";
  else if (session.failed)
    message = `Client exited${session.exit_code !== null ? ` with code ${session.exit_code}` : " unexpectedly"}. Open the client log for details.`;
  else if (!state.client_available)
    message = "Client not found · Build mako-client beside the launcher";
  else if (session.exit_code === 0)
    message = "Session ended · Ready for another?";
  $("#session-status").textContent = message;
  document.querySelectorAll(".join-server").forEach((button) => {
    button.disabled =
      preview || pending || session.running || !state.client_available;
  });
  if (lastSession?.running && !session.running)
    notify(
      session.failed
        ? "The client exited unexpectedly."
        : "Your session has ended.",
    );
  lastSession = { ...session };
}

function renderPreferences() {
  const preferences = state.preferences;
  $("#profile-name").textContent = preferences.player_name;
  $("#welcome-name").textContent = `, ${preferences.player_name}`;
  $("#avatar").textContent = preferences.player_name.slice(0, 2).toUpperCase();
  const destination = $("#destination");
  const selected = destination.value;
  destination.replaceChildren(new Option("Explore demo world", "demo"));
  preferences.servers.forEach((server, index) => {
    destination.add(new Option(server.name, String(index)));
  });
  if ([...destination.options].some((option) => option.value === selected))
    destination.value = selected;
  const list = $("#server-list");
  list.replaceChildren();
  $("#server-count").textContent = preferences.servers.length;
  $("#empty-servers").hidden = preferences.servers.length > 0;
  $("#add-server").disabled = preferences.servers.length >= 32 || pending;
  preferences.servers.forEach((server, index) => {
    const card = document.createElement("article");
    card.className = "server-card";
    card.innerHTML = `<div class="server-avatar">${icon("server")}</div><div class="server-details"><h2></h2><p></p></div><span class="server-tag">1.8.9 · Offline mode</span><button class="icon-button edit-server">${icon("edit")}</button><button class="icon-button remove-server">${icon("trash")}</button><button class="primary join-server">${icon("play")}<span>Join server</span></button>`;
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
  const shortcuts = $("#quick-server-list");
  shortcuts.replaceChildren();
  if (preferences.servers.length === 0) {
    const empty = document.createElement("p");
    empty.className = "quick-empty";
    empty.textContent = "Add a test server to keep it one click away.";
    shortcuts.append(empty);
  }
  preferences.servers.slice(0, 3).forEach((server, index) => {
    const shortcut = document.createElement("div");
    shortcut.className = "quick-server";
    shortcut.innerHTML = `<span>${icon("server")}</span><div class="quick-info"><strong></strong><small></small></div><button class="secondary quick-join join-server">Join ${icon("arrow")}</button>`;
    shortcut.querySelector("strong").textContent = server.name;
    shortcut.querySelector("small").textContent = server.address;
    const join = shortcut.querySelector("button");
    join.setAttribute("aria-label", `Join ${server.name}`);
    join.addEventListener("click", () => launch({ mode: "server", index }));
    shortcuts.append(shortcut);
  });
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
    notice(null);
    notify("Client launched. Enjoy your session.");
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
document.querySelectorAll(".brand, .sidebar-brand").forEach((link) => {
  link.addEventListener("click", (event) => {
    event.preventDefault();
    page("play");
  });
});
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
    $("#add-server").disabled = state.preferences.servers.length >= 32;
    updateSession();
  }
});

$("#confirm-delete").addEventListener("click", async () => {
  if (pending || deletingIndex === null) return;
  const preferences = structuredClone(state.preferences);
  preferences.servers.splice(deletingIndex, 1);
  pending = true;
  $("#confirm-delete").disabled = true;
  try {
    await save(preferences);
    $("#delete-dialog").close();
    notify("Server removed.");
  } catch (error) {
    $("#delete-dialog").close();
    notice(errorText(error), true);
  } finally {
    pending = false;
    $("#confirm-delete").disabled = false;
    $("#add-server").disabled = state.preferences.servers.length >= 32;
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
  };
  pending = true;
  $("#save-settings").disabled = true;
  try {
    await save(preferences);
    $("#settings-feedback").textContent = preview
      ? "Preview only — settings reset when reloaded."
      : "Saved. Changes apply the next time you launch.";
    $("#settings-feedback").classList.remove("error");
    notify(preview ? "Preview settings updated." : "Settings saved.");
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
  try {
    const fresh = await invoke("get_state");
    state.session = fresh.session;
    state.client_available = fresh.client_available;
    updateSession();
  } catch (error) {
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
      }
    : await invoke("get_state");
  if (preview)
    notice(
      "Browser preview — launch sessions from the desktop app. Preview settings reset on reload.",
    );
  else if (state.warning) notice(state.warning, true);
  renderPreferences();
  fillSettings();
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
