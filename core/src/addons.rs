//! The installed addons. Each is kept as the package it came in, `<id>.volna`, with a note of its
//! state beside it, `<id>.json`.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use anyhow::{bail, ensure, Context, Result};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    journal::Journal,
    offers::{self, Offer},
    package::{valid_id, Manifest, Package, LIMIT},
    script,
};

#[derive(Serialize, Deserialize, Default)]
struct State {
    off: bool,
    /// The address it was installed from, where a newer version may be found.
    source: Option<String>,
}

#[derive(Serialize)]
pub struct Installed {
    pub id: String,
    /// None if the package cannot be used, for the reason in `problem`.
    pub manifest: Option<Manifest>,
    pub enabled: bool,
    pub source: Option<String>,
    pub problem: Option<String>,
}

/// A package that was read but waits for the user's word.
struct Pending {
    id: String,
    bytes: Vec<u8>,
    source: Option<String>,
}

pub struct Addons {
    folder: PathBuf,
    pending: Mutex<Option<Pending>>,
    /// Holds each addon's cookies while the app runs.
    clients: Mutex<HashMap<String, Client>>,
    /// What scripts write to the console, and where they fail.
    log: Arc<Journal>,
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    let draft = path.with_extension("tmp");
    fs::write(&draft, bytes)?;
    fs::rename(draft, path).with_context(|| format!("could not save {}", path.display()))
}

async fn download(address: &str) -> Result<Vec<u8>> {
    let client = Client::builder().user_agent("VolnaStream").https_only(true).timeout(Duration::from_secs(60)).build()?;
    let mut answer = client.get(address).send().await.context("The addon could not be downloaded")?;
    ensure!(answer.status().is_success(), "The addon could not be downloaded: the site answered {}", answer.status());
    let mut bytes = Vec::new();
    while let Some(part) = answer.chunk().await.context("The download was cut short")? {
        bytes.extend_from_slice(&part);
        ensure!(bytes.len() as u64 <= LIMIT, "The addon is too large");
    }
    Ok(bytes)
}

impl Addons {
    pub fn new(folder: PathBuf, log: Journal) -> Self {
        Self { folder, pending: Mutex::default(), clients: Mutex::default(), log: Arc::new(log) }
    }

    fn place(&self, id: &str) -> Result<PathBuf> {
        ensure!(valid_id(id), "unknown addon");
        let place = self.folder.join(format!("{id}.volna"));
        ensure!(place.is_file(), "The addon {id} is not installed");
        Ok(place)
    }

