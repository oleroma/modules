//! "Update engine" for an app that runs the engine through [`crate::link`]: what a published engine says
//! it is ([`Manifest`], `engine/PHONE-UPDATES.md`), and the file it is kept in beside the app, taken while
//! the app runs ([`Engines`]). The app gives where that file goes and how it reads an address; its page
//! shows [`Engines::state`].
//!
//! It fails closed: nothing of a download is read before its signature holds, no library is kept that
//! isn't the one signed, and a file that ends the app twice right after it was taken is left alone.

mod file;

pub use file::{Engines, Place, State, MOST_TRIES, PROVEN_AFTER, RELEASE};

use crate::bank::json::Json;
use crate::pack;
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use p256::pkcs8::DecodePublicKey;
use sha2::{Digest, Sha256};

/// The public half of the key engines are signed with (`engine/android/phone-engine.pub`).
pub const KEY: &str = include_str!("engine.pub");
/// The manifest's layout this reads.
const FORMAT: f64 = 1.0;
/// Far above any engine's size: a manifest that says more is wrong.
const MOST_BYTES: u64 = 256 << 20;

/// What a published engine says it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    /// Goes up with every published build, whatever it was built from.
    pub build: u64,
    /// Its engine release, such as 0.57.0.
    pub version: String,
    /// Built from a branch, to be tried.
    pub test: bool,
    /// Its library: the name on the release, the bytes and their hash (lowercase hex).
    pub file: String,
    pub size: u64,
    sha256: String,
}

/// The engine the app runs now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Running<'a> {
    /// The one it was built with, of this release.
    BuiltIn(&'a str),
    /// An engine it downloaded, by its build.
    Downloaded(u64),
    /// A file put there by hand.
    ByHand,
}

impl Manifest {
    /// The manifest in `text` (the published file), once `key` (PEM) has signed it and an app for `abi`
    /// with this engine built in can run what it names. Err says why not, for the app's page; `app` is
    /// its name there.
    pub fn read(text: &str, key: &str, abi: &str, app: &str) -> Result<Manifest, String> {
        let line =
            signed_line(text, key).ok_or("its signature isn't right, so it was left alone")?;
        let j = Json::parse(line).ok_or("its description can't be read")?;
        if j.get("format").and_then(Json::num) != Some(FORMAT) {
            return Err(format!("it needs a newer {app}"));
        }
        let text = |name: &str| j.get(name)?.str().map(str::to_string);
        let count = |name: &str| {
            let n = j.get(name)?.num()?;
            (n >= 0.0 && n.fract() == 0.0 && n < 9e15).then_some(n as u64)
        };
        let read = || {
            Some(Manifest {
                build: count("build")?,
                version: text("version")?,
                test: match text("kind")?.as_str() {
                    "release" => false,
                    "test" => true,
                    _ => return None,
                },
                file: text("file").filter(|f| plain(f))?,
                size: count("size")?,
                sha256: text("sha256")?,
            })
        };
        let m = read().ok_or("its description can't be read")?;
        // (The phone's library speaks two: its Java calls' number is `api`, the table's `link`.)
        let speaks = count("link").or(count("api")).unwrap_or(0);
        let own = u64::from(pack::API);
        match () {
            _ if text("abi").as_deref() != Some(abi) => Err("it is for another machine".into()),
            _ if speaks > own => Err(format!("engine {} needs a newer {app}", m.version)),
            _ if speaks < own => Err(format!("engine {} is too old for this {app}", m.version)),
            _ if m.size > MOST_BYTES => Err("its size can't be right".into()),
            _ => Ok(m),
        }
    }

    /// Whether to take it in place of the engine that runs. An engine put there by hand is always
    /// replaced: the button asks for the published one.
    pub fn replaces(&self, running: Running) -> bool {
        match running {
            Running::BuiltIn(version) if self.test => release(&self.version) >= release(version),
            Running::BuiltIn(version) => release(&self.version) > release(version),
            Running::Downloaded(build) => self.build > build,
            Running::ByHand => true,
        }
    }

    /// Whether `library` is the engine it names.
    pub fn names(&self, library: &[u8]) -> bool {
        library.len() as u64 == self.size && hash(library) == self.sha256
    }
}

/// A file's name with nothing in it that leads to another address or folder.
fn plain(name: &str) -> bool {
    let of = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    !name.is_empty() && !name.starts_with('.') && name.chars().all(of)
}

/// Line 1 of `text` without its line end, when line 2 is its signature by `key`.
fn signed_line<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let (line, signature) = text.split_once('\n')?;
    let key = VerifyingKey::from_public_key_pem(key).ok()?;
    let signature = Signature::from_der(&STANDARD.decode(signature.trim_end()).ok()?).ok()?;
    key.verify(line.as_bytes(), &signature).ok().map(|()| line)
}

