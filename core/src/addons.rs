//! Addons: programs, each in a folder of its own with an `addon.json`, that answer questions the
//! core has no answer to. `addons/README.md` describes how to write one.
//!
//! An addon is started when first asked something and spoken to over its standard input and output,
//! one JSON object to a line.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex as Lock,
    },
    time::Duration,
};

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::{oneshot, Mutex},
};

/// Long enough for an addon to try a slow site a few times.
const PATIENCE: Duration = Duration::from_secs(90);
const MANIFEST: &str = "addon.json";
/// An addon with a file of this name in its folder is turned off.
const OFF: &str = "off";
/// The kind of addon of which one at a time is in use.
const CATALOG: &str = "catalog";

/// What the user is asked for when an addon needs a key.
#[derive(Serialize, Deserialize, Debug)]
pub struct Key {
    pub name: String,
    #[serde(default)]
    pub help: String,
    pub url: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Manifest {
    /// Also the name of the addon's folder.
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub description: String,
    /// A file in the addon's folder.
    pub program: String,
    /// `catalog` and `magnets` are understood.
    pub provides: Vec<String>,
    pub key: Option<Key>,
    pub credit: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct Installed {
    #[serde(flatten)]
    pub manifest: Manifest,
    pub enabled: bool,
    /// Why the addon cannot be used.
    pub problem: Option<String>,
}

/// Safe as a folder name.
fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn manifest(folder: &Path) -> Result<Manifest> {
    let bytes = fs::read(folder.join(MANIFEST)).with_context(|| format!("There is no readable {MANIFEST} in that folder"))?;
    let manifest: Manifest = serde_json::from_slice(&bytes).with_context(|| format!("{MANIFEST} could not be understood"))?;
    ensure!(valid(&manifest.id), "an addon's id is made of lower case letters, digits and hyphens");
    let program = Path::new(&manifest.program);
    ensure!(program.file_name() == Some(program.as_os_str()), "an addon's program is a file in its own folder");
    ensure!(folder.join(program).is_file(), "the addon's program, {}, is missing", manifest.program);
    Ok(manifest)
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (kind, target) = (entry.file_type()?, to.join(entry.file_name()));
        if kind.is_dir() {
            copy(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Removes a folder that may not be there.
fn clear(folder: &Path) -> Result<()> {
    if folder.exists() {
        fs::remove_dir_all(folder).with_context(|| format!("could not remove {}", folder.display()))?;
    }
    Ok(())
}

type Answer = Result<Value, String>;
/// Who waits for which answer; `None` once the addon has stopped.
type Waiting = Arc<Lock<Option<HashMap<u64, oneshot::Sender<Answer>>>>>;

#[derive(Deserialize)]
struct Reply {
    id: u64,
    #[serde(default)]
    result: Value,
    error: Option<String>,
}

/// The conversation with one running addon.
struct Link {
    input: Mutex<Box<dyn AsyncWrite + Send + Unpin>>,
    waiting: Waiting,
    next: AtomicU64,
}

impl Link {
    fn new(input: impl AsyncWrite + Send + Unpin + 'static, output: impl AsyncRead + Send + Unpin + 'static) -> Self {
        let waiting: Waiting = Arc::new(Lock::new(Some(HashMap::new())));
        let answered = waiting.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(output).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                // Anything else an addon prints is passed over.
                let Ok(reply) = serde_json::from_str::<Reply>(&line) else { continue };
                let asker = answered.lock().unwrap().as_mut().and_then(|w| w.remove(&reply.id));
                if let Some(asker) = asker {
                    let _ = asker.send(reply.error.map_or(Ok(reply.result), Err));
                }
            }
            // Dropping the askers' senders tells them there will be no answer.
            answered.lock().unwrap().take();
        });
        Self { input: Mutex::new(Box::new(input)), waiting, next: AtomicU64::new(1) }
    }

    fn open(&self) -> bool {
        self.waiting.lock().unwrap().is_some()
    }

    async fn ask(&self, method: &str, args: Value) -> Result<Value> {
        const STOPPED: &str = "The addon stopped before it answered.";
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (send, answer) = oneshot::channel();
        self.waiting.lock().unwrap().as_mut().context(STOPPED)?.insert(id, send);
        let asked = async {
            let line = format!("{}\n", json!({ "id": id, "method": method, "args": args }));
            let mut input = self.input.lock().await;
            input.write_all(line.as_bytes()).await.context(STOPPED)?;
            input.flush().await.context(STOPPED)?;
            drop(input);
            answer.await.context(STOPPED)?.map_err(anyhow::Error::msg)
        };
        let outcome = tokio::time::timeout(PATIENCE, asked).await;
        if let Some(waiting) = self.waiting.lock().unwrap().as_mut() {
            waiting.remove(&id);
        }
        outcome.context("The addon did not answer in time.")?
    }
}

struct Running {
    link: Arc<Link>,
    child: Child,
}

pub struct Addons {
    folder: PathBuf,
    /// Holds a folder for each addon to keep things in.
    data: PathBuf,
    /// Held while addons are started, changed or removed, so none starts from a half-copied folder.
    running: Mutex<HashMap<String, Running>>,
}

impl Addons {
    pub fn new(folder: PathBuf, data: PathBuf) -> Self {
        Self { folder, data, running: Mutex::default() }
    }

    fn place(&self, id: &str) -> Result<PathBuf> {
        ensure!(valid(id), "unknown addon");
        let place = self.folder.join(id);
        ensure!(place.is_dir(), "The addon {id} is not installed.");
        Ok(place)
    }

    /// Everything in the addons folder, by id. An addon that cannot be used is listed with the reason.
    pub fn list(&self) -> Vec<Installed> {
        let mut found: Vec<_> = fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| Some((entry.file_name().into_string().ok().filter(|n| valid(n))?, entry.path())))
            .filter(|(_, place)| place.is_dir())
            .map(|(id, place)| {
                let read = manifest(&place).and_then(|m| {
                    ensure!(m.id == id, "its folder should be named {}", m.id);
                    Ok(m)
                });
                match read {
                    Ok(manifest) => Installed { manifest, enabled: !place.join(OFF).exists(), problem: None },
                    Err(error) => Installed {
                        manifest: Manifest {
                            name: id.clone(),
                            id,
                            version: String::new(),
                            description: String::new(),
                            program: String::new(),
                            provides: Vec::new(),
                            key: None,
                            credit: None,
                        },
                        enabled: false,
                        problem: Some(format!("{error:#}")),
                    },
                }
            })
            .collect();
        found.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
        found
    }

    pub async fn ask(&self, id: &str, method: &str, args: Value) -> Result<Value> {
        let link = self.link(id).await?;
        link.ask(method, args).await
    }

    /// The conversation with an addon, which is started if it is not running.
    async fn link(&self, id: &str) -> Result<Arc<Link>> {
        let mut running = self.running.lock().await;
        if let Some(found) = running.get(id).filter(|r| r.link.open()) {
            return Ok(found.link.clone());
        }
        let place = self.place(id)?;
        ensure!(!place.join(OFF).exists(), "The addon {id} is turned off.");
        let manifest = manifest(&place)?;
        let data = self.data.join(id);
        fs::create_dir_all(&data)?;
        let mut command = Command::new(place.join(&manifest.program));
        command
            .current_dir(&place)
            .env("VOLNA_ADDON_DATA", &data)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        // No console window: this is CREATE_NO_WINDOW.
        #[cfg(windows)]
        command.creation_flags(0x0800_0000);
        let mut child = command.spawn().with_context(|| format!("{} could not be started", manifest.name))?;
        let (Some(input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { bail!("the addon cannot be spoken to") };
        let link = Arc::new(Link::new(input, output));
        running.insert(id.to_owned(), Running { link: link.clone(), child });
        Ok(link)
    }

    /// Installs the addon in `source`, replacing an earlier copy but keeping what that one saved.
    /// Returns its id.
    pub async fn install(&self, source: &Path) -> Result<String> {
        let id = manifest(source)?.id;
        let mut running = self.running.lock().await;
        // Copied aside first, so a failed copy leaves the earlier one whole.
        let draft = self.folder.join(format!(".new-{id}"));
        clear(&draft)?;
        copy(source, &draft).context("the addon could not be copied")?;
        stop(&mut running, &id).await;
        let place = self.folder.join(&id);
        clear(&place)?;
        fs::rename(&draft, &place).context("the addon could not be put in place")?;
        self.switch(&mut running, &id, true).await?;
        Ok(id)
    }

    pub async fn enable(&self, id: &str, enabled: bool) -> Result<()> {
        self.switch(&mut *self.running.lock().await, id, enabled).await
    }

    async fn switch(&self, running: &mut HashMap<String, Running>, id: &str, enabled: bool) -> Result<()> {
        let mark = self.place(id)?.join(OFF);
        if !enabled {
            fs::write(mark, "")?;
            stop(running, id).await;
            return Ok(());
        }
        if mark.exists() {
            fs::remove_file(mark)?;
        }
        // Titles come from one catalog, so the one just chosen takes over.
        let listed = self.list();
        let catalog = |a: &Installed| a.manifest.provides.iter().any(|p| p == CATALOG);
        if listed.iter().any(|a| a.manifest.id == id && catalog(a)) {
            for other in listed.iter().filter(|a| a.manifest.id != id && a.enabled && catalog(a)) {
                fs::write(self.folder.join(&other.manifest.id).join(OFF), "")?;
                stop(running, &other.manifest.id).await;
            }
        }
        Ok(())
    }

    /// Removes an addon and what it saved, such as a key.
    pub async fn remove(&self, id: &str) -> Result<()> {
        let mut running = self.running.lock().await;
        let place = self.place(id)?;
        stop(&mut running, id).await;
        clear(&place)?;
        clear(&self.data.join(id))
    }
}

/// Ends an addon's program and waits until it is gone, so that its files can be replaced.
async fn stop(running: &mut HashMap<String, Running>, id: &str) {
    if let Some(mut addon) = running.remove(id) {
        let _ = addon.child.kill().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(folder: &Path, id: &str, provides: &str, program: &str) {
        fs::create_dir_all(folder).unwrap();
        fs::write(folder.join("program"), program).unwrap();
        let text = json!({ "id": id, "name": id, "program": "program", "provides": [provides] });
        fs::write(folder.join(MANIFEST), text.to_string()).unwrap();
        #[cfg(unix)]
        fs::set_permissions(folder.join("program"), std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }

    fn root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("volna-core-test-addons-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        root
    }

    #[tokio::test]
    async fn matches_answers_to_questions() {
        let (ours, theirs) = tokio::io::duplex(4096);
        let (output, input) = tokio::io::split(ours);
        let link = Link::new(input, output);
        let (read, mut write) = tokio::io::split(theirs);
        // Answers two questions in the wrong order, with noise between, then leaves.
        tokio::spawn(async move {
            let mut lines = BufReader::new(read).lines();
            let mut asked = Vec::new();
            for _ in 0..2 {
                asked.push(serde_json::from_str::<Value>(&lines.next_line().await.unwrap().unwrap()).unwrap());
            }
            for question in asked.iter().rev() {
                let reply = match question["method"].as_str().unwrap() {
                    "echo" => json!({ "id": question["id"], "result": question["args"] }),
                    _ => json!({ "id": question["id"], "error": "cannot" }),
                };
                write.write_all(format!("noise\n{reply}\n").as_bytes()).await.unwrap();
            }
            lines.next_line().await.unwrap();
        });
        let (echo, other) = tokio::join!(link.ask("echo", json!({ "a": 1 })), link.ask("other", json!(null)));
        assert_eq!(echo.unwrap(), json!({ "a": 1 }));
        assert_eq!(other.unwrap_err().to_string(), "cannot");
        assert!(link.open());
        assert!(link.ask("last", json!(null)).await.unwrap_err().to_string().contains("stopped"));
        assert!(!link.open());
    }

    #[tokio::test]
    async fn installs_switches_and_removes() {
        let root = root("install");
        let addons = Addons::new(root.join("addons"), root.join("data"));
        assert!(addons.list().is_empty());
        write(&root.join("one"), "first", "catalog", "old");
        write(&root.join("two"), "second", "catalog", "");
        write(&root.join("three"), "finder", "magnets", "");
        for source in ["one", "three", "two"] {
            addons.install(&root.join(source)).await.unwrap();
        }
        let state = || addons.list().into_iter().map(|a| (a.manifest.id, a.enabled)).collect::<Vec<_>>();
        let expect = |on: [bool; 3]| ["finder", "first", "second"].map(str::to_owned).into_iter().zip(on).collect::<Vec<_>>();
        assert_eq!(state(), expect([true, false, true]), "one catalog at a time");
        addons.enable("first", true).await.unwrap();
        addons.enable("finder", false).await.unwrap();
        assert_eq!(state(), expect([false, true, false]));
        assert!(addons.ask("finder", "magnets", json!({})).await.unwrap_err().to_string().contains("turned off"));

        // A new copy replaces the program and keeps what the addon saved.
        let saved = root.join("data").join("first").join("key");
        fs::create_dir_all(saved.parent().unwrap()).unwrap();
        fs::write(&saved, "k").unwrap();
        write(&root.join("one"), "first", "catalog", "new");
        assert_eq!(addons.install(&root.join("one")).await.unwrap(), "first");
        assert_eq!(fs::read_to_string(root.join("addons/first/program")).unwrap(), "new");
        assert!(saved.exists());
        addons.remove("first").await.unwrap();
        assert!(!saved.exists() && !root.join("addons/first").exists());
        assert!(addons.remove("../data").await.is_err());
        let _ = fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn refuses_what_is_not_an_addon() {
        let root = root("refuse");
        let addons = Addons::new(root.join("addons"), root.join("data"));
        fs::create_dir_all(root.join("empty")).unwrap();
        assert!(addons.install(&root.join("empty")).await.is_err());
        write(&root.join("escaping"), "../x", "magnets", "");
        assert!(addons.install(&root.join("escaping")).await.is_err());
        write(&root.join("outside"), "outside", "magnets", "");
        fs::write(root.join("outside").join(MANIFEST), r#"{"id":"outside","name":"x","program":"../program","provides":[]}"#).unwrap();
        fs::write(root.join("program"), "").unwrap();
        assert!(addons.install(&root.join("outside")).await.is_err());
        // Put there by hand and broken, it is listed with the reason.
        write(&root.join("addons").join("misplaced"), "other", "magnets", "");
        let listed = addons.list();
        assert_eq!((listed.len(), listed[0].enabled), (1, false));
        assert!(listed[0].problem.as_ref().unwrap().contains("named other"), "{:?}", listed[0].problem);
        let _ = fs::remove_dir_all(root);
    }

    /// Runs a real program, which has to survive neither a crash nor being turned off.
    #[cfg(unix)]
    #[tokio::test]
    async fn runs_a_program_and_starts_it_again() {
        let root = root("run");
        let addons = Addons::new(root.join("addons"), root.join("data"));
        // Gives its process number and data folder as the first answer, then leaves at the second question.
        let script = "#!/bin/sh\nread line\necho \"{\\\"id\\\":1,\\\"result\\\":[$$,\\\"$VOLNA_ADDON_DATA\\\"]}\"\nread line\n";
        write(&root.join("source"), "script", "magnets", script);
        addons.install(&root.join("source")).await.unwrap();
        let first = addons.ask("script", "magnets", json!({})).await.unwrap();
        assert_eq!(first[1], json!(root.join("data").join("script")));
        assert!(addons.ask("script", "magnets", json!({})).await.unwrap_err().to_string().contains("stopped"));
        let second = addons.ask("script", "magnets", json!({})).await.unwrap();
        assert_ne!(first[0], second[0], "started again");
        addons.enable("script", false).await.unwrap();
        assert!(!Path::new(&format!("/proc/{}", second[0])).exists(), "turned off, it does not keep running");
        let _ = fs::remove_dir_all(root);
    }
}
