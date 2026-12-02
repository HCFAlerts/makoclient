export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.hostname === "www.makoclient.com") {
      url.hostname = "makoclient.com";
      return Response.redirect(url.toString(), 301);
    }
    if (url.pathname === "/beta" || url.pathname === "/beta.html") {
      return Response.redirect("https://makoclient.com/#download", 301);
    }
    if (url.pathname === "/download/windows") {
      return windowsInstaller();
    }
    if (url.pathname === "/download/linux") {
      return releaseFile(/-linux-x86_64\.AppImage$/);
    }
    if (url.pathname === "/download/linux-arm64") {
      return releaseFile(/-linux-aarch64\.AppImage$/);
    }
    if (url.pathname === "/download/windows-arm64") {
      return releaseFile(/-windows-arm64-setup\.exe$/);
    }
    if (/^\/google[0-9a-f]+\.html$/.test(url.pathname)) {
      url.pathname = url.pathname.slice(0, -".html".length);
      return env.ASSETS.fetch(new Request(url, request));
    }
    const response = await env.ASSETS.fetch(request);
    if (!url.pathname.endsWith(".mp4")) {
      return response;
    }
    const range = request.headers.get("Range");
    if (response.status !== 200 || request.method !== "GET" || !range) {
      return withAcceptRanges(response);
    }
    const body = await response.arrayBuffer();
    const size = body.byteLength;
    const bounds = parseRange(range, size);
    const headers = new Headers(response.headers);
    headers.set("Accept-Ranges", "bytes");
    if (!bounds) {
      headers.set("Content-Range", `bytes */${size}`);
      headers.delete("Content-Length");
      return new Response(null, { status: 416, headers });
    }
    const [start, end] = bounds;
    headers.set("Content-Range", `bytes ${start}-${end}/${size}`);
    headers.set("Content-Length", String(end - start + 1));
    return new Response(body.slice(start, end + 1), { status: 206, headers });
  },
};

const LATEST = "https://updates.makoclient.com/stable/latest.json";
const UPDATES = "https://updates.makoclient.com/";

async function windowsInstaller() {
  try {
    const response = await fetch(LATEST, { cf: { cacheTtl: 300 } });
    if (response.ok) {
      const latest = await response.json();
      const platform = latest?.platforms?.["windows-x86_64-nsis"] ?? latest?.platforms?.["windows-x86_64"];
      const target = typeof platform?.url === "string" ? platform.url : "";
      if (target.startsWith(UPDATES) && target.endsWith(".exe")) {
        return new Response(null, { status: 302, headers: { Location: target, "Cache-Control": "no-store" } });
      }
    }
  } catch {}
  return Response.redirect("https://makoclient.com/download", 302);
}

const RELEASES = "https://api.github.com/repos/makoclient/makoclient/releases?per_page=20";
const RELEASE_FILES = "https://github.com/makoclient/makoclient/releases/download/";

// The newest GitHub release file whose name matches `pattern` (releases come newest first).
async function releaseFile(pattern) {
  try {
    const response = await fetch(RELEASES, {
      headers: { "User-Agent": "mako-site", Accept: "application/vnd.github+json" },
      cf: { cacheTtl: 300 },
    });
    if (response.ok) {
      const releases = await response.json();
      for (const release of Array.isArray(releases) ? releases : []) {
        const asset = (release?.assets ?? []).find((a) => pattern.test(a?.name ?? ""));
        const target = typeof asset?.browser_download_url === "string" ? asset.browser_download_url : "";
        if (target.startsWith(RELEASE_FILES)) {
          return new Response(null, { status: 302, headers: { Location: target, "Cache-Control": "no-store" } });
        }
      }
    }
  } catch {}
  return Response.redirect("https://makoclient.com/download", 302);
}

function withAcceptRanges(response) {
  const headers = new Headers(response.headers);
  headers.set("Accept-Ranges", "bytes");
  return new Response(response.body, { status: response.status, statusText: response.statusText, headers });
}

function parseRange(header, size) {
  const match = /^bytes=(\d*)-(\d*)$/.exec(header.trim());
  if (!match || size === 0 || (match[1] === "" && match[2] === "")) return null;
  if (match[1] === "") {
    const length = Math.min(Number(match[2]), size);
    return length > 0 ? [size - length, size - 1] : null;
  }
  const start = Number(match[1]);
  const end = match[2] === "" ? size - 1 : Math.min(Number(match[2]), size - 1);
  return start <= end && start < size ? [start, end] : null;
}
