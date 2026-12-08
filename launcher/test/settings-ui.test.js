import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";
import { lastResultText, resolveSection, useSegmented } from "../settings-ui.js";

const NAMES = { vulkan: "Vulkan", gl: "OpenGL" };

test("segmented control is used for 2 to 4 choices", () => {
  assert.equal(useSegmented(1), false);
  assert.equal(useSegmented(2), true);
  assert.equal(useSegmented(4), true);
  assert.equal(useSegmented(5), false);
});

test("a wanted section is shown when it is available", () => {
  const ids = ["a", "b", "c"];
  assert.equal(resolveSection(ids, "b"), "b");
  assert.equal(resolveSection(ids, "c"), "c");
});

test("a missing section falls back to the first one", () => {
  assert.equal(resolveSection(["a", "b"], "x"), "a");
  assert.equal(resolveSection(["a", "b"], undefined), "a");
  assert.equal(resolveSection([], "a"), null);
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
