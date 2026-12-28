//! Remember destinations only. Unlock material stays in the live session.
use super::*;
use crate::lang::tr;
use anyhow::{Result, ensure};
use cpui::IconName as I;
use std::{fs, path::PathBuf};
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    },
};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Destination {
    Account { email: String, server: String },
    KeePass(PathBuf),
}
impl Destination {
    fn row(&self, ui: &mut Ui<'_>) -> bool {
        let (title, host) = self.labels();
        let full = format!("{title} · {host}");
        let icon = if matches!(self, Self::KeePass(_)) {
            I::Database
        } else {
            I::Cloud
        };
        let t = ui.theme();
        let mut picked = false;
        let (_, row) = ui
            .row()
            .w_fill()
            .h(50)
            .rounded(11)
            .items_center()
            .px(6)
            .gap(2)
            .hover(|s| s.bg(graphite::strong(t)))
            .children_with_response(|ui| {
                ui.icon(icon).size(15).text_color(t.muted_foreground);
                ui.column().w_fill().gap(0).children(|ui| {
                    let limit = ((ui.available_width() - 17.) / 7.).max(16.) as usize;
                    let title = if title.chars().count() > limit {
                        format!("{}…", title.chars().take(limit - 1).collect::<String>())
                    } else {
                        title
                    };
                    picked = ui
                        .button(title)
                        .small()
                        .ghost()
                        .aria_label(&full)
                        .tooltip(&full)
                        .clicked();
                    ui.row().w_fill().px(8).children(|ui| {
                        ui.text(host)
                            .text_size(11)
                            .muted()
                            .truncate()
                            .w_fill()
                            .tooltip(&full);
                    });
                });
            });
        if row.hovered() {
            ui.set_cursor(cpui::CursorIcon::Pointer);
        }
        picked || row.clicked()
    }
    fn from_parts(server: usize, email: &str, custom: &str, local: &local::Form) -> Self {
        if server == 4 {
            return Self::KeePass(local.path.clone());
        }
        Self::Account {
            email: email.trim().to_lowercase(),
            server: match server {
                0 => api::KIRI,
                2 => api::US,
                3 => api::EU,
                _ => custom.trim().trim_end_matches('/'),
            }
            .into(),
        }
    }
    fn labels(&self) -> (String, String) {
        match self {
            Self::Account { email, server } => (
                email.clone(),
                match server.as_str() {
                    api::US => "Bitwarden US",
                    api::EU => "Bitwarden EU",
                    api::KIRI => "Kiri",
                    _ => server.strip_prefix("https://").unwrap_or(server),
                }
                .into(),
            ),
            Self::KeePass(path) => (
                path.file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned(),
                path.parent()
                    .unwrap_or_else(|| std::path::Path::new(""))
                    .to_string_lossy()
                    .into_owned(),
            ),
        }
    }
}

