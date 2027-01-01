#requires -Version 7
[CmdletBinding(DefaultParameterSetName='App')]
param(
    [string]$BloodPath = $env:BLOOD_EXE,
    [switch]$Test,
    [Parameter(ParameterSetName='Autotype')][switch]$AutotypeFixture,
    [Parameter(ParameterSetName='Ui')][switch]$UiFixture,
    [Parameter(ParameterSetName='Screens')][switch]$Screens
)
$ErrorActionPreference = 'Stop'
if (!$IsWindows) { throw 'Build Bloodwarden on Windows x64.' }
$root = Split-Path -Parent $PSScriptRoot
$desktop = Join-Path $root 'desktop'
$release = Join-Path $root 'target/release'
$fixture = if ($AutotypeFixture) { 'autotype-fixture' } elseif ($UiFixture -or $Screens) { 'ui-fixture' }
$exe = if ($Screens) { 'render-fixture.exe' } elseif ($fixture) { "$fixture.exe" } else { 'Bloodwarden.exe' }

function Resolve-BloodCompiler {
    $required = '0.0.30'
    $candidate = Get-Command -Name ($BloodPath ? $BloodPath : 'blood.exe') -CommandType Application -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if ($candidate) {
        $version = & $candidate.Source --version
        if (!$LASTEXITCODE -and $version -match ('^blood ' + [regex]::Escape($required) + '(\s|$)')) {
            return $candidate.Source
        }
    }
    if ($BloodPath) { throw "Expected Blood $required at $BloodPath." }

    # Keep the pinned Windows compiler local to this checkout.
    $dir = Join-Path $root "target/tools/blood-$required"
    $compiler = Join-Path $dir 'bin/blood.exe'
    if (!(Test-Path -LiteralPath $compiler -PathType Leaf)) {
        $url = "https://github.com/anomalyco/blood/releases/download/v$required/blood-$required-windows-x86_64.zip"
        $archive = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
        Write-Host "Downloading Blood $required to $dir"
        try {
            Invoke-WebRequest -Uri $url -OutFile $archive
            if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne 'cd2afe5aeeb4a63d72cf7800b27bb349a99b069ddbae7592852778dbf9fddbec') {
                throw 'Unexpected Blood download checksum.'
            }
            [IO.Compression.ZipFile]::ExtractToDirectory($archive, $dir)
        } finally {
            if (Test-Path -LiteralPath $archive) { Remove-Item -LiteralPath $archive }
        }
    }
    if ((Get-FileHash -LiteralPath $compiler).Hash -ne 'b140ce823490fffd26022b20d885490147b599a667d5eb3be40050dd8a7fad71') {
        throw "Unexpected Blood compiler checksum in $dir."
    }
    return $compiler
}

$blood = Resolve-BloodCompiler
$cargo = Join-Path $HOME '.cargo/bin/cargo.exe'
if (!(Test-Path -LiteralPath $cargo)) { $cargo = (Get-Command cargo.exe -ErrorAction Stop).Source }

$previousCC = $env:BLOOD_CC
Push-Location -LiteralPath $root
try {
    if (!$env:BLOOD_CC) { $env:BLOOD_CC = (Get-Command clang.exe -ErrorAction Stop).Source }
    $targets = if ($fixture) { '--features',$fixture,'--config','profile.release.package.bloodwarden.opt-level=0' } else { '--bin','cw' }
    & $cargo build --locked --release --target-dir target --lib @targets
    if ($LASTEXITCODE) { throw 'Rust build failed.' }
    $appVersion = (& $cargo metadata --format-version 1 --locked --no-deps | ConvertFrom-Json).packages[0].version
    if ($LASTEXITCODE -or $appVersion -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid Cargo version.' }

    if ($env:VSCMD_ARG_TGT_ARCH -notin 'x64','amd64' -or !$env:LIB) {
        $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio/Installer/vswhere.exe'
        $vs = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($LASTEXITCODE -or !$vs) { throw 'Install Visual Studio C++ Build Tools and a Windows SDK.' }
        & (Join-Path $vs 'Common7/Tools/Launch-VsDevShell.ps1') -Arch amd64 -HostArch amd64 -SkipAutomaticLocation
        if (!$env:LIB) { throw 'Visual Studio x64 environment initialization failed.' }
    }
    Set-Location -LiteralPath $desktop
    New-Item -ItemType Directory -Force -Path lib | Out-Null
    Copy-Item -LiteralPath "$release/bloodwarden.lib" -Destination lib -Force
    # Fetch the pinned hashes before frozen (offline) checks on a clean machine.
    $lock = (Get-FileHash package.lock).Hash
    & $blood pkg fetch
    if ($LASTEXITCODE -or $lock -ne (Get-FileHash package.lock).Hash) {
        throw 'Could not fetch the locked Blood packages.'
    }
    if ($Test) {
        & $blood check --frozen
        if ($LASTEXITCODE) { throw 'Blood check failed.' }
        & $blood test --frozen --engine native
        if ($LASTEXITCODE) { throw 'Blood tests failed.' }
    }

    $entry = if ($Screens) { 'bloodwarden.fixture.main' } else { 'bloodwarden.main' }
    & $blood build $entry --release --frozen -o "$release/$exe"
    if ($LASTEXITCODE) { throw 'Blood build failed.' }
    if ((Get-Item -LiteralPath "$release/$exe").VersionInfo.ProductVersion -ne $appVersion) {
        throw 'The Blood version in desktop/package.blood must match Cargo.toml.'
    }
    Write-Host "Built $release/$exe"
    if ($Screens -and $Test) {
        $previousMode = $env:BLOODWARDEN_UI_FIXTURE
        $artifacts = New-Item -ItemType Directory -Path (Join-Path $root '.build/ui-tests') -Force
        Push-Location -LiteralPath $artifacts.FullName
        try {
            foreach ($mode in 'exercise','light-exercise','compact-exercise','light-compact-exercise') {
                $env:BLOODWARDEN_UI_FIXTURE = $mode
                & "$release/$exe" | Out-Host
                if ($LASTEXITCODE) {
                    throw "UI scenario $mode failed at step $LASTEXITCODE in desktop/exercise.blood. Check $artifacts for an offscreen diagnostic."
                }
                Write-Host "Passed $mode"
            }
        } finally {
            Pop-Location
            $env:BLOODWARDEN_UI_FIXTURE = $previousMode
        }
    }
} finally {
    Pop-Location
    $env:BLOOD_CC = $previousCC
}
