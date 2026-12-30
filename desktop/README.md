# Bloodwarden desktop

Run `./scripts/build.ps1 -Test` from the repository root on Windows x64. The script builds the Rust static library, verifies the pinned Blood packages, runs the native UI tests and links the application. The [build guide](../README.md#build-and-test) also covers rendering with synthetic data.

The [Dracula integration notes](../docs/DRACULA.md) cover the pinned local package, input and motion rules, test results and Apple Silicon UI replay.

## Where to make changes

| Area | Files |
| --- | --- |
| Window, ordered input and repaint loop | [main.blood](main.blood) and [shell.rs](../src/blood/shell.rs) |
| Blood scene, controls, icons, layers and accessibility | [view.blood](view.blood) and [brand.blood](brand.blood) |
| Text selection, notes and password editing | [edit.blood](edit.blood) |
| Screen state and actions | [lib.rs](../src/lib.rs), [view.rs](../src/view.rs) and feature modules in `src` |
| Rust view construction and virtual lists | [widgets.rs](../src/blood/widgets.rs), [controls.rs](../src/blood/controls.rs) and [scene.rs](../src/blood/scene.rs) |
| Shared scene format and events | [model.blood](model.blood) and [runtime.rs](../src/blood/runtime.rs) |

## Interface language

The General settings pane offers 繁體中文, 简体中文 and English. Ctrl+K → Language shows the next language and cycles through all three. The notification icon menu reads the same setting on every open. The left-click panel uses the normal UI catalogue. The native host stores a canonical language tag in its existing per-user Language value.

Blood resolves the initial preference with Dracula before the first host tick. Field 39 exposes the saved tag (or the active language after startup). Event 14 returns the canonical tag once, so existing zh-TW preferences keep working. Native app labels and formatted templates are translated before composing the scene. Only explicit interface strings are eligible. Blood uses Dracula to provide names for otherwise unlabelled controls without reading their contents.

Use fixture prefixes zh-, zh-Hans- or no prefix for Traditional Chinese, Simplified Chinese or English. Run the isolated Rust locale tests with `cargo test --locked --lib i18n_ -- --include-ignored --test-threads=1`.

## Frame and input handling

Blood calls `bw_init` before opening a window. Native browser messaging and CLI requests can finish at this point. Interactive mode uses one native window. The Rust host saves the previous view's size, position and scroll state when showing settings, the command palette or an approval prompt.

Each tick processes background work and returns 0 for an unchanged model, 1 for a fresh scene or 2 to exit. The model is a flat list in preorder. Each node's `end` is the index immediately after its descendants. Use stable keys when rendering repeated items so focus and edits follow the item during filtering or sorting. Blood lays out the scene and reports bounds, scroll offsets and focus to the host.

Keep event codes and field numbers synchronized across both sides of the interface. Text and image buffers are borrowed for the duration of one call. For masked fields Blood receives bullets and returns only the replacement text and a range in Unicode scalar indices. Passwords bypass undo history, including while revealed. Notes support multiline paste, splitting and joining, with selection and undo scoped to a line.

From the repository root, run `./scripts/build.ps1 -Screens -Test` to run [the offscreen interaction sequence](exercise.blood) in both themes at regular and compact widths. A failed step returns its number and writes `.build/ui-tests/exercise-failure.png` using synthetic data.

Use [interaction_tests.blood](interaction_tests.blood) for native scene behavior and the [Rust harness](../src/blood/test.rs) for application flows. The [offscreen renderer](fixture.blood) requires the separately compiled synthetic fixture and uses the same view code as the app.
