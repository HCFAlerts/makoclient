import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    version: { type: "string" },
    endpoint: { type: "string" },
    out: { type: "string" },
    artifact: { type: "string" },
    platform: { type: "string", multiple: true },
    files: { type: "string" },
    notes: { type: "string", default: "" },
  },
});

for (const key of ["version", "endpoint", "out", "artifact", "platform"]) {
  if (!values[key] || values[key].length === 0) throw new Error(`--${key} is required`);
}

const endpoint = new URL(values.endpoint);
if (endpoint.protocol !== "https:") throw new Error("The update endpoint must use https.");
const directory = endpoint.pathname.slice(0, endpoint.pathname.lastIndexOf("/"));
const base = `${endpoint.origin}${directory}`.replace(/\/+$/, "");

const signaturePath = `${values.artifact}.sig`;
if (!existsSync(values.artifact) || !existsSync(signaturePath)) {
  throw new Error(`Missing ${basename(values.artifact)} or its .sig file.`);
}
const signature = readFileSync(signaturePath, "utf8").trim();
const url = `${base}/${values.version}/${basename(values.artifact)}`;

let files;
if (values.files) {
  const filesSignature = `${values.files}.sig`;
  if (!existsSync(values.files) || !existsSync(filesSignature)) {
    throw new Error(`Missing ${basename(values.files)} or its .sig file.`);
  }
  files = {
    signature: readFileSync(filesSignature, "utf8").trim(),
    url: `${base}/${values.version}/${basename(values.files)}`,
  };
}

const manifestPath = join(values.out, "latest.json");
let manifest = {};
if (existsSync(manifestPath)) {
  manifest = JSON.parse(readFileSync(manifestPath, "utf8"));
  if (manifest.version !== values.version) manifest = {};
}
manifest.version = values.version;
manifest.notes = values.notes || manifest.notes || "";
manifest.pub_date = new Date().toISOString().replace(/\.\d{3}Z$/, "Z");
manifest.platforms ??= {};
for (const platform of values.platform) {
  manifest.platforms[platform] = files ? { signature, url, files } : { signature, url };
}
mkdirSync(values.out, { recursive: true });
writeFileSync(manifestPath, `${JSON.stringify(manifest, null, 2)}\n`);
console.error(
  `latest.json lists ${Object.keys(manifest.platforms).sort().join(", ")} for version ${values.version}`,
);
