export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    if (url.hostname === "www.makoclient.com") {
      url.hostname = "makoclient.com";
      return Response.redirect(url.toString(), 301);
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
