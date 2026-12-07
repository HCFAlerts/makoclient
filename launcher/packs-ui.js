// The Packs page: resource packs for 1.8.9 from Modrinth. The launcher's Rust side does every request; these are
// the pure helpers the page uses to show the answers.

export const PAGE_SIZE = 20;

export const SORTS = {
  relevance: "Best match",
  downloads: "Most downloads",
  follows: "Most follows",
  newest: "Newest",
  updated: "Recently updated",
};

// 1234 -> "1.2K", 3400000 -> "3.4M".
export function shortCount(n) {
  const value = Number(n) || 0;
  const trim = (x) => x.toFixed(1).replace(/\.0$/, "");
  if (value >= 1e9) return `${trim(value / 1e9)}B`;
  if (value >= 1e6) return `${trim(value / 1e6)}M`;
  if (value >= 1e3) return `${trim(value / 1e3)}K`;
  return String(Math.round(value));
}

export function downloadsText(n) {
  const value = Number(n) || 0;
  return `${shortCount(value)} ${value === 1 ? "download" : "downloads"}`;
}

// The license line every card shows. The Rust side already turned the SPDX id into words.
export function licenseText(pack) {
  const name = (pack.license ?? "").trim() || (pack.license_id ?? "").trim();
  return `License: ${name || "Custom license"}`;
}

// What a card's button does: "remove" for packs the launcher installed, otherwise "install".
export function actionFor(pack) {
  return pack.installed ? "remove" : "install";
}

export function actionLabel(action) {
  return action === "remove" ? "Remove" : "Install";
}

// Installed packs as cards, for the "Installed" view (works offline).
export function installedCards(page) {
  return (page.installed ?? []).map((pack) => ({
    id: pack.id,
    title: pack.title || pack.file,
    author: "",
    description: pack.file,
    downloads: null,
    license: pack.license ?? "",
    license_id: pack.license_id ?? "",
    icon_url: null,
    installed: pack.file,
    version: pack.version,
  }));
}

// Search results with any installed state the page knows about.
export function cardsFor(page, show = "all") {
  if (show === "installed") return installedCards(page);
  return page.packs ?? [];
}

export function pageInfo({ total = 0, offset = 0, limit = PAGE_SIZE } = {}) {
  const pages = Math.max(1, Math.ceil(total / limit));
  const current = Math.min(pages, Math.floor(offset / limit) + 1);
  return {
    current,
    pages,
    hasPrev: offset > 0,
    hasNext: offset + limit < total,
    prevOffset: Math.max(0, offset - limit),
    nextOffset: offset + limit,
  };
}

export function pageText(page) {
  if (!page.total) return "";
  const { current, pages } = pageInfo(page);
  return pages > 1 ? `Page ${current} of ${pages}` : "";
}

export function countText(page, show = "all") {
  if (show === "installed") {
    const n = page.installed?.length ?? 0;
    return n ? `${n} installed` : "";
  }
  if (!page.total) return "";
  const noun = page.total === 1 ? "pack" : "packs";
  return `${page.total.toLocaleString("en-US")} ${noun} for 1.8.9`;
}

export function emptyNote(page, show = "all", query = "") {
  if (show === "installed") {
    return page.installed?.length ? null : "No packs installed from here yet.";
  }
  if (page.reach === "unavailable") return "Modrinth is offline. Packs you installed still work.";
  if (!page.packs?.length) return query.trim() ? "No matches." : "No packs found.";
  return null;
}

export function installedText(pack) {
  return pack.installed ? `Installed as ${pack.installed}` : "";
}
