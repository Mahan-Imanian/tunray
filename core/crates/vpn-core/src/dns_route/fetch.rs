// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Fetches numbered blocks through resolvers, slowly enough not to be cut off, and goes on where it stopped.

use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use futures::StreamExt;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpStream, UdpSocket};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use super::list::{GROUP, MAX_LIST, Package};
use super::wire::{self, Answer};

const PATIENCE: Duration = Duration::from_secs(5);
/// The shortest and longest pause between two questions.
const FASTEST: Duration = Duration::from_millis(100);
const SLOWEST: Duration = Duration::from_secs(1);
/// How often one block is asked for before the network counts as gone.
const TRIES: usize = 8;
/// How often a group may come back wrong. Each time it goes to other resolvers.
const WRONG: usize = 4;
const GROUPS_AT_ONCE: usize = 2;

/// Asks one resolver, by its number, for the text of a name. `None` when the name has none.
pub trait Ask: Sync {
    fn resolvers(&self) -> usize;
    fn ask(&self, resolver: usize, name: &str) -> impl Future<Output = Result<Option<Vec<u8>>>> + Send;
}

/// Plain DNS. An answer too big for a packet comes over TCP, and so does everything while UDP stays silent.
pub struct Plain {
    at: Vec<SocketAddr>,
    /// Questions in a row that UDP left without an answer.
    silent: AtomicUsize,
}

/// After this many, TCP is asked straight away.
const SILENT: usize = 3;
/// How often UDP gets another try after that.
const AGAIN: usize = 50;

impl Plain {
    pub fn new(at: Vec<SocketAddr>) -> Self {
        Self { at, silent: AtomicUsize::new(0) }
    }
}

