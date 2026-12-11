Quadton Doctor 0.3.0: names, groups and a plain answer.

What is new:

- A plain answer at the top of the overview: "Why is my PC slow right now?" One
  short sentence from the numbers on the screen, for example "Chrome is using
  4.0 GB of your 8 GB, so other apps are being pushed to disk." If nothing is
  wrong it says "Nothing looks wrong right now. CPU 8%, memory 41%." If a number
  is missing it says so instead of guessing.
- App icons in the process list, taken from each program's own exe file. The
  icons are read once and kept, so the list stays fast. A protected process gets
  a neutral grey square, never an error.
- App details: click a process to see the publisher (company name) from the exe
  version information, the full file path, connections and more. A missing
  publisher shows "Not available", not an error.
- Group by app, now a saved setting. One row per app with the process count, the
  total CPU and memory, and a chevron to open the single processes inside. The
  groups use the exe file name and path, so two installs of one name stay apart.
  The flat list is still the default.
- Before and after numbers on every fix: "Freed 1.8 GB on disk. Memory dropped
  220 MB. CPU 18% → 4%." Both readings come from the same measurement code. A
  change that has no number, like a power plan, is described in words.
- A smooth theme change: the colours fade and a soft band moves down the screen
  over about a third of a second. Windows "reduce motion" turns this into an
  instant switch. Starting the app never animates.
- A portable zip: the exe with its runtime files, no installer. Put a file named
  `portable` next to the exe and the settings are kept in that folder, so it can
  live on a USB stick. Without the marker it uses `%APPDATA%\QuadtonDoctor`.
- A quiet update check: once a day the app asks the public GitHub releases API
  for the newest version. If a newer one exists, a small line shows the version
  and links to the release page. Nothing is downloaded, nothing is installed, and
  a failed check stays silent. It can be turned off in Settings. It is the only
  network call the app makes.
- Copy full report, on the overview: one plain-text snapshot for a bug report.
- The startup app list can now be opened in the Fixes tab. It is read only; the
  app never turns an entry off by itself.

Still offline otherwise, still no telemetry, and no new webview permissions. The
update check runs in Rust, so the page itself has no network access at all.

**Windows will warn about this file.** Quadton Doctor is new and is not
code-signed, because a real certificate costs money and a self-made one would
make things worse. SmartScreen may show "Windows protected your PC". Choose
**More info**, then **Run anyway**. Check the SHA-256 first (see below). Windows
usually stops warning after an app has enough downloads.

How to check the download before you run it:

1. Open Command Prompt in the folder you downloaded to.
2. Run `certutil -hashfile "Quadton Doctor_0.3.0_x64-setup.exe" SHA256`.
3. Compare the line it prints with the checksum below. They must match exactly.

SHA-256 checksums (also in `SECURITY.md` on GitHub):

```
__CHECKSUMS__
```

Files:

- `Quadton Doctor_0.3.0_x64-setup.exe` — installer, per user, no admin needed.
- `Quadton Doctor_0.3.0_x64_en-US.msi` — same app as an MSI package.
- `Quadton Doctor_0.3.0_x64_portable.zip` — unzip anywhere and run the exe.
