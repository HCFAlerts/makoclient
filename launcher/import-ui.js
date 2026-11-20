export const CLIENT_ICONS = {
  lunar: "moon",
  feather: "quill",
  dawn: "sunrise",
  badlion: "shield",
  vanilla: "cube",
};

export const IMPORT_PATH = "Mods → Settings → Import";

export function plural(count, word) {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}

export function changedIds(plan) {
  return plan.groups
    .flatMap((group) => group.items)
    .filter((item) => item.selected && !item.unchanged)
    .map((item) => item.id);
}

export function offerText(label) {
  return `Coming from ${label}? Import your settings and play like you always do, with better FPS.`;
}

export function importedMessage(label, count) {
  return `Imported ${plural(count, "setting")} from ${label}`;
}

export function importErrorMessage(text) {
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

export function offerSources(sources, plans) {
  return sources.filter((source) => {
    if (!source.supported) return false;
    const plan = plans.get(source.source);
    return !plan || changedIds(plan).length > 0;
  });
}
