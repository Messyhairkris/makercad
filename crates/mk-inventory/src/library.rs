//! The workshop library (doc 04 section 4.3): the maker's own tools and materials, "global per
//! user (`library.db`, SQLite) and snapshotted per project". A kit adds its tools at once (then
//! the maker removes what they don't have); a material is a quick-add line, read and kept with
//! what it was understood as.
//!
//! Desktop only: SQLite is C code (the `rusqlite` crate with SQLite bundled), so this module is
//! not built for the browser (wasm32); the rest of the crate is.
//!
//! The file carries its schema version (`PRAGMA user_version`). An empty file is set up at the
//! newest version; an older one is brought up to it (nothing in it is lost); a file from a newer
//! MakerCAD is refused, never changed.
//!
//! Version 2 (D31) adds when a tool can be used: the days of the week, and a note.
//!
//! Version 3 (doc 20 §20.5) makes a material line a **stock line**: the material kind it is
//! (a catalogue name, "Pine"), where it is kept, the count at which it is running low, and its
//! photos. A photo is a file name inside the library's own `media` folder, never a path outside
//! it (doc 20 §20.7); the files themselves are the app's to write.
//!
//! Version 4 (doc 20 §20.9) adds what a stock line cost: a price history, each price with its
//! currency as the maker wrote it ("$", "£", "EUR"), where it was paid and when.

use std::fmt;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension, Row};

use crate::availability::Availability;
use crate::quickadd::{quick_add, Item, Kind};
use crate::taxonomy;
use crate::taxonomy_data::Access;

/// The schema this code writes and reads.
pub const SCHEMA_VERSION: i64 = 4;
/// The library's file name, in the app's data folder.
pub const FILE_NAME: &str = "library.db";

const SCHEMA_V1: &str = "
CREATE TABLE tools (
    id INTEGER PRIMARY KEY,
    kind TEXT NOT NULL,
    label TEXT NOT NULL,
    access TEXT NOT NULL,
    accuracy_mm REAL,
    notes TEXT NOT NULL DEFAULT ''
);
CREATE TABLE materials (
    id INTEGER PRIMARY KEY,
    said TEXT NOT NULL,
    qty INTEGER NOT NULL,
    kind TEXT NOT NULL,
    material TEXT NOT NULL,
    section_a_mm REAL,
    section_b_mm REAL,
    length_mm REAL,
    thickness_mm REAL,
    sheet_a_mm REAL,
    sheet_b_mm REAL,
    condition TEXT,
    notes TEXT NOT NULL DEFAULT '',
    on_hand INTEGER NOT NULL DEFAULT 1
);
";

/// Version 2: when a tool can be used. 127 is every day (bit 0 Monday ... bit 6 Sunday), so a
/// tool from a version 1 file is available every day, as it was.
const SCHEMA_V2: &str = "
ALTER TABLE tools ADD COLUMN when_days INTEGER NOT NULL DEFAULT 127;
ALTER TABLE tools ADD COLUMN when_note TEXT NOT NULL DEFAULT '';
";

/// Version 3: a material line becomes a stock line. Lines from a version 2 file have no kind,
/// no place, no threshold and no photos, which is what they had.
const SCHEMA_V3: &str = "
ALTER TABLE materials ADD COLUMN kind_name TEXT NOT NULL DEFAULT '';
ALTER TABLE materials ADD COLUMN place TEXT NOT NULL DEFAULT '';
ALTER TABLE materials ADD COLUMN low_at INTEGER;
CREATE TABLE photos (
    id INTEGER PRIMARY KEY,
    material_id INTEGER NOT NULL,
    file TEXT NOT NULL,
    what TEXT NOT NULL DEFAULT ''
);
CREATE INDEX photos_by_material ON photos (material_id, id);
";

/// Version 4: what a stock line cost, oldest first. Lines from a version 3 file have no prices.
const SCHEMA_V4: &str = "
CREATE TABLE prices (
    id INTEGER PRIMARY KEY,
    material_id INTEGER NOT NULL,
    each REAL NOT NULL,
    currency TEXT NOT NULL DEFAULT '',
    place TEXT NOT NULL DEFAULT '',
    on_day TEXT NOT NULL DEFAULT ''
);
CREATE INDEX prices_by_material ON prices (material_id, id);
";

/// Why the library could not do something.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryError {
    /// SQLite's own message.
    Sqlite(String),
    /// The file was written by a newer MakerCAD (its schema version); it is left untouched.
    NewerSchema(i64),
    /// No kit has this id.
    UnknownKit(String),
    /// A material line with nothing in it.
    Empty,
    /// A row this code cannot read (what was wrong).
    Corrupt(String),
    /// A photo's file name that is not a plain name inside the media folder.
    BadPhotoName(String),
}

