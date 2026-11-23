import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

const file = (path) => readFileSync(new URL(`../web/${path}`, import.meta.url), "utf8");
const context = { module: { exports: {} } };
vm.runInNewContext(file("showcase.js"), context);
const { MODS, messages } = context.module.exports;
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

function locked(list) {
  let wildcard = false;
  const disabled = new Set();
  const allowed = new Set();
  for (const { v, type, mods = [] } of list) {
    assert.equal(v, 1);
    const ids = mods.map((mod) => mod.id ?? mod);
    if (type === "reset") {
      wildcard = false;
      disabled.clear();
      allowed.clear();
    } else if (type === "disable") {
      for (const id of ids) {
        wildcard ||= id === "*";
        disabled.add(id);
        allowed.delete(id);
      }
    } else {
      assert.equal(type, "allow");
      ids.forEach((id) => { disabled.delete(id); allowed.add(id); });
    }
  }
  return (id) => !allowed.has(id) && (wildcard || disabled.has(id));
}

test("the server view messages leave the shown mods locked", () => {
  const plain = (...args) => JSON.parse(JSON.stringify(messages(...args)));
  const none = locked(plain([], false));
  assert.ok(!none("zoom"));
  const some = locked([...plain(["zoom", "fps"], false), ...plain(["fps"], false)]);
  assert.ok(some("fps") && !some("zoom"));
  const all = locked(plain([], true, ["zoom"]));
  assert.ok(all("fps") && all("waypoints") && !all("zoom"));
});

test("the demo loads nothing from other hosts", () => {
  assert.doesNotMatch(file("showcase.js"), /https?:\/\//);
  assert.match(file("index.html"), /href="server-control.html">For servers/);
});
