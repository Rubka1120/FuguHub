use crate::lang::tr;
use anyhow::{Context, Result, bail, ensure};
use image::{ImageFormat, ImageReader, Limits};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    io::Cursor,
    path::Path,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

pub type Parts = BTreeMap<String, Vec<u8>>;
pub const MARK: &str = "application/x-fuguhub-origin";
pub const TEXT: &str = "text/plain;charset=utf-8";
pub const MAX: usize = 32 * 1024 * 1024;
pub fn plain(text: &str) -> Parts {
    [TEXT, "text/plain", "UTF8_STRING"]
        .into_iter()
        .map(|name| (name.to_string(), text.as_bytes().to_vec()))
        .collect()
}
pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: crate::lang::Language,
    pub private: bool,
    pub shortcut_disabled: bool,
    pub passwords: bool,
    pub images: bool,
    pub paste: bool,
    pub limit: u32,
    pub days: u32,
    pub opacity: u8,
    pub theme: crate::appearance::Mode,
    pub system_accent: bool,
    pub custom_color: [u8; 3],
    pub positions: BTreeMap<String, [i32; 2]>,
    pub tones: BTreeMap<String, String>,
    pub recent: BTreeMap<String, Vec<String>>,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            language: crate::lang::Language::System,
            private: false,
            shortcut_disabled: false,
            passwords: true,
            images: true,
            paste: true,
            limit: 100,
            days: 30,
            opacity: 94,
            theme: crate::appearance::Mode::System,
            system_accent: true,
            custom_color: crate::appearance::DEFAULT,
            positions: BTreeMap::new(),
            tones: BTreeMap::new(),
            recent: BTreeMap::new(),
        }
    }
}
impl Settings {
    pub fn remember_position(&mut self, screen: &str, position: [i32; 2]) {
        // Wayland can report the active output only after the overlay opens.
        self.positions.insert("default".into(), position);
        if !screen.is_empty() && screen != "default" {
            self.positions.insert(screen.into(), position);
        }
    }
    pub fn position(&self, screen: &str) -> Option<[i32; 2]> {
        self.positions
            .get(screen)
            .or_else(|| self.positions.get("default"))
            .or_else(|| {
                if self.positions.len() == 1 {
                    self.positions.values().next()
                } else {
                    None
                }
            })
            .copied()
    }

    pub fn preferred<'a>(&'a self, v: &'a str) -> &'a str {
        let Some(p) = crate::catalog::palette(v) else {
            return v;
        };
        self.tones
            .get(p[0])
            .filter(|t| p.contains(&t.as_str()))
            .map_or(p[0], String::as_str)
    }
    fn normalize_recent(&mut self) {
        if let Some(list) = self.recent.get_mut("1") {
            let mut seen = std::collections::HashSet::new();
            list.retain_mut(|v| {
                let base = crate::catalog::base(v);
                if base != v {
                    self.tones
                        .entry(base.to_owned())
                        .or_insert_with(|| v.clone());
                    *v = base.to_owned();
                }
                seen.insert(v.clone())
            });
        }
    }

