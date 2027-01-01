# Bloodwarden and Dracula

Bloodwarden builds with Blood 0.0.30. Its [workspace](../desktop/workspace.blood) includes the [Dracula 0.6.0 core](../desktop/pkg/dracula). The [file hashes](../desktop/dracula.lock) pin this copy. Building from source needs no separate checkout or installation of Dracula.

## What changed

- [The event loop](../desktop/main.blood) uses `Pump.ordered(.IncludeHandled)` so the Rust host can arbitrate shortcuts after a control handles a key. Paste, IME commits and Enter remain ordered. The pump withholds shortcut candidates during composition.
- [Editing](../desktop/edit.blood) reuses byte-range checks, caret synchronization and scroll helpers. The app owns password masking, Unicode scalar offsets, undo rules and clearing buffers. Dracula receives no copy of the vault.
- [The view](../desktop/view.blood) reuses toggle, progress ring and floating panel components. The Rust tree builds one selectable row per folder. The 26-point disclosure button has its own action on the right. Icons align at each depth with a 16-point indent per level.
- Pane transitions last 220 ms. Control, navigation and popup transitions last 160 ms. Keys change when moving between pages or details. A search, timer or text edit keeps its key. Closing an overlay or replacing a pane drops its previous contents immediately. The app honors the Windows client-area animation preference.
- Blood excludes fully transparent controls from its input routes. A pane requesting initial focus slides into place without fading from zero. Blocking panels do the same. The command palette has its own revision counter so navigating inside it can preserve the vault search field underneath.

## How much code moved

The baseline is commit `223b5d6`. Counts include comments and blank lines in the five production Blood files. The integration column measures the first refactor before the visual changes. The final column includes motion support.

| File in desktop | Baseline | Integration | Final |
| --- | ---: | ---: | ---: |
| main.blood | 199 | 178 | 185 |
| edit.blood | 362 | 308 | 308 |
| view.blood | 254 | 186 | 191 |
| brand.blood | 23 | 18 | 18 |
| model.blood | 214 | 208 | 210 |
| **Total** | **1,052** | **898** | **912** |

The initial reduction was 154 lines (14.6%). The final reduction was 140 lines (13.3%). Excluding blank lines and full-line comments gives 956, 807 and 821 lines respectively. These are changes in app-owned source size. They exclude the Rust host, tests, fixtures, manifests and the vendored framework. The reusable core grew from 665 to 933 production lines compared with the earlier MimoTrip snapshot. A single checkout including the shared code grew overall.

## Dracula 0.6.0 verification

Blood 0.0.30 verified the same 12 locked dependencies on both machines. The workspace passed the frozen check and lint on Windows x64 and Apple M1 Pro.

- Windows passed 217 native tests and skipped one macOS-only Core Text test. The isolated Rust UI fixture passed all four interaction scenarios in both themes at 1190×800 and 960×640.
- The M1 Pro built the original Blood sources for arm64 with the [synthetic scene host](../scripts/mac-replay/scene.c). All 217 applicable native tests passed. Blood skipped one Windows-only DirectWrite font test. The SF Symbols replay built both entry points and captured 31 fixture scenes and one main-loop frame.

The Mac host replays immutable Windows fixtures. It does not port the Windows Rust backend, connect to a real vault, or validate browser integration or clipboard operations.

## Original migration results

Before visual changes, 22 paired Windows captures matched the baseline exactly. Dynamic OTP countdowns were compared in the same second. Apple Silicon replay matched all 24 original fixture images and the main-loop image. A redo test used Ctrl+Y on both platforms. It now uses the platform command modifier with Shift+Z. The deliberate navigation and motion changes were checked separately.

| Final check | Result |
| --- | --- |
| Windows x64 | Release GUI and CLI built. Blood check and lint passed. All 49 native tests passed, including 22 app tests and 27 shared tests. |
| Windows synthetic interaction | All four runs passed across light and dark themes at 1190×800 and 960×640. Includes input before the first animation tick, quick actions, focus after Escape, lock and masked Unicode editing. |
| Rust host | Seven targeted tests passed for popups, masked fields, the folder tree and command palette. The full Rust suite was outside this run. |
| Apple M1 Pro | All 49 native tests passed. The renderer produced 27 synthetic scenes and one main-loop capture. The latter completed three host ticks and reported 302 bounds. |
| Standalone Dracula | Windows passed 33 tests. The Mac passed 32 and skipped one Windows-only tray test. |

## Reproduce

From the Bloodwarden root on Windows x64, use the existing build and offscreen interaction tools.

```powershell
./scripts/build.ps1 -Test
./scripts/build.ps1 -Screens -Test
```

To refresh the local framework, run the [Dracula 0.6.0 CLI](https://github.com/sinhong2011/dracula/releases/tag/v0.6.0) from the Bloodwarden root. Review the package and lock changes, then repeat the app tests.

```powershell
dracula update --project desktop
```

For Apple Silicon, use the [replay tool](../scripts/mac-replay/replay.py) with Python 3.10 or newer. In an x64 Visual Studio developer PowerShell at the Bloodwarden root, export to a fresh directory. The exporter builds an isolated `ui-fixture` library, checks its marker and requires the synthetic startup token.

```powershell
python scripts/mac-replay/replay.py export .build/mac-ui
```

Copy the contents of that directory to an empty scratch directory on the Mac. With Xcode Command Line Tools and Blood 0.0.30 on PATH, run the following command there.

```sh
python3 replay.py verify
```

Inspect `after.json` and `after/capture/`. Use the optional `--baseline COMMIT` on export only when expecting identical images. The comparison exits with a difference for intentional design changes too.
