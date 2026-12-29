//! Opt-in HIBP range lookup. No vault, plaintext or master key goes to a worker.
use crate::{Item, Vault};
use std::{
    collections::HashMap,
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use uuid::Uuid;
use zeroize::Zeroizing;

type Ranges = HashMap<String, Vec<(Uuid, Zeroizing<String>)>>;
type Counts = HashMap<Uuid, u64>;
const MAX: u64 = 1024 * 1024;

fn eligible(i: &Item) -> bool {
    i.kind == 1 && !i.deleted && !i.archived && !i.get("password").is_empty()
}

fn ranges(v: &Vault) -> Ranges {
    use std::fmt::Write;
    let mut map = Ranges::new();
    for i in v.items.iter().filter(|i| eligible(i)) {
        // SHA-1 is the service's lookup format only.
        let digest = ring::digest::digest(
            &ring::digest::SHA1_FOR_LEGACY_USE_ONLY,
            i.get("password").as_bytes(),
        );
        let mut hex = Zeroizing::new(String::with_capacity(40));
        for b in digest.as_ref() {
            write!(hex, "{b:02X}").unwrap();
        }
        map.entry(hex[..5].to_owned())
            .or_default()
            .push((i.id, Zeroizing::new(hex[5..].to_owned())));
    }
    map
}
fn fetch(client: &reqwest::blocking::Client, prefix: &str) -> Option<String> {
    let response = client
        .get(format!("https://api.pwnedpasswords.com/range/{prefix}"))
        .header("Add-Padding", "true")
        .send()
        .ok()?;
    if response.status() != 200 {
        return None;
    }
    let mut body = String::new();
    response.take(MAX + 1).read_to_string(&mut body).ok()?;
    (body.len() <= MAX as usize).then_some(body)
}
fn parse(body: &str) -> Option<HashMap<String, u64>> {
    let mut results = HashMap::new();
    for line in body.lines() {
        let (suffix, count) = line.split_once(':')?;
        if suffix.len() != 35 || !suffix.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = count.trim().parse::<u64>().ok()?;
        if n > 0 {
            results.insert(suffix.to_ascii_uppercase(), n);
        }
    }
    (!results.is_empty()).then_some(results)
}
enum Event {
    Batch(Counts),
    Failed,
}
struct Job {
    events: mpsc::Receiver<Event>,
    cancel: Arc<AtomicBool>,
    counts: Counts,
    total: usize,
    done: usize,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}
#[derive(Default)]
pub struct Scan {
    job: Option<Job>,
    pub failed: bool,
}
impl Scan {
    pub fn progress(&self) -> Option<(usize, usize)> {
        self.job.as_ref().map(|j| (j.done, j.total))
    }
    pub fn cancel(&mut self) {
        self.job = None;
    }
    pub fn start(&mut self, v: &Vault) {
        self.cancel();
        self.failed = false;
        let ranges = ranges(v);
        let total = ranges.len();
        if total == 0 {
            return;
        }
        let (tx, events) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            events,
            cancel: cancel.clone(),
            counts: Counts::new(),
            total,
            done: 0,
        });
        std::thread::spawn(move || {
            let Ok(client) = reqwest::blocking::Client::builder()
                .user_agent("Bloodwarden")
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(15))
                .build()
            else {
                return;
            };
            let work = std::sync::Mutex::new(ranges.into_iter());
            std::thread::scope(|scope| {
                for _ in 0..total.min(4) {
                    scope.spawn(|| {
                        while !cancel.load(Ordering::Acquire) {
                            let Some((prefix, entries)) = work.lock().unwrap().next() else {
                                break;
                            };
                            let Some(rows) = fetch(&client, &prefix).and_then(|body| parse(&body))
                            else {
                                cancel.store(true, Ordering::Release);
                                let _ = tx.send(Event::Failed);
                                break;
                            };
                            let counts = entries
                                .into_iter()
                                .map(|(id, suffix)| {
                                    (id, rows.get(suffix.as_str()).copied().unwrap_or(0))
                                })
                                .collect();
                            if tx.send(Event::Batch(counts)).is_err() {
                                break;
                            }
                        }
                    });
                }
            });
        });
    }
    pub fn poll(&mut self, v: &mut Vault, ui: &mut crate::blood::Ui<'_>) {
        if self.job.is_none() {
            return;
        }
        ui.request_repaint_after(Duration::from_millis(150));
        self.receive(v);
    }
    fn receive(&mut self, v: &mut Vault) {
        let Some(job) = self.job.as_mut() else { return };
        loop {
            match job.events.try_recv() {
                Ok(Event::Batch(batch)) => {
                    job.counts.extend(batch);
                    job.done += 1;
                    if job.done == job.total {
                        for i in &mut v.items {
                            i.groups.breaches = job.counts.remove(&i.id);
                        }
                        self.job = None;
                        return;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                _ => {
                    self.failed = true;
                    self.job = None;
                    return;
                }
            }
        }
    }
    // A refresh may replace the entire snapshot while a request is in flight.
    pub fn refresh(&mut self, old: &Vault, new: &mut Vault) {
        if self.job.is_none() && !old.items.iter().any(|i| i.groups.breaches.is_some()) {
            return;
        }
        let mut passwords: HashMap<_, _> = old
            .items
            .iter()
            .filter(|i| eligible(i))
            .map(|i| (i.id, i))
            .collect();
        let mut changed = old.owner != new.owner;
        for i in new.items.iter_mut().filter(|i| eligible(i)) {
            i.groups.breaches = None;
            if old.owner == new.owner
                && let Some(prior) = passwords.remove(&i.id)
                && prior.get("password") == i.get("password")
            {
                i.groups.breaches = prior.groups.breaches;
            } else {
                changed = true;
            }
        }
        if changed || !passwords.is_empty() {
            self.cancel();
        }
    }
}
pub fn coverage(v: &Vault) -> (usize, usize) {
    let mut done = 0;
    let mut total = 0;
    for i in v.items.iter().filter(|i| eligible(i)) {
        total += 1;
        if i.groups.breaches.is_some() {
            done += 1
        }
    }
    (done, total)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Vault {
        let mut v = Vault::default();
        for n in 0..5 {
            let mut i = Item::new();
            i.id = Uuid::new_v4();
            i.data.insert("password", "password".into());
            i.deleted = n == 2;
            i.archived = n == 3;
            if n == 4 {
                i.kind = 2
            }
            v.items.push(i);
        }
        v
    }
    #[test]
    fn eligibility_dedup_padding_and_invalid_responses() {
        let v = fixture();
        let ranges = ranges(&v);
        assert_eq!(ranges.len(), 1);
        let rows = &ranges["5BAA6"];
        assert_eq!(rows.len(), 2);
        let sample = format!(
            "{}:0\r\n{}:23\r\n",
            "A".repeat(35),
            rows[0].1.to_lowercase()
        );
        let parsed = parse(&sample).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[rows[0].1.as_str()], 23);
        assert!(parse("").is_none());
        assert!(parse("html").is_none());
        assert!(parse(&(sample + "bad row")).is_none());
    }
    #[test]
    fn atomic_delivery_and_changed_password_invalidation() {
        let mut v = fixture();
        let mut scan = Scan::default();
        let (tx, events) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        scan.job = Some(Job {
            events,
            cancel: cancel.clone(),
            counts: Counts::new(),
            total: 2,
            done: 0,
        });
        tx.send(Event::Batch([(v.items[0].id, 123)].into()))
            .unwrap();
        scan.receive(&mut v);
        assert_eq!(coverage(&v), (0, 2));
        tx.send(Event::Failed).unwrap();
        scan.receive(&mut v);
        assert!(scan.failed && cancel.load(Ordering::Acquire));
        assert_eq!(coverage(&v), (0, 2));
        v.items[0].groups.breaches = Some(42);
        v.items[1].groups.breaches = Some(11);
        let mut new = Vault {
            items: v.items.clone(),
            ..Default::default()
        };
        new.items[0].data.insert("password", "changed".into());
        new.index();
        scan.refresh(&v, &mut new);
        assert_eq!(coverage(&new), (1, 2));
        assert!(new.items[0].groups.breaches.is_none());
        assert_eq!(new.items[1].groups.breaches, Some(11));
    }
    #[test]
    #[ignore = "public HIBP example only, opt in with BLOODWARDEN_HIBP_TEST"]
    fn public_example() {
        if std::env::var_os("BLOODWARDEN_HIBP_TEST").is_none() {
            return;
        }
        let mut v = fixture();
        let mut scan = Scan::default();
        scan.start(&v);
        for _ in 0..200 {
            scan.receive(&mut v);
            if scan.progress().is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(coverage(&v), (2, 2));
        assert!(v.items[0].groups.breaches.is_some_and(|n| n > 0));
        assert_eq!(v.items[0].groups.breaches, v.items[1].groups.breaches);
    }
}
