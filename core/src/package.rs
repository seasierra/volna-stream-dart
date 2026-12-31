//! An addon as it is handed around: a zip file, named `.volna`, of an `addon.json` and scripts.
//! `addons/README.md` describes it for those who write one.

use std::{
    collections::HashMap,
    io::{Cursor, Read},
};

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};

const MANIFEST: &str = "addon.json";
/// What the app offers to scripts; it grows when they are offered more.
const API: u32 = 1;
/// Bytes of a package, and of all it holds once unpacked.
pub const LIMIT: u64 = 5 * 1024 * 1024;
const UNPACKED: u64 = 20 * 1024 * 1024;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Manifest {
    pub api: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    /// `magnets` is understood.
    pub provides: Vec<String>,
    /// The sites it may reach: `example.org`, or `*.example.org` for all below that.
    #[serde(default)]
    pub hosts: Vec<String>,
    #[serde(default = "main")]
    pub main: String,
}

fn main() -> String {
    "main.js".into()
}

#[derive(Debug)]
pub struct Package {
    pub manifest: Manifest,
    /// The scripts by their paths in the package.
    pub scripts: HashMap<String, String>,
}

/// Safe as a file name.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A site's full name in the open internet: not an address, nor a machine at home.
fn valid_host(host: &str) -> bool {
    let labels: Vec<&str> = host.strip_prefix("*.").unwrap_or(host).split('.').collect();
    let plain = |l: &&str| !l.is_empty() && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    labels.len() >= 2
        && labels.iter().all(plain)
        && labels.last().is_some_and(|l| l.bytes().any(|b| b.is_ascii_lowercase()) && !matches!(*l, "local" | "localhost" | "internal" | "lan" | "home"))
}

impl Manifest {
    pub fn allows(&self, host: &str) -> bool {
        self.hosts.iter().any(|known| match known.strip_prefix('*') {
            Some(ending) => host.len() > ending.len() && host.ends_with(ending),
            None => known == host,
        })
    }

    fn check(&self) -> Result<()> {
        ensure!(self.api <= API, "This addon needs a newer version of VolnaStream");
        ensure!(self.api > 0, "{MANIFEST} names no known api version");
        ensure!(valid_id(&self.id), "an addon's id is made of lower case letters, digits and hyphens");
        ensure!(!self.name.trim().is_empty(), "the addon has no name");
        ensure!(self.provides.iter().any(|p| p == "magnets"), "this version of VolnaStream has no use for what the addon provides");
        if let Some(host) = self.hosts.iter().find(|h| !valid_host(h)) {
            bail!("{host:?} is not a site an addon can ask for");
        }
        Ok(())
    }
}

impl Package {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).context("That is not an addon package")?;
        let mut texts = HashMap::new();
        let mut room = UNPACKED;
        for i in 0..archive.len() {
            let file = archive.by_index(i).context("the package is damaged")?;
            // Some Windows tools write their own kind of slash.
            let name = file.name().context("the package is damaged")?.replace('\\', "/");
            if !(name.ends_with(".js") || name.ends_with(".mjs") || name.ends_with(".json")) {
                continue;
            }
            let mut content = Vec::new();
            file.take(room + 1).read_to_end(&mut content).context("the package is damaged")?;
            room = room.checked_sub(content.len() as u64).context("The addon is too large")?;
            texts.insert(name, String::from_utf8(content).context("the addon's files are not all UTF-8")?);
        }
        // The folder may have been packed rather than what is in it.
        let top = texts
            .keys()
            .filter_map(|n| n.strip_suffix(MANIFEST))
            .filter(|top| top.is_empty() || top.ends_with('/'))
            .min_by_key(|top| top.len())
            .filter(|top| top.matches('/').count() <= 1)
            .with_context(|| format!("There is no {MANIFEST} in that package"))?
            .to_owned();
        let mut scripts: HashMap<_, _> = texts.into_iter().filter_map(|(n, text)| Some((n.strip_prefix(&top)?.to_owned(), text))).collect();
        let text = scripts.remove(MANIFEST).unwrap_or_default();
        let manifest: Manifest =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).with_context(|| format!("{MANIFEST} could not be understood"))?;
        manifest.check()?;
        ensure!(scripts.contains_key(&manifest.main), "the addon's script, {}, is missing", manifest.main);
        Ok(Self { manifest, scripts })
    }
}

/// Packs files for tests.
#[cfg(test)]
pub fn pack(files: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut archive = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in files {
        archive.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        archive.write_all(text.as_bytes()).unwrap();
    }
    archive.finish().unwrap().into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"{"api":1,"id":"a-1","name":"A","version":"1","provides":["magnets"],"hosts":["a.test","*.b.test"]}"#;

    #[test]
    fn reads_a_package() {
        let package = Package::read(&pack(&[("addon.json", GOOD), ("main.js", "1"), ("lib/x.js", "2"), ("icon.png", "3")])).unwrap();
        assert_eq!((package.manifest.id.as_str(), package.scripts.len()), ("a-1", 2));
        let m = &package.manifest;
        for (host, allowed) in [("a.test", true), ("x.a.test", false), ("x.b.test", true), ("b.test", false), ("xb.test", false)] {
            assert_eq!(m.allows(host), allowed, "{host}");
        }
        // The folder itself packed, by a tool that writes backslashes.
        let package = Package::read(&pack(&[("mine\\addon.json", GOOD), ("mine\\main.js", "1"), ("mine\\lib\\x.js", "2")])).unwrap();
        assert!(package.scripts.contains_key("lib/x.js"));
    }

    #[test]
    fn refuses_what_is_not_an_addon() {
        assert!(Package::read(b"hello").is_err());
        assert!(Package::read(&pack(&[("main.js", "1")])).is_err());
        assert!(Package::read(&pack(&[("addon.json", GOOD)])).is_err(), "no script");
        for (from, to) in [("a-1", "../a"), ("\"api\":1", "\"api\":2"), ("\"magnets\"", "\"other\""), ("a.test", "127.0.0.1"), ("a.test", "localhost"), ("a.test", "router.lan"), ("*.b.test", "*.test"), ("a.test", "a.test:80")] {
            assert!(Package::read(&pack(&[("addon.json", &GOOD.replace(from, to)), ("main.js", "1")])).is_err(), "{to}");
        }
        let large = " ".repeat(UNPACKED as usize + 1);
        let error = Package::read(&pack(&[("addon.json", GOOD), ("main.js", &large)])).unwrap_err();
        assert!(error.to_string().contains("too large"), "{error}");
    }
}
