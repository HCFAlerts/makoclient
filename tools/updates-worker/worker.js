const CATALOG = "cosmetics/catalog.json";
const FILE = /^cosmetics\/files\/[0-9a-f]{64}\.(png|json)$/;

export default {
  async fetch(request, env) {
    const url = new URL(request.url);
    const key = url.pathname.slice(1);
    if (!key.startsWith("cosmetics/")) {
      return env.ASSETS.fetch(request);
    }
    if (request.method !== "GET" && request.method !== "HEAD") {
      return new Response("Method not allowed", { status: 405, headers: { Allow: "GET, HEAD" } });
    }
    if (key !== CATALOG && !FILE.test(key)) {
      return new Response("Not found", { status: 404 });
    }
    const object = await env.COSMETICS.get(key);
    if (!object) {
      return new Response("Not found", { status: 404 });
    }
    const headers = new Headers({
      "Content-Type": key.endsWith(".png") ? "image/png" : "application/json",
      "Cache-Control": key === CATALOG ? "no-cache" : "public, max-age=31536000, immutable",
      "X-Content-Type-Options": "nosniff",
      ETag: object.httpEtag,
    });
    if (request.headers.get("If-None-Match") === object.httpEtag) {
      return new Response(null, { status: 304, headers });
    }
    return new Response(request.method === "HEAD" ? null : object.body, { headers });
  },
};
