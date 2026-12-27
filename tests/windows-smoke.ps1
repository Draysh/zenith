# Runs without Windows, a desktop, or an installation. Parse the actual
# scripts too, so syntax errors cannot leave an unused passing fixture.
$ErrorActionPreference = 'Stop'
$dist = Join-Path $PSScriptRoot '../dist/windows'
foreach ($file in Get-ChildItem $dist -Filter '*.ps1') {
    $errors = $null
    $null = [System.Management.Automation.Language.Parser]::ParseFile($file.FullName, [ref]$null, [ref]$errors)
    if ($errors) { throw "$($file.Name) failed to parse. $errors" }
}
. (Join-Path $dist 'smoke-result.ps1')
foreach ($code in @(0,1,-1)) {
    foreach ($mask in 0..15) {
        $update = Test-ZenithUpdate $code ($mask -band 1) ($mask -band 2) ($mask -band 4) ($mask -band 8)
        if ($update -ne ($code -eq 0 -and $mask -eq 15)) { throw "Incorrect update result for $code, $mask" }
    }
}
foreach ($mask in 0..63) {
    $passed = Test-ZenithSmoke ($mask -band 1) ($mask -band 2) ($mask -band 4) ($mask -band 8) ($mask -band 16) ($mask -band 32)
    # Either all six flags are true or only the three required synthetic
    # flags are true with desktop checks disabled.
    if ($passed -ne ($mask -in @(7,23,39,55,63))) { throw "Incorrect smoke result for $mask" }
}
Write-Output 'All 48 update and 64 smoke combinations passed.'

# Check the same incoming client is used even over an older installation.
$setup = Get-Content -Raw (Join-Path $dist 'zenith.iss')
$prepare = $setup.Substring($setup.IndexOf('function PrepareToInstall'))
if ($prepare -match "'status'" -or $prepare -notmatch "ExtractTemporaryFile\('zenith-quit.exe'\)" -or
    $prepare -notmatch "not Exec\(ExpandConstant\('\{tmp\}\\zenith-quit.exe'\), 'quit'" -or
    $prepare -notmatch 'or \(Code <> 0\)') {
    throw 'Setup no longer requires confirmed shutdown from the incoming client'
}
Write-Output 'Installer uses the incoming quit client without a status precondition.'
$uninstall = [regex]::Match($setup, '(?s)procedure CurUninstallStepChanged\(.*?\nend;').Value
if ($setup -match '\[UninstallRun\]' -or
    $uninstall -notmatch 'if CurUninstallStep <> usUninstall then exit;' -or
    $uninstall -notmatch "not Exec\(ExpandConstant\('\{app\}\\zenithd.exe'\), 'quit'.*ewWaitUntilTerminated, Code" -or
    $uninstall -notmatch '(?s)or \(Code <> 0\) then.*Abort;') {
    throw 'Uninstall must refuse cleanup without a successful quit reply'
}
Write-Output 'Uninstall checks the quit client before cleanup.'
