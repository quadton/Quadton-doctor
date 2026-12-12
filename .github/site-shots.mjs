// Screenshots of the built website, taken in a headless browser.
//
// Run by .github/workflows/site-shots.yml. It serves website/dist — the built
// output, never the sources — and writes the pictures to website/shots, with the
// same names the pages use in their <img> tags.
//
// The theme is set the way the site expects it: the inline script in each page
// reads localStorage "qd-theme", and when that is empty it follows the system
// preference. This script writes the stored choice in the browser before the
// page loads, so the dark pictures really are dark. It also writes the flag for
// the cookie note, so the note covers no part of the page.

import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { chromium } from "playwright";

const PORT = 4178;
const BASE = `http://127.0.0.1:${PORT}`;
const OUT = "website/shots";

// Page file, then the name used for the picture of the light theme, then whether
// the page also gets a dark picture.
const PAGES = [
  ["index.html", "landing", true],
  ["downloads.html", "downloads", true],
  ["features.html", "features", false],
  ["privacy.html", "privacy", true],
  ["terms.html", "terms", false],
];

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitForServer() {
  for (let attempt = 0; attempt < 120; attempt += 1) {
    try {
      const answer = await fetch(`${BASE}/`);
      if (answer.ok) {
        return;
      }
    } catch {
      // Not up yet.
    }
    await sleep(500);
  }
  throw new Error("The site server did not start.");
}

// Lazy images below the fold are not loaded until they are near the screen.
// Scroll the whole page once so every picture is in the shot.
async function loadEveryImage(page) {
  const height = await page.evaluate(() => {
    document.querySelectorAll("img[loading='lazy']").forEach((image) => {
      image.loading = "eager";
    });
    return document.body.scrollHeight;
  });
  for (let y = 0; y < height; y += 600) {
    await page.evaluate((top) => window.scrollTo(0, top), y);
    await sleep(120);
  }
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.waitForFunction(() =>
    Array.from(document.images).every((image) => image.complete && image.naturalWidth > 0),
  );
  await sleep(300);
}

async function main() {
  mkdirSync(OUT, { recursive: true });

  const server = spawn(process.execPath, ["serve.mjs"], {
    cwd: "website",
    env: { ...process.env, PORT: String(PORT) },
    stdio: "inherit",
  });

  const failures = [];

  try {
    await waitForServer();
    const browser = await chromium.launch();

    for (const theme of ["light", "dark"]) {
      const context = await browser.newContext({
        viewport: { width: 1280, height: 900 },
        colorScheme: theme,
        deviceScaleFactor: 1,
        reducedMotion: "reduce",
      });
      await context.addInitScript((chosen) => {
        try {
          localStorage.setItem("qd-theme", chosen);
          localStorage.setItem("qd-cookie-ok", "1");
        } catch {
          /* Storage off: the page then follows the system preference. */
        }
      }, theme);

      const page = await context.newPage();
      page.on("response", (response) => {
        if (response.status() >= 400) {
          failures.push(`${response.status()} ${response.url()}`);
        }
      });
      page.on("pageerror", (error) => failures.push(`${error.message} on ${page.url()}`));

      for (const [file, name, hasDark] of PAGES) {
        if (theme === "dark" && !hasDark) {
          continue;
        }
        await page.goto(`${BASE}/${file}`, { waitUntil: "networkidle" });
        await loadEveryImage(page);

        const applied = await page.evaluate(() => document.documentElement.dataset.theme);
        if (applied !== theme) {
          throw new Error(`${file} shows the ${applied} theme, not ${theme}.`);
        }

        const path = join(OUT, `${name}-${theme}.png`);
        await page.screenshot({ path, fullPage: true });
        console.log(`wrote ${path}`);
      }

      await context.close();
    }

    await browser.close();
  } finally {
    server.kill("SIGTERM");
  }

  if (failures.length > 0) {
    throw new Error(`The pages logged problems:\n${failures.join("\n")}`);
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