impl fmt::Display for LibraryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LibraryError::Sqlite(m) => write!(f, "the library file: {m}"),
            LibraryError::NewerSchema(v) => write!(
                f,
                "the library was written by a newer MakerCAD (version {v}); it was not changed"
            ),
            LibraryError::UnknownKit(k) => write!(f, "there is no kit called {k}"),
            LibraryError::Empty => write!(f, "nothing was typed"),
            LibraryError::Corrupt(m) => write!(f, "a row in the library could not be read: {m}"),
            LibraryError::BadPhotoName(m) => {
                write!(
                    f,
                    "\u{201c}{m}\u{201d} is not a photo in the library's folder"
                )
            }
        }
    }
}

impl std::error::Error for LibraryError {}

impl From<rusqlite::Error> for LibraryError {
    fn from(e: rusqlite::Error) -> Self {
        LibraryError::Sqlite(e.to_string())
    }
}

/// One of the maker's tools.
#[derive(Debug, Clone, PartialEq)]
pub struct Tool {
    pub id: i64,
    /// A tool kind id from the taxonomy, or free text for one it doesn't know.
    pub kind: String,
    pub label: String,
    pub access: Access,
    pub accuracy_mm: Option<f64>,
    pub notes: String,
    /// The days it can be used, and a note (D31). Every day, unless said otherwise.
    pub when: Availability,
}

/// One photo of a stock line: a file name in the library's media folder, and what it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Photo {
    pub id: i64,
    pub file: String,
    pub what: String,
}

/// What one of a stock line cost once (doc 20 §20.9).
#[derive(Debug, Clone, PartialEq)]
pub struct Price {
    pub id: i64,
    /// For one board, sheet or piece.
    pub each: f64,
    /// The currency as the maker wrote it: "$", "£", "EUR"; "" when not said.
    pub currency: String,
    /// Where it was paid ("the timber yard"); "" when not said.
    pub place: String,
    /// When ("2026-11-12"); "" when not said.
    pub on_day: String,
}

/// One stock line (doc 20 §20.5): a quick-add line as it was understood, and what the maker has
/// said about it since.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub id: i64,
    pub item: Item,
    pub on_hand: bool,
    /// The material kind's name in the catalogue ("Pine"); "" when not said.
    pub kind_name: String,
    /// Where it is kept ("garage / sheet rack"); "" when not said.
    pub place: String,
    /// Running low at this many or fewer; None when nobody is watching it.
    pub low_at: Option<u32>,
    /// Its photos, oldest first: the first is the line's picture (doc 20 §20.7).
    pub photos: Vec<Photo>,
    /// What one of it cost, oldest first (doc 20 §20.9).
    pub prices: Vec<Price>,
}

impl Material {
    /// Whether it is on hand and at or below the count it is watched at (doc 20 §20.9).
    pub fn running_low(&self) -> bool {
        self.on_hand && self.low_at.is_some_and(|low| self.item.qty <= low)
    }

    /// The price paid last, if any.
    pub fn last_price(&self) -> Option<&Price> {
        self.prices.last()
    }
}

/// Whether `file` is a plain file name: no folder, no drive, nothing that leads out of the
/// media folder.
pub fn plain_file_name(file: &str) -> bool {
    !file.is_empty()
        && file != "."
        && file != ".."
        && !file.contains(['/', '\\', ':'])
        && !file.chars().any(char::is_control)
}

/// The access words doc 04 section 4.3.1 uses.
pub fn access_key(access: Access) -> &'static str {
    match access {
        Access::Owned => "owned",
        Access::Shared => "shared",
        Access::Makerspace => "makerspace",
        Access::Rentable => "rentable",
        Access::Wishlist => "wishlist",
    }
}

/// The access a word names.
pub fn access_from(key: &str) -> Option<Access> {
    [
        Access::Owned,
        Access::Shared,
        Access::Makerspace,
        Access::Rentable,
        Access::Wishlist,
    ]
    .into_iter()
    .find(|a| access_key(*a) == key)
}

fn kind_key(kind: Kind) -> &'static str {
    match kind {
        Kind::Board => "board",
        Kind::Sheet => "sheet",
        Kind::Other => "other",
    }
}

fn kind_from(key: &str) -> Option<Kind> {
    match key {
        "board" => Some(Kind::Board),
        "sheet" => Some(Kind::Sheet),
        "other" => Some(Kind::Other),
        _ => None,
    }
}

/// The maker's library: one SQLite connection.
pub struct Library {
    conn: Connection,
}

impl Library {
    /// Opens (or makes) the library file at `path`, setting up an empty one.
    pub fn open(path: &Path) -> Result<Library, LibraryError> {
        Library::ready(Connection::open(path)?)
    }

