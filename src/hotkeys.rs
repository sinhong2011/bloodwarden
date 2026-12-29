//! Fixed Windows virtual keys and modifier combinations. No keyboard hooks.
use crate::{desktop::Command, lang::tr, tray::Tray};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use winreg::RegKey;

pub const ACTIONS: [&str; 5] = [
    "命令面板",
    "顯示 Bloodwarden",
    "鎖定所有保險庫",
    "複製新密碼",
    "自動填入",
];
const VALUES: [&str; ACTIONS.len()] = [
    "PaletteHotkey",
    "ShowHotkey",
    "LockHotkey",
    "GenerateHotkey",
    "AutoFillHotkey",
];
const MODS: [(u32, &str); 6] = [
    (MOD_CONTROL | MOD_ALT | MOD_SHIFT, "Ctrl+Alt+Shift"),
    (MOD_CONTROL | MOD_ALT, "Ctrl+Alt"),
    (MOD_CONTROL | MOD_SHIFT, "Ctrl+Shift"),
    (MOD_ALT | MOD_SHIFT, "Alt+Shift"),
    (MOD_WIN | MOD_SHIFT, "Win+Shift"),
    (MOD_WIN | MOD_ALT, "Win+Alt"),
];
pub fn action(index: usize) -> Command {
    [
        Command::GlobalPalette,
        Command::Show,
        Command::Lock,
        Command::Generate,
        Command::GlobalFill,
    ][index]
        .clone()
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Combo {
    pub mods: u32,
    pub key: u16,
}
const DEFAULTS: [Combo; ACTIONS.len()] = [
    Combo {
        mods: MODS[0].0,
        key: VK_K,
    },
    Combo { mods: 0, key: VK_W },
    Combo { mods: 0, key: VK_L },
    Combo { mods: 0, key: VK_G },
    Combo {
        mods: MODS[0].0,
        key: VK_F,
    },
];
impl Combo {
    pub fn packed(self) -> u32 {
        self.mods << 16 | u32::from(self.key)
    }
    pub fn unpack(n: u32) -> Option<Self> {
        let mods = n >> 16;
        let key = n as u16;
        if (mods == 0 || MODS.iter().any(|m| m.0 == mods)) && keys().any(|k| k == key) {
            Some(Self { mods, key })
        } else {
            None
        }
    }
    pub fn label(self) -> String {
        MODS.iter()
            .find(|m| m.0 == self.mods)
            .map(|m| format!("{}+{}", m.1, key_label(self.key)))
            .unwrap_or_default()
    }
}
fn keys() -> impl Iterator<Item = u16> {
    (VK_A..=VK_Z)
        .chain([VK_SPACE])
        .chain(VK_0..=VK_9)
        .chain(VK_F1..=VK_F11)
}
fn key_label(k: u16) -> String {
    match k {
        VK_SPACE => "Space".into(),
        VK_F1..=VK_F11 => format!("F{}", k - VK_F1 + 1),
        _ => char::from(k as u8).to_string(),
    }
}
pub struct Bindings {
    pub active: [Option<Combo>; ACTIONS.len()],
    draft: [Combo; ACTIONS.len()],
    pub titles: bool,
    message: Option<(usize, &'static str)>,
}
impl Default for Bindings {
    fn default() -> Self {
        Self {
            active: [None; ACTIONS.len()],
            draft: DEFAULTS,
            titles: false,
            message: None,
        }
    }
}
impl Bindings {
    pub fn load(&mut self, key: &RegKey) {
        self.titles = key.get_value::<u32, _>("MatchWindowTitle").unwrap_or(0) == 1;
        for (i, name) in VALUES.iter().enumerate() {
            if let Ok(n) = key.get_value::<u32, _>(name)
                && let Some(combo) = Combo::unpack(n)
            {
                self.draft[i] = combo;
            }
        }
    }
    pub fn start(&mut self, tray: &Tray) {
        for (i, combo) in self.draft.iter().enumerate() {
            if tray.bind(i, *combo) {
                self.active[i] = Some(*combo);
            }
        }
    }
    fn apply(&mut self, i: usize, tray: &Tray) {
        let next = self.draft[i];
        let previous = self.active[i];
        if !tray.bind(i, next) {
            self.message = Some((i, "快捷鍵已被占用，請選擇其他組合。"));
            return;
        }
        let result = RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
            .create_subkey(r"Software\Cwarden")
            .and_then(|(k, _)| k.set_value(VALUES[i], &next.packed()));
        if result.is_err() {
            let rollback = previous.unwrap_or(Combo { mods: 0, ..next });
            self.active[i] = if tray.bind(i, rollback) {
                previous
            } else {
                Some(next)
            };
            self.message = Some((i, "無法儲存快捷鍵設定。"));
            return;
        }
        self.active[i] = Some(next);
        self.message = None;
    }
    pub fn settings(&mut self, ui: &mut crate::blood::Ui<'_>, tray: Option<&Tray>) {
        ui.row().w_fill().items_center().children(|ui| {
            ui.text(tr("全域快捷鍵")).font_semibold();
            ui.spacer();
            if ui.button(tr("還原預設")).small().ghost().clicked() {
                self.draft = DEFAULTS;
                self.message = None;
            }
        });
        let mut modifiers = vec![(0, tr("停用"))];
        modifiers.extend(MODS);
        let choices: Vec<_> = keys().map(|k| (k, key_label(k))).collect();
        for (i, title) in ACTIONS.iter().enumerate() {
            let title = tr(title);
            ui.key(i, |ui| {
                let stacked = ui.available_width() < 475.;
                if stacked {
                    ui.text(title).w_fill().font_medium();
                }
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    if !stacked {
                        ui.text(title).w_fill().truncate().tooltip(title);
                    }
                    let draft = &mut self.draft[i];
                    let before = *draft;
                    ui.select(&mut draft.mods, &modifiers)
                        .aria_label(format!("{} · {}", title, tr("修飾鍵")))
                        .w(155);
                    ui.select(&mut draft.key, &choices)
                        .aria_label(format!("{} · {}", title, tr("按鍵")))
                        .w(89)
                        .disabled(draft.mods == 0);
                    if *draft != before {
                        self.message = None;
                    }
                    if stacked {
                        ui.spacer();
                    }
                    let changed = self.active[i] != Some(*draft);
                    if ui
                        .button(tr("套用"))
                        .disabled(tray.is_none() || !changed)
                        .clicked()
                        && let Some(tray) = tray
                    {
                        self.apply(i, tray);
                    }
                });
                if tray.is_some() && self.active[i] != Some(self.draft[i]) {
                    let label = self.active[i].map(|c| c.label()).unwrap_or_default();
                    let note = if let Some((at, text)) = self.message
                        && at == i
                    {
                        tr(text)
                    } else if self.active[i].is_none() && self.draft[i].mods != 0 && tray.is_some()
                    {
                        tr("快捷鍵尚未啟用")
                    } else {
                        ""
                    };
                    ui.text(format!(
                        "{}  {}  {}",
                        note,
                        tr("目前使用"),
                        if label.is_empty() {
                            tr("停用")
                        } else {
                            &label
                        }
                    ))
                    .text_sm()
                    .muted()
                    .w_fill();
                }
            });
        }
        let before = self.titles;
        ui.checkbox(&mut self.titles, tr("依視窗標題推薦帳號（不含瀏覽器）"));
        if before != self.titles
            && RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
                .create_subkey(r"Software\Cwarden")
                .and_then(|(k, _)| k.set_value("MatchWindowTitle", &u32::from(self.titles)))
                .is_err()
        {
            self.titles = before;
            ui.toast(tr("無法儲存快捷鍵設定。")).danger();
        }
        ui.text(tr("在任何應用程式中使用。選好組合後按該列的「套用」。"))
            .w_fill()
            .text_sm()
            .muted();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_choices() {
        assert_eq!(DEFAULTS[0].label(), "Ctrl+Alt+Shift+K");
        assert_eq!(DEFAULTS[4].label(), "Ctrl+Alt+Shift+F");
        assert!(action(4) == Command::GlobalFill);
        for (mods, _) in MODS {
            for key in keys() {
                let c = Combo { mods, key };
                assert_eq!(Combo::unpack(c.packed()), Some(c));
            }
        }
        assert!(Combo::unpack(MOD_CONTROL << 16 | u32::from(VK_K)).is_none());
        assert!(Combo::unpack(MODS[0].0 << 16 | u32::from(VK_F12)).is_none());
    }
}
