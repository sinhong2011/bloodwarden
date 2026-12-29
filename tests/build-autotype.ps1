#requires -Version 7
param([string]$BloodPath = $env:BLOOD_EXE)
$ErrorActionPreference = 'Stop'
& "$PSScriptRoot/../scripts/build.ps1" -BloodPath $BloodPath -AutotypeFixture
