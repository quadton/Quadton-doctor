$ErrorActionPreference = "Stop"
$version = $env:VERSION
$exe = Get-Item "src-tauri/target/release/quadton-doctor.exe" -ErrorAction SilentlyContinue
if (-not $exe) {
  $exe = Get-Item "src-tauri/target/release/Quadton Doctor.exe"
}
New-Item -ItemType Directory -Force -Path portable | Out-Null
Copy-Item $exe.FullName "portable/Quadton Doctor.exe"
# Any runtime file the app needs next to the exe.
Get-ChildItem "src-tauri/target/release" -Filter *.dll -File |
  Where-Object { $_.Name -notlike "quadton*" } |
  Copy-Item -Destination portable
# The marker that keeps settings next to the exe.
New-Item -ItemType File -Path "portable/portable" -Force | Out-Null
$readme = @"
Quadton Doctor $version portable copy

Run "Quadton Doctor.exe" from this folder. No installer, no admin.

The Memory column is the private working set, the same number Task Manager
shows for a process. Open Task Manager beside the app and compare the row for
Quadton Doctor itself.

The file named "portable" in this folder tells the app to keep its settings
next to the exe. Delete it to use %APPDATA%\QuadtonDoctor.

This build is not code-signed. Windows SmartScreen may warn once. Check the
SHA-256 on the release page first:
https://github.com/quadton/Quadton-doctor/releases
"@
Set-Content -Path "portable/README.txt" -Value $readme -Encoding UTF8
Compress-Archive -Path "portable/*" -DestinationPath "Quadton.Doctor_${version}_x64_portable.zip" -Force
