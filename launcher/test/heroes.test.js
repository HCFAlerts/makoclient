import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import { applyHero, DEFAULT_HERO, HEROES, heroById } from "../heroes.js";

const css = readFileSync(new URL("../style.css", import.meta.url), "utf8");

test("every hero is a CSS-only style with a rule", () => {
  const ids = HEROES.map((hero) => hero.id);
  assert.deepEqual(ids, ["glow", "grid", "plain"]);
  assert.equal(DEFAULT_HERO, "glow");
  for (const id of ids) {
    assert.ok(css.includes(`[data-hero="${id}"] .banner-art::before`), id);
  }
});

test("an unknown hero falls back to the default", () => {
  assert.equal(heroById("missing").id, DEFAULT_HERO);
  assert.equal(heroById("breach").id, DEFAULT_HERO);
  assert.equal(heroById("grid").id, "grid");
});

test("applyHero sets only the hero id", () => {
  const element = { dataset: {} };
  applyHero(element, heroById("plain"));
  assert.deepEqual(element.dataset, { hero: "plain" });
});