async fn over_udp(at: SocketAddr, id: u16, name: &str, q: &[u8]) -> Result<Answer> {
    let socket = UdpSocket::bind(if at.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" }).await?;
    socket.connect(at).await?;
    socket.send(q).await?;
    let mut buf = vec![0; 4096];
    loop {
        let n = socket.recv(&mut buf).await?;
        // A packet that answers something else is somebody guessing, so the wait goes on.
        if n < 12 || buf[..2] != q[..2] {
            continue;
        }
        return wire::answer(id, name, &buf[..n]);
    }
}

async fn over_tcp(at: SocketAddr, id: u16, name: &str, q: &[u8]) -> Result<Answer> {
    let mut s = TcpStream::connect(at).await?;
    s.write_all(&[&(q.len() as u16).to_be_bytes()[..], q].concat()).await?;
    let mut buf = vec![0; s.read_u16().await? as usize];
    s.read_exact(&mut buf).await?;
    wire::answer(id, name, &buf)
}

impl Ask for Plain {
    fn resolvers(&self) -> usize {
        self.at.len()
    }

    async fn ask(&self, resolver: usize, name: &str) -> Result<Option<Vec<u8>>> {
        let at = self.at[resolver];
        let id = rand::random();
        let q = wire::question(id, name)?;
        let silent = self.silent.load(Ordering::Relaxed);
        if silent < SILENT || silent.is_multiple_of(AGAIN) {
            match tokio::time::timeout(PATIENCE, over_udp(at, id, name, &q)).await {
                Ok(answer) => {
                    self.silent.store(0, Ordering::Relaxed);
                    match answer? {
                        Answer::Truncated => {}
                        Answer::Text(t) => return Ok(Some(t)),
                        _ => return Ok(None),
                    }
                }
                Err(_) => drop(self.silent.fetch_add(1, Ordering::Relaxed)),
            }
        } else {
            self.silent.fetch_add(1, Ordering::Relaxed);
        }
        match tokio::time::timeout(PATIENCE, over_tcp(at, id, name, &q)).await.context("no answer over TCP")?? {
            Answer::Text(t) => Ok(Some(t)),
            _ => Ok(None),
        }
    }
}

/// Spaces the questions out, further when answers go missing.
struct Pace {
    next: tokio::sync::Mutex<Instant>,
    pause_us: AtomicU64,
}

impl Pace {
    fn new() -> Self {
        Self { next: tokio::sync::Mutex::new(Instant::now()), pause_us: AtomicU64::new(FASTEST.as_micros() as u64) }
    }

    async fn turn(&self) {
        let at = {
            let mut next = self.next.lock().await;
            let at = (*next).max(Instant::now());
            *next = at + Duration::from_micros(self.pause_us.load(Ordering::Relaxed));
            at
        };
        tokio::time::sleep_until(at).await;
    }

    fn heard(&self, answered: bool) {
        let _ = self.pause_us.try_update(Ordering::Relaxed, Ordering::Relaxed, |p| {
            let p = if answered { p * 98 / 100 } else { p * 5 / 4 };
            Some(p.clamp(FASTEST.as_micros() as u64, SLOWEST.as_micros() as u64))
        });
    }
}

pub struct Fetcher<A> {
    ask: A,
    zone: String,
    pace: Pace,
    /// Moves on with every question, so the resolvers share the work.
    turn: AtomicUsize,
}

impl<A: Ask> Fetcher<A> {
    pub fn new(ask: A, zone: &str) -> Result<Self> {
        if ask.resolvers() == 0 {
            bail!("there is no resolver to ask");
        }
        Ok(Self { ask, zone: zone.into(), pace: Pace::new(), turn: AtomicUsize::new(0) })
    }

    /// One record, from whichever resolver answers. `None` when they agree that it doesn't exist.
    async fn text(&self, name: &str) -> Result<Option<Vec<u8>>> {
        let name = format!("{name}.{}", self.zone);
        let mut missing = 0;
        let mut last = None;
        for _ in 0..TRIES {
            self.pace.turn().await;
            let resolver = self.turn.fetch_add(1, Ordering::Relaxed) % self.ask.resolvers();
            let r = self.ask.ask(resolver, &name).await;
            self.pace.heard(r.is_ok());
            match r {
                Ok(Some(t)) => return Ok(Some(t)),
                Ok(None) => {
                    missing += 1;
                    if missing >= self.ask.resolvers().min(3) {
                        return Ok(None);
                    }
                }
                Err(e) => last = Some(e),
            }
        }
        match last {
            Some(e) => Err(e.context("the resolvers stopped answering")),
            None => Ok(None),
        }
    }

    async fn block(&self, set: &str, n: u64) -> Result<Option<Vec<u8>>> {
        let Some(t) = self.text(&format!("{n}.{set}")).await? else { return Ok(None) };
        // One that can't be read is as good as a wrong one: the group's hash tells.
        Ok(Some(URL_SAFE_NO_PAD.decode(t).unwrap_or_default()))
    }

    /// The signed list for `target`, unchecked. The record "new" says how many blocks it has.
    pub async fn list(&self, target: &str) -> Result<Vec<u8>> {
        let head = self.text(&format!("new.{target}")).await?.context("there is no list for this system")?;
        let head = String::from_utf8(head).context("the list's record can't be read")?;
        let (set, count) = head.split_once(' ').context("the list's record can't be read")?;
        let count: u64 = count.parse().context("the list's record can't be read")?;
        if count == 0 || count > (MAX_LIST / 200) as u64 {
            bail!("the list is too long");
        }
        let parts: Vec<Vec<u8>> = futures::stream::iter(0..count)
            .map(|n| async move { self.block(set, n).await?.context("part of the list is missing") })
            .buffered(GROUP)
            .collect::<Vec<Result<_>>>()
            .await
            .into_iter()
            .collect::<Result<_>>()?;
        Ok(parts.concat())
    }

    async fn group(&self, p: &Package, group: usize) -> Result<Vec<u8>> {
        let (_, len) = p.span(group);
        let first = (group * GROUP) as u64;
        for _ in 0..WRONG {
            let blocks = (first..(first + GROUP as u64).min(p.blocks())).map(|n| self.block(&p.set, n));
            let mut data = Vec::with_capacity(len);
            for b in futures::future::try_join_all(blocks).await? {
                data.extend(b.context("part of the update is missing")?);
            }
            if p.holds(group, &data) {
                return Ok(data);
            }
            // The same blocks go to other resolvers next time.
            self.turn.fetch_add(1, Ordering::Relaxed);
        }
        bail!("part of the update keeps arriving changed")
    }

    /// Fetches a package into `dir` and returns its file. What an earlier try saved there is checked and kept.
    /// `progress` hears how many bytes are there, out of the package's size.
    pub async fn package(&self, p: &Package, dir: &Path, stop: &CancellationToken, progress: impl Fn(u64)) -> Result<PathBuf> {
        tokio::fs::create_dir_all(dir).await?;
        let path = dir.join(format!("{}.part", p.set));
        let mut file = tokio::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&path).await?;
        file.set_len(p.size).await?;
        let mut left = Vec::new();
        let mut done = 0;
        for g in 0..p.groups.len() {
            let mut data = vec![0; p.span(g).1];
            file.read_exact(&mut data).await?;
            if p.holds(g, &data) {
                done += data.len() as u64;
            } else {
                left.push(g);
            }
        }
        progress(done);
        let mut coming = futures::stream::iter(left).map(|g| async move { (g, self.group(p, g).await) }).buffer_unordered(GROUPS_AT_ONCE);
        loop {
            let (g, data) = tokio::select! {
                () = stop.cancelled() => bail!("stopped"),
                next = coming.next() => match next {
                    Some(n) => n,
                    None => break,
                },
            };
            let data = data?;
            file.seek(std::io::SeekFrom::Start(p.span(g).0)).await?;
            file.write_all(&data).await?;
            file.flush().await?;
            done += data.len() as u64;
            progress(done);
        }
        file.sync_all().await?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::super::list::tests::package;
    use super::super::wire::tests::reply;
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Resolvers in memory. Each one loses, forges or answers by its own rule, given the number of the question.
    struct Fake {
        records: HashMap<String, Vec<u8>>,
        rules: Vec<fn(usize) -> Mood>,
        asked: Mutex<Vec<String>>,
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Mood {
        Fine,
        Silent,
        Forged,
    }

    impl Ask for &Fake {
        fn resolvers(&self) -> usize {
            self.rules.len()
        }

        async fn ask(&self, resolver: usize, name: &str) -> Result<Option<Vec<u8>>> {
            let n = {
                let mut a = self.asked.lock().unwrap();
                a.push(name.into());
                a.len()
            };
            match self.rules[resolver](n) {
                Mood::Fine => Ok(self.records.get(name).cloned()),
                Mood::Silent => {
                    tokio::time::sleep(PATIENCE).await;
                    bail!("no answer")
                }
                Mood::Forged => Ok(Some(URL_SAFE_NO_PAD.encode([9; 800]).into_bytes())),
            }
        }
    }

    fn fake(data: &[u8], rules: &[fn(usize) -> Mood]) -> Fake {
        let records = data.chunks(800).enumerate().map(|(i, c)| (format!("{i}.a1.u.example"), URL_SAFE_NO_PAD.encode(c).into_bytes())).collect();
        Fake { records, rules: rules.to_vec(), asked: Mutex::default() }
    }

    fn data() -> Vec<u8> {
        (0..60_001u32).map(|i| (i * 7 % 251) as u8).collect()
    }

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tunray-dns-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[tokio::test(start_paused = true)]
    async fn a_package_arrives_whole_past_loss_and_forged_blocks() {
        let data = data();
        let f = fake(&data, &[|_| Mood::Fine, |n| if n % 3 == 0 { Mood::Silent } else { Mood::Fine }, |n| if n % 40 == 0 { Mood::Forged } else { Mood::Fine }]);
        let p = package(&data, 800);
        let d = dir("whole");
        let seen = Mutex::new(vec![]);
        let path = Fetcher::new(&f, "u.example").unwrap().package(&p, &d, &CancellationToken::new(), |n| seen.lock().unwrap().push(n)).await.unwrap();
        assert_eq!(std::fs::read(path).unwrap(), data);
        let seen = seen.into_inner().unwrap();
        assert!(seen.is_sorted() && seen.first() == Some(&0) && seen.last() == Some(&p.size), "{seen:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test(start_paused = true)]
    async fn what_was_saved_is_not_asked_for_again() {
        let data = data();
        let p = package(&data, 800);
        let d = dir("resume");
        // Everything goes silent after 45 questions.
        let f = fake(&data, &[|n| if n > 45 { Mood::Silent } else { Mood::Fine }]);
        assert!(Fetcher::new(&f, "u.example").unwrap().package(&p, &d, &CancellationToken::new(), |_| {}).await.is_err());
        let first = Mutex::new(None);
        let f = fake(&data, &[|_| Mood::Fine]);
        let path = Fetcher::new(&f, "u.example")
            .unwrap()
            .package(&p, &d, &CancellationToken::new(), |n| {
                first.lock().unwrap().get_or_insert(n);
            })
            .await
            .unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
        let had = first.into_inner().unwrap().unwrap();
        assert!(had >= 12_800, "kept {had}");
        assert_eq!(f.asked.lock().unwrap().len() as u64, p.blocks() - had / 800);
        // A saved part that was damaged since is fetched again.
        let mut bytes = data.clone();
        bytes[13_000] ^= 1;
        std::fs::write(&path, bytes).unwrap();
        let f = fake(&data, &[|_| Mood::Fine]);
        Fetcher::new(&f, "u.example").unwrap().package(&p, &d, &CancellationToken::new(), |_| {}).await.unwrap();
        assert_eq!((std::fs::read(&path).unwrap() == data, f.asked.lock().unwrap().len()), (true, GROUP));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test(start_paused = true)]
    async fn only_forged_answers_end_with_an_error() {
        let data = data();
        let f = fake(&data, &[|_| Mood::Forged]);
        let d = dir("forged");
        let e = Fetcher::new(&f, "u.example").unwrap().package(&package(&data, 800), &d, &CancellationToken::new(), |_| {}).await.unwrap_err();
        assert!(e.to_string().contains("changed"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[tokio::test(start_paused = true)]
    async fn stopping_ends_it_and_a_missing_record_is_said() {
        let data = data();
        let f = fake(&data, &[|_| Mood::Silent]);
        let d = dir("stop");
        let stop = CancellationToken::new();
        stop.cancel();
        assert_eq!(Fetcher::new(&f, "u.example").unwrap().package(&package(&data, 800), &d, &stop, |_| {}).await.unwrap_err().to_string(), "stopped");
        let _ = std::fs::remove_dir_all(&d);
        let f = fake(&[], &[|_| Mood::Fine]);
        assert!(Fetcher::new(&f, "u.example").unwrap().list("windows-x86_64").await.unwrap_err().to_string().contains("no list"));
        assert_eq!(f.asked.lock().unwrap().len(), 1);
        assert!(Fetcher::new(Plain::new(vec![]), "u.example").is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn the_list_comes_in_order_and_its_length_is_limited() {
        let data = data();
        let mut f = fake(&data, &[|_| Mood::Fine]);
        f.records.insert("new.windows-x86_64.u.example".into(), format!("a1 {}", data.len().div_ceil(800)).into_bytes());
        assert_eq!(Fetcher::new(&f, "u.example").unwrap().list("windows-x86_64").await.unwrap(), data);
        for bad in ["a1 9999999", "a1 0", "a1", "a1 x"] {
            f.records.insert("new.windows-x86_64.u.example".into(), bad.into());
            assert!(Fetcher::new(&f, "u.example").unwrap().list("windows-x86_64").await.is_err(), "{bad}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn questions_slow_down_when_answers_go_missing() {
        let p = Pace::new();
        let t = Instant::now();
        for _ in 0..11 {
            p.turn().await;
        }
        assert_eq!(t.elapsed().as_millis(), 1000);
        (0..50).for_each(|_| p.heard(false));
        assert_eq!(p.pause_us.load(Ordering::Relaxed), 1_000_000);
        (0..500).for_each(|_| p.heard(true));
        assert_eq!(p.pause_us.load(Ordering::Relaxed), 100_000);
    }

    #[tokio::test]
    async fn plain_dns_moves_to_tcp_for_a_big_answer() {
        let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let at = udp.local_addr().unwrap();
        let tcp = tokio::net::TcpListener::bind(at).await.unwrap();
        let text = vec![b'y'; 3000];
        let whole = text.clone();
        tokio::spawn(async move {
            let mut b = [0; 512];
            let (n, from) = udp.recv_from(&mut b).await.unwrap();
            // A guess with the wrong number comes first and must be passed over.
            let mut guess = reply(&b[..n], 0, &[b"forged"]);
            guess[0] ^= 1;
            udp.send_to(&guess, from).await.unwrap();
            let mut cut = reply(&b[..n], 0, &[]);
            cut[2] |= 2;
            udp.send_to(&cut, from).await.unwrap();
            let (mut s, _) = tcp.accept().await.unwrap();
            let mut q = vec![0; s.read_u16().await.unwrap() as usize];
            s.read_exact(&mut q).await.unwrap();
            let r = reply(&q, 0, &[&whole]);
            s.write_all(&[&(r.len() as u16).to_be_bytes()[..], &r].concat()).await.unwrap();
        });
        assert_eq!(Plain::new(vec![at]).ask(0, "a.example").await.unwrap(), Some(text));
    }

    #[tokio::test]
    async fn plain_dns_uses_tcp_while_udp_is_silent() {
        // UDP takes the questions and never answers.
        let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let at = udp.local_addr().unwrap();
        let tcp = tokio::net::TcpListener::bind(at).await.unwrap();
        tokio::spawn(async move {
            loop {
                let (mut s, _) = tcp.accept().await.unwrap();
                let mut q = vec![0; s.read_u16().await.unwrap() as usize];
                s.read_exact(&mut q).await.unwrap();
                let r = reply(&q, 0, &[b"here"]);
                s.write_all(&[&(r.len() as u16).to_be_bytes()[..], &r].concat()).await.unwrap();
            }
        });
        let p = Plain::new(vec![at]);
        p.silent.store(SILENT - 1, Ordering::Relaxed);
        assert_eq!(p.ask(0, "a.example").await.unwrap().unwrap(), b"here");
        let t = Instant::now();
        assert_eq!(p.ask(0, "a.example").await.unwrap().unwrap(), b"here");
        assert!(t.elapsed() < PATIENCE, "UDP was tried again too soon");
    }
}
