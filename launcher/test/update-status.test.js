import assert from "node:assert/strict";
import test from "node:test";

import {
  ACTION_COMMANDS,
  UP_TO_DATE_MS,
  percentOf,
  statusView,
  trackUpToDate,
} from "../update-status.js";

const base = { enabled: true, can_install: true, current_version: "0.1.4" };
const at = (phase, extra = {}) => ({ ...base, phase, ...extra });

test("nothing shows when updates are off or before the first check", () => {
  assert.equal(statusView({ ...base, enabled: false, phase: "checking" }).kind, "hidden");
  assert.equal(statusView(at("idle")).kind, "hidden");
  assert.equal(statusView(undefined).kind, "hidden");
});

test("a check says so, then shows the current version for a few seconds", () => {
  assert.equal(statusView(at("checking")).text, "Checking for updates…");
  const since = trackUpToDate(null, "up_to_date", 1000);
  assert.equal(since, 1000);
  assert.equal(trackUpToDate(since, "up_to_date", 2000), 1000);
  const early = statusView(at("up_to_date"), { upToDateSince: since, now: 1000 + UP_TO_DATE_MS - 1 });
  assert.equal(early.text, "Up to date (0.1.4)");
  const late = statusView(at("up_to_date"), { upToDateSince: since, now: 1000 + UP_TO_DATE_MS });
  assert.equal(late.kind, "hidden");
  assert.equal(trackUpToDate(since, "checking", 3000), null);
});

test("download shows the real percent and a progress value", () => {
  const view = statusView(at("downloading", { version: "0.1.5", downloaded: 45, total: 100 }));
  assert.equal(view.text, "Downloading 0.1.5… 45%");
  assert.equal(view.progress, 45);
  assert.equal(view.action, null);
});

test("download without a size is indeterminate and a full one is verifying", () => {
  const unknown = statusView(at("downloading", { version: "0.1.5", downloaded: 10, total: null }));
  assert.equal(unknown.text, "Downloading 0.1.5…");
  assert.equal(unknown.progress, null);
  const full = statusView(at("downloading", { version: "0.1.5", downloaded: 100, total: 100 }));
  assert.equal(full.text, "Verifying 0.1.5…");
  assert.equal(percentOf({ downloaded: 500, total: 100 }), 100);
  assert.equal(percentOf({ downloaded: 5, total: 0 }), null);
});

test("with automatic updates off an available update waits for Install", () => {
  const view = statusView(at("available", { version: "0.1.5" }), { auto: false });
  assert.equal(view.text, "Update 0.1.5 available");
  assert.equal(view.action.id, "install");
  assert.equal(ACTION_COMMANDS[view.action.id], "check_for_updates");
});

test("an install that cannot update itself has no button", () => {
  const view = statusView(at("available", { version: "0.1.5", can_install: false }));
  assert.equal(view.action, null);
  assert.match(view.text, /0\.1\.5/);
});

test("a ready update never installs under a running game", () => {
  const auto = statusView(at("ready", { version: "0.1.5" }), { auto: true, running: true });
  assert.equal(auto.text, "Update ready after you close the game");
  assert.equal(auto.action, null);
  const manual = statusView(at("ready", { version: "0.1.5" }), { auto: false, running: true });
  assert.equal(manual.text, "Update ready after you close the game");
  assert.equal(manual.action.disabled, true);
});

test("a ready update restarts by itself or by button", () => {
  const auto = statusView(at("ready", { version: "0.1.5" }), { auto: true });
  assert.equal(auto.text, "Restarting to update to 0.1.5…");
  assert.equal(auto.action, null);
  const manual = statusView(at("ready", { version: "0.1.5" }), { auto: false });
  assert.equal(manual.action.label, "Restart to update");
  assert.equal(manual.action.disabled, false);
  assert.equal(ACTION_COMMANDS[manual.action.id], "install_update");
});

test("installing, failure and offline have their own text", () => {
  assert.equal(statusView(at("installing", { version: "0.1.5" })).text, "Installing 0.1.5…");
  const failed = statusView(at("failed", { message: "Could not reach the update server." }));
  assert.equal(failed.text, "Update failed");
  assert.equal(failed.title, "Could not reach the update server.");
  assert.equal(failed.action.id, "retry");
  assert.equal(ACTION_COMMANDS[failed.action.id], "check_for_updates");
  const offline = statusView(at("offline"));
  assert.equal(offline.text, "Can't check for updates");
  assert.equal(offline.kind, "offline");
  assert.equal(offline.action, null);
});
