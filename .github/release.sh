#!/usr/bin/env bash
set -euo pipefail

mkdir -p release
cp src-tauri/target/release/bundle/nsis/*.exe release/
cp src-tauri/target/release/bundle/msi/*.msi release/
cp "Quadton.Doctor_${VERSION}_x64_portable.zip" release/

# The checksums are published in the notes and nowhere else in the app.
( cd release && sha256sum * > ../checksums.txt )
cat checksums.txt

# Put the hashes into the release notes before the release is created.
node -e 'const fs=require("fs");const notes=fs.readFileSync(".github/release-notes-0.3.0.md","utf8");const sums=fs.readFileSync("checksums.txt","utf8").trim();fs.writeFileSync("release-notes.md",notes.replace("__CHECKSUMS__",sums));'
cat release-notes.md
