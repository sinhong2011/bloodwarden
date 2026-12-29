# Reuse the existing Triwarden development environment. Never reset or seed it.
[CmdletBinding()]
param([ValidateSet("Status","Start","Test","Run")][string] $Task = "Status")

$ErrorActionPreference = 'Stop'
$docker = Join-Path $env:LOCALAPPDATA 'Kiri\bin\docker.exe'
if (-not (Test-Path -LiteralPath $docker)) {
    $docker = (Get-Command docker.exe -ErrorAction Stop).Source
}
$container = 'triwarden-dev-vaultwarden-1'
$state = & $docker --context kiri inspect $container --format '{{.State.Status}}'
if ($LASTEXITCODE -ne 0) { throw 'Open Kiri and check that the triwarden-dev project is installed.' }
if ($state -ne 'running' -and $Task -ne 'Status') {
    & $docker --context kiri start $container
    if ($LASTEXITCODE -ne 0) { throw 'Kiri could not start the development vault.' }
}
$ports = & $docker --context kiri port $container 80/tcp
if ($LASTEXITCODE -ne 0 -or $ports -notcontains '127.0.0.1:18880') {
    throw "Check Kiri port binding for $container. Expected 127.0.0.1:18880."
}
$base = 'http://127.0.0.1:18880'
$version = $null
for ($attempt = 0; $attempt -lt 20; $attempt++) {
    try {
        $version = Invoke-RestMethod -Uri "$base/api/version" -TimeoutSec 3 -MaximumRedirection 0
        break
    } catch {
        if ($Task -eq 'Status' -or $attempt -eq 19) { throw }
        Start-Sleep -Seconds 1
    }
}
Write-Output "Kiri | $container | Vaultwarden $version | $base"
if ($Task -in 'Test','Run') {
    $cargo = Join-Path $HOME '.cargo\bin\cargo.exe'
    if (-not (Test-Path -LiteralPath $cargo)) { $cargo = (Get-Command cargo.exe).Source }
    Push-Location -LiteralPath $PSScriptRoot
    try {
        if ($Task -eq 'Test') {
            & $cargo test --locked --release -- --include-ignored --test-threads=1
            if ($LASTEXITCODE -ne 0) { throw "Cargo tests failed with code $LASTEXITCODE" }
            & ./scripts/build.ps1 -Test
        } else {
            & ./scripts/build.ps1
            & ./target/release/Bloodwarden.exe
        }
    } finally {
        Pop-Location
    }
}