    /// A library that lives in memory only (tests, and a first run with no folder).
    pub fn in_memory() -> Result<Library, LibraryError> {
        Library::ready(Connection::open_in_memory()?)
    }

    fn ready(conn: Connection) -> Result<Library, LibraryError> {
        let version: i64 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(LibraryError::NewerSchema(version));
        }
        if version < SCHEMA_VERSION {
            // One transaction: a file is either at its old version or the new one, never half.
            let tx = conn.unchecked_transaction()?;
            if version < 1 {
                tx.execute_batch(SCHEMA_V1)?;
            }
            if version < 2 {
                tx.execute_batch(SCHEMA_V2)?;
            }
            if version < 3 {
                tx.execute_batch(SCHEMA_V3)?;
            }
            if version < 4 {
                tx.execute_batch(SCHEMA_V4)?;
            }
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
            tx.commit()?;
        }
        Ok(Library { conn })
    }

    /// The schema version of the open file.
    pub fn schema_version(&self) -> Result<i64, LibraryError> {
        Ok(self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?)
    }

    /// Adds a tool and returns its id. An empty label takes the taxonomy's name for the kind
    /// (or the kind itself, for a kind the taxonomy doesn't know).
    pub fn add_tool(
        &self,
        kind: &str,
        label: &str,
        access: Access,
        accuracy_mm: Option<f64>,
    ) -> Result<i64, LibraryError> {
        let label = match label.trim() {
            "" => taxonomy::tool(kind).map_or(kind, |t| t.name).to_string(),
            given => given.to_string(),
        };
        let accuracy = accuracy_mm.filter(|a| a.is_finite() && *a > 0.0);
        self.conn.execute(
            "INSERT INTO tools (kind, label, access, accuracy_mm) VALUES (?1, ?2, ?3, ?4)",
            params![kind, label, access_key(access), accuracy],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Adds every tool of a kit whose kind the library doesn't have yet, with the kit's access;
    /// returns how many were added.
    pub fn add_kit(&self, kit_id: &str) -> Result<usize, LibraryError> {
        let kit = taxonomy::kit(kit_id).ok_or_else(|| LibraryError::UnknownKit(kit_id.into()))?;
        let tx = self.conn.unchecked_transaction()?;
        let mut added = 0;
        for kind in kit.tools {
            let have: Option<i64> = tx
                .query_row(
                    "SELECT id FROM tools WHERE kind = ?1 LIMIT 1",
                    params![kind],
                    |row| row.get(0),
                )
                .optional()?;
            if have.is_none() {
                let name = taxonomy::tool(kind).map_or(*kind, |t| t.name);
                tx.execute(
                    "INSERT INTO tools (kind, label, access) VALUES (?1, ?2, ?3)",
                    params![kind, name, access_key(kit.access)],
                )?;
                added += 1;
            }
        }
        tx.commit()?;
        Ok(added)
    }

    /// Every tool, oldest first.
    pub fn tools(&self) -> Result<Vec<Tool>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, kind, label, access, accuracy_mm, notes, when_days, when_note
             FROM tools ORDER BY id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<f64>>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
                row.get::<_, String>(7)?,
            ))
        })?;
        let mut tools = Vec::new();
        for row in rows {
            let (id, kind, label, access, accuracy_mm, notes, days, note) = row?;
            let access = access_from(&access).ok_or_else(|| {
                LibraryError::Corrupt(format!("tool {id} has the access \"{access}\""))
            })?;
            let when = u8::try_from(days)
                .ok()
                .and_then(Availability::from_mask)
                .ok_or_else(|| LibraryError::Corrupt(format!("tool {id} has the days {days}")))?
                .with_note(&note);
            tools.push(Tool {
                id,
                kind,
                label,
                access,
                accuracy_mm,
                notes,
                when,
            });
        }
        Ok(tools)
    }

    /// Changes when a tool can be used; false when there is no such tool.
    pub fn set_tool_when(&self, id: i64, when: &Availability) -> Result<bool, LibraryError> {
        let n = self.conn.execute(
            "UPDATE tools SET when_days = ?1, when_note = ?2 WHERE id = ?3",
            params![i64::from(when.mask()), when.note(), id],
        )?;
        Ok(n > 0)
    }

    /// Changes how the maker has a tool; false when there is no such tool.
    pub fn set_tool_access(&self, id: i64, access: Access) -> Result<bool, LibraryError> {
        let n = self.conn.execute(
            "UPDATE tools SET access = ?1 WHERE id = ?2",
            params![access_key(access), id],
        )?;
        Ok(n > 0)
    }

    /// Removes a tool; false when there is no such tool.
    pub fn remove_tool(&self, id: i64) -> Result<bool, LibraryError> {
        Ok(self
            .conn
            .execute("DELETE FROM tools WHERE id = ?1", params![id])?
            > 0)
    }

    /// Reads a quick-add line ("15 pine 2x4s, 3 foot") and keeps it with what it was understood
    /// as.
    pub fn add_material(&self, said: &str) -> Result<Material, LibraryError> {
        if said.trim().is_empty() {
            return Err(LibraryError::Empty);
        }
        let item = quick_add(said);
        self.conn.execute(
            "INSERT INTO materials (said, qty, kind, material, section_a_mm, section_b_mm,
                length_mm, thickness_mm, sheet_a_mm, sheet_b_mm, condition, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                item.text,
                item.qty,
                kind_key(item.kind),
                item.material,
                item.section_mm.map(|s| s.0),
                item.section_mm.map(|s| s.1),
                item.length_mm,
                item.thickness_mm,
                item.sheet_mm.map(|s| s.0),
                item.sheet_mm.map(|s| s.1),
                item.condition,
                item.notes.join("\n"),
            ],
        )?;
        Ok(Material {
            id: self.conn.last_insert_rowid(),
            item,
            on_hand: true,
            kind_name: String::new(),
            place: String::new(),
            low_at: None,
            photos: Vec::new(),
            prices: Vec::new(),
        })
    }

    /// Every material line, oldest first, each with its photos.
    pub fn materials(&self) -> Result<Vec<Material>, LibraryError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, said, qty, kind, material, section_a_mm, section_b_mm, length_mm,
                thickness_mm, sheet_a_mm, sheet_b_mm, condition, notes, on_hand,
                kind_name, place, low_at
             FROM materials ORDER BY id",
        )?;
        let rows = stmt.query_map([], material_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row??);
        }
        let mut stmt = self
            .conn
            .prepare("SELECT id, material_id, file, what FROM photos ORDER BY material_id, id")?;
        let photos = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(1)?,
                Photo {
                    id: row.get(0)?,
                    file: row.get(2)?,
                    what: row.get(3)?,
                },
            ))
        })?;
        for photo in photos {
            let (owner, photo) = photo?;
            if let Some(m) = out.iter_mut().find(|m| m.id == owner) {
                m.photos.push(photo);
            }
        }
        let mut stmt = self.conn.prepare(
            "SELECT id, material_id, each, currency, place, on_day FROM prices
             ORDER BY material_id, id",
        )?;
        let prices = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(1)?,
                Price {
                    id: row.get(0)?,
                    each: row.get(2)?,
                    currency: row.get(3)?,
                    place: row.get(4)?,
                    on_day: row.get(5)?,
                },
            ))
        })?;
        for price in prices {
            let (owner, price) = price?;
            if let Some(m) = out.iter_mut().find(|m| m.id == owner) {
                m.prices.push(price);
            }
        }
        Ok(out)
    }

    /// Says what one of a line cost (a number of 0 or more), in `currency` as written, where and
    /// when. Returns the price's id, or None when there is no such line or the number is not a
    /// price.
    pub fn add_price(
        &self,
        id: i64,
        each: f64,
        currency: &str,
        place: &str,
        on_day: &str,
    ) -> Result<Option<i64>, LibraryError> {
        if !each.is_finite() || each < 0.0 {
            return Ok(None);
        }
        let have: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM materials WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        if have.is_none() {
            return Ok(None);
        }
        self.conn.execute(
            "INSERT INTO prices (material_id, each, currency, place, on_day)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, each, currency.trim(), place.trim(), on_day.trim()],
        )?;
        Ok(Some(self.conn.last_insert_rowid()))
    }

    /// Says what material kind a line is (a catalogue name; "" for not said); false when there is
    /// no such line.
    pub fn set_kind(&self, id: i64, kind_name: &str) -> Result<bool, LibraryError> {
        let n = self.conn.execute(
            "UPDATE materials SET kind_name = ?1 WHERE id = ?2",
            params![kind_name.trim(), id],
        )?;
        Ok(n > 0)
    }

    /// Says where a line is kept; false when there is no such line.
    pub fn set_place(&self, id: i64, place: &str) -> Result<bool, LibraryError> {
        let n = self.conn.execute(
            "UPDATE materials SET place = ?1 WHERE id = ?2",
            params![place.trim(), id],
        )?;
        Ok(n > 0)
    }

    /// Watches a line: running low at `low_at` or fewer (None stops watching it); false when
    /// there is no such line.
    pub fn set_low_at(&self, id: i64, low_at: Option<u32>) -> Result<bool, LibraryError> {
        let n = self.conn.execute(
            "UPDATE materials SET low_at = ?1 WHERE id = ?2",
            params![low_at, id],
        )?;
        Ok(n > 0)
    }

    /// Adds a photo to a line: `file` is a plain file name in the library's media folder.
    /// Returns the photo's id, or None when there is no such line.
    pub fn add_photo(&self, id: i64, file: &str, what: &str) -> Result<Option<i64>, LibraryError> {
        if !plain_file_name(file) {
            return Err(LibraryError::BadPhotoName(file.to_string()));
        }
        let have: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM materials WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        if have.is_none() {
            return Ok(None);
        }
        self.conn.execute(
            "INSERT INTO photos (material_id, file, what) VALUES (?1, ?2, ?3)",
            params![id, file, what.trim()],
        )?;
        Ok(Some(self.conn.last_insert_rowid()))
    }

    /// Takes a photo off its line (the file stays); false when there is no such photo.
    pub fn remove_photo(&self, photo_id: i64) -> Result<bool, LibraryError> {
        Ok(self
            .conn
            .execute("DELETE FROM photos WHERE id = ?1", params![photo_id])?
            > 0)
    }

    /// Changes how many of a material line there are; false when there is no such line.
    pub fn set_qty(&self, id: i64, qty: u32) -> Result<bool, LibraryError> {
        let n = self.conn.execute(
            "UPDATE materials SET qty = ?1 WHERE id = ?2",
            params![qty, id],
        )?;
        Ok(n > 0)
    }

    /// Marks a material line as on hand or not (used up, lent); false when there is no such line.
    pub fn set_on_hand(&self, id: i64, on_hand: bool) -> Result<bool, LibraryError> {
        let n = self.conn.execute(
            "UPDATE materials SET on_hand = ?1 WHERE id = ?2",
            params![on_hand, id],
        )?;
        Ok(n > 0)
    }

    /// Removes a material line, its photos' entries and its prices; false when there is no such
    /// line.
    pub fn remove_material(&self, id: i64) -> Result<bool, LibraryError> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM photos WHERE material_id = ?1", params![id])?;
        tx.execute("DELETE FROM prices WHERE material_id = ?1", params![id])?;
        let n = tx.execute("DELETE FROM materials WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(n > 0)
    }
}

