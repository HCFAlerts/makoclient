export const SEGMENT_MAX = 4;

export function useSegmented(count) {
  return count >= 2 && count <= SEGMENT_MAX;
}

export function activeSection(sections, height) {
  let best = null;
  let most = -1;
  for (const section of sections) {
    const seen = Math.min(section.bottom, height) - Math.max(section.top, 0);
    if (seen > most) {
      most = seen;
      best = section.id;
    }
  }
  return best;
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
