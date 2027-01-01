#requires -Version 7
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
$version = (Get-Content extension/manifest.json -Raw | ConvertFrom-Json).version
if ($version -notmatch '^\d+\.\d+\.\d+$' -or (& ./target/release/cw.exe version) -ne $version -or
    (Get-Item target/release/Bloodwarden.exe).VersionInfo.ProductVersion -ne $version) {
    throw 'Build both Windows binaries with the same version as the extension before packaging.'
}
$stage = "dist/$version"
$out = "dist/upload-$version"
New-Item -ItemType Directory -Path $stage, $out | Out-Null
$docs = @('README.md','README.zh-TW.md','LICENSE','NOTICE','LICENSE-APACHE','LICENSE-KEEPASS')
Copy-Item -LiteralPath $docs -Destination $stage
Copy-Item desktop/pkg/dracula/LICENSE "$stage/LICENSE-DRACULA"
Copy-Item docs "$stage/docs" -Recurse
node ./docsite/build.mjs "$stage/docsite"
if ($LASTEXITCODE -or !(Test-Path -LiteralPath "$stage/docsite/index.html" -PathType Leaf) -or
    !(Test-Path -LiteralPath "$stage/docsite/en/index.html" -PathType Leaf)) {
    throw 'Failed to build the offline guides'
}
Copy-Item target/release/Bloodwarden.exe "$stage/Bloodwarden.exe"
Copy-Item target/release/cw.exe "$stage/cw.exe"
Copy-Item extension "$stage/extension" -Recurse
git archive --format=zip --output="$stage/Bloodwarden-source.zip" HEAD
if ($LASTEXITCODE) { throw 'Failed to archive source' }

$files = @("Bloodwarden-Windows-x64-$version.zip", "Bloodwarden-extension-$version.zip")
[IO.Compression.ZipFile]::CreateFromDirectory("$PWD/$stage", "$PWD/$out/$($files[0])")
[IO.Compression.ZipFile]::CreateFromDirectory("$PWD/$stage/extension", "$PWD/$out/$($files[1])")
$sums = foreach ($file in $files) {
    $hash = (Get-FileHash "$out/$file" -Algorithm SHA256).Hash.ToLowerInvariant()
    "$hash  $file"
}
[IO.File]::WriteAllText("$PWD/$out/SHA256SUMS.txt", ($sums -join "`n") + "`n")
$sums
