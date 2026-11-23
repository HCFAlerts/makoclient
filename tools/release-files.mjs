import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    version: { type: "string" },
    target: { type: "string" },
    out: { type: "string" },
    file: { type: "string", multiple: true },
    "max-bytes": { type: "string", default: String(25 * 1024 * 1024) },
    "nsis-main": { type: "string" },
  },
});

for (const key of ["version", "target", "out", "file"]) {
  if (!values[key] || values[key].length === 0) throw new Error(`--${key} is required`);
}
const maxBytes = Number(values["max-bytes"]);
const safePart = /^[^\\:*?"<>|\u0000-\u001f]+$/;
const unbundled = Buffer.from("__TAURI_BUNDLE_TYPE_VAR_UNK");
const nsisBundle = Buffer.from("__TAURI_BUNDLE_TYPE_VAR_NSS");

function markNsis(path, data) {
  const at = data.indexOf(unbundled);
  if (at < 0) throw new Error(`${path} has no Tauri bundle type marker to patch.`);
  const marked = Buffer.from(data);
  nsisBundle.copy(marked, at);
  return marked;
}

mkdirSync(values.out, { recursive: true });
const seen = new Set();
const files = values.file.map((spec) => {
  const split = spec.indexOf("=");
  if (split <= 0) throw new Error(`--file must be <install path>=<source file>: ${spec}`);
  const path = spec.slice(0, split);
  const source = spec.slice(split + 1);
  const parts = path.split("/");
  if (parts.some((part) => !part || part === "." || part === ".." || !safePart.test(part))) {
    throw new Error(`Unsafe install path: ${path}`);
  }
  if (seen.has(path.toLowerCase())) throw new Error(`Duplicate install path: ${path}`);
  seen.add(path.toLowerCase());
  const raw = readFileSync(source);
  const data = path === values["nsis-main"] ? markNsis(path, raw) : raw;
  const size = data.length;
  if (size > maxBytes) throw new Error(`${path} is larger than ${maxBytes} bytes.`);
  const sha256 = createHash("sha256").update(data).digest("hex");
  const name = `file-${sha256}`;
  writeFileSync(join(values.out, name), data);
  return { path, size, sha256, url: name };
});
if (values["nsis-main"] && !seen.has(values["nsis-main"].toLowerCase())) {
  throw new Error(`--nsis-main ${values["nsis-main"]} is not one of the --file paths`);
}

const listPath = join(values.out, `files-${values.target}.json`);
const list = { format: 1, version: values.version, target: values.target, files };
writeFileSync(listPath, `${JSON.stringify(list, null, 2)}\n`);
console.log(listPath);
