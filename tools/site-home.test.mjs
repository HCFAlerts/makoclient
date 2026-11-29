import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const file = (path) => readFileSync(new URL(`../web/${path}`, import.meta.url), "utf8");
const rows = [...file("server-control.html").matchAll(/<tr><td><code>([a-z0-9_]+)<\/code><\/td>/g)];

test("the page names the real number of mods", () => {
  const mods = rows.map(([, id]) => id).filter((id) => !["reconnect", "cosmetics"].includes(id));
  const named = [...file("index.html").matchAll(/(\d+) (?:built-in )?mods/g)].map(([, count]) => Number(count));
  assert.ok(named.length >= 2);
  assert.ok(named.every((count) => count === mods.length), `${named} should be ${mods.length}`);
});

test("the page links the server feature list", () => {
  assert.match(file("index.html"), /href="server-control.html">For servers/);
});

test("the page loads scripts and images only from this site", () => {
  const page = file("index.html");
  for (const [, url] of page.matchAll(/<(?:script|img|source)[^>]+(?:src|srcset)="([^"]+)"/g)) {
    assert.doesNotMatch(url, /^(https?:)?\/\//, url);
  }
});
