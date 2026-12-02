import assert from "node:assert/strict";
import test from "node:test";

import {
  allMods,
  categoriesOf,
  countText,
  filterMods,
  sortMods,
  stateOf,
  stateText,
  tagsOf,
  uniqueLabels,
} from "../mods-ui.js";

const hud = { id: "a", name: "Zeta HUD", author: "Bob", categories: ["hud"], version: "1.0.0", installed: "1.0.0" };
const util = { id: "b", name: "alpha util", author: "", categories: ["utility"], version: "1.0.0", installed: null };
const old = { id: "c", name: "Middle", author: "Ann", categories: ["hud", "utility"], version: "2.0.0", installed: "1.0.0" };
const own = { id: "d", name: "Own", author: "", categories: [], version: "0.1.0", installed: "0.1.0", local: true };

test("catalog and own mods become one list without duplicates", () => {
  const result = { catalog: [hud, util], installed: [{ ...hud }, own] };
  assert.deepEqual(
    allMods(result).map((mod) => mod.id),
    ["a", "b", "d"],
  );
});

test("categories are unique and sorted", () => {
  assert.deepEqual(categoriesOf([hud, util, old, own]), ["hud", "utility"]);
});

test("state filter", () => {
  const list = [hud, util, old, own];
  const ids = (options) => filterMods(list, options).map((mod) => mod.id);
  assert.equal(stateOf(old), "updates");
  assert.deepEqual(ids({ state: "installed" }), ["a", "c", "d"]);
  assert.deepEqual(ids({ state: "not-installed" }), ["b"]);
  assert.deepEqual(ids({ state: "updates" }), ["c"]);
  assert.deepEqual(ids({}), ["a", "b", "c", "d"]);
});

test("category and search filters combine", () => {
  const list = [hud, util, old];
  assert.deepEqual(filterMods(list, { category: "hud" }).map((mod) => mod.id), ["a", "c"]);
  assert.deepEqual(filterMods(list, { category: "hud", query: "middle" }).map((mod) => mod.id), ["c"]);
  assert.deepEqual(filterMods(list, { category: "none" }), []);
});

test("sorting", () => {
  const list = [hud, util, old];
  const ids = (sort) => sortMods(list, sort).map((mod) => mod.id);
  assert.deepEqual(ids("catalog"), ["a", "b", "c"]);
  assert.deepEqual(ids("name"), ["b", "c", "a"]);
  assert.deepEqual(ids("name-desc"), ["a", "c", "b"]);
  assert.deepEqual(ids("author"), ["c", "a", "b"]);
  assert.deepEqual(ids("installed"), ["a", "c", "b"]);
  assert.deepEqual(list.map((mod) => mod.id), ["a", "b", "c"]);
});

test("each tag shows once, ignoring case, keeping the capitalised form", () => {
  assert.deepEqual(uniqueLabels(["hud", "HUD", "Utility", "utility"]), ["HUD", "Utility"]);
  const travel = { categories: ["hud"], permissions: ["hud", "player_state"] };
  assert.deepEqual(
    tagsOf(travel).map((tag) => tag.label),
    ["HUD", "Position"],
  );
  assert.equal(tagsOf(travel)[0].title, "Draws on screen");
  assert.deepEqual(categoriesOf([{ categories: ["hud"] }, { categories: ["HUD", "Utility"] }]), ["HUD", "Utility"]);
  assert.equal(filterMods([{ name: "x", categories: ["hud"] }], { category: "HUD" }).length, 1);
});

test("state and count text", () => {
  assert.equal(stateText(hud), "Installed 1.0.0");
  assert.equal(stateText(old), "Installed 1.0.0, update to 2.0.0");
  assert.equal(stateText(util), "Version 1.0.0");
  assert.equal(stateText(own), "Your mod 0.1.0");
  assert.equal(countText(0, 0), "");
  assert.equal(countText(1, 1), "1 mod");
  assert.equal(countText(2, 5), "2 of 5 mods");
});
