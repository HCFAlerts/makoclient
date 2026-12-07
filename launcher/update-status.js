export const UP_TO_DATE_MS = 5000;

export function percentOf(update) {
  return update.total
    ? Math.min(100, Math.floor((update.downloaded / update.total) * 100))
    : null;
}

export function trackUpToDate(since, phase, now) {
  if (phase !== "up_to_date") return null;
  return since ?? now;
}

export function statusView(update, context = {}) {
  const { auto = true, running = false, upToDateSince = null, now = 0 } = context;
  const hidden = { kind: "hidden", text: "", title: "", progress: null, action: null };
  if (!update?.enabled) return hidden;
  const version = update.version;
  switch (update.phase) {
    case "checking":
      return { ...hidden, kind: "checking", text: "Checking for updates…" };
    case "up_to_date": {
      if (upToDateSince !== null && now - upToDateSince >= UP_TO_DATE_MS)
        return hidden;
      return {
        ...hidden,
        kind: "up_to_date",
        text: `Up to date (${update.current_version})`,
      };
    }
    case "available":
      if (!update.can_install)
        return {
          ...hidden,
          kind: "available",
          text: `Version ${version} is available`,
          title: "This install cannot update itself. Download the new version.",
        };
      return {
        ...hidden,
        kind: "available",
        text: `Update ${version} available`,
        action: { id: "install", label: "Install", disabled: false, title: "" },
      };
    case "downloading": {
      const done = percentOf(update);
      if (done === 100)
        return { ...hidden, kind: "downloading", text: `Verifying ${version}…`, progress: 100 };
      return {
        ...hidden,
        kind: "downloading",
        text:
          done === null
            ? `Downloading ${version}…`
            : `Downloading ${version}… ${done}%`,
        progress: done,
      };
    }
    case "ready": {
      if (running)
        return {
          ...hidden,
          kind: "ready",
          text: "Update ready after you close the game",
          title: `Update ${version} is downloaded. It installs when the game is closed.`,
          action: auto
            ? null
            : {
                id: "restart",
                label: "Restart to update",
                disabled: true,
                title: "Close the game first.",
              },
        };
      if (auto)
        return { ...hidden, kind: "ready", text: `Restarting to update to ${version}…` };
      return {
        ...hidden,
        kind: "ready",
        text: `Update ${version} ready`,
        action: { id: "restart", label: "Restart to update", disabled: false, title: "" },
      };
    }
    case "installing":
      return { ...hidden, kind: "installing", text: `Installing ${version}…` };
    case "failed":
      return {
        ...hidden,
        kind: "failed",
        text: "Update failed",
        title: update.message ?? "",
        action: { id: "retry", label: "Retry", disabled: false, title: "" },
      };
    case "offline":
      return {
        ...hidden,
        kind: "offline",
        text: "Can't check for updates",
        title: "No connection to the update server.",
      };
    default:
      return hidden;
  }
}

export const ACTION_COMMANDS = {
  install: "check_for_updates",
  retry: "check_for_updates",
  restart: "install_update",
};
