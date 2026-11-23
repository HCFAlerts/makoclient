import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

const script = new URL("./release-files.mjs", import.meta.url).pathname;

function run(dir, extra) {
  const launcher = join(dir, "mako-launcher.exe");
  const client = join(dir, "mako-client.exe");
  writeFileSync(launcher, "MZ head __TAURI_BUNDLE_TYPE_VAR_UNK tail");
  writeFileSync(client, "client bytes");
  const out = join(dir, "out");
  execFileSync(process.execPath, [script, "--version", "0.4.0", "--target", "windows-x86_64",
    "--out", out, "--file", `mako-launcher.exe=${launcher}`, "--file", `mako-client.exe=${client}`,
    ...extra], { stdio: "pipe" });
  return { out, list: JSON.parse(readFileSync(join(out, "files-windows-x86_64.json"), "utf8")) };
}

test("the NSIS launcher is listed with the bundle marker the installer writes", () => {
  const { out, list } = run(mkdtempSync(join(tmpdir(), "mako-files-")), ["--nsis-main", "mako-launcher.exe"]);
  const launcher = list.files.find((file) => file.path === "mako-launcher.exe");
  const bytes = readFileSync(join(out, launcher.url));
  assert.equal(bytes.toString(), "MZ head __TAURI_BUNDLE_TYPE_VAR_NSS tail");
  assert.equal(launcher.size, bytes.length);
  assert.equal(launcher.sha256, createHash("sha256").update(bytes).digest("hex"));
  const client = list.files.find((file) => file.path === "mako-client.exe");
  assert.equal(readFileSync(join(out, client.url)).toString(), "client bytes");
});

test("a launcher without the marker is refused", () => {
  const dir = mkdtempSync(join(tmpdir(), "mako-files-"));
  assert.throws(() => run(dir, ["--nsis-main", "mako-client.exe"]));
  assert.throws(() => run(dir, ["--nsis-main", "other.exe"]));
});
