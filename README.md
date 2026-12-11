<p align="center"><img src="assets/banner.png" alt="q quadton" width="320"></p>

# Quadton Doctor

A calm system doctor for Windows. It shows what the PC is doing, explains in plain
English what is wrong, and offers safe one-click fixes. It is a friendlier Task
Manager for people who do not know what a PID is.

**Everything runs on your PC.** No telemetry, no analytics, no AI service. The only
network call is an optional once-a-day check for a newer version, which asks the
public GitHub releases API for a version number and nothing else. It can be turned
off in Settings.

## What is new in 0.3.0

- A plain answer at the top of the overview: "Why is my PC slow right now?" One short
  sentence from the live numbers, or "Nothing looks wrong right now. CPU 8%, memory
  41%." Missing data is stated, never guessed.
- App icons from each program's own exe, read once and cached. Unreadable icons get a
  neutral grey placeholder, never an error row.
- App details on click: the publisher from the exe version information, the file path,
  connections and more.
- Group by app as a saved setting: one row per app with the count and the totals, and a
  chevron to open the single processes. Grouped by exe name and path. The flat list is
  still the default.
- Before and after numbers on every fix, from the same measurement code, for example
  "Freed 1.8 GB on disk. Memory dropped 220 MB." A change with no number is described
  in words.
- A smooth theme change: the colours fade and a soft band moves down the screen over
  about a third of a second. Windows reduce motion makes it instant, and starting the
  app never animates.
- A portable zip with no installer, and an optional `portable` marker file that keeps
  the settings next to the exe.
- A quiet update check with a small line and a link to the release page. Nothing is
  downloaded or installed.
- Copy full report on the overview, and the read-only startup app list in the Fixes tab.

Settings live in one file, `%APPDATA%\QuadtonDoctor\settings.json`, or next to the exe
for a portable copy. No registry writes, no autostart entry, nothing else outside that
folder.

See [SECURITY.md](SECURITY.md) for how to check a download and what to do at the
SmartScreen prompt.

## Features

**Overview**
- A plain answer to "Why is my PC slow right now?" above the numbers, in larger text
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
- App icon next to each name, from the exe file, cached by path
- Optional grouping by app: one row with the count and the total CPU and memory,
  openable to show the single processes inside
- Click a process for details, including the publisher from the exe version information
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

Every fix takes a reading before it runs and a reading after, then adds a short
result line: "Freed 1.8 GB on disk. Memory dropped 220 MB. CPU 18% → 4%." Both
readings come from the same collector. A fix that has no number, like a power plan
change, explains what changed in words.

Fixes that may need administrator rights carry a small "needs admin" badge. Without
rights, the app explains why, offers to restart itself with rights, and never tries to
bypass the Windows prompt. Rights are not remembered after the app closes.

## Install the built app

1. Open the [latest release](https://github.com/quadton/Quadton-doctor/releases/latest).
2. Download `Quadton Doctor_0.3.0_x64-setup.exe` (recommended) or the `.msi`.
3. Check the SHA-256 against the value in the release notes (see [SECURITY.md](SECURITY.md)).
4. Run it. Windows SmartScreen may warn because the build is not code-signed: choose
   **More info**, then **Run anyway**.
5. Start **Quadton Doctor** from the Start menu.

Requirements: Windows 10 or 11 on x64. The installer is per-user by default and does
not need admin.

The portable zip needs no installer. Unzip it anywhere and run `Quadton Doctor.exe`. It
ships with a file named `portable`, which keeps the settings in that folder. Delete the
file to use `%APPDATA%\QuadtonDoctor` again.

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

The rules that decide something for you have their own tests in `src-tauri/core`: the
"why slow" answer (memory, disk, CPU, low disk, missing data), the before-and-after
line, the release version comparison and the once-a-day rule, the group key, the
settings defaults for old files, and the portable settings folder.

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

## Known limits in 0.3.0

- Windows reports no per-app byte counts, so the network tip combines the total speed
  with the number of open TCP connections for each app. The tip says so in its evidence.
- Startup apps are read-only: the app opens the Windows settings page instead of
  disabling entries.
- The power plan change usually needs administrator rights; the app asks Windows for
  them by relaunching when you agree.
- The installers are unsigned, so Windows SmartScreen shows a warning on first run.
  The app is new, so Windows may warn until it has enough downloads.
- Process CPU is shown as a share of the whole PC, like Task Manager's default view.
- Windows has no one true "disk busy" figure, so the disk activity and the disk part of
  the slow answer use the bytes moving per second, and say so.
- A protected process may hide its icon and publisher; the app shows a placeholder and
  "Not available".
- The update check only tells you about a new version. It does not download anything.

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

- **One network call, in Rust.** The optional update check asks the GitHub releases
  API for the latest version tag through WinHTTP, at most once a day. It sends no data
  about this PC, downloads nothing, and stays silent on any failure. The webview has no
  network permission. Network speed and connection counts come from local Windows
  counters; nothing is sent.
- **Unsigned binary.** Windows SmartScreen shows "Windows protected your PC" on
  first run because no code-signing certificate is used. Choose **More info** then
  **Run anyway**. A signed build needs a paid certificate; until then, check the
  download against the SHA-256 in the release notes. [SECURITY.md](SECURITY.md) has the
  exact steps.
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