pub(crate) fn dpapi(mut bytes: Vec<u8>, protect: bool) -> Result<Vec<u8>> {
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len().try_into()?,
        pbData: bytes.as_mut_ptr(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // Both calls allocate the returned buffer with LocalAlloc. The input
    // remains live for the call and no prompts are allowed on startup.
    unsafe {
        if protect {
            CryptProtectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        } else {
            CryptUnprotectData(
                &input,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )?;
        }
        ensure!(!out.pbData.is_null());
        let result = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(result)
    }
}

#[derive(Default)]
pub(crate) struct Recent {
    path: Option<PathBuf>,
    entries: Vec<Destination>,
}
impl Recent {
    pub fn open(path: PathBuf) -> Self {
        let entries = fs::read(&path)
            .ok()
            .and_then(|b| dpapi(b, false).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            path: Some(path),
            entries,
        }
    }
    fn update(&mut self, item: Destination, remember: bool) -> Result<()> {
        let mut next = self.entries.clone();
        next.retain(|x| x != &item);
        if remember {
            next.insert(0, item);
            next.truncate(12);
        }
        if next == self.entries {
            return Ok(());
        }
        if let Some(path) = &self.path {
            let data = dpapi(serde_json::to_vec(&next)?, true)?;
            if let Some(dir) = path.parent() {
                fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension(Uuid::new_v4().to_string());
            if let Err(e) = fs::write(&tmp, data).and_then(|_| fs::rename(&tmp, path)) {
                let _ = fs::remove_file(tmp);
                return Err(e.into());
            }
        }
        self.entries = next;
        Ok(())
    }
}
impl Cwarden {
    // Restore only the destination. A remembered account has no live session,
    // Hello ticket or key file until the user authenticates again.
    pub(crate) fn restore_destination(&mut self, file: Option<PathBuf>) {
        if let Some(path) = file.filter(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("kdbx"))
        }) {
            self.choose_recent_file(path);
        } else if let Some(entry) = self.recent.entries.first().cloned() {
            self.choose_recent(entry);
        }
    }
    pub(crate) fn remember_current(&mut self, keep: bool) {
        let entry = Destination::from_parts(self.server, &self.email, &self.custom, &self.local);
        if self.recent.update(entry, keep).is_err() {
            self.error = tr("無法更新最近使用清單").into();
        }
    }
    pub(crate) fn choose_recent_file(&mut self, path: PathBuf) {
        self.choose_recent(Destination::KeePass(path));
    }
    fn choose_recent(&mut self, entry: Destination) {
        if let Destination::KeePass(path) = &entry {
            if self.server == 4
                && (self.locked || self.connection.is_some())
                && self.local.matches_file(path)
            {
                return;
            }
            if let Some(index) = self.other_keepass(path) {
                self.switch(index);
                return;
            }
        }
        if let Some(i) = self.tabs.iter().position(|t| {
            (t.locked || t.connection.is_some())
                && Destination::from_parts(t.server, &t.email, &t.custom, &t.local) == entry
        }) {
            self.switch(i + usize::from(i >= self.index));
            return;
        }
        if self.locked || self.connection.is_some() {
            if !self.can_switch() {
                return;
            }
            self.new_tab();
        }
        self.password.zeroize();
        self.confirm.zeroize();
        self.code.zeroize();
        self.device_code = false;
        self.ticket = None;
        self.save_cache = false;
        self.error.clear();
        self.email.clear();
        self.custom.clear();
        self.local = Default::default();
        match entry {
            Destination::Account { email, server } => {
                self.email = email;
                self.server = match server.as_str() {
                    api::KIRI => 0,
                    api::US => 2,
                    api::EU => 3,
                    _ => {
                        self.custom = server;
                        1
                    }
                };
            }
            Destination::KeePass(path) => {
                self.server = 4;
                self.local.path = path;
                self.email = self.local.label();
            }
        }
        self.locked = true;
        self.timed_out = false;
        self.browser.unlock_options = false;
        self.epoch += 1;
    }
    pub(crate) fn other_destinations(&mut self, ui: &mut Ui<'_>) -> bool {
        let current = Destination::from_parts(self.server, &self.email, &self.custom, &self.local);
        let others: Vec<_> = self
            .recent
            .entries
            .iter()
            .filter(|entry| {
                **entry != current
                    && !self.tabs.iter().any(|t| {
                        (t.locked || t.connection.is_some())
                            && Destination::from_parts(t.server, &t.email, &t.custom, &t.local)
                                == **entry
                    })
            })
            .collect();
        if others.is_empty() {
            return false;
        }
        let mut selected = None;
        ui.sidebar_label(tr("最近使用"));
        ui.scroll()
            .w_fill()
            .h(52 * others.len().min(2) as i32)
            .children(|ui| {
                for entry in others {
                    if entry.row(ui) {
                        selected = Some(entry.clone());
                    }
                }
            });
        ui.menu_separator();
        if let Some(entry) = selected {
            self.choose_recent(entry);
            return true;
        }
        false
    }
    pub(crate) fn recent_list(&mut self, ui: &mut Ui<'_>) {
        if self.recent.entries.is_empty() {
            return;
        }
        ui.sidebar_label(tr("最近使用"));

        let mut action = None;
        for (i, item) in self.recent.entries.iter().enumerate() {
            ui.key(("recent", i), |ui| {
                ui.row().w_fill().items_center().gap(2).children(|ui| {
                    if item.row(ui) {
                        action = Some((i, true));
                    }
                    if ui
                        .button(tr("從最近使用移除"))
                        .icon(I::Close)
                        .small()
                        .ghost()
                        .icon_only()
                        .tooltip(tr("從最近使用移除"))
                        .clicked()
                    {
                        action = Some((i, false));
                    }
                });
            });
        }
        if let Some((i, select)) = action {
            let item = self.recent.entries[i].clone();
            if select {
                self.choose_recent(item);
            } else if self.recent.update(item, false).is_err() {
                self.error = tr("無法更新最近使用清單").into();
            }
        }
        ui.separator();
    }
}
