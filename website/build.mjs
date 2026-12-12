// Build the static site into website/dist.
//
// Plain files in, plain files out: no framework, no bundler. Every HTML page
// goes through one token pass, so the version, the file names, the sizes and
// the hashes come from release.json and nowhere else.

import { readFile, writeFile, mkdir, rm, copyFile, readdir, stat } from "node:fs/promises";
import { join, dirname, extname, relative } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const srcDir = join(here, "src");
const outDir = join(here, "dist");
const repoDir = join(here, "..");

const release = JSON.parse(await readFile(join(here, "release.json"), "utf8"));

/** Every value a page may use, as {{TOKEN}}. */
function buildTokens(data) {
  const mib = 1024 * 1024;
  const tokens = {
    VERSION: data.version,
    TAG: data.tag,
    UPDATED: data.updated,
    RELEASE_PAGE: data.releasePage,
    RELEASES_PAGE: data.releasesPage,
    REPO: data.repo,
    DOWNLOAD_BASE: data.downloadBase,
  };
  data.files.forEach((file, index) => {
    const key = `F${index + 1}`;
    tokens[`${key}_TITLE`] = file.title;
    tokens[`${key}_NAME`] = file.name;
    tokens[`${key}_URL`] = data.downloadBase + file.name;
    tokens[`${key}_MB`] = (file.bytes / mib).toFixed(1);
    tokens[`${key}_BYTES`] = file.bytes.toLocaleString("en-US");
    tokens[`${key}_SHA`] = file.sha256;
    tokens[`${key}_NOTE`] = file.note;
  });
  return tokens;
}

const tokens = buildTokens(release);

function render(text, name) {
  const filled = text.replace(/\{\{([A-Z0-9_]+)\}\}/g, (whole, key) => {
    if (!Object.hasOwn(tokens, key)) {
      throw new Error(`${name}: unknown token ${whole}`);
    }
    return tokens[key];
  });
  if (filled.includes("{{")) {
    throw new Error(`${name}: a token was left empty`);
  }
  return filled;
}

async function walk(dir) {
  const entries = await readdir(dir, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const path = join(dir, entry.name);
    files.push(...(entry.isDirectory() ? await walk(path) : [path]));
  }
  return files;
}

async function copyInto(from, to) {
  await mkdir(dirname(to), { recursive: true });
  await copyFile(from, to);
}

await rm(outDir, { recursive: true, force: true });
await mkdir(outDir, { recursive: true });

const written = [];
for (const file of await walk(srcDir)) {
  const target = join(outDir, relative(srcDir, file));
  if (extname(file) === ".html") {
    const html = render(await readFile(file, "utf8"), relative(srcDir, file));
    await mkdir(dirname(target), { recursive: true });
    await writeFile(target, html);
  } else {
    await copyInto(file, target);
  }
  written.push(relative(outDir, target));
}

// The product images come from the app repo, unchanged.
const images = [
  ["assets/banner.png", "assets/banner.png"],
  ["assets/icon-1024.png", "assets/icon-1024.png"],
  ["assets/icon.svg", "assets/icon.svg"],
];
for (const [from, to] of images) {
  await copyInto(join(repoDir, from), join(outDir, to));
  written.push(to);
}

const shotDir = join(repoDir, "shots");
for (const name of (await readdir(shotDir)).filter((file) => file.endsWith(".png"))) {
  await copyInto(join(shotDir, name), join(outDir, "shots", name));
  written.push(`shots/${name}`);
}

// A last look: every link to a local page must exist in the output.
for (const file of written.filter((name) => name.endsWith(".html"))) {
  const html = await readFile(join(outDir, file), "utf8");
  const hrefs = [...html.matchAll(/href="([^"#:]+\.html)"/g)].map((match) => match[1]);
  for (const href of hrefs) {
    await stat(join(outDir, href)).catch(() => {
      throw new Error(`${file} links to ${href}, which the build did not write`);
    });
  }
}

const total = (
  await Promise.all(written.map(async (name) => (await stat(join(outDir, name))).size))
).reduce((sum, size) => sum + size, 0);

console.log(`Built ${written.length} files into website/dist (${(total / 1024).toFixed(0)} KB).`);