    pub fn remember(&mut self, tab: usize, text: &str) {
        if self.private {
            return;
        }
        let text = if tab == 1 {
            let base = crate::catalog::base(text);
            if base != text {
                self.tones.insert(base.into(), text.into());
            } else {
                self.tones.remove(base);
            }
            base
        } else {
            text
        };
        let list = self.recent.entry(tab.to_string()).or_default();
        list.retain(|v| v != text);
        list.insert(0, text.to_owned());
        list.truncate(30);
    }
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub id: i64,
    pub kind: String,
    pub label: String,
    pub thumb: Option<Vec<u8>>,
    pub app: String,
    pub created: f64,
    pub pin: bool,
}
#[derive(Debug, Clone)]
pub struct Capture {
    pub time: f64,
    pub source: String,
    pub parts: Parts,
    pub info: Info,
    pub digest: Vec<u8>,
}
#[derive(Debug, Clone)]
pub struct Info {
    pub kind: &'static str,
    pub text: String,
    pub png: Option<Vec<u8>>,
}
fn kind(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().replace(' ', "").as_str() {
        "text/uri-list" | "x-special/gnome-copied-files" => Some("files"),
        "text/plain" | "text/plain;charset=utf-8" | "text" | "utf8_string" | "string" => {
            Some("text")
        }
        "image/png" | "image/jpeg" | "image/webp" | "image/gif" | "image/bmp" | "image/tiff" => {
            Some("image")
        }
        "text/html"
        | "text/html;charset=utf-8"
        | "text/rtf"
        | "application/rtf"
        | "application/x-kde-cutselection" => Some("extra"),
        _ => None,
    }
}
pub fn allowed(names: &[String], opt: &Settings) -> Vec<String> {
    if opt.private
        || names.len() > 128
        || names.iter().any(|name| {
            name == MARK
                || opt.passwords
                    && matches!(
                        name.split(';')
                            .next()
                            .unwrap_or_default()
                            .trim()
                            .to_ascii_lowercase()
                            .as_str(),
                        "x-kde-passwordmanagerhint"
                            | "application/x-kde-passwordmanagerhint"
                            | "application/x-kde-password-manager-hint"
                            | "application/x-keepassxc"
                            | "application/x-sensitive"
                    )
        })
    {
        return vec![];
    }
    let mut list: Vec<_> = names
        .iter()
        .filter(|n| kind(n).is_some_and(|k| k != "image" || opt.images))
        .cloned()
        .collect();
    list.sort();
    list.dedup();
    if list.iter().all(|n| kind(n) == Some("extra")) {
        list.clear()
    }
    list
}
pub fn describe(parts: &Parts, small: bool) -> Result<Info> {
    for category in ["files", "text", "image"] {
        let Some((name, data)) = parts
            .iter()
            .filter(|(k, v)| kind(k) == Some(category) && !v.is_empty())
            .min_by_key(|(k, _)| match k.as_str() {
                TEXT | "image/png" | "text/uri-list" => 0,
                "text/plain" | "UTF8_STRING" => 1,
                _ => 2,
            })
        else {
            continue;
        };
        if category == "image" {
            let mut reader = ImageReader::new(Cursor::new(data)).with_guessed_format()?;
            let mut limits = Limits::default();
            limits.max_alloc = Some(256 * 1024 * 1024);
            reader.limits(limits);
            let decoder = reader.into_decoder()?;
            let (w, h) = image::ImageDecoder::dimensions(&decoder);
            ensure!(
                u64::from(w) * u64::from(h) <= 40_000_000,
                tr("Изображение слишком большое", "Image too large")
            );
            let img = image::DynamicImage::from_decoder(decoder)?;
            let (x, y) = if small { (64, 64) } else { (420, 240) };
            let mut out = Cursor::new(Vec::new());
            img.thumbnail(x.min(w), y.min(h))
                .write_to(&mut out, ImageFormat::Png)?;
            return Ok(Info {
                kind: category,
                text: format!("{w} × {h}"),
                png: Some(out.into_inner()),
            });
        }
        let text = if name == "STRING" {
            data.iter().map(|&b| char::from(b)).collect()
        } else {
            String::from_utf8_lossy(data).into_owned()
        };
        return Ok(Info {
            kind: category,
            text: text.trim_end_matches('\0').replace('\0', "␀"),
            png: None,
        });
    }
    bail!(tr("Пустое содержимое", "Empty content"))
}
impl Capture {
    pub fn new(source: String, parts: Parts, time: f64) -> Result<Self> {
        let mut hash = Sha256::new();
        for (k, v) in &parts {
            hash.update(k.as_bytes());
            hash.update([0]);
            hash.update(Sha256::digest(v))
        }
        let mut info = describe(&parts, true)?;
        info.text = if info.png.is_some() {
            info.text
        } else {
            info.text
                .chars()
                .take(512)
                .collect::<String>()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        Ok(Self {
            source,
            parts,
            time,
            info,
            digest: hash.finalize().to_vec(),
        })
    }
}
pub struct Store {
    db: Connection,
    pub opt: Settings,
}
impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let db = Connection::open(path)?;
        db.busy_timeout(std::time::Duration::from_secs(2))?;
        db.execute_batch(
            "PRAGMA foreign_keys=ON;PRAGMA secure_delete=ON;
        CREATE TABLE IF NOT EXISTS items(id INTEGER PRIMARY KEY AUTOINCREMENT,hash BLOB UNIQUE,
        kind TEXT,label TEXT,thumb BLOB,app TEXT,created REAL,used REAL,pin INTEGER DEFAULT 0);
        CREATE TABLE IF NOT EXISTS payload(item INTEGER REFERENCES items ON DELETE CASCADE,
        mime TEXT,content BLOB,PRIMARY KEY(item,mime));
        CREATE TABLE IF NOT EXISTS config(k TEXT PRIMARY KEY,v TEXT);
        CREATE INDEX IF NOT EXISTS recency ON items(pin DESC,used DESC);",
        )?;
        let mut json = serde_json::Map::new();
        {
            let mut stmt = db.prepare("SELECT k,v FROM config")?;
            let mut rows = stmt.query([])?;
            while let Some(row) = rows.next()? {
                json.insert(
                    row.get(0)?,
                    serde_json::from_str(&row.get::<_, String>(1)?)?,
                );
            }
        }
        let mut opt: Settings = serde_json::from_value(json.into())?;
        opt.normalize_recent();
        opt.opacity = opt.opacity.clamp(45, 100);
        opt.limit = opt.limit.clamp(1, 500);
        let mut s = Self { db, opt };
        s.prune()?;
        Ok(s)
    }
    pub fn configure(&mut self, opt: Settings) -> Result<()> {
        let tx = self.db.transaction()?;
        if let serde_json::Value::Object(values) = serde_json::to_value(&opt)? {
            for (k, v) in values {
                tx.execute("REPLACE INTO config VALUES(?,?)", params![k, v.to_string()])?;
            }
        }
        if opt.limit != self.opt.limit || opt.days != self.opt.days {
            Self::trim(&tx, &opt)?
        }
        tx.commit()?;
        self.opt = opt;
        Ok(())
    }
    fn trim(db: &Connection, opt: &Settings) -> Result<()> {
        if opt.days > 0 {
            db.execute(
                "DELETE FROM items WHERE pin=0 AND used<?",
                [now() - 86400. * f64::from(opt.days)],
            )?;
        }
        db.execute("DELETE FROM items WHERE id IN (SELECT id FROM items WHERE pin=0 ORDER BY used DESC,id DESC LIMIT -1 OFFSET ?)",[opt.limit])?;
        Ok(())
    }
    pub fn prune(&mut self) -> Result<()> {
        Self::trim(&self.db, &self.opt)
    }
    pub fn save(&mut self, c: &Capture) -> Result<()> {
        if self.opt.private || (!self.opt.images && c.info.kind == "image") {
            return Ok(());
        }
        let tx = self.db.transaction()?;
        let id: i64 = tx.query_row(
            "INSERT INTO items(hash,kind,label,thumb,app,created,used)
            VALUES(?,?,?,?,?,?,?) ON CONFLICT(hash) DO UPDATE SET used=max(used,excluded.used)
            RETURNING id",
            params![
                c.digest,
                c.info.kind,
                c.info.text,
                c.info.png,
                c.source,
                c.time,
                c.time
            ],
            |r| r.get(0),
        )?;
        for (k, v) in &c.parts {
            tx.execute(
                "INSERT OR IGNORE INTO payload VALUES(?,?,?)",
                params![id, k, v],
            )?;
        }
        Self::trim(&tx, &self.opt)?;
        tx.commit()?;
        Ok(())
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        Ok(self.db.prepare("SELECT id,kind,label,thumb,app,created,pin FROM items ORDER BY pin DESC,used DESC,id DESC")?.query_map([],|r|Ok(Entry{id:r.get(0)?,kind:r.get(1)?,label:r.get(2)?,thumb:r.get(3)?,app:r.get(4)?,created:r.get(5)?,pin:r.get(6)?}))?.collect::<rusqlite::Result<_>>()?)
    }
    pub fn parts(&self, id: i64) -> Result<Arc<Parts>> {
        let parts: Parts = self
            .db
            .prepare("SELECT mime,content FROM payload WHERE item=?")?
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        parts
            .keys()
            .next()
            .context(tr("Запись больше недоступна", "Item no longer available"))?;
        Ok(Arc::new(parts))
    }
    pub fn pin(&mut self, id: i64) -> Result<()> {
        self.db
            .execute("UPDATE items SET pin=1-pin WHERE id=?", [id])?;
        self.prune()
    }
    pub fn delete(&self, id: Option<i64>) -> Result<()> {
        if let Some(i) = id {
            self.db.execute("DELETE FROM items WHERE id=?", [i])?;
        } else {
            self.db.execute("DELETE FROM items WHERE pin=0", [])?;
        }
        Ok(())
    }
    pub fn used(&self, id: i64) -> Result<()> {
        if !self.opt.private {
            self.db
                .execute("UPDATE items SET used=? WHERE id=?", params![now(), id])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persistent_history_preserves_full_text() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("history");
        let mut db = Store::open(&path)?;
        let text = "строка 😀\n".repeat(300);
        let item = Capture::new("editor".into(), plain(&text), now())?;
        db.save(&item)?;
        db.save(&item)?;
        assert_eq!(db.list()?.len(), 1);
        let id = db.list()?[0].id;
        db.pin(id)?;
        db.configure(Settings {
            limit: 2,
            opacity: 80,
            ..Settings::default()
        })?;
        for i in 0..5 {
            db.save(&Capture::new(String::new(), plain(&i.to_string()), now())?)?;
        }
        drop(db);
        let db = Store::open(&path)?;
        assert_eq!(db.opt.opacity, 80);
        assert_eq!(db.list()?.len(), 3);
        db.delete(None)?;
        assert_eq!(db.list()?.len(), 1);
        assert_eq!(db.parts(id)?[TEXT], text.as_bytes());
        db.delete(Some(id))?;
        assert!(db.parts(id).is_err());
        Ok(())
    }
    #[test]
    fn private_mode_blocks_inflight_captures() -> Result<()> {
        let mut db = Store::open(Path::new(":memory:"))?;
        let old = Capture::new("editor".into(), plain("old"), now())?;
        db.save(&old)?;
        let pending = Capture::new("editor".into(), plain("pending"), now())?;
        db.configure(Settings {
            private: true,
            ..Settings::default()
        })?;
        db.save(&pending)?;
        assert_eq!(db.list()?.len(), 1);
        assert_eq!(db.list()?[0].label, "old");
        Ok(())
    }
    #[test]
    fn privacy_filters() {
        let mut opt = Settings::default();
        for marker in [
            MARK,
            "application/x-keepassxc",
            "application/x-sensitive",
            "x-kde-passwordManagerHint",
            "application/x-sensitive; charset=utf-8",
        ] {
            assert!(allowed(&[TEXT.into(), marker.into()], &opt).is_empty());
        }
        opt.passwords = false;
        assert_eq!(
            allowed(&[TEXT.into(), "x-kde-passwordManagerHint".into()], &opt),
            [TEXT]
        );
        assert!(allowed(&[TEXT.into(), MARK.into()], &opt).is_empty());
        opt.images = false;
        assert!(allowed(&["image/png".into()], &opt).is_empty());
        opt.private = true;
        opt.remember(1, "😀");
        assert!(opt.recent.is_empty());
        assert!(allowed(&[TEXT.into()], &opt).is_empty());
    }
}

