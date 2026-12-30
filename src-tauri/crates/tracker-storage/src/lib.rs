//! Storage layer: SQLite WAL.

use std::fmt;
use std::path::Path;

use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;

/// `app_settings` key holding the version of the catalog last loaded into `items`.
pub const CATALOG_VERSION_KEY: &str = "catalog_version";

/// Schema migrations, applied in order. `PRAGMA user_version` records how many have run.
const MIGRATIONS: &[&str] = &[
    // 1: item catalog and settings.
    "CREATE TABLE items (
        id          INTEGER PRIMARY KEY,
        slug        TEXT,
        name_zh     TEXT,
        name_vi     TEXT NOT NULL,
        category    TEXT NOT NULL,
        rarity      INTEGER,
        tags_json   TEXT NOT NULL DEFAULT '{}',
        codex_group TEXT,
        icon        TEXT
    );
    CREATE INDEX items_name_vi ON items(name_vi);
    CREATE INDEX items_codex_group ON items(codex_group) WHERE codex_group IS NOT NULL;
    CREATE TABLE app_settings (
        key        TEXT PRIMARY KEY,
        value_json TEXT NOT NULL
    );",
];

#[derive(Debug)]
pub enum Error {
    Sqlite(rusqlite::Error),
    Catalog(serde_json::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Sqlite(e) => write!(f, "sqlite: {e}"),
            Error::Catalog(e) => write!(f, "catalog: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::Sqlite(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Catalog(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// The bundled catalog file, as written by `scripts/build-catalog.mjs`.
#[derive(Debug, Deserialize)]
struct CatalogFile {
    version: String,
    items: Vec<CatalogItem>,
}

#[derive(Debug, Deserialize)]
struct CatalogItem {
    id: i64,
    slug: Option<String>,
    name_vi: String,
    category: String,
    rarity: Option<i64>,
    #[serde(default)]
    tags: serde_json::Value,
    codex_group: Option<String>,
    icon: Option<String>,
}

/// What `sync_catalog` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogSync {
    /// `items` already holds this catalog version; nothing was written.
    UpToDate { version: String },
    /// The catalog was (re)loaded.
    Loaded { version: String, count: usize },
}

pub struct Storage {
    conn: Connection,
}

impl Storage {
    /// Opens (or creates) the database file in WAL mode and runs pending migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(mut conn: Connection) -> Result<Self> {
        conn.pragma_update(None, "foreign_keys", "ON")?;
        migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        let raw: Option<String> = self
            .conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = ?1",
                [key],
                |r| r.get(0),
            )
            .optional()?;
        Ok(raw.map(|s| serde_json::from_str(&s)).transpose()?)
    }

    /// Loads the bundled catalog into `items` unless this version is already loaded.
    ///
    /// Rows are upserted, never deleted, so ids that later tables reference stay valid
    /// even if a newer catalog drops them.
    pub fn sync_catalog(&mut self, catalog_json: &str) -> Result<CatalogSync> {
        let catalog: CatalogFile = serde_json::from_str(catalog_json)?;
        let loaded = self.setting(CATALOG_VERSION_KEY)?;
        if loaded.as_ref().and_then(|v| v.as_str()) == Some(catalog.version.as_str()) {
            return Ok(CatalogSync::UpToDate {
                version: catalog.version,
            });
        }

        let tx = self.conn.transaction()?;
        {
            let mut upsert = tx.prepare(
                "INSERT INTO items (id, slug, name_vi, category, rarity, tags_json, codex_group, icon)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                    slug = excluded.slug, name_vi = excluded.name_vi,
                    category = excluded.category, rarity = excluded.rarity,
                    tags_json = excluded.tags_json, codex_group = excluded.codex_group,
                    icon = excluded.icon",
            )?;
            for it in &catalog.items {
                let tags = if it.tags.is_null() {
                    "{}".to_owned()
                } else {
                    it.tags.to_string()
                };
                upsert.execute(params![
                    it.id,
                    it.slug,
                    it.name_vi,
                    it.category,
                    it.rarity,
                    tags,
                    it.codex_group,
                    it.icon
                ])?;
            }
        }
        tx.execute(
            "INSERT INTO app_settings (key, value_json) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![
                CATALOG_VERSION_KEY,
                serde_json::Value::from(catalog.version.as_str()).to_string()
            ],
        )?;
        tx.commit()?;

        Ok(CatalogSync::Loaded {
            version: catalog.version,
            count: catalog.items.len(),
        })
    }

    pub fn item_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM items", [], |r| r.get(0))?)
    }
}

fn migrate(conn: &mut Connection) -> Result<()> {
    let applied: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (version, sql) in (1..).zip(MIGRATIONS).skip_while(|(v, _)| *v <= applied) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", version)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog(version: &str, name: &str) -> String {
        format!(
            r#"{{"version":"{version}","count":2,"items":[
                {{"id":41001,"slug":"calico-koi","name_vi":"{name}","category":"fish","rarity":2,
                  "tags":{{"sources":["Câu Cá"]}},"codex_group":"fish","icon":"images/fish/41001.webp"}},
                {{"id":30130,"slug":"iron-ore","name_vi":"Quặng Sắt","category":"material","rarity":1,
                  "tags":{{}},"codex_group":null,"icon":null}}
            ]}}"#
        )
    }

    #[test]
    fn loads_catalog_once_per_version() {
        let mut s = Storage::open_in_memory().unwrap();
        assert_eq!(
            s.sync_catalog(&catalog("v1", "Cá Koi Calico")).unwrap(),
            CatalogSync::Loaded {
                version: "v1".into(),
                count: 2
            }
        );
        assert_eq!(s.item_count().unwrap(), 2);
        assert_eq!(
            s.sync_catalog(&catalog("v1", "Cá Koi Calico")).unwrap(),
            CatalogSync::UpToDate {
                version: "v1".into()
            }
        );
        assert_eq!(
            s.setting(CATALOG_VERSION_KEY).unwrap(),
            Some(serde_json::json!("v1"))
        );
    }

    #[test]
    fn new_version_updates_rows_in_place() {
        let mut s = Storage::open_in_memory().unwrap();
        s.sync_catalog(&catalog("v1", "Cá Koi Calico")).unwrap();
        s.sync_catalog(&catalog("v2", "Cá Koi Tam Thể")).unwrap();
        let name: String = s
            .conn
            .query_row("SELECT name_vi FROM items WHERE id = 41001", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(name, "Cá Koi Tam Thể");
        assert_eq!(s.item_count().unwrap(), 2);
    }

    #[test]
    fn bundled_catalog_parses_and_loads() {
        let json = include_str!("../../../resources/catalog.json");
        let mut s = Storage::open_in_memory().unwrap();
        let CatalogSync::Loaded { count, .. } = s.sync_catalog(json).unwrap() else {
            panic!("fresh database should load the catalog");
        };
        assert_eq!(s.item_count().unwrap(), count as i64);
        let codex: i64 = s
            .conn
            .query_row(
                "SELECT COUNT(*) FROM items WHERE codex_group IS NOT NULL",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(codex > 300, "expected the creature codex, got {codex}");
    }
}
