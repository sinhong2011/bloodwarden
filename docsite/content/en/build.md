# Build from source
Build the Bloodwarden desktop app and its command-line tool on Windows x64 with PowerShell 7.

## Prepare the toolchain

Install Git, Visual Studio C++ Build Tools, the Windows SDK, Clang and the Rust 1.93.0 MSVC toolchain. The extension tests and documentation site use Node.js 24.

```powershell
git clone https://github.com/sinhong2011/bloodwarden.git
cd bloodwarden
./scripts/build.ps1 -Test
```

The build looks for Blood 0.0.30 on PATH. If it cannot find that version, it uses a verified copy in `target/tools`, downloading it if needed. To choose an existing installation, set `$env:BLOOD_EXE` to the full path of its `blood.exe`.

## Launch the app

Run these commands from the repository root after the build completes.

```powershell
./target/release/cw.exe version
./target/release/Bloodwarden.exe
```

## Check the interface

```powershell
./scripts/build.ps1 -Screens -Test
```

The offscreen checks use synthetic data and exercise both themes at two window sizes. For a failed interaction, compare the step in `desktop/exercise.blood` with the image in `.build/ui-tests/`.

## Build the docs

```powershell
node docsite/build.mjs
node --test docsite/test.mjs
```

Open `dist/docsite/en/index.html` in a browser. To read the guides on another computer, copy the whole `dist/docsite` folder.
