Quadton Doctor is a PC doctor for Windows: it says why your PC is slow, in plain words, and changes something only after you approve it.

## What is new in v__VERSION__

- **Memory per app matches Task Manager.** The Memory column is now the private working set, the same number Task Manager's Processes tab shows. It is not the full working set any more, so a small app no longer reads eight times larger than it is. If Windows will not open a process, the row says not available.
- **CPU and disk take two samples.** A percent or a rate now needs a real window of time between two readings. The first reading of a counter is never shown as a spike.
- **No more fake spikes on disk.** A counter that resets, or a window too short to read, gives no number instead of a 100% burst.
- **Tips no longer fire on a false Defender scan.** The tip rules waited for a scan that was not running and blamed the disk for it.
- **A row with helper processes says so.** The grouped view adds an app's processes and also shows the main process on its own, for example "160 MB (100 MB main)".

**Testers:** open the app beside Task Manager, sort both by Memory, and compare the row for Quadton Doctor itself. The two numbers should be close. If any number still looks wrong, please report it with the app name, the two values and the PC.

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

```text
__CHECKSUMS__
```

## Honest limits

- A protected process can hide its command line, its owner, its start time or its memory. The app then says "not available on this PC". A protected process keeps the full working set as its memory reading, which is larger than Task Manager's number.
- **GPU and temperature show only with a real source.** Windows does not give every PC a GPU reading or a temperature, and the app does not invent one. When the source is missing, the app says so.
- Startup impact needs a measurement Windows writes at boot. An app with no record yet shows "Not measured", as Task Manager does.
- SMART is the drive health flag Windows exposes, not a full drive report.
- The only network call is the optional daily update check against the GitHub releases page. It downloads and installs nothing.
