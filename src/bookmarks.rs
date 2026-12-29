//! ブックマークの保持と保存（設定ディレクトリの bookmarks.json）。
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bookmark {
    /// 全ファイル共通の通し番号。削除しても使い回さない。
    pub id: u64,
    pub path: String,
    pub time: f64,
    #[serde(default)]
    pub name: Option<String>,
}

impl Bookmark {
    pub fn display_name(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| format!("名称未設定{}", self.id))
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Data {
    last_number: u64,
    bookmarks: Vec<Bookmark>,
}

#[derive(Default)]
pub struct Bookmarks {
    data: Data,
    /// Noneのときは保存しない（読み込めなかったファイルを上書きしないため）
    file: Option<PathBuf>,
}

impl Bookmarks {
    pub fn load() -> Self {
        let Some(dir) = dirs::config_dir() else {
            log::error!("Failed to get config directory");
            return Self::default();
        };
        Self::load_from(dir.join(crate::APP_NAME).join("bookmarks.json"))
    }

    fn load_from(file: PathBuf) -> Self {
        let data = match std::fs::read_to_string(&file) {
            Ok(text) => serde_json::from_str(&text).context("parse"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Data::default()),
            Err(e) => Err(e).context("read"),
        };
        match data {
            Ok(data) => Self {
                data,
                file: Some(file),
            },
            Err(e) => {
                log::error!("Failed to load {}: {e:#}", file.display());
                Self::default()
            }
        }
    }

    pub fn can_save(&self) -> bool {
        self.file.is_some()
    }

    pub fn all(&self) -> &[Bookmark] {
        &self.data.bookmarks
    }

    pub fn add(&mut self, path: &str, time: f64) -> Result<String> {
        self.data.last_number += 1;
        let bookmark = Bookmark {
            id: self.data.last_number,
            path: path.to_owned(),
            time,
            name: None,
        };
        let name = bookmark.display_name();
        self.data.bookmarks.push(bookmark);
        self.save()?;
        Ok(name)
    }

    /// 空の名前は「名称未設定n」に戻す。
    pub fn rename(&mut self, id: u64, name: &str) -> Result<()> {
        if let Some(bookmark) = self.data.bookmarks.iter_mut().find(|b| b.id == id) {
            let name = name.trim();
            bookmark.name = (!name.is_empty()).then(|| name.to_owned());
        }
        self.save()
    }

    pub fn remove(&mut self, id: u64) -> Result<Option<Bookmark>> {
        let index = self.data.bookmarks.iter().position(|b| b.id == id);
        let removed = index.map(|i| self.data.bookmarks.remove(i));
        self.save()?;
        Ok(removed)
    }

    pub fn restore(&mut self, bookmark: Bookmark) -> Result<()> {
        self.data.bookmarks.push(bookmark);
        self.save()
    }

    /// 過去に付けた名前を、新しいものから重複なく返す。
    pub fn past_names(&self, input: &str) -> Vec<String> {
        let input = input.to_lowercase();
        let mut names: Vec<String> = Vec::new();
        for name in self
            .data
            .bookmarks
            .iter()
            .rev()
            .filter_map(|b| b.name.as_ref())
        {
            if name.to_lowercase().contains(&input) && !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    fn save(&self) -> Result<()> {
        let file = self
            .file
            .as_ref()
            .context("bookmarks.json is not writable")?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // 書き込み途中で終了しても、元のファイルが残るようにする
        let temporary = file.with_extension("json.tmp");
        std::fs::write(&temporary, serde_json::to_string_pretty(&self.data)?)?;
        std::fs::rename(&temporary, file)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_global_and_never_reused() {
        let file = std::env::temp_dir().join(format!("chronos-bm-{}.json", std::process::id()));
        let mut bookmarks = Bookmarks::load_from(file.clone());
        bookmarks.add("a.mkv", 1.0).unwrap();
        bookmarks.add("b.mkv", 2.0).unwrap();
        bookmarks.remove(2).unwrap();
        let mut reloaded = Bookmarks::load_from(file.clone());
        assert_eq!(reloaded.add("a.mkv", 3.0).unwrap(), "名称未設定3");
        reloaded.rename(1, "散開").unwrap();
        assert_eq!(reloaded.past_names("散"), ["散開"]);
        reloaded.rename(1, " ").unwrap();
        assert_eq!(reloaded.all()[0].display_name(), "名称未設定1");
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_broken_file_is_not_overwritten() {
        let file = std::env::temp_dir().join(format!("chronos-bm-bad-{}.json", std::process::id()));
        std::fs::write(&file, "broken").unwrap();
        let mut bookmarks = Bookmarks::load_from(file.clone());
        assert!(bookmarks.add("a.mkv", 1.0).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "broken");
        std::fs::remove_file(file).unwrap();
    }
}
