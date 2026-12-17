#!/usr/bin/env bash
set -euo pipefail

version="${1:-}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Usage: set-version.sh <x.y.z>" >&2
  exit 1
fi

pnpm version "$version" --no-git-tag-version --allow-same-version

node - "$version" <<'NODE'
const fs = require("node:fs");
const version = process.argv[2];

// Windows runners may check files out with CRLF line endings, so normalize
// every read to LF before splitting and write files back with LF.
const readText = (path) => fs.readFileSync(path, "utf8").replace(/\r\n/g, "\n");

const cargoPath = "src-tauri/Cargo.toml";
const cargo = readText(cargoPath).split("\n");
let inPackage = false;
let cargoChanged = false;
for (let i = 0; i < cargo.length; i += 1) {
  const line = cargo[i];
  if (line.trim() === "[package]") {
    inPackage = true;
    continue;
  }
  if (inPackage && line.trim().startsWith("[")) {
    break;
  }
  if (inPackage && /^version\s*=\s*"[^"]+"/.test(line)) {
    cargo[i] = `version = "${version}"`;
    cargoChanged = true;
    break;
  }
}
if (!cargoChanged) {
  throw new Error("Could not find [package] version in src-tauri/Cargo.toml");
}
fs.writeFileSync(cargoPath, cargo.join("\n"));

const lockPath = "src-tauri/Cargo.lock";
const lock = readText(lockPath);
const blocks = lock.split("\n[[package]]\n");
let lockChanged = false;
for (let i = 1; i < blocks.length; i += 1) {
  if (/^name\s*=\s*"rack"\r?\n/.test(blocks[i])) {
    blocks[i] = blocks[i].replace(/^version\s*=\s*"[^"]+"/m, `version = "${version}"`);
    lockChanged = true;
    break;
  }
}
if (!lockChanged) {
  throw new Error('Could not find name = "rack" package block in src-tauri/Cargo.lock');
}
fs.writeFileSync(lockPath, blocks.join("\n[[package]]\n"));
NODE
