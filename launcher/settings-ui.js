export const SEGMENT_MAX = 4;

export function useSegmented(count) {
  return count >= 2 && count <= SEGMENT_MAX;
}

export function activeSection(sections, offset = 0) {
  let current = sections[0] ?? null;
  for (const section of sections) {
    if (section.top <= offset) current = section;
  }
  return current ? current.id : null;
}

export function lastResultText(progress, apiNames) {
  if (progress?.state !== "finished" || !progress.choice) return "";
  const api = progress.choice.api;
  const name = apiNames[api] ?? api;
  const fps = (progress.runs ?? [])
    .filter((run) => run.api === api && run.outcome === "ok")
    .reduce((best, run) => Math.max(best, run.fps), 0);
  return fps > 0
    ? `${name} · ${Math.round(fps).toLocaleString("en-US")} FPS`
    : name;
}
