import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const file = (path) => readFileSync(new URL(`../web/${path}`, import.meta.url), "utf8");
const context = { module: { exports: {} } };
vm.runInNewContext(file("showcase.js"), context);
const { MODS, message } = context.module.exports;
const rows = [...file("server-control.html").matchAll(/<tr><td><code>([a-z0-9_]+)<\/code><\/td><td>([^<]+)<\/td><td>([^<]+)<\/td>/g)];

test("demo mods match the public feature list", () => {
  const features = new Map(rows.map(([, id, name, description]) => [id, { name, description }]));
  for (const mod of MODS) {
    assert.deepEqual(features.get(mod.id), { name: mod.name, description: mod.description });
  }
});

test("the page names the real number of mods", () => {
  const mods = rows.map(([, id]) => id).filter((id) => !["reconnect", "cosmetics"].includes(id));
  const named = [...file("index.html").matchAll(/(\d+) (?:built-in )?mods/g)].map(([, count]) => Number(count));
  assert.ok(named.length >= 2);
  assert.ok(named.every((count) => count === mods.length), `${named} should be ${mods.length}`);
});

test("the server view shows valid control messages", () => {
  const plain = (value) => JSON.parse(JSON.stringify(value));
  assert.deepEqual(plain(message([], false)), { v: 1, type: "reset" });
  assert.deepEqual(plain(message(["zoom"], false)).mods.map((mod) => mod.id), ["zoom"]);
  assert.deepEqual(plain(message(["zoom"], true)).mods.map((mod) => mod.id), ["*"]);
});

test("the demo loads nothing from other hosts", () => {
  assert.doesNotMatch(file("showcase.js"), /https?:\/\//);
  assert.match(file("index.html"), /href="server-control.html">For servers/);
});
