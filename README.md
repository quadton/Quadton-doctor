<p align="center"><img src="assets/banner.png" alt="Quadton Doctor" width="760"></p>

<h1 align="center"><img src="assets/icon-1024.png" alt="" width="44"> Quadton Doctor</h1>

<p align="center">
  <a href="https://github.com/quadton/Quadton-doctor/releases/latest"><img src="https://img.shields.io/github/v/release/quadton/Quadton-doctor?label=release" alt="Latest release"></a>
  <a href="https://github.com/quadton/Quadton-doctor/actions/workflows/build.yml"><img src="https://github.com/quadton/Quadton-doctor/actions/workflows/build.yml/badge.svg" alt="Build status"></a>
  <img src="https://img.shields.io/badge/licence-MIT-blue" alt="Licence: MIT">
  <img src="https://img.shields.io/badge/platform-Windows-0078D4" alt="Platform: Windows">
</p>

**Quadton Doctor is a PC doctor for Windows.** It says why your PC is slow, in plain
words, and it changes something only after you approve it.

It reads the same numbers Task Manager reads, then explains them in sentences a normal
person can follow. Every fix waits for your button press and a confirm. Nothing runs in
the background, nothing is sent anywhere, and no number is ever made up.

## Contents

- [Why this instead of Task Manager](#why-this-instead-of-task-manager)
- [Screenshots](#screenshots)
- [Features](#features)
  - [Readings](#readings)
  - [Why answers](#why-answers)
  - [Tips and diagnostics](#tips-and-diagnostics)
  - [The Task Manager parts](#the-task-manager-parts)
  - [Fixes with before and after](#fixes-with-before-and-after)
  - [Themes, tray and portable mode](#themes-tray-and-portable-mode)
  - [Update check](#update-check)
  - [Honesty rules](#honesty-rules)
- [Install](#install)
- [First run](#first-run)
- [Privacy](#privacy)
- [Build from source](#build-from-source)
- [Limitations](#limitations)
- [Contributing](#contributing)
- [Licence](#licence)

## Why this instead of Task Manager

| | Task Manager | Quadton Doctor |
| --- | --- | --- |
| Resource use | A full list of numbers | The same numbers, plus one sentence that says what they mean |
| Reasons | You work out the cause | It says the cause in plain words, with the numbers it used |
| Fixes | You find the setting | A fix button, a confirm dialog, and a before-and-after line |
| Portability | Built into Windows | One small app, no install needed, settings can live beside the exe |

Task Manager is a fine tool for people who know what a PID is. Quadton Doctor is for
everyone else, and for the moment when a PC feels slow and you want to know why.

## Screenshots

The overview, in the light theme:

![Overview in the light theme](shots/overview-light.png)

The same page in the dark theme:

![Overview in the dark theme](shots/overview-dark.png)

The process list:

![Process list](shots/processes.png)

Details for one process, with the command line, the account, the parent process and the
memory figures:

![Process details](shots/details.png)

Services, with state, start type and the account each one runs as:

![Services](shots/services.png)

Startup apps, with the impact Windows measured at the last start:

![Startup apps](shots/startup.png)

## Features

### Readings

- Processor use for the whole PC and for each core
- Memory in use and installed, including virtual memory and the commit figures
- Free space per drive, plus live disk read and write speed
- Network download and upload speed
- Uptime, battery state and the number of startup apps
- All values refresh about once a second, and you can slow that down or pause it

### Why answers

The top of the overview answers one question: **why is my PC slow right now?** It is one
short sentence built from the live numbers, for example "Edge is using 26% of your
processor, so other apps have to wait." When nothing is wrong it says so. When a number
is missing it says that instead of guessing.

### Tips and diagnostics

The Attention tab lists what is worth a look. Each tip has a plain title, why it matters,
the real numbers behind it, and what to do. The rules are local and simple:

1. Memory above 85% in use
2. One process above 40% of the processor for more than 20 seconds
3. A fixed drive under 10% free
4. More than 10 startup apps
5. One process causing very high disk activity
6. Many background apps for the memory installed
7. No restart for more than 7 days
8. High network use, named by the app with the most open connections

There is also a `--diagnostics` switch that prints what the app can read on this PC. It
writes no file and sends nothing.

### The Task Manager parts

- **Processes.** Every process with its name, PID, processor use, memory, disk use and
  the app it belongs to. Sort by any column, search by name or PID, and group by app if
  you like. Background processes are marked, using visible windows to tell them apart.
- **Details.** Click a process to see its command line, the account that owns it (the
  account name, not a long ID), the parent process and its PID, the start time, the
  total processor time, the working set and the private bytes.
- **Accounts.** The running processes grouped by the account that runs them, with a
  processor total and a memory total for each account. This is what makes a shared PC
  make sense.
- **Services.** Every Windows service with its name, display name, state, start type and
  the account it runs as. Stop, start and restart are offered only where Windows allows
  them, always behind the confirm dialog, and a refusal shows the real Windows error
  text. There is no disable and no delete.
- **Startup.** The apps that start with Windows, from both Run keys and both startup
  folders, with the publisher, the on or off state, and the start impact Windows
  recorded (high, medium, low or none) with the measure it came from. On and off use the
  same record Windows itself writes. An entry Windows keeps no record for is read-only,
  and the row says so.
- **Performance graphs.** Short history for processor, memory, disk and network.
- **App history.** Per-app totals for this run: peak processor use, memory now, and the
  bytes each app has moved.

### Fixes with before and after

Each fix starts only when you press its button and confirm. The app takes a reading
before, runs the fix, takes a reading after, and adds a short result line, for example
"Freed 1.8 GB on disk. Memory dropped 220 MB." A fix with no number, like a power plan
change, explains what changed in words.

- **Clear temporary files.** Scans first, shows the folders, the file count, the size and
  a sample, then deletes only that exact list. Files in use are skipped, links and
  junctions are never followed, and folders are never deleted.
- **Open startup settings.** Opens the Windows page where you decide what starts with
  Windows.
- **Power plan.** Switches to High performance or back to Balanced. This one needs
  administrator rights.
- **Restart Explorer.** Restarts the taskbar and desktop, with a warning that they blink.
- **End a task.** From the process list or the details panel, always with a confirm that
  names the process or the whole app.

### Themes, tray and portable mode

- Light, dark, or follow Windows. A theme change fades over about a third of a second,
  and Windows "reduce motion" makes it instant.
- Closing the window hides it to the tray. Quit lives in the tray menu.
- The portable zip needs no installer. Put a file named `portable` next to the exe and
  the settings stay in that folder, so the app can live on a USB stick.

### Update check

Once a day the app asks the public GitHub releases page for the newest version number.
If a newer one exists, a small line shows it with a link. Nothing is downloaded and
nothing is installed. You can turn the check off in Settings. It is the only network
call the app makes.

### Honesty rules

- A value with no real source says "not available on this PC". It is never shown as a
  zero and never guessed.
- A protected process may hide its command line, its owner or its memory. The app says
  so on the row.
- The app never claims to be code-signed, because it is not.
- The app never claims a fix helped unless the numbers before and after show it.

## Install

1. Open the [latest release](https://github.com/quadton/Quadton-doctor/releases/latest).
2. Download the setup file, `Quadton Doctor_<version>_x64-setup.exe`, or the package
   `Quadton Doctor_<version>_x64_en-US.msi`. Both are the same app.
3. Check the SHA-256 (see below).
4. Run the file.

**Windows will warn you.** The app is not code signed yet, because a real certificate
costs money. SmartScreen may show "Windows protected your PC". Choose **More info**, check
that the app name says Quadton Doctor and the publisher says **Unknown publisher**, then
choose **Run anyway**. If there is no **More info** button, or the file name is different,
delete the file and download it again from the release page.

### Check the SHA-256 on Windows

Every release lists the SHA-256 of each file. A checksum is a fingerprint of the file. If
your download gives the same fingerprint, the file arrived exactly as it was built.

Open PowerShell in the folder you downloaded to and run:

```powershell
Get-FileHash ".\Quadton Doctor_0.4.0_x64-setup.exe" -Algorithm SHA256
```

Use the real file name for the `.msi` or the `.zip`. Compare the long line it prints with
the value on the release page. The letters and digits must match; case and spaces do not
matter. If they differ, delete the file.

### Portable zip

The portable zip needs no installer. Unzip it anywhere and run `Quadton Doctor.exe`. It
ships with a file named `portable`, which keeps the settings in that folder. Delete that
file to use `%APPDATA%\QuadtonDoctor` again.

## First run

- The window opens on the overview and fills in within a second or two.
- Nothing is changed on your PC. The app only reads.
- Some fixes need administrator rights: the power plan change, and ending a process that
  Windows protects. Those show a small "needs admin" badge. Without rights the app
  explains why and offers to restart itself with rights, through the normal Windows
  prompt. It never tries to get around that prompt, and it never keeps the rights after
  it closes.
- Everything else, including the whole process list, the accounts view, the service list
  and the startup list, works without administrator rights.

## Privacy

- Everything stays on your PC. There is no telemetry, no analytics, no account and no AI
  service.
- The only network call is the daily update check against the public GitHub releases API.
  It sends no data about you or your PC, downloads nothing, and stays silent when it
  fails. Turn it off in **Settings > Updates**.
- Settings live in one file, `%APPDATA%\QuadtonDoctor\settings.json`, or next to the exe
  in portable mode. No registry writes and no autostart entry.
- The page inside the app has no network permission at all. The update check runs in
  Rust, and only the version number and the link reach the page.

## Build from source

You need Rust (stable), Node.js 20 or newer, and the Microsoft C++ build tools with
WebView2, which is the standard Tauri setup on Windows.

```powershell
npm ci
npm run tauri build
```

The installers land in `src-tauri/target/release/bundle/nsis/` and
`src-tauri/target/release/bundle/msi/`.

For development:

```powershell
npm ci
npm run tauri dev
```

To look at the interface in a normal browser, without the Rust side, start the dev server
and add `?mock=1` to the address:

```powershell
npm run dev
# then open http://localhost:1420/?mock=1
```

The mock answers every command with fixed sample data, so every screen can be seen
without Windows. It is development only and is not part of the built app.

Checks, the same ones CI runs:

```powershell
npm ci
npm run build
npm run lint
cd src-tauri
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

The rules that decide something for you live in `src-tauri/core`, a small pure Rust crate
with its own tests: the slow answer, the tips, the before-and-after line, the version
comparison, the settings defaults and the Task Manager rules. They run without Windows.

## Limitations

- **Not code signed yet.** Windows SmartScreen warns on first run. Check the SHA-256.
- **Some values need a real Windows session.** A protected process can hide its command
  line, its owner, its start time or its memory. The app then says "not available on this
  PC". It cannot show what Windows refuses to give.
- **Startup impact needs a measurement.** Windows writes the startup log at boot. An app
  that has not started since the log was turned on shows "Not measured", which is what
  Task Manager shows too.
- **SMART is only the failure flag.** The app reports the drive health flag Windows
  exposes. It does not read temperatures, wear levels or error counts.
- **Network per app is a count, not bytes.** Windows gives no per-app byte counts, so the
  network tip uses the total speed and the number of open connections, and says so.
- **The update check only tells you.** It never downloads or installs anything.

## Contributing

Bug reports and ideas are welcome at
[Issues](https://github.com/quadton/Quadton-doctor/issues). Please include the output of
`Quadton Doctor.exe --diagnostics`, and remove anything private first.

For a change, keep it small and in the same style: plain English in the interface, the
rule in `src-tauri/core` with a test, and no new network call. Run the checks above
before you open a pull request. Security problems go through the private advisory page,
as described in [SECURITY.md](SECURITY.md).

## Licence

MIT. See [LICENSE](LICENSE).

---

<p align="center">Made by <a href="https://github.com/quadton">quadton</a>.</p>
