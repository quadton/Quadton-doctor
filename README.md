<p align="center"><img src="assets/banner.png" alt="q quadton" width="320"></p>

# Quadton Doctor

A calm system doctor for Windows. It shows what the PC is doing, explains in plain
English what is wrong, and offers safe one-click fixes. It is a friendlier Task
Manager for people who do not know what a PID is.

**Everything runs on your PC. Quadton Doctor never connects to the internet.** No
telemetry, no analytics, no AI service, no update check.

## What is new in 0.2.0

- The real Quadton look: the yellow q icon, the wordmark, and Light and Dark themes
  that follow Windows by default. The light theme uses a soft grey page with white
  cards and a sky-blue accent. The dark theme uses banana yellow (#FBD020).
- Sparklines for the last 60 seconds of CPU, memory, disk and network. They live in
  memory only: no files, no database.
- Top mover: the process whose memory grew most in the last minute, with the number.
- Self cost: what Quadton Doctor itself uses, read from its own process.
- A tray icon with Open, Pause monitoring and Quit. Closing the window hides it to the
  tray; the tray menu is the only way to quit.
- Refresh rate of 0.5, 1, 2 or 5 seconds, plus a pause button in the header.
- Process filters: only apps, hide Windows processes, and one app group. Remembered.
- Right-click a process to copy a clean summary. Ctrl+F focuses the search; Escape
  closes any dialog or panel.
- A settings panel with a mute switch per tip type, and an in-app diagnostics page
  with the same report as `--diagnostics` and a copy button.

Settings live in one file, `%APPDATA%\QuadtonDoctor\settings.json`. No registry
writes, no autostart entry, nothing outside that folder.

## Features

**Overview**
- CPU use for the whole PC and for each core
- Memory used and installed, including virtual memory
- Disk free space per drive and live disk read/write speed
- Network download and upload speed
- Uptime and startup-app count
- All values refresh about once a second. Missing values show "not available" instead
  of guessing.

**Processes**
- Live table of every process: name, PID, CPU, memory, disk read/write, and the app it
  belongs to
- One-click sort by CPU, memory, disk or name; search by name or PID
- Optional grouping by app, so all 20 browser processes are one row
- Background processes are marked, using visible windows to tell them apart

**End a task**
- A confirm dialog always names the process or the whole app and how many processes
  will close. Nothing is killed silently, and there is no keyboard shortcut that ends
  a task.
- If Windows refuses (access denied), the real error is shown and you can restart with
  administrator rights.

**Tips (local rules, no AI)**
Each tip has a plain-English title, why it matters, the real numbers, and what to do.
Rules in v1:
1. Memory above 85% used
2. One process above 40% CPU for more than 20 seconds
3. A fixed drive under 10% free
4. More than 10 startup apps
5. One process causing very high disk activity
6. Many background apps for the memory installed
7. No restart for more than 7 days
8. High network use, named by the app with the most open connections

**Fixes (each starts only when you press the button)**
- **Clear temporary files** – scans, shows the folders, the file count, the size and a
  sample of the files, then deletes only that exact list. Files in use are skipped. The
  bytes freed are shown afterwards. It never deletes outside the scanned temp folders.
- **Startup apps** – opens the Windows startup settings page. v1 does not disable
  startup entries itself.
- **Power plan** – switches to High performance or back to Balanced, and shows which
  plan is active. Marked "needs admin".
- **Restart Explorer** – with a warning that the taskbar will blink.
- **End a process** – from the Processes page, with the confirm dialog.

Fixes that may need administrator rights carry a small "needs admin" badge. Without
rights, the app explains why, offers to restart itself with rights, and never tries to
bypass the Windows prompt. Rights are not remembered after the app closes.

## Install the built app

1. Open the [latest release](https://github.com/quadton/Quadton-doctor/releases/latest).
2. Download `Quadton Doctor_0.2.0_x64-setup.exe` (recommended) or the `.msi`.
3. Run it. Windows SmartScreen may warn because the build is not code-signed: choose
   **More info**, then **Run anyway**.
4. Start **Quadton Doctor** from the Start menu.

Requirements: Windows 10 or 11 on x64. The installer is per-user by default and does
not need admin.

## Build from source

You need Rust (stable), Node.js 20 or newer, and the Microsoft C++ build tools
(the standard Tauri Windows setup, including WebView2).

```powershell
npm install --no-audit --no-fund
npm run tauri build
```

The installers land in `src-tauri/target/release/bundle/msi/` and
`src-tauri/target/release/bundle/nsis/`.

For development:

```powershell
npm install
npm run tauri dev
```

Checks:

```powershell
npm ci
npm run lint
npm run build
cd src-tauri
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo audit
```

One test fails if a single collection pass takes 15 ms or more (median of 30 passes),
and another fails if the process list, CPU tracks, sparkline history or per-process
memory baselines grow without bound.

`Cargo.lock` and `package-lock.json` are committed on purpose. An unsigned binary
must build from the exact dependency versions that were tested, not from whatever
is newest on build day.

The tip engine and the temp-file safety checks live in `src-tauri/core`, a small pure
Rust crate with its own unit tests, so they can be tested without the UI or Windows.

## How it is built

```
src/                    React + TypeScript UI (Overview, Processes, Tips, Fixes)
src-tauri/src/
  monitoring/           sysinfo collection, staggered refresh, power plan, startup apps
  actions/              process end, temp cleaner, Explorer restart
  commands.rs           the only entry points the UI can call
  winapi.rs             all Windows API calls in one place
src-tauri/core/         pure logic: data model, tip rules, temp path safety
.github/workflows/      Windows CI: fmt, clippy, tests, MSI/EXE build, release
```

- Tauri 2 with a Rust backend and a React frontend, one window, no installer bloat.
- `sysinfo` for CPU, memory, disks, processes and network.
- Windows APIs only where `sysinfo` has no answer: visible windows, ending a process,
  open TCP connections, elevation.
- No `unwrap()` on anything that can fail at runtime; missing data becomes "not
  available" in the UI.

## Known limits in 0.2.0

- Windows reports no per-app byte counts, so the network tip combines the total speed
  with the number of open TCP connections for each app. The tip says so in its evidence.
- Startup apps are read-only: the app opens the Windows settings page instead of
  disabling entries.
- The power plan change usually needs administrator rights; the app asks Windows for
  them by relaunching when you agree.
- The installers are unsigned, so Windows SmartScreen shows a warning on first run.
- Process CPU is shown as a share of the whole PC, like Task Manager's default view.

## Diagnostics

If a result looks wrong, run this from Command Prompt and paste the output into the
report:

```powershell
"%LOCALAPPDATA%\Programs\Quadton Doctor\Quadton Doctor.exe" --diagnostics
```

It prints the Windows version and build, whether the app runs as administrator, the
app version, which data sources could be read, and the temporary folders with their
free space. A home path is shortened to `%USERPROFILE%`, and so is a TEMP folder
that lives outside the profile. It prints to the screen only: no network, no
upload, no file written.

## Security notes

- **Offline by design.** The app has no HTTP client, no updater and no telemetry.
  The only network use is Windows WebView2 loading the files bundled in the app.
  Network speed and connection counts come from local Windows counters; nothing is
  sent.
- **Unsigned binary.** Windows SmartScreen shows "Windows protected your PC" on
  first run because no code-signing certificate is used. Choose **More info** then
  **Run anyway**. A signed build needs a paid certificate; until then, check the
  download against the SHA-256 shown on the release page.
- **Administrator rights.** Admin is used only for the power plan change and for
  ending a process Windows protects. The app asks Windows for elevation by
  relaunching itself; it never stores or reuses rights after it closes.
- **Temporary cleaner.** It can delete only files it listed after a scan, inside
  the `TEMP`, `TMP` and `%LOCALAPPDATA%\Temp` folders. It never follows a symlink or
  junction out of those folders: just before each delete it resolves the file's
  folder again, skips anything outside the real root, and skips a folder that is a
  link or junction. It never deletes folders, and skips files that are in use or
  changed since the scan. A scan is refused after 15 minutes.
- **Confirmation is checked twice.** The React dialog asks first, and the Rust side
  refuses an end-process, end-app, temp-clean or Explorer-restart command unless the
  exact target was just confirmed and the confirmation is less than two minutes old.
- **Dependencies.** `cargo audit` and `npm audit` run in CI on every push, and
  Dependabot checks weekly. The old Vite and esbuild advisories are fixed by the
  upgrade to Vite 8. One warning remains: the `chrono` crate is flagged as
  unmaintained (RUSTSEC-2026-0543). It comes in through Tauri, has no security
  advisory and no fixed upgrade, and is recorded as an exception in
  `.cargo/audit.toml`. Re-check it when Tauri updates its tree.
- **Page lockdown.** A strict Content-Security-Policy allows only bundled files
  and the local Tauri IPC: no remote hosts, no inline script, no `eval`. The window
  is created in Rust and refuses to navigate to anything except the bundled app
  (and the local Vite server in development). The only Tauri capability is
  `core:default`, the minimal core set; it grants no filesystem, shell, HTTP or
  process access.
- **One audit gap.** The build machine has no Git credentials for the private repo,
  so the scan for secrets covered every current file, not the full commit history.
  Run `gitleaks git` on a machine with a clone before publishing again.

To report a problem, include the diagnostics output. Do not include a full file
path, a document name or anything else private that is not needed.