/// One materials row back into a Material (an inner error when a value can't be read).
fn material_row(row: &Row<'_>) -> rusqlite::Result<Result<Material, LibraryError>> {
    let id: i64 = row.get(0)?;
    let qty: i64 = row.get(2)?;
    let kind: String = row.get(3)?;
    let pair = |a: Option<f64>, b: Option<f64>| a.zip(b);
    let notes: String = row.get(12)?;
    let low_at: Option<i64> = row.get(16)?;
    let low_at = match low_at.map(u32::try_from) {
        None => None,
        Some(Ok(n)) => Some(n),
        Some(Err(_)) => {
            return Ok(Err(LibraryError::Corrupt(format!(
                "material {id} is running low at {}",
                low_at.unwrap_or_default()
            ))))
        }
    };
    let Ok(qty) = u32::try_from(qty) else {
        return Ok(Err(LibraryError::Corrupt(format!(
            "material {id} has the quantity {qty}"
        ))));
    };
    let Some(kind) = kind_from(&kind) else {
        return Ok(Err(LibraryError::Corrupt(format!(
            "material {id} has the kind \"{kind}\""
        ))));
    };
    let item = Item {
        qty,
        kind,
        material: row.get(4)?,
        section_mm: pair(row.get(5)?, row.get(6)?),
        length_mm: row.get(7)?,
        thickness_mm: row.get(8)?,
        sheet_mm: pair(row.get(9)?, row.get(10)?),
        condition: row.get(11)?,
        notes: notes
            .split('\n')
            .filter(|n| !n.is_empty())
            .map(String::from)
            .collect(),
        text: row.get(1)?,
    };
    Ok(Ok(Material {
        id,
        item,
        on_hand: row.get(13)?,
        kind_name: row.get(14)?,
        place: row.get(15)?,
        low_at,
        photos: Vec::new(),
        prices: Vec::new(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::availability::Day;

    fn scratch(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "makercad-library-test-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_new_library_is_set_up_at_the_newest_version_and_empty() {
        let lib = Library::in_memory().unwrap();
        assert_eq!(lib.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(SCHEMA_VERSION, 4);
        assert!(lib.tools().unwrap().is_empty());
        assert!(lib.materials().unwrap().is_empty());
    }

    #[test]
    fn tools_are_kept_with_their_access_and_accuracy() {
        let lib = Library::in_memory().unwrap();
        let jig = lib
            .add_tool("jigsaw", "Ryobi jigsaw", Access::Owned, Some(1.0))
            .unwrap();
        let laser = lib
            .add_tool("laser_cutter", "", Access::Makerspace, Some(f64::NAN))
            .unwrap();
        let tools = lib.tools().unwrap();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0].id, jig);
        assert_eq!(tools[0].label, "Ryobi jigsaw");
        assert_eq!(tools[0].accuracy_mm, Some(1.0));
        assert_eq!(tools[1].id, laser);
        assert_eq!(tools[1].access, Access::Makerspace);
        assert_eq!(tools[1].accuracy_mm, None, "NaN is not an accuracy");
        assert!(!tools[1].label.is_empty());
        assert!(lib.set_tool_access(jig, Access::Shared).unwrap());
        assert_eq!(lib.tools().unwrap()[0].access, Access::Shared);
        assert!(lib.remove_tool(jig).unwrap());
        assert!(!lib.remove_tool(jig).unwrap());
        assert_eq!(lib.tools().unwrap().len(), 1);
    }

    #[test]
    fn a_kit_adds_each_tool_kind_once() {
        let lib = Library::in_memory().unwrap();
        let first = lib.add_kit("basic_household").unwrap();
        assert!(first > 0);
        assert_eq!(lib.tools().unwrap().len(), first);
        assert_eq!(lib.add_kit("basic_household").unwrap(), 0);
        assert_eq!(
            lib.add_kit("no_such_kit"),
            Err(LibraryError::UnknownKit("no_such_kit".into()))
        );
        let kit = taxonomy::kit("basic_household").unwrap();
        assert!(lib.tools().unwrap().iter().all(|t| t.access == kit.access));
    }

    #[test]
    fn materials_come_back_as_quick_add_read_them() {
        let lib = Library::in_memory().unwrap();
        let lines = [
            "15 pine 2x4s, 3 foot",
            "half sheet 3/4 ply",
            "an old bookshelf",
        ];
        for line in lines {
            let m = lib.add_material(line).unwrap();
            assert_eq!(m.item, quick_add(line));
        }
        let back = lib.materials().unwrap();
        assert_eq!(back.len(), 3);
        for (m, line) in back.iter().zip(lines) {
            assert_eq!(m.item, quick_add(line), "{line}");
            assert!(m.on_hand);
        }
        assert_eq!(lib.add_material("   "), Err(LibraryError::Empty));
        assert!(lib.set_qty(back[0].id, 9).unwrap());
        assert!(lib.set_on_hand(back[1].id, false).unwrap());
        let again = lib.materials().unwrap();
        assert_eq!(again[0].item.qty, 9);
        assert!(!again[1].on_hand);
        assert!(lib.remove_material(back[2].id).unwrap());
        assert_eq!(lib.materials().unwrap().len(), 2);
        assert!(!lib.set_qty(back[2].id, 1).unwrap());
    }

    #[test]
    fn the_library_file_keeps_everything_between_runs() {
        let dir = scratch("reopen");
        let path = dir.join(FILE_NAME);
        {
            let lib = Library::open(&path).unwrap();
            lib.add_tool("jigsaw", "", Access::Owned, None).unwrap();
            lib.add_material("15 pine 2x4s, 3 foot").unwrap();
        }
        let lib = Library::open(&path).unwrap();
        assert_eq!(lib.tools().unwrap().len(), 1);
        assert_eq!(lib.materials().unwrap()[0].item.qty, 15);
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_from_a_newer_makercad_is_refused_and_left_alone() {
        let dir = scratch("newer");
        let path = dir.join(FILE_NAME);
        {
            let conn = Connection::open(&path).unwrap();
            conn.pragma_update(None, "user_version", 7).unwrap();
        }
        assert_eq!(
            Library::open(&path).err(),
            Some(LibraryError::NewerSchema(7))
        );
        let conn = Connection::open(&path).unwrap();
        let v: i64 = conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, 7);
        drop(conn);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn access_words_round_trip() {
        for a in [
            Access::Owned,
            Access::Shared,
            Access::Makerspace,
            Access::Rentable,
            Access::Wishlist,
        ] {
            assert_eq!(access_from(access_key(a)), Some(a));
        }
        assert_eq!(access_from("borrowed"), None);
    }

    #[test]
    fn a_tool_is_available_every_day_until_told_otherwise() {
        let lib = Library::in_memory().unwrap();
        let id = lib
            .add_tool("multimeter", "", Access::Shared, None)
            .unwrap();
        assert_eq!(lib.tools().unwrap()[0].when, Availability::always());
        let weekends = Availability::weekends().with_note("at Sam's");
        assert!(lib.set_tool_when(id, &weekends).unwrap());
        assert_eq!(lib.tools().unwrap()[0].when, weekends);
        assert!(lib.set_tool_when(id, &Availability::always()).unwrap());
        assert!(lib.tools().unwrap()[0].when.is_plain());
        assert!(!lib.set_tool_when(id + 1, &weekends).unwrap());
    }

    #[test]
    fn a_kit_tool_and_a_second_tool_each_keep_their_own_days() {
        let lib = Library::in_memory().unwrap();
        let a = lib
            .add_tool("multimeter", "", Access::Shared, None)
            .unwrap();
        let b = lib.add_tool("jigsaw", "", Access::Owned, None).unwrap();
        lib.set_tool_when(a, &Availability::weekends()).unwrap();
        let tools = lib.tools().unwrap();
        assert_eq!(tools[0].id, a);
        assert_eq!(tools[0].when, Availability::weekends());
        assert_eq!(tools[1].id, b);
        assert_eq!(tools[1].when, Availability::always());
        lib.add_kit("basic_household").unwrap();
        assert!(lib.tools().unwrap()[2..].iter().all(|t| t.when.is_plain()));
    }

    #[test]
    fn the_days_are_kept_between_runs() {
        let dir = scratch("when");
        let path = dir.join(FILE_NAME);
        {
            let lib = Library::open(&path).unwrap();
            let id = lib
                .add_tool("multimeter", "", Access::Shared, None)
                .unwrap();
            let when = Availability::on(&[Day::Tue, Day::Sat]).unwrap();
            lib.set_tool_when(id, &when.with_note("makerspace open night"))
                .unwrap();
        }
        let lib = Library::open(&path).unwrap();
        let when = &lib.tools().unwrap()[0].when;
        assert_eq!(when.days(), vec![Day::Tue, Day::Sat]);
        assert_eq!(when.note(), "makerspace open night");
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_version_1_file_is_brought_up_and_loses_nothing() {
        let dir = scratch("v1");
        let path = dir.join(FILE_NAME);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.pragma_update(None, "user_version", 1).unwrap();
            conn.execute(
                "INSERT INTO tools (kind, label, access, notes) VALUES ('jigsaw', 'Old jigsaw', 'owned', 'was my dad''s')",
                [],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO materials (said, qty, kind, material) VALUES ('15 pine 2x4s, 3 foot', 15, 'board', 'pine')",
                [],
            )
            .unwrap();
        }
        let lib = Library::open(&path).unwrap();
        assert_eq!(lib.schema_version().unwrap(), SCHEMA_VERSION);
        let tools = lib.tools().unwrap();
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].label, "Old jigsaw");
        assert_eq!(tools[0].notes, "was my dad's");
        assert!(tools[0].when.is_plain(), "available every day, as it was");
        assert_eq!(lib.materials().unwrap()[0].item.qty, 15);
        drop(lib);
        // Opened again, it is at the new version and is not changed a second time.
        let lib = Library::open(&path).unwrap();
        assert_eq!(lib.tools().unwrap().len(), 1);
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stock_line_keeps_its_kind_place_threshold_and_photos_between_runs() {
        let dir = scratch("stock");
        let path = dir.join(FILE_NAME);
        let (id, other) = {
            let lib = Library::open(&path).unwrap();
            let m = lib.add_material("15 pine 2x4s, 3 foot").unwrap();
            let other = lib.add_material("half sheet 3/4 ply").unwrap().id;
            assert!(m.kind_name.is_empty() && m.place.is_empty() && m.low_at.is_none());
            assert!(lib.set_kind(m.id, " Pine ").unwrap());
            assert!(lib.set_place(m.id, "garage / rack ").unwrap());
            assert!(lib.set_low_at(m.id, Some(4)).unwrap());
            lib.add_photo(m.id, "a1b2.jpg", "the stack")
                .unwrap()
                .unwrap();
            lib.add_photo(other, "c3d4.jpg", "").unwrap().unwrap();
            lib.add_photo(m.id, "e5f6.jpg", "an end").unwrap().unwrap();
            (m.id, other)
        };
        let lib = Library::open(&path).unwrap();
        let lines = lib.materials().unwrap();
        let m = &lines[0];
        assert_eq!(m.id, id);
        assert_eq!(m.kind_name, "Pine");
        assert_eq!(m.place, "garage / rack");
        assert_eq!(m.low_at, Some(4));
        let files: Vec<&str> = m.photos.iter().map(|p| p.file.as_str()).collect();
        assert_eq!(files, ["a1b2.jpg", "e5f6.jpg"], "its own, oldest first");
        assert_eq!(m.photos[0].what, "the stack");
        assert_eq!(lines[1].photos.len(), 1);
        assert!(!lines[0].running_low(), "15 is above 4");
        assert!(lib.set_qty(id, 4).unwrap());
        assert!(lib.materials().unwrap()[0].running_low(), "4 is at 4");
        assert!(lib.set_on_hand(id, false).unwrap());
        assert!(
            !lib.materials().unwrap()[0].running_low(),
            "a used-up line is not running low"
        );
        assert!(lib.set_low_at(id, None).unwrap());
        assert_eq!(lib.materials().unwrap()[0].low_at, None);
        assert!(lib.remove_photo(m.photos[0].id).unwrap());
        assert_eq!(lib.materials().unwrap()[0].photos.len(), 1);
        assert!(lib.remove_material(id).unwrap());
        let left: i64 = lib
            .conn
            .query_row("SELECT COUNT(*) FROM photos", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 1, "only the other line's photo is left");
        assert_eq!(lib.materials().unwrap()[0].id, other);
        assert_eq!(
            lib.add_photo(id, "x.jpg", "").unwrap(),
            None,
            "no such line"
        );
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_photo_is_a_plain_name_in_the_media_folder_never_a_path() {
        let lib = Library::in_memory().unwrap();
        let id = lib.add_material("half sheet 3/4 ply").unwrap().id;
        for bad in [
            "",
            "..",
            "../secret.jpg",
            "media/x.jpg",
            "C:\\photos\\x.jpg",
            "c:x.jpg",
            "a\nb.jpg",
        ] {
            assert_eq!(
                lib.add_photo(id, bad, ""),
                Err(LibraryError::BadPhotoName(bad.to_string())),
                "{bad:?}"
            );
        }
        assert!(lib.materials().unwrap()[0].photos.is_empty());
    }

    #[test]
    fn a_version_2_file_is_brought_up_with_its_lines_unwatched_and_without_photos() {
        let dir = scratch("v2");
        let path = dir.join(FILE_NAME);
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(SCHEMA_V1).unwrap();
            conn.execute_batch(SCHEMA_V2).unwrap();
            conn.pragma_update(None, "user_version", 2).unwrap();
            conn.execute(
                "INSERT INTO materials (said, qty, kind, material) VALUES ('15 pine 2x4s, 3 foot', 15, 'board', 'pine')",
                [],
            )
            .unwrap();
        }
        let lib = Library::open(&path).unwrap();
        assert_eq!(lib.schema_version().unwrap(), SCHEMA_VERSION);
        let m = &lib.materials().unwrap()[0];
        assert_eq!(m.item.qty, 15);
        assert!(m.kind_name.is_empty() && m.place.is_empty());
        assert_eq!(m.low_at, None);
        assert!(m.photos.is_empty() && !m.running_low());
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_stock_lines_prices_are_kept_oldest_first_and_go_with_it() {
        let dir = scratch("prices");
        let path = dir.join(FILE_NAME);
        let (pine, ply) = {
            let lib = Library::open(&path).unwrap();
            let pine = lib.add_material("15 pine 2x4s, 3 foot").unwrap().id;
            let ply = lib.add_material("half sheet 3/4 ply").unwrap().id;
            lib.add_price(pine, 3.4, "$", "the big box store", "2026-11-12")
                .unwrap()
                .unwrap();
            lib.add_price(ply, 52.0, " \u{a3} ", "", "")
                .unwrap()
                .unwrap();
            lib.add_price(pine, 3.1, "$", " the timber yard ", "2026-11-29")
                .unwrap()
                .unwrap();
            assert_eq!(lib.add_price(pine, -1.0, "$", "", "").unwrap(), None);
            assert_eq!(lib.add_price(pine, f64::NAN, "$", "", "").unwrap(), None);
            assert_eq!(lib.add_price(pine + 99, 1.0, "$", "", "").unwrap(), None);
            (pine, ply)
        };
        let lib = Library::open(&path).unwrap();
        let lines = lib.materials().unwrap();
        let p = &lines[0].prices;
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].each, p[0].currency.as_str()), (3.4, "$"));
        assert_eq!(p[1].place, "the timber yard");
        assert_eq!(lines[0].last_price().map(|p| p.each), Some(3.1));
        assert_eq!(lines[1].prices[0].currency, "\u{a3}");
        assert!(lib.remove_material(pine).unwrap());
        let left: i64 = lib
            .conn
            .query_row("SELECT COUNT(*) FROM prices", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 1, "only the ply's price is left");
        assert_eq!(lib.materials().unwrap()[0].id, ply);
        drop(lib);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn days_no_week_has_are_a_damaged_row_not_a_guess() {
        let lib = Library::in_memory().unwrap();
        let id = lib.add_tool("jigsaw", "", Access::Owned, None).unwrap();
        for bad in [0_i64, 128, 300, -1] {
            lib.conn
                .execute(
                    "UPDATE tools SET when_days = ?1 WHERE id = ?2",
                    params![bad, id],
                )
                .unwrap();
            assert!(
                matches!(lib.tools(), Err(LibraryError::Corrupt(m)) if m.contains(&bad.to_string())),
                "{bad}"
            );
        }
    }
}
