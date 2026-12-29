#requires -Version 7
param(
    [Parameter(Mandatory)][ValidatePattern('^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$')][string]$Version,
    [string]$NotesFile = "docs/releases/$Version.md",
    [switch]$DryRun
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location "$PSScriptRoot/.."
$tag = "v$Version"
if (git status --porcelain) { throw 'Commit all release changes first.' }
if ((git branch --show-current) -ne 'main') { throw 'Run from main.' }
git fetch origin main --tags
$sha = git rev-parse HEAD
if ($sha -ne (git rev-parse origin/main)) { throw 'Local and remote main must agree.' }
foreach ($previous in (git tag --list 'v*')) {
    if ($previous -match '^v(\d+\.\d+\.\d+)$' -and [version]$Matches[1] -ge [version]$Version) {
        throw "Version must be newer than $previous."
    }
}
if ((Get-Content extension/manifest.json -Raw | ConvertFrom-Json).version -ne $Version -or
    (Get-Content desktop/package.blood -Raw) -cnotmatch ('(?m)^\s*version:\s*"' + [regex]::Escape($Version) + '"\s*$') -or
    (cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json).packages[0].version -ne $Version) {
    throw 'Set matching Cargo, Blood and extension versions before tagging.'
}
git ls-files --error-unmatch -- $NotesFile | Out-Null
if (!(Get-Content -Raw -LiteralPath $NotesFile).Trim()) { throw 'Release notes are empty.' }
$run = gh run list --workflow ci.yml --event push --branch main --commit $sha --status success --json databaseId --jq '.[0].databaseId // empty'
if (!$run) { throw "Wait for CI on $sha to pass." }
$artifact = gh api "repos/{owner}/{repo}/actions/runs/$run/artifacts" --jq '.artifacts[] | select(.name=="windows-x64" and .expired==false) | .id'
if (!$artifact) { throw 'CI artifact missing or expired. Re-run the push workflow first.' }
Write-Host "$tag -> $sha (CI $run, artifact $artifact)"
if ($DryRun) { return }
git tag -a $tag $sha --cleanup=whitespace -F $NotesFile
git push origin "refs/tags/$tag"
