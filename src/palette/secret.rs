use super::*;
use crate::generate::Mode;

#[derive(PartialEq, Eq, Clone, Copy)]
enum Spec {
    Password(usize),
    Phrase(usize),
}
impl Spec {
    fn parse(query: &str, settings: &Generator) -> Option<Self> {
        let mut parts = query.split_whitespace();
        let head = parts.next()?.to_ascii_lowercase();
        let size = parts.next().map(str::parse::<usize>).transpose().ok()?;
        if parts.next().is_some() {
            return None;
        }
        match head.as_str() {
            "gen" | "generate" | "pwgen" | "pw" | "password" | "產生密碼" => {
                Some(Self::Password(size.unwrap_or(settings.size).clamp(8, 128)))
            }
            "passphrase" | "phrase" | "words" | "通關片語" => {
                Some(Self::Phrase(size.unwrap_or(settings.words).clamp(3, 20)))
            }
            _ => None,
        }
    }
}
pub(super) struct Generated {
    spec: Spec,
    pub value: Zeroizing<String>,
    pub reveal: bool,
}
impl Generated {
    pub fn row(&self) -> Row {
        let (title, detail) = match self.spec {
            Spec::Password(n) => (
                crate::lang::localized!("產生密碼", "Generate password", "产生密码"),
                crate::lang::localized!("{} 字元", "{} characters", "{} 字元", n),
            ),
            Spec::Phrase(n) => (
                crate::lang::localized!("產生通關片語", "Generate passphrase", "产生密码短语"),
                crate::lang::localized!("{} 個單字", "{} words", "{} 个单字", n),
            ),
        };
        Row {
            title,
            detail,
            icon: I::Shuffle,
            score: u32::MAX,
            target: Target::CopyGenerated,
        }
    }
}
impl Palette {
    pub(super) fn refresh_secret(&mut self, settings: &Generator, enabled: bool, reroll: bool) {
        let Some(spec) = Spec::parse(&self.query, settings).filter(|_| {
            enabled && !self.fill_only && matches!(self.context, None | Some(Context::App(_)))
        }) else {
            self.generated = None;
            return;
        };
        if !reroll && self.generated.as_ref().is_some_and(|g| g.spec == spec) {
            return;
        }
        let mut gen_opts = Generator {
            groups: settings.groups,
            capital: settings.capital,
            number: settings.number,
            separator: settings.separator,
            ..Default::default()
        };
        match spec {
            Spec::Password(n) => gen_opts.size = n,
            Spec::Phrase(n) => {
                gen_opts.mode = Mode::Passphrase;
                gen_opts.words = n;
            }
        }
        gen_opts.roll();
        self.generated = Some(Generated {
            spec,
            value: Zeroizing::new(gen_opts.value),
            reveal: false,
        });
    }
}
