# Quadton Doctor

A calm system doctor for Windows. It shows what the PC is doing, explains in plain
English what is wrong, and offers safe one-click fixes. It is a friendlier Task
Manager for people who do not know what a PID is.

**Everything runs on your PC. Quadton Doctor never connects to the internet.** No
telemetry, no analytics, no AI service, no update check.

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
2. Download the `.exe` setup (recommended) or the `.msi` from the release assets.
3. Run it. Windows SmartScreen may warn because the build is not code-signed: choose
   **More info**, then **Run anyway**.
4. Start **Quadton Doctor** from the Start menu.

Requirements: Windows 10 or 11 on x64. The installer is per-user by default and does
not need admin.

## Build from source

You need Rust (stable), Node.js 20 or newer, and the Microsoft C++ build tools
(the standard Tauri Windows setup, including WebView2).

```powershell
npm install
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
cd src-tauri
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

The tip engine and the temp-file safety checks live in `src-tauri/core`, a small pure
Rust crate with its own unit tests, so they can be tested without the UI or Windows.

### Icons

The app icon is a small vector file, `assets/icon.svg`. `npm run icons` generates the
Windows `.ico` and PNG files into `src-tauri/icons/`. Every `npm run build` does this
automatically (through the `prebuild` script), so a fresh clone needs no extra step.
The generated icon files are not committed.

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

## Known limits in v1

- Windows reports no per-app byte counts, so the network tip combines the total speed
  with the number of open TCP connections for each app. The tip says so in its evidence.
- Startup apps are read-only in v1: the app opens the Windows settings page instead of
  disabling entries.
- The power plan change usually needs administrator rights; the app asks Windows for
  them by relaunching when you agree.
- The installers are unsigned, so Windows SmartScreen shows a warning on first run.
- Process CPU is shown as a share of the whole PC, like Task Manager's default view.