#[cfg(test)]
mod preference_tests {
    use super::*;
    #[test]
    fn saved_positions_survive_display_changes() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("db");
        let mut db = Store::open(&path)?;
        let mut opt = db.opt.clone();
        assert_eq!(opt.position("default"), None);
        opt.remember_position("DP-4", [170, 84]);
        opt.remember_position("HDMI-1", [44, 350]);
        db.configure(opt)?;
        drop(db);
        let db = Store::open(&path)?;
        assert_eq!(db.opt.position("DP-4"), Some([170, 84]));
        assert_eq!(db.opt.position("default"), Some([44, 350]));
        assert_eq!(db.opt.position("HDMI-1"), Some([44, 350]));
        Ok(())
    }
    #[test]
    fn language_preference_survives_restart() -> Result<()> {
        use crate::lang::Language;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("db");
        assert_eq!(Store::open(&path)?.opt.language, Language::System);
        for language in [Language::English, Language::Russian, Language::System] {
            let mut db = Store::open(&path)?;
            db.configure(Settings {
                language,
                ..db.opt.clone()
            })?;
            drop(db);
            assert_eq!(Store::open(&path)?.opt.language, language);
        }
        Ok(())
    }
    #[test]
    fn stored_individual_tones() -> Result<()> {
        let d = tempfile::tempdir()?;
        let path = d.path().join("db");
        let mut db = Store::open(&path)?;
        let mut opt = db.opt.clone();
        opt.remember(1, "👋🏿");
        opt.remember(1, "☝🏽");
        opt.remember(1, "👋🏾");
        db.configure(opt)?;
        drop(db);
        let mut opt = Store::open(&path)?.opt;
        assert_eq!(opt.recent["1"], ["👋", "☝️"]);
        assert_eq!(opt.preferred("👋"), "👋🏾");
        assert_eq!(opt.preferred("☝️"), "☝🏽");
        assert_eq!(opt.preferred("👏"), "👏");
        opt.remember(1, "👋");
        assert_eq!(opt.preferred("👋"), "👋");
        opt.private = true;
        opt.remember(1, "👋🏿");
        assert_eq!(opt.preferred("👋"), "👋");
        Ok(())
    }
}