    fn state(&self, id: &str) -> State {
        fs::read(self.folder.join(format!("{id}.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save_state(&self, id: &str, state: &State) -> Result<()> {
        write(&self.folder.join(format!("{id}.json")), &serde_json::to_vec(state)?)
    }

    fn open(&self, id: &str) -> Result<Package> {
        let package = Package::read(&fs::read(self.place(id)?)?)?;
        ensure!(package.manifest.id == id, "the package is of another addon, {}", package.manifest.id);
        Ok(package)
    }

    pub fn list(&self) -> Vec<Installed> {
        let mut found: Vec<_> = fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Some(entry.file_name().to_str()?.strip_suffix(".volna")?.to_owned()))
            .filter(|id| valid_id(id))
            .map(|id| {
                let (state, package) = (self.state(&id), self.open(&id));
                let (manifest, problem) = match package {
                    Ok(package) => (Some(package.manifest), None),
                    Err(error) => (None, Some(format!("{error:#}"))),
                };
                Installed { enabled: !state.off && manifest.is_some(), source: state.source, id, manifest, problem }
            })
            .collect();
        found.sort_by(|a, b| a.id.cmp(&b.id));
        found
    }

    /// Reads the package in a file or at an `https://` address, for the user to see what it is
    /// before `install` keeps it.
    pub async fn read(&self, source: &str) -> Result<Manifest> {
        let source = source.trim();
        let (bytes, address) = if source.starts_with("https://") {
            (download(source).await?, Some(source.to_owned()))
        } else if source.contains("://") {
            bail!("An addon's link starts with https://");
        } else {
            let size = fs::metadata(source).context("That file could not be read")?.len();
            ensure!(size <= LIMIT, "The addon is too large");
            (fs::read(source).context("That file could not be read")?, None)
        };
        let manifest = Package::read(&bytes)?.manifest;
        *self.pending.lock().unwrap() = Some(Pending { id: manifest.id.clone(), bytes, source: address });
        Ok(manifest)
    }

    /// Keeps the package last read, in place of an earlier version.
    pub fn install(&self, id: &str) -> Result<()> {
        let pending = self.pending.lock().unwrap().take_if(|p| p.id == id).context("The addon has to be read again")?;
        fs::create_dir_all(&self.folder)?;
        write(&self.folder.join(format!("{id}.volna")), &pending.bytes)?;
        self.clients.lock().unwrap().remove(id);
        self.save_state(id, &State { off: false, source: pending.source })
    }

    pub fn enable(&self, id: &str, enabled: bool) -> Result<()> {
        self.place(id)?;
        self.save_state(id, &State { off: !enabled, ..self.state(id) })
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        fs::remove_file(self.place(id)?)?;
        let _ = fs::remove_file(self.folder.join(format!("{id}.json")));
        self.clients.lock().unwrap().remove(id);
        Ok(())
    }

    /// Asks an addon for the magnet links there are for a title.
    pub async fn magnets(&self, id: &str, title: Value) -> Result<Vec<Offer>> {
        let package = self.open(id)?;
        ensure!(!self.state(id).off, "The addon {id} is turned off");
        let known = self.clients.lock().unwrap().get(id).cloned();
        let client = match known {
            Some(client) => client,
            None => {
                let client = script::client(&package.manifest)?;
                self.clients.lock().unwrap().insert(id.to_owned(), client.clone());
                client
            }
        };
        let (log, name) = (self.log.clone(), id.to_owned());
        let answer = script::call(package, client, "magnets", title, Arc::new(move |text| log.write(&format!("{name}: {text}")))).await?;
        let (found, wrong) = offers::check(answer).map_err(anyhow::Error::msg)?;
        for problem in wrong {
            self.log.write(&format!("{id}: {problem}"));
        }
        Ok(found)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::pack;
    use serde_json::json;

    fn package(id: &str, version: &str) -> Vec<u8> {
        let manifest = json!({ "api": 1, "id": id, "name": id, "version": version, "provides": ["magnets"] }).to_string();
        let main = format!("export const magnets = ({{ title }}) => [{{ title: title + ' {version}', magnet: 'magnet:?xt=urn:btih:{}' }}, {{}}]", "a".repeat(40));
        pack(&[("addon.json", &manifest), ("main.js", &main)])
    }

    #[tokio::test]
    async fn installs_asks_and_removes() {
        let root = std::env::temp_dir().join(format!("volna-core-test-addons-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let addons = Addons::new(root.join("addons"), Journal::open(root.join("addons.log")));
        assert!(addons.list().is_empty());
        let file = root.join("some file.volna");
        let path = file.to_str().unwrap();
        fs::write(&file, package("one", "1")).unwrap();
        assert_eq!(addons.read(path).await.unwrap().version, "1");
        assert!(addons.list().is_empty(), "nothing is kept before the user agrees");
        assert!(addons.install("other").is_err());
        addons.install("one").unwrap();
        assert!(addons.install("one").is_err(), "once");
        let ask = || addons.magnets("one", json!({ "title": "Film" }));
        assert_eq!(ask().await.unwrap()[0].title, "Film 1");
        assert!(fs::read_to_string(root.join("addons.log")).unwrap().contains("one: result 1 is left out"));

        addons.enable("one", false).unwrap();
        assert!(!addons.list()[0].enabled);
        assert!(ask().await.unwrap_err().to_string().contains("turned off"));
        fs::write(&file, package("one", "2")).unwrap();
        addons.read(path).await.unwrap();
        addons.install("one").unwrap();
        assert_eq!(ask().await.unwrap()[0].title, "Film 2", "a new version is on");

        fs::write(root.join("addons/broken.volna"), "x").unwrap();
        let listed = addons.list();
        assert_eq!((listed[0].id.as_str(), listed[0].enabled, listed[0].problem.is_some()), ("broken", false, true));
        for id in ["broken", "one"] {
            addons.remove(id).unwrap();
        }
        assert_eq!(fs::read_dir(root.join("addons")).unwrap().count(), 0);
        for wrong in ["http://a.test/x.volna", "/no/such/file"] {
            assert!(addons.read(wrong).await.is_err(), "{wrong}");
        }
        assert!(addons.remove("../one").is_err());
        let _ = fs::remove_dir_all(root);
    }

    /// The addon that comes with the source, on an answer like Torrentio's.
    #[tokio::test]
    async fn rutracker_reads_the_list() {
        let main = include_str!("../../addons/rutracker/main.js");
        let answer = json!({ "streams": [
            { "name": "Torrentio\n1080p", "title": "A Film [1080p]\n👤 3 💾 1.5 GB ⚙️ Rutracker", "infoHash": "A".repeat(40) },
            { "name": "Torrentio\n4k", "title": "A Series / Season 1\nEpisode 2.mkv\n👤 53 💾 700 MB ⚙️ Rutracker\n🇬🇧", "infoHash": "b".repeat(40),
              "fileIdx": 1, "sources": ["tracker:http://t.test/ann?magnet", "dht:abc"] },
            { "title": "No torrent", "url": "https://example.test" },
        ] });
        // In place of the site, a fetch that remembers what it was asked and fails once.
        let fake = format!(
            "let tries = 0; globalThis.fetch = async (url) => {{ console.log(url); return {{ ok: tries++ > 0, status: 502, json: async () => ({answer}) }} }};
            export {{ magnets }} from './rutracker.js';"
        );
        let package = Package::read(&pack(&[("addon.json", include_str!("../../addons/rutracker/addon.json")), ("main.js", &fake), ("rutracker.js", main)])).unwrap();
        let said = Arc::new(Mutex::new(Vec::new()));
        let log = said.clone();
        let client = script::client(&package.manifest).unwrap();
        let title = json!({ "kind": "tv", "imdb": "tt0903747", "season": 1, "episode": 2 });
        let answer = script::call(package, client, "magnets", title, Arc::new(move |t| log.lock().unwrap().push(t.to_owned()))).await.unwrap();
        assert_eq!(said.lock().unwrap()[1], "https://torrentio.strem.fun/providers=rutracker/stream/series/tt0903747:1:2.json");
        let (found, wrong) = offers::check(answer).unwrap();
        assert_eq!((found.len(), wrong.len()), (2, 0));
        let series = &found[0];
        assert_eq!((series.title.as_str(), series.filename.as_deref(), series.file), ("A Series / Season 1", Some("Episode 2.mkv"), Some(1)));
        assert_eq!((series.quality.as_str(), series.seeders, series.size), ("4k", Some(53), Some(700 * 1024 * 1024)));
        assert!(series.magnet.ends_with("&dn=A%20Series%20%2F%20Season%201&tr=http%3A%2F%2Ft.test%2Fann%3Fmagnet"), "{}", series.magnet);
        let film = &found[1];
        assert_eq!((film.hash.clone(), film.filename.as_deref(), film.seeders, film.size), ("a".repeat(40), None, Some(3), Some(1_610_612_736)));
    }
}
