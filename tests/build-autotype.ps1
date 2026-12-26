$ErrorActionPreference='Stop'
$stage=Join-Path $PSScriptRoot '../.build/autotype'
$null=New-Item -ItemType Directory -Force -Path $stage
Copy-Item -LiteralPath "$PSScriptRoot/../Cargo.toml","$PSScriptRoot/../Cargo.lock","$PSScriptRoot/../build.rs","$PSScriptRoot/../src","$PSScriptRoot/../assets" -Destination $stage -Recurse -Force
$source=Get-Content "$stage/src/main.rs" -Raw
$source.Replace('fn main()', '#[allow(dead_code)]' + [Environment]::NewLine + 'fn normal_main()') | Set-Content "$stage/src/main.rs"
Get-Content "$PSScriptRoot/fixtures/autotype.rs" | Add-Content "$stage/src/main.rs"
Add-Content "$stage/Cargo.toml" @"
[[bin]]
name = "autotype-fixture"
path = "src/fixture.rs"
"@
Copy-Item "$stage/src/main.rs" "$stage/src/fixture.rs" -Force
cargo build --release --locked --manifest-path "$stage/Cargo.toml" --target-dir "$PSScriptRoot/../target" --bin autotype-fixture
if($LASTEXITCODE){throw 'Build failed'}
