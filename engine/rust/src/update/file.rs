//! The engine's file beside the app: taken when the app starts and whenever it changes, and the newest one
//! downloaded into it.

use super::{Manifest, Running, KEY};
use crate::link::{self, Link};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Where the newest engines are always published; no sign-in is needed.
pub const RELEASE: &str = "https://github.com/oleroma/modules/releases/download/engine-live/";
const MOST_MANIFEST_BYTES: u64 = 64 << 10;
const LOOK_EVERY: Duration = Duration::from_millis(500);
/// An engine the app ran this long with doesn't crash it.
pub const PROVEN_AFTER: Duration = Duration::from_secs(20);
/// How often the app may end sooner than that before it leaves the file alone.
pub const MOST_TRIES: u32 = 2;
/// How long going over to a new file may take.
const SWAP_WAIT: Duration = Duration::from_secs(10);

/// Where an app keeps its engine file, and which engines it takes.
#[derive(Clone, Debug)]
pub struct Place {
    /// The app's name, for its page.
    pub app: &'static str,
    /// The file, such as `engine.dll` beside the app: put there by hand, or downloaded, then with what
    /// was published beside it (`engine.txt`).
    pub file: PathBuf,
    /// A folder of the app's own for the copies that are loaded: the file itself is never locked.
    pub copies: PathBuf,
    /// When the app itself was installed: an older file is left alone, the app's own engine is newer.
    pub built: Option<SystemTime>,
    /// What is published for it: the text's name and its machine ("engine-windows.txt",
    /// "x86_64-windows").
    pub text: &'static str,
    pub abi: &'static str,
}

/// Reads an https address: hands each part of the body on as it comes, until told to stop (false), and
/// gives the answer's status.
pub type Get = dyn Fn(&str, &mut dyn FnMut(&[u8]) -> bool) -> Result<u32, String> + Send;

/// How far an update is, for the app's page.
#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Not asked since the app started.
    Idle,
    /// What's being done.
    Busy(String),
    /// How it ended.
    Done(String),
    /// Why it didn't work.
    Failed(String),
}

/// Where the app hears what happened, from either thread.
type Says = Box<dyn Fn(&str) + Send>;

/// The app's engine file, and the button that gets the newest. One an app.
pub struct Engines {
    place: Place,
    key: String,
    load: fn(&Path, &str) -> Result<Link, String>,
    state: Mutex<State>,
    version: AtomicU64,
    /// The app's log, once started.
    says: Mutex<Option<Says>>,
}

fn load(file: &Path, name: &str) -> Result<Link, String> {
    // SAFETY: an engine's file, its signature checked as it was downloaded or put there by the
    // machine's owner.
    unsafe { Link::load(file, name) }
}

