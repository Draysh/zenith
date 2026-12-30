# Build Zenith for Windows and its setup program:
#   out\Zenith-<version>-windows-x86_64-setup.exe
#
# Needs Rust, Python 3.11+ and Qt 6.8.3 (qmake and windeployqt on the PATH):
#   MPV_DIR     a libmpv development folder: include\mpv\*.h, libmpv-2.dll, optional mpv.lib
#   FFMPEG_DIR  an ffmpeg build: bin\ffmpeg.exe, bin\ffprobe.exe and their DLLs, LICENSE.txt
#   ISCC        Inno Setup's compiler (default: its usual place)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..\..")

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
$root = (Get-Location).Path
$out = Join-Path $root "out"
$stage = Join-Path $out "stage"
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

# The pinned archive includes a MinGW .dll.a, but no MSVC import
# library or definition file. Only import the player API Zenith uses.
$mpvLib = Join-Path $env:MPV_DIR "mpv.lib"
if (-not (Test-Path -LiteralPath $mpvLib)) {
    & lib.exe /nologo /def:dist\windows\mpv.def /machine:x64 "/out:$mpvLib"
    if ($LASTEXITCODE -ne 0) { throw "Could not create the libmpv import library" }
}

cargo build --release --locked -p zenith -p zenith-daemon -p zenith-rec --features zenith/bundled-sqlite
if ($LASTEXITCODE -ne 0) { throw "the build failed" }
# The window, the background recorder, and the program that does the recording.
Copy-Item target\release\zenith-clips.exe, target\release\zenithd.exe, target\release\zenith-rec.exe $stage

# Qt's own files: its libraries, plugins and the QML modules the screens use.
windeployqt --release --no-translations --qmldir app\qml (Join-Path $stage "zenith-clips.exe")
if ($LASTEXITCODE -ne 0) { throw "windeployqt failed" }

# The video player's library, and ffmpeg for thumbnails, export and probing.
Copy-Item (Join-Path $env:MPV_DIR "libmpv-2.dll") $stage
Copy-Item (Join-Path $env:FFMPEG_DIR "bin\ffmpeg.exe"), (Join-Path $env:FFMPEG_DIR "bin\ffprobe.exe") $stage
Copy-Item (Join-Path $env:FFMPEG_DIR "bin\*.dll") $stage

# The recorder captures through these two; an ffmpeg without them would
# install and then record by the slowest way, or not the game's window.
$filters = & (Join-Path $stage "ffmpeg.exe") -hide_banner -filters 2>$null | Out-String
foreach ($filter in "ddagrab", "gfxcapture") {
    if ($filters -notmatch "\s$filter\s") { throw "this ffmpeg has no $filter filter: the recorder needs it" }
}

$notices = Join-Path $stage "notices"
New-Item -ItemType Directory -Force $notices | Out-Null
Copy-Item (Join-Path $env:FFMPEG_DIR "LICENSE.txt") (Join-Path $notices "FFmpeg-LICENSE.txt")
if ((& qmake -query QT_VERSION) -ne '6.8.3') { throw 'Review the Qt runtime source and notice pins before changing Qt' }
& python dist/windows/runtime.py $stage
if ($LASTEXITCODE -ne 0) { throw 'Could not verify Windows runtime sources and notices' }
Copy-Item vendor\forma-engine\LICENSE (Join-Path $notices "Forma-MIT.txt")
Copy-Item vendor\forma-engine\THIRD_PARTY.txt (Join-Path $notices "Forma-third-party.txt")
Copy-Item vendor\forma-engine\assets\Outfit-LICENSE (Join-Path $notices "OFL-Outfit.txt")
Copy-Item vendor\forma-engine\assets\OFL-spacegrotesk.txt (Join-Path $notices "OFL-SpaceGrotesk.txt")
Copy-Item LICENSE, dist\NOTICES.md, app\fonts\OFL-*.txt $notices
cargo tree --locked --prefix none --edges normal --format "{p} {l}" -p zenith -p zenith-daemon -p zenith-rec --features zenith/bundled-sqlite |
    ForEach-Object { $_ -replace ' \(\*\)$', '' -replace ' \([A-Za-z]:[^)]*\)', '' } |
    Sort-Object -Unique | Set-Content (Join-Path $notices "rust-dependencies.txt") -Encoding utf8
if ($LASTEXITCODE -ne 0) { throw "Could not enumerate Rust dependencies" }
& python dist/release/rust-notices.py $notices
if ($LASTEXITCODE -ne 0) { throw "Could not collect Rust notices" }
New-Item -ItemType File -Force (Join-Path $notices "files.txt") | Out-Null
$root = (Resolve-Path $stage).Path
Get-ChildItem $stage -File -Recurse | ForEach-Object { $_.FullName.Substring($root.Length + 1) } |
    Sort-Object | Set-Content (Join-Path $notices "files.txt") -Encoding utf8
foreach ($notice in @("LICENSE", "NOTICES.md", "FFmpeg-LICENSE.txt", "OFL-Anton.txt", "OFL-IBMPlexMono.txt", "OFL-Inter.txt", "OFL-Moonrise.txt", "Forma-MIT.txt", "Forma-third-party.txt", "OFL-Outfit.txt", "OFL-SpaceGrotesk.txt", "rust-dependencies.txt", "rust-notices.txt", "windows-runtime.md", "windows-binaries.sha256")) {
    if (-not (Test-Path (Join-Path $notices $notice))) { throw "Missing $notice" }
}
$iscc = if ($env:ISCC) { $env:ISCC } else { "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" }
& $iscc "/DAppVersion=$version" "/DStage=$stage" "/DOutDir=$out" dist\windows\zenith.iss
if ($LASTEXITCODE -ne 0) { throw "the setup program could not be made" }
Write-Output (Join-Path $out "Zenith-$version-windows-x86_64-setup.exe")
