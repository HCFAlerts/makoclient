import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import {
  changedIds,
  importErrorMessage,
  importedMessage,
  offerSources,
  offerText,
  plural,
} from "../import-ui.js";

const plan = (...items) => ({
  groups: [{ group: "video", items }, { group: "hud", items: [] }],
});
const item = (id, unchanged = false, selected = true) => ({
  id,
  unchanged,
  selected,
});
const source = (name, supported = true) => ({
  source: name,
  label: name,
  supported,
});

test("changedIds keeps only selected items that change", () => {
  const result = changedIds(
    plan(item("a"), item("b", true), item("c", false, false), item("d")),
  );
  assert.deepEqual(result, ["a", "d"]);
});

test("offerSources hides unsupported clients and clients with no changes", () => {
  const plans = new Map([
    ["lunar", plan(item("a"))],
    ["feather", plan(item("a", true))],
  ]);
  const sources = [
    source("lunar"),
    source("feather"),
    source("badlion", false),
    source("dawn"),
  ];
  assert.deepEqual(
    offerSources(sources, plans).map((entry) => entry.source),
    ["lunar", "dawn"],
  );
});

test("offer and result lines match the product text", () => {
  assert.equal(
    offerText("Lunar Client"),
    "Coming from Lunar Client? Import your settings and play like you always do, with better FPS.",
  );
  assert.equal(importedMessage("Lunar Client", 26), "Imported 26 settings from Lunar Client");
  assert.equal(importedMessage("Feather", 1), "Imported 1 setting from Feather");
  assert.equal(plural(0, "setting"), "0 settings");
});

test("import errors are plain sentences", () => {
  assert.equal(importErrorMessage("Mako Client is running. Close it first."), "Close the game first.");
  assert.equal(importErrorMessage("sign in first, please"), "Sign in first.");
  assert.equal(importErrorMessage("disk full"), "Disk full.");
});

test("launcher markup has only the one-click import controls", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  for (const id of ["import-sources", "import-empty", "import-status", "import-hint-open", "import-hint-dismiss"])
    assert.ok(html.includes(`id="${id}"`), id);
  for (const id of ["import-preview", "import-groups", "import-unchanged", "import-backups", "import-apply", "import-undo-dialog", "import-hint-choose"])
    assert.ok(!html.includes(`id="${id}"`), id);
  assert.ok(html.includes("Mods → Settings → Import"));
});

test("style.css braces are balanced", () => {
  const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");
  let depth = 0;
  for (const char of css.replace(/\/\*[\s\S]*?\*\//g, "")) {
    if (char === "{") depth += 1;
    if (char === "}") depth -= 1;
    assert.ok(depth >= 0, "closing brace without an opening brace");
  }
  assert.equal(depth, 0);
});
