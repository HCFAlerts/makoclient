import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { activeSection, lastResultText, useSegmented } from "../settings-ui.js";

const NAMES = { vulkan: "Vulkan", gl: "OpenGL" };

test("segmented control is used for 2 to 4 choices", () => {
  assert.equal(useSegmented(1), false);
  assert.equal(useSegmented(2), true);
  assert.equal(useSegmented(4), true);
  assert.equal(useSegmented(5), false);
});

test("the active section is the last one above the line", () => {
  const sections = [
    { id: "a", top: 0 },
    { id: "b", top: 300 },
    { id: "c", top: 900 },
  ];
  assert.equal(activeSection(sections, 240), "a");
  assert.equal(activeSection(sections, 300), "b");
  assert.equal(activeSection(sections, 1000), "c");
  assert.equal(activeSection([{ id: "a", top: 50 }], 0), "a");
  assert.equal(activeSection([], 240), null);
});

test("last Optimize result shows the API and the best FPS", () => {
  const progress = {
    state: "finished",
    choice: { api: "vulkan" },
    runs: [
      { api: "vulkan", outcome: "ok", fps: 1100.2 },
      { api: "vulkan", outcome: "ok", fps: 1240.4 },
      { api: "gl", outcome: "ok", fps: 900 },
    ],
  };
  assert.equal(lastResultText(progress, NAMES), "Vulkan · 1,240 FPS");
  assert.equal(lastResultText({ state: "idle" }, NAMES), "");
  assert.equal(lastResultText({ state: "finished", choice: null }, NAMES), "");
  assert.equal(
    lastResultText({ state: "finished", choice: { api: "gl" }, runs: [] }, NAMES),
    "OpenGL",
  );
});

test("every settings menu link points at a section", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  const links = [...html.matchAll(/data-section="(settings-[a-z]+)"/g)].map(
    (match) => match[1],
  );
  assert.ok(links.length >= 5);
  for (const id of links) assert.ok(html.includes(`id="${id}"`), id);
});

test("every setting row has a name and an info tip with text", () => {
  const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
  for (const id of [
    "start-server",
    "keep-open",
    "instance-vsync",
    "open-quick-setup",
    "graphics-api",
    "crash-reports",
    "daily-count",
    "analytics",
  ])
    assert.ok(html.includes(`id="${id}"`), id);
  for (const match of html.matchAll(/class="info-tip"[^>]*data-info="([^"]*)"/g))
    assert.ok(match[1].length > 10);
});
