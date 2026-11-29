// The Mods page lists only third-party mods: the Peakstone catalog and mods the player adds from disk. Built-in mods
// live in the game (Right Shift).

// A short tag for each permission, and the plain sentence shown when the player points at it.
export const PERMISSION_NAMES = {
  hud: ["HUD", "Draws on screen"],
  input: ["Keys", "Reads your keys"],
  player_state: ["Position", "Reads your position"],
  config: ["Settings", "Saves its settings"],
};

export function permissionNames(permissions = []) {
  return permissions.map((p) => PERMISSION_NAMES[p] ?? [p, p]);
}

export function matches(mod, query) {
  const words = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return true;
  const text = [mod.name, mod.summary, mod.author, mod.id, ...(mod.categories ?? [])]
    .join(" ")
    .toLowerCase();
  return words.every((word) => text.includes(word));
}

// What the card's button does: "install", "update", "remove" or "none" (no version for this game version).
export function actionFor(mod) {
  if (mod.local) return "remove";
  if (!mod.installed) return mod.version ? "install" : "none";
  if (mod.version && mod.version !== mod.installed) return "update";
  return "remove";
}

export function actionLabel(action, gameVersion) {
  return {
    install: "Install",
    update: "Update",
    remove: "Remove",
    none: `Not for ${gameVersion}`,
  }[action];
}

export function catalogNote(result, shown) {
  if (result.reach === "unavailable") return "Peakstone is offline. Your own mods still work.";
  if (!result.catalog.length) return "No mods yet.";
  if (!shown) return "No matches.";
  return null;
}

export function isPackageName(name) {
  return /\.mpk$/i.test(name);
}
