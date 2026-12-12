Quadton Doctor is a PC doctor for Windows: it says why your PC is slow, in plain words, and changes something only after you approve it.

## What is new in v__VERSION__

- **Truer readings.** Processor use per core and for the whole PC, memory shown as Windows' own "in use", and a disk figure that says what it measured. A value Windows does not give says "not available on this PC"; it is never shown as a zero.
- **Deeper diagnostics and tips.** The plain answer to "why is my PC slow right now?" now names the process, the account and the numbers behind it. The tips carry the evidence they used.
- **Faster and lighter.** One collection pass on a worker thread, cached icons and publishers, and less work per tick, so the list stays smooth on a busy PC.
- **The new clean UI.** One top bar, a summary strip, calmer cards, and the same colours and brand. Light and dark, with a fade between them.
- **The Task Manager set.** Details for each process (command line, account, parent, start time, total processor time, working set, private bytes), an Accounts view grouped by user, a full Services list with stop, start and restart behind a confirm, and Startup apps with the impact Windows measured and the same on/off record Task Manager writes.
- **A real README and the MIT licence.** Plain instructions for install, first run, privacy and building from source.

## Download

| File | Size | SHA-256 |
| --- | --- | --- |
__FILES__

The setup file and the `.msi` are the same app. The portable zip needs no installer: unzip it anywhere and run `Quadton Doctor.exe`. It ships with a file named `portable`, which keeps the settings in that folder.

## Windows will warn you

This build is **not code signed**, because a real certificate costs money. SmartScreen may show "Windows protected your PC". Choose **More info**, check that the app name says Quadton Doctor and the publisher says **Unknown publisher**, then choose **Run anyway**. If there is no **More info** button, or the file name is different, delete the file and download it again from this page.

## Check the hash before you run it

Open PowerShell in the folder you downloaded to and run:

```powershell
Get-FileHash ".\Quadton.Doctor___VERSION___x64-setup.exe" -Algorithm SHA256
```

Compare the long line it prints with the SHA-256 of that file above. The letters and digits must match; case and spaces do not matter. If they differ, delete the file.

Command Prompt works too, with `certutil -hashfile "Quadton.Doctor___VERSION___x64-setup.exe" SHA256`.

The full list, as written by the build:

```text
__CHECKSUMS__
```

## Honest limits

- A protected process can hide its command line, its owner, its start time or its memory. The app then says "not available on this PC".
- **GPU and temperature show only with a real source.** Windows does not give every PC a GPU reading or a temperature, and the app does not invent one. When the source is missing, the app says so.
- Startup impact needs a measurement Windows writes at boot. An app with no record yet shows "Not measured", as Task Manager does.
- SMART is the drive health flag Windows exposes, not a full drive report.
- The only network call is the optional daily update check against the GitHub releases page. It downloads and installs nothing.
