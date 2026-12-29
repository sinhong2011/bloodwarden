use anyhow::{Context, Result, ensure};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use winreg::{RegKey, enums::*, types::ToRegValue};

fn matches(entry: &str, dir: &str) -> bool {
    entry
        .trim()
        .trim_matches('"')
        .trim_end_matches('\\')
        .eq_ignore_ascii_case(dir)
}
fn updated(path: &str, dir: &str, install: bool) -> String {
    if install {
        if path.split(';').any(|p| matches(p, dir)) {
            return path.into();
        }
        if path.is_empty() {
            return dir.into();
        }
        format!("{path};{dir}")
    } else {
        path.split(';')
            .filter(|p| !matches(p, dir))
            .collect::<Vec<_>>()
            .join(";")
    }
}
pub fn run(install: bool) -> Result<()> {
    let exe = std::env::current_exe()?;
    let folder = exe.parent().context("missing directory")?;
    let dir = folder.to_str().context("invalid directory")?;
    ensure!(
        !dir.contains([';', '%']) && !dir.ends_with('\\'),
        "Unsupported PATH directory"
    );
    if install {
        ensure!(
            folder.join("Bloodwarden.exe").is_file(),
            "Keep Bloodwarden.exe beside cw.exe"
        );
        for entry in folder.read_dir()? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().to_lowercase();
            ensure!(
                matches!(name.as_str(), "cw.exe" | "bloodwarden.exe")
                    || !matches!(
                        name.rsplit('.').next(),
                        Some("exe" | "cmd" | "bat" | "com" | "ps1")
                    ),
                "Place cw.exe and Bloodwarden.exe in a dedicated directory first"
            );
        }
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let env = hkcu.open_subkey_with_flags("Environment", KEY_READ | KEY_SET_VALUE)?;
    let (path, kind) = match env.get_raw_value("Path") {
        Ok(raw) => {
            ensure!(
                matches!(raw.vtype, REG_SZ | REG_EXPAND_SZ),
                "Unexpected PATH registry type"
            );
            let units = raw
                .bytes
                .chunks_exact(2)
                .map(|b| u16::from_le_bytes([b[0], b[1]]))
                .collect::<Vec<_>>();
            ensure!(raw.bytes.len() % 2 == 0);
            let path = String::from_utf16(&units)?;
            let path = path.trim_end_matches('\0');
            ensure!(!path.contains('\0'));
            (path.to_owned(), raw.vtype)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), REG_EXPAND_SZ),
        Err(e) => return Err(e.into()),
    };
    let next = updated(&path, dir, install);
    if next == path {
        return Ok(());
    }
    let (state, _) = hkcu.create_subkey(r"Software\Cwarden")?;
    let key = "TerminalPath";
    let previous = state.get_value::<String, _>(key).ok();
    ensure!(
        previous.as_ref().is_none_or(|s| matches(s, dir)),
        "Uninstall the previous cw installation first"
    );
    if install {
        ensure!(next.encode_utf16().count() < 32767);
        state.set_value(key, &dir)?;
    } else {
        ensure!(previous.is_some(), "This PATH entry is not managed by cw");
    }
    let mut raw = next.to_reg_value();
    raw.vtype = kind;
    env.set_raw_value("Path", &raw)?;
    if !install {
        state.delete_value(key)?;
    }
    let name = "Environment\0".encode_utf16().collect::<Vec<_>>();
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            name.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            200,
            std::ptr::null_mut(),
        );
    }
    Ok(())
}
#[test]
fn path_roundtrip() {
    let base = r"%TOOLS%;D:\Bloodwarden2;C:\other;";
    let dir = r"D:\Bloodwarden";
    let p = updated(base, dir, true);
    assert_eq!(updated(&p, r"d:\bloodwarden", true), p);
    assert_eq!(updated(&p, dir, false), base);
}
