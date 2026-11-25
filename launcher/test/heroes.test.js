import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import test from "node:test";

import { DEFAULT_HERO, HEROES, heroById } from "../heroes.js";

const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");

test("every hero image is our own art with a style rule", () => {
  const ids = HEROES.map((hero) => hero.id);
  assert.equal(new Set(ids).size, ids.length);
  assert.ok(ids.includes(DEFAULT_HERO));
  for (const hero of HEROES) {
    assert.ok(existsSync(new URL(`../assets/${hero.art}.png`, import.meta.url)), hero.art);
    assert.ok(css.includes(`[data-art="${hero.art}"]`), hero.art);
    assert.match(hero.focus, /^\d+,\d+$/);
  }
});

test("an unknown hero falls back to the default", () => {
  assert.equal(heroById("missing").id, DEFAULT_HERO);
  assert.equal(heroById("storm").id, "storm");
});
