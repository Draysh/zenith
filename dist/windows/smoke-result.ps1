# Keep the release decision independent of the machine running the checks.
function Test-ZenithUpdate {
    param([int]$ExitCode, [bool]$Installed, [bool]$Logged, [bool]$Opened, [bool]$Cleaned)
    return ($ExitCode -eq 0 -and $Installed -and $Logged -and $Opened -and $Cleaned)
}

function Test-ZenithSmoke {
    param([bool]$Updated, [bool]$Pipeline, [bool]$DaemonSaved,
          [bool]$CaptureDesktop, [bool]$Screen, [bool]$ScreenSound)
    return ($Updated -and $Pipeline -and $DaemonSaved -and
            (-not $CaptureDesktop -or ($Screen -and $ScreenSound)))
}