/// SHA-256 as the manifest writes it.
fn hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// An engine release's numbers, to compare: 0.9.0 comes before 0.10.0.
fn release(version: &str) -> Vec<u32> {
    let numbers = version.split('.');
    numbers.map(|part| part.parse().unwrap_or(0)).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use p256::ecdsa::signature::Signer;
    use p256::ecdsa::SigningKey;
    use p256::pkcs8::{EncodePublicKey, LineEnding};

    pub const LIBRARY: &[u8] = b"an engine";
    pub const ABI: &str = "x86_64-windows";

    /// A manifest's line, each of `with`'s fields in place of the plain one.
    pub fn line(with: &[(&str, &str)]) -> String {
        let (size, sha) = (LIBRARY.len().to_string(), format!("\"{}\"", hash(LIBRARY)));
        let api = pack::API.to_string();
        let plain = [
            ("format", "1"),
            ("build", "7"),
            ("version", "\"0.57.0\""),
            ("kind", "\"release\""),
            ("api", "3"),
            ("link", &api),
            ("abi", "\"x86_64-windows\""),
            ("file", "\"engine-7.dll\""),
            ("size", &size),
            ("sha256", &sha),
            ("a later field", "true"),
        ];
        let now = |name: &str| with.iter().find(|(n, _)| *n == name).map(|(_, v)| *v);
        let of = |(n, v): &(&str, &str)| format!("\"{n}\":{}", now(n).unwrap_or(v));
        let all: Vec<_> = plain.iter().map(of).collect();
        format!("{{{}}}", all.join(","))
    }

    /// `line` as it is published, and the public key it was signed for.
    pub fn signed(line: &str) -> (String, String) {
        let secret = SigningKey::from_slice(&[7; 32]).unwrap();
        let signature: Signature = secret.sign(line.as_bytes());
        let key = secret.verifying_key();
        let key = key.to_public_key_pem(LineEnding::LF).unwrap();
        let signature = STANDARD.encode(signature.to_der());
        (format!("{line}\n{signature}\n"), key)
    }

    fn read(with: &[(&str, &str)]) -> Result<Manifest, String> {
        let (text, key) = signed(&line(with));
        Manifest::read(&text, &key, ABI, "Oryx")
    }

    #[test]
    fn a_signed_engine_for_this_app_is_read() {
        let m = read(&[]).unwrap();
        assert_eq!((m.build, &m.version[..], m.test), (7, "0.57.0", false));
        assert_eq!(m.file, "engine-7.dll");
        assert!(m.names(LIBRARY));
        assert!(!m.names(b"an enginE"), "as long, but another");
        assert!(!m.names(b"an"));
    }

    #[test]
    fn a_changed_or_wrongly_signed_text_is_refused() {
        let (text, key) = signed(&line(&[]));
        let bad = |text: &str, key: &str| {
            let why = Manifest::read(text, key, ABI, "Oryx").unwrap_err();
            assert!(why.contains("signature"), "{why}");
        };
        bad(&text.replace("0.57.0", "0.58.0"), &key);
        bad(&text, KEY);
        bad(text.lines().next().unwrap(), &key);
        bad("", &key);
    }

    #[test]
    fn an_engine_this_app_cant_run_is_refused() {
        let why = |name: &str, v: &str| read(&[(name, v)]).unwrap_err();
        let (newer, older) = ((pack::API + 1).to_string(), (pack::API - 1).to_string());
        assert_eq!(why("format", "2"), "it needs a newer Oryx");
        assert_eq!(why("link", &newer), "engine 0.57.0 needs a newer Oryx");
        assert_eq!(
            why("link", &older),
            "engine 0.57.0 is too old for this Oryx"
        );
        assert_eq!(why("abi", "\"arm64-v8a\""), "it is for another machine");
        assert!(why("size", "1e15").contains("size"));
        for (name, v) in [
            ("build", "-1"),
            ("size", "1.5"),
            ("version", "3"),
            ("kind", "\"another\""),
        ] {
            assert!(why(name, v).contains("read"), "{name}");
        }
        for file in ["../engine.dll", ".engine", "a/b", "a?b", ""] {
            assert!(
                why("file", &format!("\"{file}\"")).contains("read"),
                "{file}"
            );
        }
    }

    #[test]
    fn the_key_is_the_one_engines_are_signed_with() {
        assert!(VerifyingKey::from_public_key_pem(KEY).is_ok());
        let theirs = concat!(env!("CARGO_MANIFEST_DIR"), "/../android/phone-engine.pub");
        // (An app's copy of this crate comes without it.)
        if let Ok(key) = std::fs::read_to_string(theirs) {
            assert_eq!(KEY, key);
        }
    }

    #[test]
    fn only_a_newer_engine_replaces_the_one_that_runs() {
        let released = read(&[]).unwrap();
        let test = read(&[("kind", "\"test\"")]).unwrap();
        assert!(released.replaces(Running::BuiltIn("0.56.0")));
        assert!(
            released.replaces(Running::BuiltIn("0.9.0")),
            "0.57 is newer"
        );
        assert!(!released.replaces(Running::BuiltIn("0.57.0")), "the same");
        assert!(!released.replaces(Running::BuiltIn("0.58.0")));
        assert!(test.replaces(Running::BuiltIn("0.57.0")), "a branch's");
        assert!(released.replaces(Running::Downloaded(6)));
        assert!(!released.replaces(Running::Downloaded(7)));
        assert!(released.replaces(Running::ByHand));
    }
}
