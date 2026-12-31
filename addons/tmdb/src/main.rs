//! Movies and series from The Movie Database, read with the user's own key.

mod catalog;
mod secret;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{bail, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::sync::Mutex;

struct Addon {
    catalog: catalog::Catalog,
    key_file: PathBuf,
    /// Saves happen one at a time.
    saving: Mutex<()>,
}

#[derive(Deserialize)]
struct Key {
    key: String,
}

#[derive(Deserialize)]
struct Language {
    language: String,
}

#[derive(Deserialize)]
struct Search {
    query: String,
    section: Option<String>,
    sort: String,
    page: Option<u64>,
    language: String,
}

#[derive(Deserialize)]
struct Wanted {
    kind: String,
    id: u64,
    language: String,
}

impl Addon {
    fn key(&self) -> Result<String> {
        let key = secret::load(&self.key_file)?;
        if key.is_empty() {
            bail!("Add your TMDB API key to search.");
        }
        Ok(key)
    }

    async fn answer(&self, method: &str, args: Value) -> Result<Value> {
        Ok(match method {
            "has_key" => json!(!secret::load(&self.key_file)?.is_empty()),
            "save_key" => {
                let key = volna_addon::args::<Key>(args)?.key.trim().to_owned();
                if key.is_empty() {
                    bail!("The key is empty.");
                }
                // Only a key TMDB accepts is kept.
                self.catalog.check(&key).await?;
                let _one = self.saving.lock().await;
                json!(secret::save(&self.key_file, &key)?)
            }
            "sections" => json!(self.catalog.sections(&self.key()?, &volna_addon::args::<Language>(args)?.language).await?),
            "search" => {
                let a: Search = volna_addon::args(args)?;
                let page = a.page.unwrap_or(1);
                json!(self.catalog.search(&self.key()?, &a.query, a.section.as_deref(), &a.sort, page, &a.language).await?)
            }
            "title" => {
                let a: Wanted = volna_addon::args(args)?;
                json!(self.catalog.title(&self.key()?, &a.kind, a.id, &a.language).await?)
            }
            _ => bail!("unknown method {method}"),
        })
    }
}

/// Before there were addons, the app kept the key in its own folder, two above this addon's.
fn adopt_old_key(folder: &Path, key_file: &Path) {
    if let Some(old) = folder.ancestors().nth(2).map(|app| app.join("tmdb.dat")) {
        if !key_file.exists() && old.exists() {
            let _ = fs::rename(old, key_file);
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    let folder = volna_addon::data_folder()?;
    let key_file = folder.join("key.dat");
    adopt_old_key(&folder, &key_file);
    let addon = Arc::new(Addon { catalog: Default::default(), key_file, saving: Mutex::new(()) });
    volna_addon::serve(move |method, args| {
        let addon = addon.clone();
        async move { addon.answer(&method, args).await }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_over_the_key_the_app_kept() {
        let root = std::env::temp_dir().join(format!("volna-tmdb-test-adopt-{}", std::process::id()));
        let folder = root.join("addon-data").join("tmdb");
        fs::create_dir_all(&folder).unwrap();
        let key_file = folder.join("key.dat");
        adopt_old_key(&folder, &key_file);
        assert!(!key_file.exists());
        fs::write(root.join("tmdb.dat"), "old").unwrap();
        adopt_old_key(&folder, &key_file);
        assert_eq!(fs::read(&key_file).unwrap(), b"old");
        assert!(!root.join("tmdb.dat").exists());
        fs::write(root.join("tmdb.dat"), "older").unwrap();
        adopt_old_key(&folder, &key_file);
        assert_eq!(fs::read(&key_file).unwrap(), b"old", "a key already here stays");
        let _ = fs::remove_dir_all(root);
    }
}
