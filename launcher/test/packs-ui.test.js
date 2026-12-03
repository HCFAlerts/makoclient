import assert from "node:assert/strict";
import test from "node:test";

import {
  actionFor,
  actionLabel,
  cardsFor,
  countText,
  downloadsText,
  emptyNote,
  installedText,
  licenseText,
  pageInfo,
  pageText,
  shortCount,
} from "../packs-ui.js";

const hit = { id: "a", title: "Cool", license: "MIT", license_id: "MIT", downloads: 1234, installed: null };
const page = {
  reach: "fresh",
  packs: [hit, { ...hit, id: "b", installed: "Other.zip" }],
  total: 45,
  offset: 20,
  limit: 20,
  installed: [{ id: "b", title: "Other", file: "Other.zip", version: "2.0", license: "MIT", license_id: "MIT" }],
};

test("download counts are short and plain", () => {
  assert.equal(shortCount(999), "999");
  assert.equal(shortCount(1234), "1.2K");
  assert.equal(shortCount(1000), "1K");
  assert.equal(shortCount(3_400_000), "3.4M");
  assert.equal(downloadsText(1), "1 download");
  assert.equal(downloadsText(1234), "1.2K downloads");
  assert.equal(downloadsText(undefined), "0 downloads");
});

test("every card names its license", () => {
  assert.equal(licenseText(hit), "License: MIT");
  assert.equal(licenseText({ license: "All rights reserved" }), "License: All rights reserved");
  assert.equal(licenseText({ license: "", license_id: "EUPL-1.2" }), "License: EUPL-1.2");
  assert.equal(licenseText({}), "License: Custom license");
});

test("the button follows what the launcher installed", () => {
  assert.equal(actionFor(hit), "install");
  assert.equal(actionFor(page.packs[1]), "remove");
  assert.equal(actionLabel("install"), "Install");
  assert.equal(actionLabel("remove"), "Remove");
  assert.equal(installedText(page.packs[1]), "Installed as Other.zip");
  assert.equal(installedText(hit), "");
});

test("paging works out pages and offsets", () => {
  assert.deepEqual(pageInfo(page), {
    current: 2,
    pages: 3,
    hasPrev: true,
    hasNext: true,
    prevOffset: 0,
    nextOffset: 40,
  });
  assert.equal(pageInfo({ total: 45, offset: 40, limit: 20 }).hasNext, false);
  assert.equal(pageInfo({ total: 0, offset: 0, limit: 20 }).pages, 1);
  assert.equal(pageText(page), "Page 2 of 3");
  assert.equal(pageText({ total: 5, offset: 0, limit: 20 }), "");
});

test("installed view lists packs from the launcher's record", () => {
  const cards = cardsFor(page, "installed");
  assert.equal(cards.length, 1);
  assert.equal(cards[0].title, "Other");
  assert.equal(actionFor(cards[0]), "remove");
  assert.equal(licenseText(cards[0]), "License: MIT");
  assert.equal(cardsFor(page).length, 2);
});

test("counts and notes read plainly", () => {
  assert.equal(countText(page), "45 packs for 1.8.9");
  assert.equal(countText({ total: 1 }), "1 pack for 1.8.9");
  assert.equal(countText(page, "installed"), "1 installed");
  assert.equal(emptyNote(page), null);
  assert.equal(emptyNote({ reach: "unavailable", packs: [] }), "Modrinth is offline. Packs you installed still work.");
  assert.equal(emptyNote({ reach: "fresh", packs: [] }, "all", "zzz"), "No matches.");
  assert.equal(emptyNote({ reach: "fresh", packs: [] }), "No packs found.");
  assert.equal(emptyNote({ installed: [] }, "installed"), "No packs installed from here yet.");
});
