//! Local generation shared by the desktop UI and the standalone CLI.
use rand::{
    Rng, SeedableRng,
    rngs::{OsRng, StdRng},
    seq::{IndexedRandom, SliceRandom},
};
use std::sync::LazyLock;
use zeroize::Zeroizing;

static WORDS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    include_str!("../assets/eff_large_wordlist.txt")
        .lines()
        .filter_map(|s| s.split_once('\t').map(|(_, w)| w))
        .collect()
});

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Password,
    Passphrase,
    Pin,
    Username,
}
pub struct Generator {
    pub mode: Mode,
    pub size: usize,
    pub words: usize,
    pub digits: usize,
    pub separator: &'static str,
    pub capital: bool,
    pub number: bool,
    pub username: u8,
    pub address: String,
    pub groups: [bool; 4],
    pub value: String,
}
impl Default for Generator {
    fn default() -> Self {
        Self {
            mode: Mode::Password,
            size: 20,
            words: 6,
            digits: 6,
            separator: "-",
            capital: false,
            number: false,
            username: 0,
            address: String::new(),
            groups: [true; 4],
            value: String::new(),
        }
    }
}
impl Generator {
    pub fn roll(&mut self) {
        use zeroize::Zeroize;
        self.value.zeroize();
        let mut rng = StdRng::from_rng(&mut rand::TryRngCore::unwrap_err(OsRng));
        self.value = match self.mode {
            Mode::Password => {
                let sets: [&[u8]; 4] = [
                    b"abcdefghijkmnopqrstuvwxyz",
                    b"ABCDEFGHJKLMNPQRSTUVWXYZ",
                    b"23456789",
                    b"!@#$%&*+-=?_",
                ];
                let mut chars = Vec::new();
                let mut alphabet = Vec::new();
                for (set, on) in sets.into_iter().zip(self.groups) {
                    if on {
                        alphabet.extend_from_slice(set);
                        chars.push(*set.choose(&mut rng).unwrap());
                    }
                }
                if !alphabet.is_empty() {
                    while chars.len() < self.size.clamp(8, 128) {
                        chars.push(*alphabet.choose(&mut rng).unwrap());
                    }
                    chars.shuffle(&mut rng);
                }
                String::from_utf8(chars).unwrap()
            }
            Mode::Pin => (0..self.digits.clamp(4, 16))
                .map(|_| char::from(rng.random_range(b'0'..=b'9')))
                .collect(),
            Mode::Username if self.username != 0 => {
                let tag: String = (0..8)
                    .map(|_| {
                        char::from(
                            *b"abcdefghijkmnpqrstuvwxyz23456789"
                                .choose(&mut rng)
                                .unwrap(),
                        )
                    })
                    .collect();
                let value = self.address.trim();
                if value.chars().any(char::is_whitespace) {
                    return;
                }
                let (prefix, domain) = if self.username == 1 {
                    let Some((local, domain)) = value.split_once('@') else {
                        return;
                    };
                    let local = local.split('+').next().unwrap_or_default();
                    if local.is_empty() {
                        return;
                    }
                    (format!("{local}+"), domain)
                } else {
                    (String::new(), value.trim_start_matches('@'))
                };
                if domain.contains('@')
                    || !domain.contains('.')
                    || domain.split('.').any(str::is_empty)
                {
                    return;
                }
                format!("{prefix}{tag}@{domain}")
            }
            Mode::Passphrase | Mode::Username => {
                let count = if self.mode == Mode::Username {
                    1
                } else {
                    self.words.clamp(3, 20)
                };
                let number_at = rng.random_range(0..count);
                let mut result = String::new();
                for n in 0..count {
                    if n > 0 {
                        result.push_str(self.separator);
                    }
                    let word = *WORDS.choose(&mut rng).expect("bundled word list");
                    if self.capital {
                        result.push_str(&word[..1].to_ascii_uppercase());
                        result.push_str(&word[1..]);
                    } else {
                        result.push_str(word)
                    }
                    if self.number && n == number_at {
                        for _ in 0..if count == 1 { 4 } else { 1 } {
                            result.push(char::from(rng.random_range(b'0'..=b'9')));
                        }
                    }
                }
                result
            }
        }
    }
    pub fn fresh() -> Zeroizing<String> {
        let mut g = Self::default();
        g.roll();
        Zeroizing::new(g.value)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generated_formats() {
        assert_eq!(WORDS.len(), 7776);
        assert!(WORDS.iter().all(|w| !w.is_empty() && w.is_ascii()));
        let mut g = Generator {
            mode: Mode::Passphrase,
            separator: " ",
            ..Default::default()
        };
        g.roll();
        assert_eq!(g.value.split_whitespace().count(), 6);
        g.mode = Mode::Pin;
        g.roll();
        assert_eq!(g.value.len(), 6);
        assert!(g.value.bytes().all(|b| b.is_ascii_digit()));
        g.mode = Mode::Username;
        g.username = 1;
        g.address = "test+tag@example.org".into();
        g.roll();
        assert!(g.value.starts_with("test+") && g.value.ends_with("@example.org"));
        g.address = "invalid".into();
        g.roll();
        assert!(g.value.is_empty());
        assert_eq!(Generator::fresh().len(), 20);
    }
}
