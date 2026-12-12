#!/usr/bin/env bash
# Collect the installers, work out their sizes and SHA-256 values, and fill in
# the release notes. The version comes from src-tauri/tauri.conf.json only.
set -euo pipefail

VERSION=${VERSION:-$(node -p "require('./src-tauri/tauri.conf.json').version")}
NOTES=.github/release-notes.md

rm -rf release
mkdir -p release
cp src-tauri/target/release/bundle/nsis/*.exe release/
cp src-tauri/target/release/bundle/msi/*.msi release/
cp "Quadton.Doctor_${VERSION}_x64_portable.zip" release/

# Names, sizes and hashes, in the order the notes list them.
files=""
: > checksums.txt
for path in release/*; do
  name=$(basename "$path")
  bytes=$(wc -c < "$path" | tr -d ' ')
  hash=$(sha256sum "$path" | cut -d' ' -f1)
  echo "$hash  $name" >> checksums.txt
  files="${files}| \`${name}\` | ${bytes} bytes | \`${hash}\` |"$'\n'
done

cat checksums.txt

# Fill the notes template. Three placeholders, one pass, so a value that
# contains a placeholder cannot be filled twice.
node - "$VERSION" "$NOTES" "$files" <<'NODE'
const fs = require("fs");
const [version, template, files] = process.argv.slice(2);
const checksums = fs.readFileSync("checksums.txt", "utf8").trim();
const text = fs
  .readFileSync(template, "utf8")
  .replaceAll("__VERSION__", version)
  .replaceAll("__CHECKSUMS__", "```\n" + checksums + "\n```")
  .replaceAll("__FILES__", files.trimEnd());
fs.writeFileSync("release-notes.md", text);
NODE

cat release-notes.md
