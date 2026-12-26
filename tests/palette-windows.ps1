#requires -Version 7
# Run locally on an interactive Windows desktop after cargo build --release.
# Launch a separate, locked copy. Never send commands to the installed app.
param([string]$Bin = "$PSScriptRoot/../target/release")
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ("Cwarden-palette-" + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $root
$exe = Join-Path $root 'Cwarden.exe'
$cli = Join-Path $root 'cw.exe'
Copy-Item "$Bin/cwarden.exe" $exe
Copy-Item "$Bin/cw.exe" $cli
function Wait-CwardenView([bool]$Main, [bool]$Panel) {
    for ($n = 0; $n -lt 30; $n++) {
        Start-Sleep -Milliseconds 150
        $state = & $cli status 2>$null | ConvertFrom-Json
        if ($null -eq $state) { continue }
        if ($state.unlocked) { throw 'Unexpected unlocked test vault' }
        if ($Panel -and $state.visible) { throw 'Palette raised the hidden main window' }
        if ($state.visible -eq $Main -and $state.floating -eq $Panel -and $state.palette -eq $Panel) { return }
    }
    throw "Expected main=$Main, floating=$Panel"
}
$process = Start-Process $exe -WindowStyle Hidden -PassThru
try {
    Wait-CwardenView $true $false
    & $cli hide
    Wait-CwardenView $false $false
    & $cli palette
    Wait-CwardenView $false $true
    Start-Sleep -Milliseconds 450
    Wait-CwardenView $false $true
    & $cli lock
    Wait-CwardenView $false $false
    & $cli show
    Wait-CwardenView $true $false
    Write-Host 'PASS standalone palette leaves the main window hidden and closes on lock'
} finally {
    $process.Refresh()
    if (!$process.HasExited -and $process.Path -eq $exe) {
        if (!$process.CloseMainWindow() -or !$process.WaitForExit(2000)) {
            # Only the throwaway process created above, even with hide-on-close enabled.
            if (!$process.HasExited -and $process.Path -eq $exe) { $process.Kill(); $process.WaitForExit() }
        }
    }
    if ($process.HasExited) {
        Remove-Item -LiteralPath $exe,$cli
        [IO.Directory]::Delete($root)
    }
}
