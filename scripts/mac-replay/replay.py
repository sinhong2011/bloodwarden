"""Replay Bloodwarden's synthetic Windows scenes on Apple Silicon.

Run "python replay.py export OUT [--baseline COMMIT]" at the Windows repo
root in an x64 VS developer shell. Transfer OUT to a Mac, cd there, then run
"python3 replay.py verify". Requires Python 3.10+, Blood 0.0.30 and Xcode CLT.
The optional baseline uses the exact same synthetic scene files as the candidate.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import re
import shutil
import struct
import subprocess
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
MODES = """vault light-vault compact light-compact-vault zh-vault zh-light-compact-vault
palette zh-palette developer signin compact-signin zh-compact-locked edit
zh-compact-edit generator codes health light-compact-general zh-light-compact-security
shortcuts compact-server browser accounts zh-light-compact-about tree light-tree zh-compact-tree
zh-Hans-compact-tree zh-Hans-general zh-Hans-signin zh-Hans-palette""".split()

# src/blood/style.rs assigns Windows private-use characters to IconName.
# Keep the original scene bytes, keys and styles. Render the corresponding
# SF Symbols only while compiling the disposable Apple Silicon test copy.
SYMBOLS = {
    0xe700: "sidebar.left", 0xe70d: "chevron.down", 0xe70f: "pencil",
    0xe710: "plus", 0xe711: "xmark", 0xe712: "ellipsis", 0xe713: "gearshape",
    0xe715: "envelope", 0xe716: "person.2", 0xe71b: "link", 0xe71c: "line.3.horizontal.decrease",
    0xe721: "magnifyingglass",
    0xe723: "paperclip", 0xe72c: "arrow.clockwise", 0xe72e: "lock", 0xe734: "star",
    0xe73e: "checkmark", 0xe74a: "arrow.up", 0xe74b: "arrow.down", 0xe74d: "trash",
    0xe753: "cloud", 0xe756: "terminal", 0xe76b: "chevron.left", 0xe76c: "chevron.right",
    0xe774: "globe", 0xe77b: "person", 0xe7a7: "arrow.uturn.backward", 0xe7b3: "eye",
    0xe7b8: "archivebox", 0xe7ba: "exclamationmark.triangle", 0xe7c3: "doc", 0xe7e8: "power",
    0xe80a: "square.grid.2x2", 0xe81e: "square.3.layers.3d", 0xe896: "arrow.down.to.line",
    0xe8a0: "sidebar.right", 0xe8a5: "doc.text", 0xe8ab: "arrow.left.arrow.right",
    0xe8b1: "shuffle", 0xe8b7: "folder", 0xe8c7: "creditcard", 0xe8c8: "doc.on.doc",
    0xe8cb: "chevron.up.chevron.down", 0xe8d7: "key", 0xe8f4: "folder.badge.plus",
    0xe916: "timer", 0xe921: "minus", 0xe922: "square", 0xe923: "square.on.square",
    0xe943: "chevron.left.forwardslash.chevron.right", 0xe946: "info.circle",
    0xe968: "server.rack", 0xea18: "checkmark.shield", 0xea8f: "bell",
    0xeb5e: "wifi.slash", 0xeb9f: "photo", 0xed1a: "eye.slash",
}


def use_mac_symbols(src):
    view = src/"view.blood"
    original = view.read_text("utf8")
    text = "v.text_box(n.key, n.text, dimension(n.w), dimension(n.h), st)"
    if original.count(text) != 1:
        raise RuntimeError("Review the macOS icon adapter for the updated Blood view")
    icon = """if n.kind == ICON {
            let size = ui.Size { w:n.w.to_f32(), h:n.h.to_f32() }
            v.icon_styled(n.key, replay_symbol(n.text), size, ui.IconSpec {}, st)
        } else { """ + text + " }"
    lookup = "\nfn replay_symbol(glyph: str) -> str {\n"
    for code, symbol in SYMBOLS.items():
        lookup += f'    if glyph == "{chr(code)}" {{ return "{symbol}" }}\n'
    lookup += '    "circle"\n}\n'
    view.write_text(original.replace(text, icon) + lookup, "utf8")


def compile_exporter(work):
    # This temporary Cargo target is never shared with a release build.
    cargo = shutil.which("cargo.exe") or Path.home()/".cargo/bin/cargo.exe"
    subprocess.run([cargo, "build", "--locked", "--release", "--lib", "--no-default-features",
                    "--features", "ui-fixture", "--target-dir", work/"target", "--config",
                    "profile.release.package.bloodwarden.opt-level=0"], check=True)
    lib = work/"target/release/bloodwarden.lib"
    if b"BLOODWARDEN_UI_FIXTURE" not in lib.read_bytes():
        raise RuntimeError("Refusing to link a non-fixture host")
    manifest = Path("desktop/package.blood").read_text("utf8")
    windows = re.search(r'\btarget:\s*"windows"[^}]*?\blibs:\s*\[([^]]+)\]', manifest)
    if not windows:
        raise RuntimeError("Missing Windows link libraries in desktop/package.blood")
    libs = re.findall(r'"(\w+)"', windows[1])
    subprocess.run(["clang-cl", "/nologo", "/MD", "/O2", "/DBW_FIXTURE_EXPORT",
                    HERE/"scene.c", "/Fe:export.exe", lib, "/link", *(s+".lib" for s in libs)],
                   cwd=work, check=True)


def export_frames(work, frames):
    frames.mkdir()
    env = dict(os.environ, APPDATA=str(work), LOCALAPPDATA=str(work), USERPROFILE=str(work),
               TEMP=str(work), TMP=str(work))
    for mode in MODES:
        data = subprocess.check_output([work/"export.exe"], cwd=work, timeout=30,
                                       env=dict(env, BLOODWARDEN_UI_FIXTURE=mode))
        if not data.startswith(b"BWFX2\0") or len(data) > 16*1024*1024:
            raise RuntimeError("Invalid synthetic frame for "+mode)
        (frames/f"{mode}.bwf").write_bytes(data)


def export(out, baseline):
    if os.name != "nt" or not Path("desktop/package.blood").is_file():
        raise SystemExit("Run export at the Bloodwarden root in Windows x64 developer PowerShell")
    style = Path("src/blood/style.rs").read_text("utf8").split("icons! {",1)[1].split("}",1)[0]
    missing = {int(value,16) for value in re.findall(r":\s*0x([0-9a-fA-F]+)",style)} - SYMBOLS.keys()
    if missing:
        raise RuntimeError(f"Missing Mac symbol names for {sorted(map(hex, missing))}")
    out.mkdir(parents=True)
    for file in ("scene.c", "replay.py"):
        shutil.copyfile(HERE/file, out/file)
    if baseline:
        ref = subprocess.check_output(["git", "rev-parse", "--verify", "--end-of-options",
                                       baseline+"^{commit}"], text=True).strip()
        archive = subprocess.check_output(["git", "archive", "--format=zip", ref+":desktop"])
        with zipfile.ZipFile(io.BytesIO(archive)) as z:
            z.extractall(out/"before", [name for name in z.namelist()
                         if name.endswith((".blood",".ico",".lock",".c")) or name == "pkg/dracula/LICENSE"])
    for folder in ("", "pkg/dracula"):
        dest = out/"after"/folder
        dest.mkdir(parents=True, exist_ok=True)
        for file in (Path("desktop")/folder).iterdir():
            if file.is_file() and (file.suffix in {".blood", ".ico", ".lock", ".c"} or file.name == "LICENSE"):
                shutil.copyfile(file, dest/file.name)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp).resolve()
        compile_exporter(work)
        export_frames(work, out/"frames")
    print("Copy the contents of", out, "to an empty scratch directory on the Mac.")


def render(root, stem, binary, main):
    directory = root/"capture"
    directory.mkdir(exist_ok=True)
    report = {}
    for mode in [*MODES, "launch"]:
        with tempfile.TemporaryDirectory() as tmp:
            work = Path(tmp)
            source = "vault" if mode == "launch" else mode
            shutil.copyfile(HERE/"frames"/f"{source}.bwf", work/"scene.bwf")
            cmd = [binary] if mode != "launch" else [
                main, "--headless-render", "fixture.png", "--frames", "2"]
            process = subprocess.run(cmd, cwd=work, timeout=30, capture_output=True,
                env=dict(HOME=tmp, CFFIXED_USER_HOME=tmp, TMPDIR=tmp, PATH="/usr/bin:/bin",
                         LANG="en_US.UTF-8"))
            match = re.search(rb"BW_REPLAY ticks=(\d+) bounds=(\d+)", process.stderr)
            if process.returncode or not match or int(match[1]) < 2 or not int(match[2]):
                raise RuntimeError(f"{mode} did not exercise the UI host: {process.stderr[-400:]}")
            if mode == "launch":
                print((process.stdout+process.stderr).decode(errors="replace"))
            image = (work/"fixture.png").read_bytes()
            width, height = struct.unpack_from(">II", image, 16)
            if image[:8] != b"\x89PNG\r\n\x1a\n" or min(width,height) <= 50:
                raise RuntimeError("Invalid PNG for "+mode)
            (directory/f"{mode}.png").write_bytes(image)
            report[mode] = [width, height, hashlib.sha256(image).hexdigest()]
    (HERE/f"{stem}.json").write_text(json.dumps(report,indent=2)+"\n")
    print(stem, len(report), "captures,", len({v[-1] for v in report.values()}), "unique images")
    return report


def verify():
    if platform.system() != "Darwin" or platform.machine() != "arm64":
        raise SystemExit("Verify requires Apple Silicon macOS")
    os.environ.update(BLOOD_TOOLCHAIN="local", MACOSX_DEPLOYMENT_TARGET="15.0")
    compiler = os.environ.get("BLOOD_EXE","blood")
    reports = []
    for stage in ("before","after") if (HERE/"before").is_dir() else ("after",):
        root = HERE/stage
        # Only write to an isolated copy of the app. Never link this into a release.
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp)/"desktop"
            shutil.copytree(root, src, ignore=shutil.ignore_patterns("lib", "capture", ".blood*"))
            use_mac_symbols(src)
            (src/"lib").mkdir()
            subprocess.run(["xcrun","clang","-std=c11","-O2","-Wall","-Werror","-c",HERE/"scene.c",
                            "-o","lib/scene.o"], cwd=src, check=True)
            subprocess.run(["xcrun","ar","rcs","lib/libbloodwarden.a","lib/scene.o"], cwd=src, check=True)
            subprocess.run([compiler,"pkg","fetch"], cwd=src, check=True)
            subprocess.run([compiler,"check","--frozen"], cwd=src, check=True)
            for name,entry in (("main","bloodwarden.main"), ("fixture","bloodwarden.fixture.main")):
                subprocess.run([compiler,"build","--release","--frozen",entry,"-o",Path(tmp)/name],
                               cwd=src, check=True)
            reports.append(render(root,stage,Path(tmp)/"fixture",Path(tmp)/"main"))
            if stage == "after":
                subprocess.run([compiler,"test","--engine","native","--frozen"], cwd=src, check=True)
    if len(reports) == 2:
        changed = [k for k in reports[0] if reports[0][k] != reports[1][k]]
        if changed:
            raise SystemExit("Changed PNGs: "+", ".join(changed))
        print(f"All {len(MODES)} fixture images and the main-loop image match exactly.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    create = commands.add_parser("export")
    create.add_argument("out", type=Path, help="new directory for the portable test bundle")
    create.add_argument("--baseline", help="optional Git revision for visual comparison")
    commands.add_parser("verify")
    args = parser.parse_args()
    if args.command == "export":
        export(args.out.resolve(), args.baseline)
    else:
        verify()
