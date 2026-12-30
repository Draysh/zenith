# Run against the installed package on a disposable Windows runner. The same
# self-tests can run locally against a Linux build for script regression checks.
# Only generated media goes into these profiles. The Qt software backend tests
# the native controls and export pipeline without requiring a GPU on CI.
#Requires -Version 7.0
param([Parameter(Mandatory)][string]$AppDir, [Parameter(Mandatory)][string]$WorkDir, [switch]$Moonrise)
$ErrorActionPreference = 'Stop'
$profileFlag = if ($Moonrise) { '--moonrise' } else { '--forma-editor' }
$app = (Resolve-Path -LiteralPath $AppDir).Path
$root = (New-Item -ItemType Directory -Path (Join-Path $WorkDir ([guid]::NewGuid().ToString()))).FullName
$video = Join-Path $root 'three tracks.mp4'
if ($IsWindows) {
    $binary = Join-Path $app 'zenith-clips.exe'
    $encoder = Join-Path $app 'ffmpeg.exe'
    $probe = Join-Path $app 'ffprobe.exe'
    $logName = 'data/Zenith/logs/zenith-clips.log'
    $sources = Join-Path $PSScriptRoot '../vendor/forma-engine'
    $notices = @{
        'Forma-MIT.txt' = 'LICENSE'
        'Forma-third-party.txt' = 'THIRD_PARTY.txt'
        'OFL-Outfit.txt' = 'assets/Outfit-LICENSE'
        'OFL-SpaceGrotesk.txt' = 'assets/OFL-spacegrotesk.txt'
    }
    $fontNotice = Join-Path $PSScriptRoot '../app/fonts/OFL-Moonrise.txt'
    $installedFontNotice = Join-Path $app 'notices/OFL-Moonrise.txt'
    if ((Get-FileHash $fontNotice).Hash -ne (Get-FileHash $installedFontNotice).Hash) {
        throw 'Incorrect installed Moonrise font notice'
    }
    foreach ($entry in $notices.GetEnumerator()) {
        $source = Join-Path $sources $entry.Value
        $installed = Join-Path $app "notices/$($entry.Key)"
        if ((Get-FileHash $source).Hash -ne (Get-FileHash $installed).Hash) {
            throw "Incorrect installed notice $($entry.Key)"
        }
    }
} else {
    $binary = Join-Path $app 'zenith-clips'
    $encoder = 'ffmpeg'
    $probe = 'ffprobe'
    $logName = 'data/zenith-clips/logs/zenith-clips.log'
}

function Invoke-FormaTest([string]$Name, [string[]]$Options, [string[]]$Expected) {
    $folder = Join-Path $root $Name
    $start = [Diagnostics.ProcessStartInfo]::new($binary)
    $start.UseShellExecute = $false
    $start.Environment['ZENITH_TEST_DIR'] = $folder
    $start.Environment['QT_QUICK_BACKEND'] = 'software'
    $start.WorkingDirectory = $root
    if ($IsWindows) {
        # A development installation must not supply a missing DLL or QML module.
        foreach ($key in 'QT_PLUGIN_PATH','QML2_IMPORT_PATH','QML_IMPORT_PATH','QT_QPA_PLATFORM_PLUGIN_PATH') {
            $null = $start.Environment.Remove($key)
        }
        $start.Environment['PATH'] = "$app;$env:SystemRoot\System32;$env:SystemRoot"
    } else {
        $start.Environment['QT_QPA_PLATFORM'] = 'offscreen'
    }
    foreach ($arg in (@($profileFlag,'--size','900x600') + $Options)) {
        $start.ArgumentList.Add($arg)
    }
    $process = [Diagnostics.Process]::Start($start)
    if (-not $process.WaitForExit(90000)) {
        $process.Kill($true)
        throw "Forma $Name timed out"
    }
    $log = Get-Content -Raw -LiteralPath (Join-Path $folder $logName)
    if ($process.ExitCode -ne 0 -or $log -match 'binding loop|database is locked|TypeError|ReferenceError|is not a type|Cannot assign|Unable to assign|failed to load component|Cannot load font') {
        throw "Forma $Name failed with exit code $($process.ExitCode). $log"
    }
    if ($Moonrise -and $Name -eq 'settings') {
        # Only the Moonrise branch exercises the warning palette.
        $Expected += 'selftest: warning contrast passed'
        $Expected += 'selftest: motion preference and timecode carry passed'
    }
    foreach ($marker in $Expected) {
        if (-not $log.Contains($marker)) { throw "Forma $Name missed '$marker'. $log" }
    }
    Write-Host "$profileFlag $Name passed"
    return $log
}

# Independent profiles should all run even if an earlier scenario failed.
$failures = [System.Collections.Generic.List[string]]::new()
function Test-Scenario([scriptblock]$Action) {
    try { & $Action } catch {
        $failures.Add($_.Exception.Message)
        Write-Warning $_.Exception.Message
    }
}
Test-Scenario {
    $null = Invoke-FormaTest 'welcome' @('--selftest','--welcome','--welcome-at','2','--defer-consent') @(
    'selftest: stale untouched setup blocked and choices reviewed', 'recording allowed false')
}
Test-Scenario {
    $null = Invoke-FormaTest 'settings' @('--selftest','--settings') @(
    'selftest: focused settings exit passed', 'selftest: stale settings cannot re-enable the microphone',
    'selftest: live, saved and restored palette', 'selftest: settings')
}
& $encoder -nostdin -v error -f lavfi -i testsrc2=size=480x270:rate=30 -f lavfi -i sine `
    -map 0:v -map 1:a -map 1:a -map 1:a -c:v libx264 -preset ultrafast -c:a aac -t 9 $video
if ($LASTEXITCODE -ne 0) { throw 'Failed to generate the Forma test video' }
Test-Scenario {
    $shot = Join-Path $root 'library.png'
    $null = Invoke-FormaTest 'library' @('--forma-demo','--test-clip',$video,'--shot',$shot) @('==== closed')
    if ([BitConverter]::ToString([IO.File]::ReadAllBytes($shot), 0, 8) -ne '89-50-4E-47-0D-0A-1A-0A') {
        throw 'The installed Forma library did not produce a PNG'
    }
}
foreach ($name in 'editor','still') {
    Test-Scenario {
        $options = @('--selftest','--edit','--test-clip',$video)
        if ($name -eq 'still') { $options += '--forma-still' }
        $log = Invoke-FormaTest $name $options @(
            'selftest: post-export feed, rename and audio labels passed', 'selftest: undone; the clip is as it was')
        if ($log -notmatch 'selftest: exported (.+) [0-9]+ bytes ok') { throw 'No completed export' }
        $file = Get-Item -LiteralPath $Matches[1]
        if ($file.Length -gt 20000000) { throw 'Export exceeded the Discord preset' }
        $media = & $probe -v error -show_entries stream=codec_type:format=duration -of json $file.FullName | ConvertFrom-Json
        if ($LASTEXITCODE -ne 0 -or (($media.streams.codec_type | Sort-Object) -join ',') -ne 'audio,video' -or
            [double]$media.format.duration -lt 6.1 -or [double]$media.format.duration -gt 6.5) {
            throw "Invalid Forma $name export"
        }
        Write-Host "Verified $name export with mixed audio and trimmed video"
    }
}
if ($failures.Count) { throw "$($failures.Count) installed Forma scenarios failed" }
