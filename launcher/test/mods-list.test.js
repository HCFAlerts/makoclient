import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

const file = (path) => readFileSync(new URL(path, import.meta.url), "utf8");
const CATEGORIES = { PvpHud: "PvP HUD", Visual: "Visual", Performance: "Performance" };

test("the Mods page lists every built-in mod", () => {
  const catalog = [
    ...file("../../crates/mako-mods/src/catalog.rs").matchAll(
      /name: ("[^"]+"),\s+description: ("[^"]+"),\s+category: Category::(\w+)/g,
    ),
  ].map(([, name, description, category]) => [
    JSON.parse(name),
    CATEGORIES[category],
    JSON.parse(description),
  ]);
  const list = file("../app.js").match(/const MODS = \[[^]*?\n\];/)[0];
  const shown = [...list.matchAll(/^ {2}(\[.*\]),$/gm)].map(([, row]) => JSON.parse(row));
  assert.ok(catalog.length > 0);
  assert.deepEqual(shown, catalog);
});
