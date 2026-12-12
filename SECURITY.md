# Security and trust

Quadton Doctor is a small, offline Windows app. This page explains what it does,
what it does not do, and how to check a download before you run it.

## The download is not code-signed

The installers are unsigned. A real code-signing certificate costs money and must
be issued to a real person or company, so this project does not have one. A
self-made certificate would not help: Windows would still warn, and it would
teach people to trust a certificate that anyone can make.

Because of that:

- The `.exe` and the `.msi` carry full version information (product name,
  company, file and product version, copyright), but no signature.
- Windows SmartScreen may show **"Windows protected your PC"** on first run. That
  is normal for a new, unsigned app.
- Windows usually stops warning after an app has enough downloads.

We never claim the app is signed. If a page says it is, that page is wrong.

## What to do at the SmartScreen prompt

1. Read the file name. It should match the one on the release page exactly.
2. Choose **More info**.
3. Check that the app name says **Quadton Doctor** and the publisher says
   **Unknown publisher**. That is expected for an unsigned build.
4. Choose **Run anyway**.

If the prompt does not offer **More info**, or the file name is different, do not
run the file. Delete it and download again from the official release page:
<https://github.com/quadton/Quadton-doctor/releases>

## Check the checksum before you run it

Every release lists the SHA-256 of each file. A checksum is a long fingerprint of
the file. If your download gives the same fingerprint, the file arrived exactly
as it was built. If it differs, the file is not ours: delete it.

On Windows, open PowerShell in the folder with the downloaded file and run:

```powershell
Get-FileHash ".\Quadton Doctor_0.4.0_x64-setup.exe" -Algorithm SHA256
```

Use the real file name for the `.msi` or the portable `.zip`. Compare the long
line it prints, character by character, with the value on the release page. Case
does not matter. Spaces do not matter; the letters and digits do.

Command Prompt works too, with `certutil -hashfile "<file name>" SHA256`.

You can also right-click the file, choose **Properties**, and compare the size in
bytes with the size on the release page.

## How to check a running copy

The app itself can tell you what it is:

```bat
"%LOCALAPPDATA%\Programs\Quadton Doctor\Quadton Doctor.exe" --diagnostics
```

That prints the app version, the Windows build, whether the app has administrator
rights and which data sources could be read. It writes no file and sends nothing.

## What the app does on your PC

- **It reads.** CPU, memory, disks, network counters, processes, services, startup
  entries and the power plan, all through Windows APIs on this PC.
- **It changes something only after a button press and a confirm.** Ending a
  process, clearing temporary files, changing the power plan, restarting
  Explorer, stopping or starting a service, and turning a startup app on or off
  each need an explicit confirmation that names the exact target. The Rust side
  checks that confirmation again before it acts.
- **Services.** Stop, start and restart are offered only where Windows says the
  service accepts them, and a refusal is reported with the real Windows error
  text. The app never disables or deletes a service.
- **Startup apps.** On and off writes only the 12-byte approval record Windows
  itself writes, under `Explorer\StartupApproved`. The Run value and the
  shortcut are never edited. An entry Windows keeps no record for is read-only.
- **Temporary files.** It can delete only files it listed in a scan, inside
  `TEMP`, `TMP` and `%LOCALAPPDATA%\Temp`. It skips links and junctions, skips
  files that are in use or changed, never deletes folders, and refuses a scan
  older than 15 minutes.
- **Administrator rights** are used only for the power plan and for ending a
  process Windows protects. The app asks Windows for elevation by relaunching
  itself, and never keeps those rights after it closes.

## Network use

The app has exactly one network call: the optional update check. At most once a
day it sends a plain HTTPS GET to
`https://api.github.com/repos/quadton/Quadton-doctor/releases/latest` and reads
the version number and the release link. It sends no data about you or your PC.
It downloads and installs nothing. If the check fails or you are offline, the app
stays silent. You can turn it off in **Settings > Updates**.

The request is made in Rust through WinHTTP. The web page inside the app has no
network permission: the Content-Security-Policy allows only bundled files and the
local Tauri bridge, and the only Tauri capability is `core:default`, which grants
no file, shell, HTTP or process access.

## Settings files

- Normal install: `%APPDATA%\QuadtonDoctor\settings.json`, plus
  `update-check.json` with the date of the last update check.
- Portable copy: the same two files in the folder of the exe, when a file named
  `portable` is next to it.
- No registry writes and no autostart entry.

## Reporting a problem

Open an issue at <https://github.com/quadton/Quadton-doctor/issues> and include
the `--diagnostics` output. Remove anything private first. Do not paste a full
file path, a document name or a password.

If you find a security problem, please report it privately through GitHub's
security advisory page rather than in a public issue.