fn modified(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

impl Engines {
    pub fn new(place: Place) -> Arc<Engines> {
        Engines::with(place, KEY, load)
    }

    fn with(
        place: Place,
        key: &str,
        load: fn(&Path, &str) -> Result<Link, String>,
    ) -> Arc<Engines> {
        Arc::new(Engines {
            place,
            key: key.into(),
            load,
            state: Mutex::new(State::Idle),
            version: AtomicU64::new(0),
            says: Mutex::new(None),
        })
    }

    /// Takes the file if there is one, and from then on looks at it twice a second on a thread of its
    /// own, going over to a new one while the app runs. `says` what happened, each time the engine
    /// changed, a file wasn't taken or an update failed, for the app's log (and to draw again). Once, as the app starts,
    /// after live tuning does.
    pub fn start(self: &Arc<Self>, says: impl Fn(&str) + Send + 'static) -> std::io::Result<()> {
        self.clean_copies();
        *self.log() = Some(Box::new(says));
        let mut seen = modified(&self.place.file);
        self.tell(&self.take(seen));
        let mut proving = Some(Instant::now());
        let me = self.clone();
        let looking = std::thread::Builder::new().name("engine-file".into());
        looking.spawn(move || loop {
            std::thread::sleep(LOOK_EVERY);
            if proving.is_some_and(|since| since.elapsed() >= PROVEN_AFTER) {
                proving = None;
                me.proven();
            }
            let now = modified(&me.place.file);
            if seen != now {
                seen = now;
                proving = Some(Instant::now());
                me.tell(&me.take(now));
            }
        })?;
        Ok(())
    }

    /// Acts on the file as it is now (`at`: its time, none when there's none), and says what it did.
    fn take(&self, at: Option<SystemTime>) -> String {
        let name = self.name();
        let why = match at {
            None => String::new(),
            Some(t) if self.place.built.is_some_and(|b| t <= b) => {
                format!("{name} is older than {}", self.place.app)
            }
            Some(t) => match self.loaded(t) {
                Ok(link) => {
                    link::install(Some(link), "");
                    return link::status();
                }
                Err(e) => format!("{name} not used: {e}"),
            },
        };
        link::install(None, &why);
        link::status()
    }

    fn name(&self) -> String {
        let name = self.place.file.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }

    /// Loads a copy of the file and takes its table.
    fn loaded(&self, at: SystemTime) -> Result<Link, String> {
        let (file, dir) = (&self.place.file, &self.place.copies);
        let stamp = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
        self.count_try(stamp)?;
        std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
        let ending = file.extension().unwrap_or_default().to_string_lossy();
        let copy = dir.join(format!("engine-{stamp}.{ending}"));
        if !copy.exists() {
            let part = dir.join(format!("engine-{stamp}.part"));
            let copied = std::fs::copy(file, &part).and_then(|_| {
                // (Android loads no code that could still be written to.)
                #[cfg(target_os = "android")]
                {
                    let mut may = std::fs::metadata(&part)?.permissions();
                    may.set_readonly(true);
                    std::fs::set_permissions(&part, may)?;
                }
                std::fs::rename(&part, &copy)
            });
            copied.map_err(|e| format!("can't copy it: {e}"))?;
        }
        (self.load)(&copy, &self.name())
    }

    fn tries_file(&self) -> PathBuf {
        self.place.file.with_extension("tries")
    }

    /// Counts this try of the file of time `stamp`; Err when it has had its last.
    fn count_try(&self, stamp: u128) -> Result<(), String> {
        let kept = self.tries_file();
        let so_far = tries(&std::fs::read_to_string(&kept).unwrap_or_default(), stamp);
        if so_far >= MOST_TRIES {
            let app = self.place.app;
            return Err(format!("{app} ended right after taking it, {so_far} times"));
        }
        let text = format!("{stamp} {}", so_far + 1);
        std::fs::write(&kept, text).map_err(|e| format!("can't write {}: {e}", kept.display()))
    }

    /// The app has run long enough with the file to trust it.
    fn proven(&self) {
        if link::in_file() {
            let _ = std::fs::remove_file(self.tries_file());
        }
    }

    /// Removes the copies earlier runs left (one still loaded by another run stays: it's locked).
    fn clean_copies(&self) {
        let Ok(dir) = std::fs::read_dir(&self.place.copies) else {
            return;
        };
        for e in dir.flatten() {
            if e.file_name().to_string_lossy().starts_with("engine-") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    fn log(&self) -> MutexGuard<'_, Option<Says>> {
        self.says.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn tell(&self, what: &str) {
        if let Some(says) = &*self.log() {
            says(what);
        }
    }

    fn now(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn state(&self) -> State {
        self.now().clone()
    }

    /// Goes up with each change of [`Engines::state`].
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    fn say(&self, state: State) {
        let mut now = self.now();
        if *now != state {
            *now = state;
            self.version.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// Gets the newest engine in the background, unless that's going on already; the file's thread
    /// ([`Engines::start`]) goes over to it. `get` reads an https address, following redirects: it
    /// hands each part of the body as it comes until it's told to stop (false), and gives the
    /// answer's status.
    pub fn update(self: &Arc<Self>, get: Box<Get>) {
        {
            let mut now = self.now();
            if matches!(*now, State::Busy(_)) {
                return;
            }
            *now = State::Busy("Looking for a newer engine…".into());
        }
        self.version.fetch_add(1, Ordering::SeqCst);
        let me = self.clone();
        let started = std::thread::Builder::new()
            .name("engine-update".into())
            .spawn(move || {
                let _ = me.updated(&*get);
            });
        if let Err(e) = started {
            self.failed(&e.to_string());
        }
    }

    /// Gets it here and now, and says how it ended.
    fn updated(&self, get: &Get) -> Result<String, String> {
        let ended = self.newest(get);
        match &ended {
            Ok(how) => self.say(State::Done(how.clone())),
            Err(why) => self.failed(why),
        }
        ended
    }

    fn failed(&self, why: &str) {
        self.say(State::Failed(why.into()));
        self.tell(&format!("engine update: {why}"));
    }

    fn newest(&self, get: &Get) -> Result<String, String> {
        let text = read(get, self.place.text, MOST_MANIFEST_BYTES, &mut |_| {})?;
        let text = String::from_utf8(text).map_err(|_| "its description can't be read")?;
        let manifest = self.manifest(&text)?;
        if !manifest.replaces(self.running()) {
            return Ok(format!("{} has the newest engine.", self.place.app));
        }
        let version = &manifest.version;
        let library = read(get, &manifest.file, manifest.size, &mut |got| {
            let percent = (got * 100 / manifest.size.max(1)).min(100);
            self.say(State::Busy(format!(
                "Downloading engine {version}: {percent}%"
            )));
        })?;
        if !manifest.names(&library) {
            return Err("the download isn't whole, try again".into());
        }
        let before = link::current().0;
        let put = self.put(&library, &text);
        put.map_err(|e| format!("it couldn't be saved: {e}"))?;
        self.swapped(before, version)
    }

    fn manifest(&self, text: &str) -> Result<Manifest, String> {
        Manifest::read(text, &self.key, self.place.abi, self.place.app)
    }

    /// The engine that runs now.
    fn running(&self) -> Running<'static> {
        if !link::in_file() {
            return Running::BuiltIn(link::VERSION);
        }
        let downloaded = || {
            let text = std::fs::read_to_string(self.note()).ok()?;
            let library = std::fs::read(&self.place.file).ok()?;
            self.manifest(&text).ok().filter(|m| m.names(&library))
        };
        downloaded().map_or(Running::ByHand, |m| Running::Downloaded(m.build))
    }

    fn note(&self) -> PathBuf {
        self.place.file.with_extension("txt")
    }

    /// Puts `library` in place, whole at once, and what it was published as (`text`) beside it.
    fn put(&self, library: &[u8], text: &str) -> std::io::Result<()> {
        let part = self.place.file.with_extension("part");
        std::fs::write(&part, library)?;
        std::fs::write(self.note(), text)?;
        std::fs::rename(&part, &self.place.file)
    }

    /// Waits until the app has gone over from the engine of generation `before`, and says how that went.
    fn swapped(&self, before: u32, version: &str) -> Result<String, String> {
        self.say(State::Busy(format!("Going over to engine {version}…")));
        let asked = Instant::now();
        while link::current().0 == before && asked.elapsed() < SWAP_WAIT {
            std::thread::sleep(Duration::from_millis(50));
        }
        if link::current().0 != before && link::in_file() {
            Ok(format!("Updated to engine {version}."))
        } else {
            Err(format!("{} runs its {}", self.place.app, link::status()))
        }
    }
}

/// Published file `name`, at most `most` bytes: one that goes on is left off there.
fn read(get: &Get, name: &str, most: u64, got: &mut dyn FnMut(u64)) -> Result<Vec<u8>, String> {
    let (mut all, mut over) = (Vec::new(), false);
    let status = get(&format!("{RELEASE}{name}"), &mut |bytes| {
        over = all.len() as u64 + bytes.len() as u64 > most;
        if !over {
            all.extend_from_slice(bytes);
            got(all.len() as u64);
        }
        !over
    })?;
    match status {
        200 if over => Err("its file is larger than it should be".into()),
        200 => Ok(all),
        // A newer one is being put in its place.
        404 => Err("a new one is being published, try again in a minute".into()),
        other => Err(format!("the download answered {other}")),
    }
}

/// How often the app ended soon after it took the file of time `stamp`, as `kept` says: 0 for another's.
fn tries(kept: &str, stamp: u128) -> u32 {
    match kept.trim().split_once(' ') {
        Some((of, n)) if of.parse() == Ok(stamp) => n.parse().unwrap_or(0),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{line, signed, ABI, LIBRARY};
    use super::*;

    /// The engine this test runs in, as from a file; one that says "broken" isn't one.
    fn own(file: &Path, name: &str) -> Result<Link, String> {
        if std::fs::read(file).unwrap() == b"broken" {
            return Err("no table".into());
        }
        // SAFETY: the table of this very program.
        unsafe { Link::new(link::api(), name) }
    }

    const NEWER: &[(&str, &str)] = &[("version", "\"99.0.0\"")];

    fn engines(name: &str) -> Arc<Engines> {
        let dir = std::env::temp_dir().join(format!("engine-update-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let place = Place {
            app: "Oryx",
            file: dir.join("engine.dll"),
            copies: dir.join("copies"),
            built: None,
            text: "engine-windows.txt",
            abi: ABI,
        };
        Engines::with(place, &signed("").1, own)
    }

    fn publish(with: &'static [(&str, &str)], library: &'static [u8]) -> Box<Get> {
        Box::new(move |url, part| {
            let name = url.strip_prefix(RELEASE).expect("the release");
            let body = match name {
                "engine-windows.txt" => signed(&line(with)).0.into_bytes(),
                "engine-7.dll" => library.to_vec(),
                _ => return Ok(404),
            };
            body.chunks(4).all(part);
            Ok(200)
        })
    }

    /// One test: the engine in use is the whole program's.
    #[test]
    fn a_download_is_checked_kept_and_taken() {
        let e = engines("whole");
        refuses(&e);
        let (told, log) = std::sync::mpsc::channel();
        e.start(move |s| _ = told.send(s.to_string())).unwrap();
        let said = || log.recv_timeout(SWAP_WAIT).expect("said");
        takes(&e, &said);
        leaves_alone(&e, &said);
        link::install(None, "");
    }

    /// Refused, and nothing kept: an older one, one that isn't what was signed, one too long.
    fn refuses(e: &Engines) {
        let said = e.updated(&publish(&[], LIBRARY));
        assert_eq!(said.unwrap(), "Oryx has the newest engine.");
        let why = e.updated(&publish(NEWER, b"an enginE")).unwrap_err();
        assert!(why.contains("whole"), "{why}");
        let why = e
            .updated(&publish(NEWER, b"an engine and more"))
            .unwrap_err();
        assert!(why.contains("larger"), "{why}");
        let gone: Box<Get> = Box::new(|_, _| Ok(404));
        assert!(e.updated(&gone).unwrap_err().contains("published"));
        assert!(!e.place.file.exists());
    }

    /// Taken, while the app runs.
    fn takes(e: &Arc<Engines>, said: &dyn Fn() -> String) {
        assert!(said().starts_with("built-in"));
        e.update(publish(NEWER, LIBRARY));
        assert!(matches!(e.state(), State::Busy(_)));
        assert!(said().contains("from engine.dll"));
        let asked = Instant::now();
        while matches!(e.state(), State::Busy(_)) && asked.elapsed() < SWAP_WAIT {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(e.state(), State::Done("Updated to engine 99.0.0.".into()));
        assert!(link::in_file() && e.version() > 1);
        assert_eq!(e.running(), Running::Downloaded(7));
        let again = e.updated(&publish(NEWER, LIBRARY));
        assert_eq!(again.unwrap(), "Oryx has the newest engine.");
        // One that fails is in the app's log too.
        e.update(Box::new(|_, _| Err("no network".into())));
        assert_eq!(said(), "engine update: no network");
        assert_eq!(e.state(), State::Failed("no network".into()));
    }

    /// Taken away it is the app's own engine again; one that isn't an engine, one that ends the app and
    /// one older than the app are left alone.
    fn leaves_alone(e: &Engines, said: &dyn Fn() -> String) {
        std::fs::remove_file(&e.place.file).unwrap();
        assert!(said().starts_with("built-in"));
        std::fs::write(&e.place.file, "broken").unwrap();
        assert!(said().contains("engine.dll not used: no table"));

        // Started again and again without lasting: the third time it isn't taken; once it lasted, it is.
        std::fs::write(&e.place.file, LIBRARY).unwrap();
        assert!(said().contains("from engine.dll"));
        let at = modified(&e.place.file);
        assert!(e.take(at).contains("from engine.dll"));
        assert!(e.take(at).contains("ended right after taking it, 2 times"));
        assert!(!link::in_file());
        std::fs::remove_file(e.tries_file()).unwrap();
        assert!(e.take(at).contains("from engine.dll"));
        e.proven();
        assert!(!e.tries_file().exists());

        // A newer app has a newer engine.
        let mut place = e.place.clone();
        place.built = Some(SystemTime::now() + Duration::from_secs(5));
        let newer_app = Engines::with(place, "", own);
        assert!(newer_app.take(at).contains("engine.dll is older than Oryx"));
    }

    /// A built engine file loads, as an app loads it: named in `ENGINE_FILE` by the check that built one.
    #[test]
    fn a_built_file_is_an_engine() {
        let Some(file) = std::env::var_os("ENGINE_FILE") else {
            return;
        };
        let link = load(Path::new(&file), "engine.dll").expect("an engine");
        assert!(link.name.ends_with("from engine.dll"), "{}", link.name);
    }

    #[test]
    fn tries_count_for_one_file_only() {
        assert_eq!(tries("1766649600123 2", 1766649600123), 2);
        assert_eq!(tries("1766649600123 2", 1766649600124), 0);
        assert_eq!((tries("", 1), tries("1 x", 1)), (0, 0));
    }
}
