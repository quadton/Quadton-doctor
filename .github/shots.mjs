// Screenshots for the README, taken from the mock UI in a headless browser.
//
// Run by .github/workflows/shots.yml. The mock answers every command with fixed
// sample data, so the pictures show the real interface without a Windows session.

import { spawn } from "node:child_process";
import { mkdirSync } from "node:fs";
import { chromium } from "playwright";

const PORT = 3001;
const BASE = `http://127.0.0.1:${PORT}/?mock=1`;
const OUT = "shots";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function waitForServer() {
  for (let attempt = 0; attempt < 120; attempt += 1) {
    try {
      const answer = await fetch(`http://127.0.0.1:${PORT}/`);
      if (answer.ok) {
        return;
      }
    } catch {
      // Not up yet.
    }
    await sleep(500);
  }
  throw new Error("The dev server did not start.");
}

async function openTab(page, name) {
  await page.getByRole("button", { name, exact: true }).click();
  await sleep(600);
}

async function shoot(page, name) {
  await page.screenshot({ path: `${OUT}/${name}.png` });
  console.log(`wrote ${OUT}/${name}.png`);
}

async function main() {
  mkdirSync(OUT, { recursive: true });
  const server = spawn(
    "npx",
    ["vite", "--port", String(PORT), "--strictPort", "--host", "127.0.0.1"],
    { stdio: "inherit" },
  );

  try {
    await waitForServer();
    const browser = await chromium.launch();

    // Light theme.
    const light = await browser.newContext({
      viewport: { width: 1280, height: 900 },
      colorScheme: "light",
      deviceScaleFactor: 1,
    });
    const page = await light.newPage();
    await page.goto(BASE, { waitUntil: "networkidle" });
    await page.waitForSelector(".summary-strip");
    await sleep(1200);
    await shoot(page, "overview-light");

    await openTab(page, "Processes");
    await page.waitForSelector(".body-row");
    await shoot(page, "processes");

    await page.locator(".body-row").first().click();
    await page.waitForSelector(".drawer");
    await sleep(800);
    await shoot(page, "details");

    await openTab(page, "Accounts");
    await page.waitForSelector(".history-table tbody tr");
    await shoot(page, "accounts");

    await openTab(page, "Services");
    await page.waitForSelector(".services-table tbody tr");
    await shoot(page, "services");

    await openTab(page, "Startup");
    await page.waitForSelector(".startup-table tbody tr");
    await shoot(page, "startup");

    await light.close();

    // Dark theme.
    const dark = await browser.newContext({
      viewport: { width: 1280, height: 900 },
      colorScheme: "dark",
      deviceScaleFactor: 1,
    });
    const darkPage = await dark.newPage();
    await darkPage.goto(BASE, { waitUntil: "networkidle" });
    await darkPage.waitForSelector(".summary-strip");
    await sleep(1200);
    await shoot(darkPage, "overview-dark");
    await dark.close();

    await browser.close();
  } finally {
    server.kill("SIGTERM");
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
