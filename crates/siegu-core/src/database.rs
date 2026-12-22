use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use chrono::Datelike;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

/// Autocomplete suggestion returned by search queries.
#[derive(Debug, Clone, Serialize)]
pub struct SearchSuggestion {
    pub title: String,
    #[serde(rename = "type")]
    pub suggestion_type: String,
}

/// A named person shown in the search dropdown, with the number of photos
/// that contain them and a representative face thumbnail.
#[derive(Debug, Clone, Serialize)]
pub struct SearchPerson {
    pub id: String,
    pub name: String,
    pub representative_crop: Option<String>,
    pub encoded: Option<String>,
    pub photo_count: i64,
}

/// Library-wide counts shown in the search dropdown footer.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SearchStats {
    pub photos: i64,
    pub videos: i64,
    pub favorites: i64,
    pub ocr_photos: i64,
    pub faces: i64,
    pub named_people: i64,
    /// Photos containing at least one detected face.
    pub face_photos: i64,
    /// Photos classified as NSFW (nsfw score >= 0.8).
    pub nsfw_photos: i64,
}

/// A natural-language query resolved into the library's existing facets.
/// `residual` holds words that were not recognised as a facet and is passed
/// to the normal full-text search on top of `filter`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StoryQuery {
    pub raw: String,
    pub title: String,
    pub residual: String,
    pub filter: PhotoFilter,
}

/// A cluster of photos that form one event/story, with a cover and the ids
/// needed to open it as a drill-down.
#[derive(Debug, Clone, Serialize)]
pub struct StoryCard {
    pub id: String,
    pub title: String,
    pub date_range: String,
    pub count: usize,
    pub score: f64,
    pub cover_photo_id: Option<String>,
    pub photo_ids: Vec<String>,
}

/// A visually similar photo returned by `find_similar_photos`. The score is
/// CLIP cosine similarity in `0..=1` (negative scores are filtered out).
#[derive(Debug, Clone, Serialize)]
pub struct SimilarPhoto {
    pub id: String,
    pub score: f32,
}

/// A lightweight photo used by the discovery rails (best shots, favorites,
/// recent). Carries just enough to render a thumbnail and a badge.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SearchPhotoTile {
    pub id: String,
    pub location: String,
    pub encoded: String,
    pub created: String,
    pub aesthetics_score: Option<f64>,
    pub favorite: bool,
}

/// A resolved location with a representative photo thumbnail so the discovery
/// rail can show a real preview instead of a bare label.
#[derive(Debug, Clone, Default, Serialize)]
pub struct LocationGroup {
    pub name: String,
    pub count: i64,
    pub photo_location: Option<String>,
    pub encoded: Option<String>,
}

/// An auto-generated category from CLIP label grouping.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct ClipCategory {
    pub name: String,
    pub count: i64,
    pub previews: Vec<String>,
}

/// Photo/video counts for a single calendar day (`YYYY-MM-DD`), powering the
/// date-range picker in the search dropdown.
#[derive(Debug, Clone, Default, Serialize)]
pub struct DayCount {
    pub date: String,
    pub photos: i64,
    pub videos: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct RegisteredPeer {
    pub device_id: String,
    pub name: String,
    pub ip: String,
    pub port: i64,
    pub device_type: String,
    pub os: String,
    pub photo_count: i64,
    pub video_count: i64,
    pub remote_photo_count: i64,
    pub remote_video_count: i64,
    pub storage_used: i64,
    pub storage_capacity: i64,
    pub last_seen: String,
}

/// CLIP zero-shot classes that correspond to documents, receipts and
/// screenshots, powering the "Papers & screenshots" section and filter.
pub const PAPER_CLASSES: &[&str] = &[
    "a passport",
    "a driver's license",
    "an id card",
    "a document",
    "a receipt",
    "a screenshot",
    "a meme",
    "a text message",
];

/// Builds a SQL-safe `IN (...)` clause from the paper class list, escaping
/// embedded quotes so labels like "a driver's license" stay valid literals.
fn paper_class_in_clause() -> String {
    PAPER_CLASSES
        .iter()
        .map(|c| format!("'{}'", c.replace('\'', "''")))
        .collect::<Vec<_>>()
        .join(",")
}

/// How multiple person filters are combined.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PersonMatch {
    /// Photos must contain all selected people together.
    #[default]
    And,
    /// Photos must contain at least one of the selected people.
    Or,
}

/// Optional facet filters combined with AND against the media list.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PhotoFilter {
    /// Photos must contain these people, combined per `person_match`.
    #[serde(default)]
    pub person_ids: Vec<String>,
    /// Combine multiple selected people with AND (together) or OR (any).
    #[serde(default)]
    pub person_match: PersonMatch,
    /// Restrict to photos whose only detected faces belong to the selected
    /// people (e.g. "X alone in the frame").
    #[serde(default)]
    pub person_alone: bool,
    /// Photos must NOT contain any of these people.
    #[serde(default)]
    pub person_exclude_ids: Vec<String>,
    pub location: Option<String>,
    pub tag: Option<String>,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    /// Free-text search applied to captions, objects, OCR, people, etc.
    pub query: Option<String>,
    /// Only photos that are videos.
    pub videos: Option<bool>,
    /// Only photos marked as favorites.
    pub favorite: bool,
    /// Only photos containing at least one detected face.
    pub has_faces: bool,
    /// Only photos whose aesthetics score is at least this value.
    pub aesthetics_min: Option<f64>,
    /// Only photos shot with a camera whose Make or Model contains this value.
    pub camera: Option<String>,
    /// Only photos whose object classes are documents/screenshots (CLIP).
    pub papers: bool,
    /// Only show photos classified as NSFW (nsfw score >= 0.8).
    pub nsfw_only: bool,
    /// Only show photos whose originals are stored locally (not view-only).
    pub stored_only: bool,
    /// Only show photos that are view-only (originals not on this device).
    pub not_stored_only: bool,
    /// Random order instead of newest-first (used by "Surprise me").
    pub random: bool,
    /// Sort order: "newest" (default), "oldest", "best" (aesthetics desc),
    /// "random", "relevance" (most matching FTS5 sources first, text search
    /// only — falls back to newest when the query has no FTS terms).
    pub order_by: Option<String>,
    /// Only photos that belong to this album.
    pub album_id: Option<String>,
}

/// A day bucket used by date-grouped library views. `key` is `YYYY-MM-DD`;
/// photos without a usable timestamp share the empty key and sort last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhotoDateGroup {
    pub key: String,
    pub count: usize,
}

/// How a non-manual album computes its membership.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlbumKind {
    /// A plain user-managed album with explicit album_item rows.
    Manual,
    /// A rule-based album whose contents are computed from a stored `PhotoFilter`.
    Smart,
    /// An automatically detected trip (date-bounded collection of photos).
    Trip,
}

impl AlbumKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Smart => "smart",
            Self::Trip => "trip",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "smart" => Self::Smart,
            "trip" => Self::Trip,
            _ => Self::Manual,
        }
    }
}

/// A user-created collection of photos. Albums are local and free for
/// everyone; sharing them is a separate (paid) feature.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Album {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub cover_photo_id: Option<String>,
    pub sort_order: i64,
    /// Number of photos currently in the album.
    pub item_count: i64,
    /// Membership model: manual, smart, or trip.
    pub kind: AlbumKind,
    /// JSON-serialized `PhotoFilter` for smart albums (null otherwise).
    pub rule: Option<String>,
    /// Last modification timestamp (used to order trip albums).
    pub updated_at: Option<String>,
    /// Number of times this album has been viewed through a share link.
    pub share_count: i64,
}

/// One tile inside an Albums-view section: a person, a place, or a persisted
/// album (manual / smart / trip).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumSectionItem {
    /// Stable id the frontend uses to open the item (album id, or
    /// `person:<id>` / `place:<name>` for virtual sections).
    pub id: String,
    pub name: String,
    /// Number of photos in this item.
    pub count: i64,
    /// Data-URL thumbnail for the tile (null when no preview is available).
    pub cover_encoded: Option<String>,
    /// Filesystem path of the cover photo, used by the frontend to request a
    /// fresh thumbnail from the media server (falls back to `cover_encoded`).
    pub cover_location: Option<String>,
    /// Face crop path (people section only).
    pub cover_crop: Option<String>,
    /// Section-level type: "person", "location", "trip", "smart", "manual".
    pub kind: String,
    /// The persisted album when this item is backed by an album row.
    pub album: Option<Album>,
}

/// A titled group of tiles in the Albums view (People, Places, Trips, Smart,
/// and manual albums).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumSection {
    pub id: String,
    pub items: Vec<AlbumSectionItem>,
}

/// Persisted sync session for auto-reconnect on app restart.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSession {
    pub room_id: String,
    pub signaling_url: String,
    pub port: u16,
    pub is_initiator: bool,
    pub passphrase: String,
}

impl SavedSession {
    /// Encrypt the passphrase using AES-256-GCM with a device-derived key.
    /// Returns a base64-encoded string of nonce + ciphertext.
    pub fn encrypt(&self) -> String {
        use aes_gcm::{
            aead::{Aead, KeyInit, OsRng},
            Aes256Gcm, Nonce,
        };
        use base64::{engine::general_purpose::STANDARD as B64, Engine};
        use rand::RngCore;

        let key = Self::derive_key();
        let cipher = Aes256Gcm::new(&key.into());

        let mut nonce_bytes = [0u8; 12];
        OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let plaintext = self.passphrase.as_bytes();
        match cipher.encrypt(nonce, plaintext) {
            Ok(ciphertext) => {
                let mut combined = nonce_bytes.to_vec();
                combined.extend_from_slice(&ciphertext);
                B64.encode(combined)
            }
            Err(_) => String::new(),
        }
    }

    /// Decrypt a base64-encoded nonce + ciphertext string back to the passphrase.
    pub fn decrypt(encrypted: &str) -> Result<String, Box<dyn std::error::Error>> {
        use aes_gcm::{
            aead::{Aead, KeyInit},
            Aes256Gcm, Nonce,
        };
        use base64::{engine::general_purpose::STANDARD as B64, Engine};

        let key = Self::derive_key();
        let cipher = Aes256Gcm::new(&key.into());

        let combined = B64.decode(encrypted)?;
        if combined.len() < 12 {
            return Err("Invalid encrypted data".into());
        }
        let (nonce_bytes, ciphertext) = combined.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);

        let plaintext = cipher.decrypt(nonce, ciphertext)?;
        Ok(String::from_utf8(plaintext)?)
    }

    /// Derive a 256-bit key from a machine-specific seed.
    /// Uses the hostname + a hardcoded salt for simplicity.
    fn derive_key() -> [u8; 32] {
        use sha2::{Digest, Sha256};
        let hostname = sysinfo::System::name().unwrap_or_else(|| "siegu-default".to_string());
        let mut hasher = Sha256::new();
        hasher.update(format!("siegu-session-key-v1-{hostname}"));
        let result = hasher.finalize();
        let mut key = [0u8; 32];
        key.copy_from_slice(&result);
        key
    }
}

/// SQLite-backed photo, face, and sync metadata store.
pub struct Database {
    pub connection: Connection,
}

use crate::scanner;

/// Build a SQL WHERE clause fragment matching all known video file extensions.
fn video_sql_like() -> String {
    let parts: Vec<String> = scanner::VIDEO_EXTENSIONS
        .iter()
        .map(|ext| format!("location LIKE '%.{ext}'"))
        .collect();
    format!("({})", parts.join(" OR "))
}

/// Build a SQL WHERE clause fragment excluding all known video file extensions.
fn video_sql_not_like() -> String {
    format!(
        "NOT ({})",
        video_sql_like()
            .strip_prefix('(')
            .unwrap_or("")
            .strip_suffix(')')
            .unwrap_or("")
    )
}

/// Whether a file path is one of the known video extensions (case-insensitive).
pub fn is_video_path(path: &str) -> bool {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    scanner::VIDEO_EXTENSIONS.contains(&ext.as_str())
}

const MONTH_NAMES: &[(u8, &str, &str)] = &[
    (1, "january", "jan"),
    (2, "february", "feb"),
    (3, "march", "mar"),
    (4, "april", "apr"),
    (5, "may", "may"),
    (6, "june", "jun"),
    (7, "july", "jul"),
    (8, "august", "aug"),
    (9, "september", "sep"),
    (10, "october", "oct"),
    (11, "november", "nov"),
    (12, "december", "dec"),
];

/// Convert a month name (e.g. "january", "mar") to a SQL LIKE pattern for date matching.
fn month_name_to_like(query: &str) -> Option<String> {
    let q_lower = query.to_lowercase();
    for &(num, full, abbr) in MONTH_NAMES {
        if q_lower.contains(full) || q_lower.contains(abbr) {
            return Some(format!("%-{:02}-%", num));
        }
    }
    None
}

/// Build an FTS5 MATCH expression from a free-text query: alphanumeric runs
/// quoted as prefix terms (`"tok"*`), joined with AND. Returns `None` when
/// the query has no searchable tokens. The expression is a literal blob of
/// safe characters and can never inject SQL.
fn fts_match_terms(query: &str) -> Option<String> {
    let tokens: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .map(|t| format!("\"{t}\"*"))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" AND "))
    }
}

/// A date-prefix pattern for a query that looks like the start of an ISO date
/// ("2024", "2024-05", "2024-05-12"). Unlike the old
/// `p.created LIKE '%term%'`, a prefix pattern can use `idx_photo_created`,
/// so a year/date search no longer scans the whole photo table.
fn created_prefix_pattern(query: &str) -> Option<String> {
    let q = query.trim();
    if q.len() >= 4
        && q.chars().next().is_some_and(|c| c.is_ascii_digit())
        && q.chars().all(|c| c.is_ascii_digit() || c == '-')
    {
        Some(format!("{q}%"))
    } else {
        None
    }
}

/// ORDER BY clause for `order_by = "relevance"`: rank text-search results
/// by how many FTS5 sources the query matches in (caption, file path, OCR,
/// transcript, tags, place, people), most sources first, newest first on
/// ties. `?3` is the MATCH expression bound by the WHERE clause, so this
/// reuses it and needs no extra parameter. Only used when the query has FTS
/// terms; callers fall back to newest-first otherwise.
///
/// This deliberately does NOT use bm25(): SQLite rejects bm25() inside an
/// aggregate subquery ("unable to use function bm25 in the requested
/// context"), and the one-to-many sources (tags, OCR rows, ...) need an
/// aggregate to collapse to one value per photo. Counting sources captures
/// the same intent — a photo matching in more sources ranks first — without
/// the fragile per-table score arithmetic.
fn relevance_order_sql() -> &'static str {
    "ORDER BY ( \
        EXISTS(SELECT 1 FROM fts_caption WHERE fts_caption MATCH ?3 AND fts_caption.rowid = p.rowid) \
        + EXISTS(SELECT 1 FROM fts_location WHERE fts_location MATCH ?3 AND fts_location.rowid = p.rowid) \
        + EXISTS(SELECT 1 FROM fts_ocr WHERE fts_ocr MATCH ?3 AND fts_ocr.rowid IN (SELECT rowid FROM ocr WHERE photo_id = p.id)) \
        + EXISTS(SELECT 1 FROM fts_transcript WHERE fts_transcript MATCH ?3 AND fts_transcript.rowid IN (SELECT rowid FROM transcript WHERE photo_id = p.id)) \
        + EXISTS(SELECT 1 FROM fts_tag WHERE fts_tag MATCH ?3 AND fts_tag.rowid IN (SELECT tag_id FROM photo_tag WHERE photo_id = p.id)) \
        + EXISTS(SELECT 1 FROM fts_place WHERE fts_place MATCH ?3 AND fts_place.rowid = p.place_id) \
        + EXISTS(SELECT 1 FROM fts_person WHERE fts_person MATCH ?3 AND fts_person.person_id IN (SELECT person_id FROM faces WHERE photo_id = p.id)) \
    ) DESC, p.created DESC"
}

/// SQL fragment matching a photo against every FTS5 index (caption, OCR,
/// transcript, object tags, places, people, file path). `{param}` is the
/// placeholder for the bound MATCH expression, e.g. `?3`. The subqueries
/// return rowid/photo-id sets from the indexes, so no LIKE-scan of the photo
/// table — and no correlated EXISTS scan per row — is needed to answer a
/// text search.
fn fts_photo_match_sql(param: &str) -> String {
    format!(
        "p.rowid IN (SELECT rowid FROM fts_caption WHERE fts_caption MATCH {param}) \
         OR p.id IN (SELECT o.photo_id FROM fts_ocr JOIN ocr o ON o.rowid = fts_ocr.rowid WHERE fts_ocr MATCH {param}) \
         OR p.id IN (SELECT tr.photo_id FROM fts_transcript JOIN transcript tr ON tr.rowid = fts_transcript.rowid WHERE fts_transcript MATCH {param}) \
         OR p.id IN (SELECT pt.photo_id FROM photo_tag pt JOIN fts_tag ft ON ft.rowid = pt.tag_id WHERE fts_tag MATCH {param}) \
         OR p.place_id IN (SELECT pl.id FROM place pl JOIN fts_place fp ON fp.rowid = pl.id WHERE fts_place MATCH {param}) \
         OR p.id IN (SELECT f.photo_id FROM faces f JOIN fts_person fp ON fp.person_id = f.person_id WHERE fts_person MATCH {param}) \
         OR p.rowid IN (SELECT rowid FROM fts_location WHERE fts_location MATCH {param})"
    )
}

const STORY_STOP_WORDS: &[&str] = &[
    "the",
    "and",
    "with",
    "this",
    "that",
    "for",
    "from",
    "at",
    "in",
    "on",
    "of",
    "my",
    "our",
    "some",
    "photo",
    "photos",
    "picture",
    "pictures",
    "video",
    "videos",
    "show",
    "find",
    "give",
    "me",
    "want",
    "looking",
    "look",
    "best",
    "top",
    "favorite",
    "favourite",
    "summer",
    "winter",
    "spring",
    "autumn",
    "fall",
];

/// Lowercase, de-duplicated meaningful words for semantic token matching.
fn story_words(text: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= 3)
        .filter(|word| {
            let lower = word.to_lowercase();
            !STORY_STOP_WORDS.contains(&lower.as_str())
        })
        .filter_map(|word| {
            let lower = word.to_lowercase();
            seen.insert(lower.clone()).then_some(lower)
        })
        .collect()
}

fn story_contains_word(haystack: &str, needle: &str) -> bool {
    haystack
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case(needle))
}

fn story_remove_words(text: &str, words: &[String]) -> String {
    text.split_whitespace()
        .filter(|token| !words.iter().any(|word| token.eq_ignore_ascii_case(word)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn story_month_label(month: u8) -> &'static str {
    MONTH_NAMES
        .iter()
        .find(|(num, _, _)| *num == month)
        .map(|(_, full, _)| *full)
        .unwrap_or("")
}

/// Readable range for a story cluster, from day indices used by trip detection.
fn story_date_range(first_day: i64, last_day: i64) -> String {
    let from = day_index_to_date(first_day).unwrap_or_default();
    let to = day_index_to_date(last_day).unwrap_or_default();
    let parse = |date: &str, start: usize, len: usize| -> usize {
        date.get(start..start + len)
            .and_then(|v| v.parse().ok())
            .unwrap_or(1)
    };
    let (fy, fm, fd) = (
        parse(&from, 0, 4) as i64,
        parse(&from, 5, 2),
        parse(&from, 8, 2),
    );
    let (ty, tm, td) = (parse(&to, 0, 4) as i64, parse(&to, 5, 2), parse(&to, 8, 2));
    if from == to {
        format!("{} {}, {}", story_month_label(fm as u8), fd, fy)
    } else if fy == ty && fm == tm {
        format!("{} {} – {}, {}", story_month_label(fm as u8), fd, td, fy)
    } else if fy == ty {
        format!(
            "{} – {} {}",
            story_month_label(fm as u8),
            story_month_label(tm as u8),
            fy
        )
    } else {
        format!(
            "{} {} – {} {}",
            story_month_label(fm as u8),
            fy,
            story_month_label(tm as u8),
            ty
        )
    }
}

/// Days since 1970-01-01 for a date string in either `YYYY-MM-DD` or
/// `YYYY:MM:DD` form (EXIF uses colons). Returns None for unparseable input.
fn date_day_index(value: &str) -> Option<i64> {
    let mut normalized = value.chars().take(10).collect::<String>();
    if normalized.len() < 10 {
        return None;
    }
    if normalized.contains(':') {
        normalized = normalized.replace(':', "-");
    }
    let mut parts = normalized.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: i32 = parts.next()?.parse().ok()?;
    let day: i32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day))
}

/// Inverse of [`date_day_index`] (Howard Hinnant's civil-from-days).
fn day_index_to_date(days: i64) -> Option<String> {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    Some(format!("{y:04}-{m:02}-{d:02}"))
}

/// Howard Hinnant's days-from-civil algorithm (proleptic Gregorian).
fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as i64;
    let mp = ((month + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era as i64 * 146_097 + doe - 719_468
}

/// Photo data for syncing between devices.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct PhotoSyncInfo {
    pub id: String,
    pub location: String,
    pub created: String,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub objects: String, // JSON array of {class, probability}
    pub faces: String,   // JSON array of {face_id, crop_path, encoded, person_id}
    pub caption: Option<String>,
    pub aesthetics_score: Option<f64>,
}

/// A detected object class with its confidence score, used in sync payloads.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct SyncObject {
    pub class: String,
    pub probability: String,
}

/// Face crop data for syncing between devices.
#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct SyncFace {
    pub face_id: String,
    pub crop_path: String,
    pub encoded: String,
    pub person_id: Option<String>,
}

/// Borrowed photo data for importing into the database within a transaction.
pub struct ImportedPhoto<'a> {
    pub id: &'a str,
    pub location: &'a str,
    pub created: &'a str,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub objects_json: &'a str,
    pub faces_json: &'a str,
    pub encoded: &'a str,
    pub caption: Option<&'a str>,
    pub aesthetics_score: Option<f64>,
    /// True when the photo was imported from a peer over sync (a backup copy).
    /// Originals scanned from a library folder set this to false.
    pub received: bool,
}

/// A detected face with its associated person name (if any).
#[derive(Debug, Clone, Serialize)]
pub struct FaceWithPerson {
    pub photo_id: String,
    pub face_id: String,
    pub crop_path: String,
    pub encoded: String,
    pub person_id: Option<String>,
    pub person_name: Option<String>,
}

/// Another person who appears in at least one photo that also contains
/// `person_id`, with how many of those shared photos they appear in.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonCooccurrence {
    pub person_id: String,
    pub person_name: Option<String>,
    pub representative_crop: Option<String>,
    pub representative_encoded: Option<String>,
    pub photo_count: i64,
    pub face_count: i64,
}

/// Maximum gap (days) between consecutive photos that keeps them in one trip
/// cluster. Larger gaps start a new cluster.
const TRIP_GAP_DAYS: i64 = 1;

/// Minimum photos a trip must contain to be shown.
const TRIP_MIN_PHOTOS: usize = 3;

/// Minimum photos in a cluster that must be away from the library's home place
/// before the cluster counts as a trip. Date-only runs are not trips.
const TRIP_MIN_AWAY_PHOTOS: usize = 2;

/// Two different place names count as the same location when their coordinates
/// are closer than this. Avoids treating nearby neighbourhoods as travel.
const TRIP_HOME_DISTANCE_KM: f64 = 25.0;

/// Window (days) within which an adjacent same-country cluster is folded into
/// the current trip, so one journey spanning several cities with quiet gaps
/// in between reads as a single trip.
const TRIP_MERGE_DAYS: i64 = 6;

/// Story search groups nearby days into events rather than trips: a weekend
/// or a birthday matters even when it does not leave the home city.
const STORY_GAP_DAYS: i64 = 3;
const STORY_MAX_DAYS: i64 = 14;
const STORY_MIN_PHOTOS: usize = 3;
const STORY_LOOKBACK_PHOTOS: usize = 2000;

/// Country part of a `"City, Country"` location name, if any.
fn location_country(location: &str) -> Option<&str> {
    location
        .rsplit_once(", ")
        .map(|(_, country)| country.trim())
        .filter(|c| !c.is_empty())
}

/// The library's most common place, used as the "home" baseline. A tie between
/// places means there is no reliable home, so every known place can count as
/// travel.
struct HomePlace {
    name: String,
    coordinates: Option<(f64, f64)>,
}

/// Great-circle distance in kilometres between two WGS84 coordinates.
pub(crate) fn haversine_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    const EARTH_RADIUS_KM: f64 = 6371.0088;
    let to_rad = |degrees: f64| degrees.to_radians();
    let dlat = to_rad(b.0 - a.0);
    let dlon = to_rad(b.1 - a.1);
    let h = (dlat / 2.0).sin().powi(2)
        + to_rad(a.0).cos() * to_rad(b.0).cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_KM * h.sqrt().asin()
}

/// True when a photo's place is different enough from home to count as travel.
/// Unknown locations never count, so a date-only run cannot become a trip.
fn is_away_from_home(
    place: &str,
    coordinates: Option<(f64, f64)>,
    home: Option<&HomePlace>,
) -> bool {
    if place.trim().is_empty() {
        return false;
    }
    let Some(home) = home else {
        return true;
    };
    if place.eq_ignore_ascii_case(&home.name) {
        return false;
    }
    match (coordinates, home.coordinates) {
        (Some(photo), Some(home_coords)) => {
            haversine_km(photo, home_coords) > TRIP_HOME_DISTANCE_KM
        }
        _ => true,
    }
}

/// Parses `YYYY-MM-DD` into `(year, month, day)`.
fn ymd_parts(value: &str) -> Option<(i32, i32, i32)> {
    let mut parts = value.split('-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month: i32 = parts.next()?.parse().ok()?;
    let day: i32 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some((year, month, day))
}

/// Day-of-year index for `(month, day)` in a fixed non-leap year (2001), so
/// differences between two results equal calendar-day differences.
fn day_of_year_non_leap(month: i32, day: i32) -> i64 {
    let month = month.clamp(1, 12);
    let day = if month == 2 {
        day.clamp(1, 28)
    } else {
        day.clamp(1, 31)
    };
    days_from_civil(2001, month, day)
}

/// Smallest number of days between two day-of-year indexes, wrapping across
/// year boundaries (e.g. Dec 30 and Jan 2 are 3 days apart).
fn circular_year_gap(a: i64, b: i64) -> i64 {
    let diff = (a - b).abs();
    diff.min(365 - diff)
}

/// Seasonal gap (0..=182) between a `YYYY-MM-DD` date and today, ignoring the
/// year so trips from past years surface when they fall around this time of
/// year. `None` when either date cannot be parsed.
fn seasonal_distance_from_today(date: &str) -> Option<i64> {
    let today = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|d| day_index_to_date((d.as_secs() / 86_400) as i64))?;
    let (_, tm, td) = ymd_parts(&today)?;
    let (_, m, d) = ymd_parts(date)?;
    let today_doy = day_of_year_non_leap(tm, td);
    let date_doy = day_of_year_non_leap(m, d);
    Some(circular_year_gap(today_doy, date_doy))
}

/// Sort key for a trip album id (`trip:YYYY-MM-DD:YYYY-MM-DD`): seasonal gap
/// to today first (closest time of year surfaces), then recency so trips in
/// the same season order newest first.
fn trip_sort_key(album_id: &str) -> (i64, i64) {
    let start = album_id
        .strip_prefix("trip:")
        .and_then(|rest| rest.split(':').next());
    match start {
        Some(date) => (
            seasonal_distance_from_today(date).unwrap_or(i64::MAX),
            -date_day_index(date).unwrap_or(0),
        ),
        None => (i64::MAX, 0),
    }
}

/// One photo considered by trip detection: id, day index, place name, and GPS.
type TripRow = (String, i64, String, Option<f64>, Option<f64>);

/// Finds the library's usual place. A single place is home; a unique most
/// common place is home; a tie means there is no trustworthy baseline.
fn detect_home_place(rows: &[TripRow]) -> Option<HomePlace> {
    let mut counts: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (_, _, place, _, _) in rows {
        if !place.trim().is_empty() {
            *counts.entry(place.as_str()).or_insert(0) += 1;
        }
    }
    let mut ranked: Vec<(&str, usize)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    if ranked.is_empty() || (ranked.len() > 1 && ranked[0].1 == ranked[1].1) {
        return None;
    }
    let name = ranked[0].0.to_string();
    let coordinates = rows
        .iter()
        .find(|row| row.2.eq_ignore_ascii_case(&name))
        .and_then(|row| row.3.zip(row.4));
    Some(HomePlace { name, coordinates })
}

/// Accumulator for one candidate trip: its photos, date span, resolved
/// locations (`location_name` → photo count), and how many photos are away
/// from the library's home place. Used to fold same-country clusters and to
/// reject runs that are not really travel.
#[derive(Default)]
struct TripAcc {
    photos: Vec<String>,
    first_day: i64,
    last_day: i64,
    locations: std::collections::HashMap<String, i64>,
    away_photos: usize,
}

impl TripAcc {
    fn from_cluster(cluster: &[TripRow], home: Option<&HomePlace>) -> Self {
        let mut acc = TripAcc {
            first_day: cluster.iter().map(|c| c.1).min().unwrap_or(0),
            last_day: cluster.iter().map(|c| c.1).max().unwrap_or(0),
            ..TripAcc::default()
        };
        for (id, _day, location, latitude, longitude) in cluster {
            acc.photos.push(id.clone());
            if !location.is_empty() {
                let coordinates = (*latitude).zip(*longitude);
                if is_away_from_home(location, coordinates, home) {
                    acc.away_photos += 1;
                }
                *acc.locations.entry(location.clone()).or_insert(0) += 1;
            }
        }
        acc
    }

    fn merge(&mut self, other: TripAcc) {
        self.first_day = self.first_day.min(other.first_day);
        self.last_day = self.last_day.max(other.last_day);
        self.photos.extend(other.photos);
        self.away_photos += other.away_photos;
        for (location, count) in other.locations {
            *self.locations.entry(location).or_insert(0) += count;
        }
    }

    /// A cluster only becomes a trip when it has enough photos and enough of
    /// them were taken away from the library's usual place.
    fn qualifies_as_trip(&self) -> bool {
        self.photos.len() >= TRIP_MIN_PHOTOS && self.away_photos >= TRIP_MIN_AWAY_PHOTOS
    }

    /// Distinct countries visited by this trip's photos.
    fn countries(&self) -> Vec<&str> {
        let mut countries: Vec<&str> = Vec::new();
        for location in self.locations.keys() {
            if let Some(country) = location_country(location) {
                if !countries.contains(&country) {
                    countries.push(country);
                }
            }
        }
        countries
    }

    /// True when both trips resolve to at least one location and share a
    /// country. Trips without location data never merge.
    fn shares_country_with(&self, other: &TripAcc) -> bool {
        let mine = self.countries();
        if mine.is_empty() {
            return false;
        }
        let theirs = other.countries();
        !theirs.is_empty() && theirs.iter().any(|c| mine.contains(c))
    }

    /// Compact display name: `"City, Country"` for a single location,
    /// `"Country"` when one country spans several cities, else the two most
    /// photographed locations. Falls back to `"Trip"` without location data.
    fn display_name(&self) -> String {
        let mut ranked: Vec<(&str, i64)> = self
            .locations
            .iter()
            .map(|(k, v)| (k.as_str(), *v))
            .collect();
        ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        if ranked.is_empty() {
            return String::new();
        }
        let countries = self.countries();
        if countries.len() == 1 && ranked.len() > 1 {
            return countries[0].to_string();
        }
        ranked.truncate(2);
        ranked
            .into_iter()
            .map(|(name, _)| name.to_string())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// Generate a human-readable date-range name for a trip (e.g. "May 2024",
    /// "May – Jun 2024", "May 3 – 12, 2024").
    fn date_range_name(&self) -> String {
        const MONTHS: &[&str] = &[
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        let from = day_index_to_date(self.first_day).unwrap_or_default();
        let to = day_index_to_date(self.last_day).unwrap_or_default();
        // Parse "YYYY-MM-DD"
        let parse_month = |s: &str| -> usize {
            s.get(5..7)
                .and_then(|m| m.parse::<usize>().ok())
                .unwrap_or(1)
                .saturating_sub(1)
        };
        let parse_day = |s: &str| -> usize {
            s.get(8..10)
                .and_then(|d| d.parse::<usize>().ok())
                .unwrap_or(1)
        };
        let from_month = parse_month(&from);
        let from_day = parse_day(&from);
        let to_month = parse_month(&to);
        let to_day = parse_day(&to);
        let from_year: i64 = from.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0);
        let to_year: i64 = to.get(..4).and_then(|y| y.parse().ok()).unwrap_or(0);

        if from == to {
            // Single day
            format!("{} {}, {}", MONTHS[from_month], from_day, from_year)
        } else if from_month == to_month && from_year == to_year {
            // Same month, same year
            format!(
                "{} {} – {}, {}",
                MONTHS[from_month], from_day, to_day, from_year
            )
        } else if from_year == to_year {
            // Different months, same year
            format!(
                "{} – {} {}",
                MONTHS[from_month], MONTHS[to_month], from_year
            )
        } else {
            // Cross-year
            format!(
                "{} {} – {} {}",
                MONTHS[from_month], from_year, MONTHS[to_month], to_year
            )
        }
    }
}

/// Current database schema version, tracked in `PRAGMA user_version`.
///
/// Version 1 is the fully normalized schema (dictionary tables, junction
/// tables, foreign keys, FTS5). Version 2 adds FTS indexes for tags, places and
/// people names. Version 3 adds an FTS index over photo file paths
/// (`fts_location`) and finishes issue #53: the free-text search path no
/// longer LIKE-scans the photo table. Version 4 adds person-based live
/// sharing (`shared_scope` + `person_share_pending`, issue #17). Version 5
/// adds a `(place_id, created)` index so the Collections "Places" tile can
/// pick each place's newest photo without sorting every row (and therefore
/// without reading every stored thumbnail blob). Version 6 adds sidecar-derived
/// person and place hint tables and clears the false video AI completion flags
/// written by the old `aggregate_frame_results`.
/// Existing pre-normalization databases are
/// not migrated — `Database::new` replaces them with a clean install — but
/// every schema change from here on is an append-only numbered migration.
const DB_SCHEMA_VERSION: i32 = 7;

/// A single schema migration: version number plus an `up` closure.
type Migration = (i32, fn(&rusqlite::Connection) -> rusqlite::Result<()>);

/// Ordered, append-only schema migrations. Each entry applies its `up` closure
/// inside its own transaction and only bumps `user_version` on success. To
/// change the schema in the future, append a new `(N, migration_vN)` entry —
/// never modify an existing one.
fn schema_migrations() -> Vec<Migration> {
    vec![
        (1, migration_v1),
        (2, migration_v2),
        (3, migration_v3),
        (4, migration_v4),
        (5, migration_v5),
        (6, migration_v6),
        (7, migration_v7),
    ]
}

/// True when the database still uses the pre-normalization schema (unkeyed
/// `object`/`properties` tables). Such a database is replaced via clean install.
fn legacy_pre_normalize_schema_present(conn: &rusqlite::Connection) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name IN ('object','properties'))",
        [],
        |r| r.get::<_, i64>(0),
    )
    .unwrap_or(0)
        == 1
}

/// Serializes database initialization (legacy-schema detection, clean install
/// replacement and schema migration) across the many `Database::new` calls the
/// app makes from different threads at startup. Without this, two connections
/// can both observe a pre-migration `user_version` and race to create the same
/// tables — one panics on the conflicting `CREATE` — and multiple threads can
/// each replay the legacy-file replacement. The lock is taken once per open in
/// `Database::new`; the app is single-instance (Tauri plugin), so an in-process
/// latch fully covers the race.
static MIGRATION_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Set once per process after the first successful startup integrity check.
/// `Database::open` is called on every RPC command and media request, and a
/// full `PRAGMA integrity_check` scans the whole library, so the check runs
/// once per process instead of on every open. The flag is only set on
/// success: if the first check fails, the next opener retries it instead of
/// silently opening a corrupt library.
static STARTUP_INTEGRITY_CHECK_DONE: AtomicBool = AtomicBool::new(false);

/// Monotonic suffix so two backups created in the same millisecond never
/// collide on a filename.
static BACKUP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Bring the database up to `DB_SCHEMA_VERSION`, applying any pending
/// migrations in order. Runs before any query; migration failures are fatal
/// because the app cannot operate against a half-schema database. Callers must
/// hold `MIGRATION_LOCK` (see `Database::new`).
#[allow(clippy::panic)]
fn ensure_schema_version(conn: &mut rusqlite::Connection) -> crate::Result<()> {
    let current: i64 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap_or(0);
    tracing::debug!(
        current,
        expected = DB_SCHEMA_VERSION,
        "database schema version"
    );
    for (version, up) in schema_migrations() {
        if (version as i64) <= current {
            continue;
        }
        let tx = conn.transaction().map_err(|e| {
            crate::SieguError::config(format!(
                "failed to start database schema migration v{version}: {e}"
            ))
        })?;
        (up)(&tx).map_err(|e| {
            let msg = format!("database schema migration v{version} failed: {e}");
            tracing::error!("{msg}");
            crate::SieguError::config(msg)
        })?;
        tx.pragma_update(None, "user_version", version)
            .map_err(|e| {
                crate::SieguError::config(format!("failed to record schema version {version}: {e}"))
            })?;
        tx.commit().map_err(|e| {
            crate::SieguError::config(format!(
                "failed to commit database schema migration v{version}: {e}"
            ))
        })?;
        tracing::info!(version, "applied database schema migration");
    }
    Ok(())
}

/// Migration 1: the fully normalized schema. No data is migrated into it — it
/// is the initial schema for clean installs and future migrations build on it.
/// Every statement is IF NOT EXISTS: if `user_version` ever reads low on a
/// database that already has the schema (interrupted first run, WAL
/// inconsistency), re-running must repair the version, not brick every open
/// with "table already exists".
fn migration_v1(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    let is_video_expr = scanner::VIDEO_EXTENSIONS
        .iter()
        .map(|ext| format!("location LIKE '%.{ext}'"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let ddl = format!(
        r#"
        -- ---------------------------------------------------------------------------
        -- Vocabulary / dictionary tables: every repeated value stored once.
        -- ---------------------------------------------------------------------------
        CREATE TABLE IF NOT EXISTS tag (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE COLLATE NOCASE
        );
        CREATE TABLE IF NOT EXISTS place (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE COLLATE NOCASE
        );
        CREATE TABLE IF NOT EXISTS camera_make (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE COLLATE NOCASE
        );
        CREATE TABLE IF NOT EXISTS camera_model (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE COLLATE NOCASE,
            make_id INTEGER REFERENCES camera_make(id) ON DELETE CASCADE
        );
        CREATE TABLE IF NOT EXISTS meta_key (
            id INTEGER PRIMARY KEY,
            name TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS meta_value (
            id INTEGER PRIMARY KEY,
            text TEXT NOT NULL UNIQUE
        );
        CREATE TABLE IF NOT EXISTS directory (
            name TEXT
        );
        CREATE TABLE IF NOT EXISTS config (
            key TEXT PRIMARY KEY,
            value TEXT
        );

        -- ---------------------------------------------------------------------------
        -- Photos: core row plus typed, normalized columns.
        -- ---------------------------------------------------------------------------
        CREATE TABLE IF NOT EXISTS photo(
            id TEXT PRIMARY KEY,
            location TEXT NOT NULL,
            encoded TEXT,
            created TEXT,
            latitude REAL,
            longitude REAL,
            indexed INTEGER NOT NULL DEFAULT 0,
            caption TEXT,
            aesthetics_score REAL,
            sync_needed INTEGER NOT NULL DEFAULT 0,
            received INTEGER NOT NULL DEFAULT 0,
            deleted_at TEXT,
            view_only INTEGER NOT NULL DEFAULT 0,
            last_opened INTEGER NOT NULL DEFAULT 0,
            dup_hash TEXT,
            file_sha256 TEXT,
            clip_embedding BLOB,
            dup_clip_state INTEGER NOT NULL DEFAULT 0,
            favorite INTEGER NOT NULL DEFAULT 0,
            nsfw_score REAL,
            place_id INTEGER REFERENCES place(id),
            make_id INTEGER REFERENCES camera_make(id),
            model_id INTEGER REFERENCES camera_model(id),
            is_video INTEGER GENERATED ALWAYS AS ({is_video_expr}) VIRTUAL
        );
        CREATE UNIQUE INDEX idx_photo_location_unique ON photo(location);
        CREATE INDEX IF NOT EXISTS idx_photo_deleted_at ON photo(deleted_at) WHERE deleted_at IS NOT NULL;
        CREATE INDEX IF NOT EXISTS idx_photo_file_sha256 ON photo(file_sha256) WHERE file_sha256 IS NOT NULL;
        CREATE INDEX IF NOT EXISTS idx_photo_dup_hash ON photo(dup_hash) WHERE dup_hash IS NOT NULL;
        CREATE INDEX IF NOT EXISTS idx_photo_dup_clip ON photo(dup_clip_state, clip_embedding) WHERE dup_clip_state > 0;
        CREATE INDEX IF NOT EXISTS idx_photo_is_video ON photo(is_video);
        CREATE INDEX IF NOT EXISTS idx_photo_created ON photo(created);
        CREATE INDEX IF NOT EXISTS idx_photo_aesthetics ON photo(aesthetics_score);
        CREATE INDEX IF NOT EXISTS idx_photo_aesthetics_desc ON photo(aesthetics_score DESC);
        CREATE INDEX IF NOT EXISTS idx_photo_indexed ON photo(indexed);
        CREATE INDEX IF NOT EXISTS idx_photo_coords ON photo(latitude, longitude);
        CREATE INDEX IF NOT EXISTS idx_photo_favorite ON photo(favorite) WHERE favorite = 1;
        CREATE INDEX IF NOT EXISTS idx_photo_nsfw ON photo(nsfw_score) WHERE nsfw_score IS NOT NULL;
        CREATE INDEX IF NOT EXISTS idx_photo_place ON photo(place_id);

        -- ---------------------------------------------------------------------------
        -- AI status / faces / people / albums / sync-side tables.
        -- ---------------------------------------------------------------------------
        CREATE TABLE IF NOT EXISTS ai_status (photo_id TEXT PRIMARY KEY REFERENCES photo(id) ON DELETE CASCADE,
            clip INTEGER DEFAULT 0, face INTEGER DEFAULT 0, ocr INTEGER DEFAULT 0,
            nsfw INTEGER DEFAULT 0, aesthetics INTEGER DEFAULT 0, yolo INTEGER DEFAULT 0,
            blip INTEGER DEFAULT 0, arcface INTEGER DEFAULT 0, midas INTEGER DEFAULT 0,
            whisper INTEGER DEFAULT 0, sam INTEGER DEFAULT 0, superres INTEGER DEFAULT 0);
        CREATE INDEX IF NOT EXISTS idx_ai_status_clip ON ai_status(clip) WHERE clip = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_face ON ai_status(face) WHERE face = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_ocr ON ai_status(ocr) WHERE ocr = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_nsfw ON ai_status(nsfw) WHERE nsfw = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_aesthetics ON ai_status(aesthetics) WHERE aesthetics = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_yolo ON ai_status(yolo) WHERE yolo = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_blip ON ai_status(blip) WHERE blip = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_arcface ON ai_status(arcface) WHERE arcface = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_midas ON ai_status(midas) WHERE midas = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_whisper ON ai_status(whisper) WHERE whisper = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_sam ON ai_status(sam) WHERE sam = 0;
        CREATE INDEX IF NOT EXISTS idx_ai_status_superres ON ai_status(superres) WHERE superres = 0;
        CREATE TABLE IF NOT EXISTS faces (photo_id TEXT, face_id TEXT PRIMARY KEY, crop_path TEXT, encoded TEXT, embedding BLOB, person_id TEXT);
        CREATE INDEX IF NOT EXISTS idx_faces_person_id ON faces(person_id);
        CREATE INDEX IF NOT EXISTS idx_faces_person_photo ON faces(person_id, photo_id);
        CREATE INDEX IF NOT EXISTS idx_faces_photo_id ON faces(photo_id);
        CREATE TABLE IF NOT EXISTS people (id TEXT PRIMARY KEY, name TEXT, embedding BLOB);
        CREATE INDEX IF NOT EXISTS idx_people_name ON people(name);
        CREATE TABLE IF NOT EXISTS model_timings (photo_id TEXT, model TEXT, ms REAL, PRIMARY KEY(photo_id, model));
        CREATE TABLE IF NOT EXISTS album(
            id TEXT PRIMARY KEY, name TEXT NOT NULL,
            created_at TEXT DEFAULT (datetime('now')),
            cover_photo_id TEXT REFERENCES photo(id) ON DELETE SET NULL,
            sort_order INTEGER DEFAULT 0,
            kind TEXT NOT NULL DEFAULT 'manual',
            rule TEXT,
            updated_at TEXT DEFAULT (datetime('now')),
            share_count INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS idx_album_kind ON album(kind);
        CREATE TABLE IF NOT EXISTS album_item(
            album_id TEXT NOT NULL REFERENCES album(id) ON DELETE CASCADE,
            photo_id TEXT NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
            added_at TEXT DEFAULT (datetime('now')),
            position INTEGER DEFAULT 0,
            PRIMARY KEY (album_id, photo_id)
        );
        CREATE INDEX IF NOT EXISTS idx_album_item_album ON album_item(album_id, position);
        CREATE INDEX IF NOT EXISTS idx_album_item_photo ON album_item(photo_id);
        CREATE TABLE IF NOT EXISTS peer_device(
            device_id TEXT PRIMARY KEY, name TEXT, ip TEXT, port INTEGER DEFAULT 0,
            device_type TEXT DEFAULT '', os TEXT DEFAULT '',
            models_enabled TEXT DEFAULT '[]', protocol_version INTEGER DEFAULT 1,
            storage_used INTEGER DEFAULT 0, storage_capacity INTEGER DEFAULT 0,
            last_seen TEXT DEFAULT (datetime('now')),
            photo_count INTEGER DEFAULT 0, video_count INTEGER DEFAULT 0,
            remote_photo_count INTEGER DEFAULT 0, remote_video_count INTEGER DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS dismissed_trip(id TEXT PRIMARY KEY);

        -- ---------------------------------------------------------------------------
        -- Normalized facts / junctions (replaces object + properties).
        -- ---------------------------------------------------------------------------
        CREATE TABLE IF NOT EXISTS photo_tag(
            photo_id TEXT NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
            tag_id INTEGER NOT NULL REFERENCES tag(id) ON DELETE CASCADE,
            probability REAL NOT NULL DEFAULT 1.0,
            PRIMARY KEY (photo_id, tag_id)
        );
        CREATE INDEX IF NOT EXISTS idx_photo_tag_tag ON photo_tag(tag_id);
        CREATE TABLE IF NOT EXISTS photo_meta(
            photo_id TEXT NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
            meta_key_id INTEGER NOT NULL REFERENCES meta_key(id),
            meta_value_id INTEGER NOT NULL REFERENCES meta_value(id),
            PRIMARY KEY (photo_id, meta_key_id)
        );
        CREATE INDEX IF NOT EXISTS idx_photo_meta_key ON photo_meta(meta_key_id);
        CREATE TABLE IF NOT EXISTS transcript(
            photo_id TEXT PRIMARY KEY REFERENCES photo(id) ON DELETE CASCADE,
            text TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS ocr(
            photo_id TEXT NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
            n INTEGER NOT NULL,
            text TEXT NOT NULL,
            PRIMARY KEY (photo_id, n)
        );
        CREATE INDEX IF NOT EXISTS idx_ocr_photo_id ON ocr(photo_id, n);

        -- ---------------------------------------------------------------------------
        -- FTS5 external-content indexes (kept in sync by triggers below).
        -- ---------------------------------------------------------------------------
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_caption USING fts5(caption, content='photo', content_rowid='rowid', tokenize='porter');
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_ocr USING fts5(text, content='ocr', content_rowid='rowid', tokenize='porter');
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_transcript USING fts5(text, content='transcript', content_rowid='rowid', tokenize='porter');

        CREATE TRIGGER IF NOT EXISTS fts_caption_ai AFTER INSERT ON photo BEGIN
            INSERT INTO fts_caption(rowid, caption) VALUES (new.rowid, new.caption);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_caption_ad AFTER DELETE ON photo BEGIN
            INSERT INTO fts_caption(fts_caption, rowid, caption) VALUES ('delete', old.rowid, old.caption);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_caption_au AFTER UPDATE OF caption ON photo BEGIN
            INSERT INTO fts_caption(fts_caption, rowid, caption) VALUES ('delete', old.rowid, old.caption);
            INSERT INTO fts_caption(rowid, caption) VALUES (new.rowid, new.caption);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_ocr_ai AFTER INSERT ON ocr BEGIN
            INSERT INTO fts_ocr(rowid, text) VALUES (new.rowid, new.text);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_ocr_ad AFTER DELETE ON ocr BEGIN
            INSERT INTO fts_ocr(fts_ocr, rowid, text) VALUES ('delete', old.rowid, old.text);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_ocr_au AFTER UPDATE OF photo_id, n, text ON ocr BEGIN
            INSERT INTO fts_ocr(fts_ocr, rowid, text) VALUES ('delete', old.rowid, old.text);
            INSERT INTO fts_ocr(rowid, text) VALUES (new.rowid, new.text);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_transcript_ai AFTER INSERT ON transcript BEGIN
            INSERT INTO fts_transcript(rowid, text) VALUES (new.rowid, new.text);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_transcript_ad AFTER DELETE ON transcript BEGIN
            INSERT INTO fts_transcript(fts_transcript, rowid, text) VALUES ('delete', old.rowid, old.text);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_transcript_au AFTER UPDATE OF text ON transcript BEGIN
            INSERT INTO fts_transcript(fts_transcript, rowid, text) VALUES ('delete', old.rowid, old.text);
            INSERT INTO fts_transcript(rowid, text) VALUES (new.rowid, new.text);
        END;

        -- Backfill existing rows into the external-content FTS5 indexes so
        -- pre-upgrade photos are immediately searchable via MATCH.
        INSERT INTO fts_caption(fts_caption) VALUES('rebuild');
        INSERT INTO fts_ocr(fts_ocr) VALUES('rebuild');
        INSERT INTO fts_transcript(fts_transcript) VALUES('rebuild');
        "#
    );
    conn.execute_batch(&ddl)?;
    // Logs are no longer stored in SQLite (unbounded disk growth). Drop any
    // legacy table to reclaim space.
    let _ = conn.execute("DROP TABLE IF EXISTS logs", ());
    let _ = conn.execute("DROP TABLE IF EXISTS device", ());
    Ok(())
}

/// Migration 2: index the remaining searchable text — tag/object names, place
/// names and person names — so free-text search no longer has to LIKE-scan the
/// dictionary tables for every photo. Also ensures the external-content FTS5
/// tables created in migration v1 are populated with existing rows, since the
/// original v1 migration created them empty.
fn migration_v2(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_tag USING fts5(name, content='tag', content_rowid='id', tokenize='porter');
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_place USING fts5(name, content='place', content_rowid='id', tokenize='porter');
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_person USING fts5(name, person_id UNINDEXED, tokenize='porter');

        -- Ensure external-content FTS5 tables from migration v1 exist
        -- (they may have been dropped or never created on very old DBs).
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_caption USING fts5(caption, content='photo', content_rowid='rowid', tokenize='porter');
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_ocr USING fts5(text, content='ocr', content_rowid='rowid', tokenize='porter');
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_transcript USING fts5(text, content='transcript', content_rowid='rowid', tokenize='porter');

        INSERT INTO fts_tag(fts_tag) VALUES('rebuild');
        INSERT INTO fts_place(fts_place) VALUES('rebuild');
        DELETE FROM fts_person;
        INSERT INTO fts_person(rowid, name, person_id) SELECT rowid, COALESCE(name, ''), id FROM people;

        -- Backfill external-content FTS5 indexes created in migration v1 so
        -- databases upgraded from v1 have their existing captions, OCR and
        -- transcripts searchable via MATCH.
        INSERT INTO fts_caption(fts_caption) VALUES('rebuild');
        INSERT INTO fts_ocr(fts_ocr) VALUES('rebuild');
        INSERT INTO fts_transcript(fts_transcript) VALUES('rebuild');

        CREATE TRIGGER IF NOT EXISTS fts_tag_ai AFTER INSERT ON tag BEGIN
            INSERT INTO fts_tag(rowid, name) VALUES (new.id, new.name);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_tag_ad AFTER DELETE ON tag BEGIN
            INSERT INTO fts_tag(fts_tag, rowid, name) VALUES ('delete', old.id, old.name);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_tag_au AFTER UPDATE OF name ON tag BEGIN
            INSERT INTO fts_tag(fts_tag, rowid, name) VALUES ('delete', old.id, old.name);
            INSERT INTO fts_tag(rowid, name) VALUES (new.id, new.name);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_place_ai AFTER INSERT ON place BEGIN
            INSERT INTO fts_place(rowid, name) VALUES (new.id, new.name);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_place_ad AFTER DELETE ON place BEGIN
            INSERT INTO fts_place(fts_place, rowid, name) VALUES ('delete', old.id, old.name);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_place_au AFTER UPDATE OF name ON place BEGIN
            INSERT INTO fts_place(fts_place, rowid, name) VALUES ('delete', old.id, old.name);
            INSERT INTO fts_place(rowid, name) VALUES (new.id, new.name);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_person_ai AFTER INSERT ON people BEGIN
            INSERT INTO fts_person(rowid, name, person_id) VALUES (new.rowid, COALESCE(new.name, ''), new.id);
        END;
        -- fts_person stores its own content (it is not an external-content
        -- table), so it uses ordinary DELETEs rather than FTS5's 'delete'
        -- command, which is only valid for external-content indexes.
        CREATE TRIGGER IF NOT EXISTS fts_person_ad AFTER DELETE ON people BEGIN
            DELETE FROM fts_person WHERE rowid = old.rowid;
        END;
        CREATE TRIGGER IF NOT EXISTS fts_person_au AFTER UPDATE OF name ON people BEGIN
            DELETE FROM fts_person WHERE rowid = old.rowid;
            INSERT INTO fts_person(rowid, name, person_id) VALUES (new.rowid, COALESCE(new.name, ''), new.id);
        END;
        "#,
    )
}

/// Rebuild every FTS5 search index from its source table. This is the
/// "rebuild script" for issue #53: it re-populates the indexes for
/// pre-upgrade databases (also run by `migration_v3`) and repairs an index
/// that has drifted out of sync. It is a single pass per table, so on a very
/// large library it is a maintenance operation, not something to run on every
/// open — the per-row triggers keep the indexes in sync day to day.
fn rebuild_fts_indexes(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        INSERT INTO fts_caption(fts_caption) VALUES('rebuild');
        INSERT INTO fts_ocr(fts_ocr) VALUES('rebuild');
        INSERT INTO fts_transcript(fts_transcript) VALUES('rebuild');
        INSERT INTO fts_tag(fts_tag) VALUES('rebuild');
        INSERT INTO fts_place(fts_place) VALUES('rebuild');
        DELETE FROM fts_person;
        INSERT INTO fts_person(rowid, name, person_id) SELECT rowid, COALESCE(name, ''), id FROM people;
        INSERT INTO fts_location(fts_location) VALUES('rebuild');
        "#,
    )
}

/// Migration 3: finish issue #53. Adds an FTS5 index over photo file paths
/// (`fts_location`, external content on `photo.location`) so the last
/// LIKE-scan in free-text search — `p.location LIKE '%term%'`, which forced a
/// full scan of the photo table on every search — can be replaced by a MATCH.
/// Also rebuilds every FTS index so pre-upgrade rows are searchable at once.
fn migration_v3(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        CREATE VIRTUAL TABLE IF NOT EXISTS fts_location USING fts5(location, content='photo', content_rowid='rowid', tokenize='porter');

        CREATE TRIGGER IF NOT EXISTS fts_location_ai AFTER INSERT ON photo BEGIN
            INSERT INTO fts_location(rowid, location) VALUES (new.rowid, new.location);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_location_ad AFTER DELETE ON photo BEGIN
            INSERT INTO fts_location(fts_location, rowid, location) VALUES ('delete', old.rowid, old.location);
        END;
        CREATE TRIGGER IF NOT EXISTS fts_location_au AFTER UPDATE OF location ON photo BEGIN
            INSERT INTO fts_location(fts_location, rowid, location) VALUES ('delete', old.rowid, old.location);
            INSERT INTO fts_location(rowid, location) VALUES (new.rowid, new.location);
        END;
        "#,
    )?;
    rebuild_fts_indexes(conn)
}

/// Migration 4: person-based live sharing (issue #17, paid tier).
///
/// `shared_scope` records one active share per (person, recipient device):
/// every current and future photo of that person is auto-pushed to that
/// trusted recipient as a persistent backup. `person_share_pending` is the
/// durable push queue: the match hook enqueues a row when face detection
/// writes a matching `faces` row, and the sync layer drains it when a data
/// channel to that recipient is open (or on the next connect — the recipient
/// may be offline when the photo is indexed). Revoking a share deletes its
/// pending rows; already-sent files stay with the recipient, like any backup.
///
/// Nothing biometric is ever stored here: face embeddings stay in the
/// `faces` table on this device only. The wire format (`PhotoSyncInfo`)
/// carries face ids, crop paths and person ids, never embeddings.
fn migration_v4(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS shared_scope (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            scope_type TEXT NOT NULL DEFAULT 'person',
            person_id TEXT NOT NULL,
            recipient_device_id TEXT NOT NULL,
            active INTEGER NOT NULL DEFAULT 1,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(scope_type, person_id, recipient_device_id)
        );
        CREATE INDEX IF NOT EXISTS idx_shared_scope_person ON shared_scope(person_id, active);
        CREATE INDEX IF NOT EXISTS idx_shared_scope_recipient ON shared_scope(recipient_device_id, active);

        CREATE TABLE IF NOT EXISTS person_share_pending (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            share_id INTEGER NOT NULL REFERENCES shared_scope(id) ON DELETE CASCADE,
            photo_id TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(share_id, photo_id)
        );
        CREATE INDEX IF NOT EXISTS idx_person_share_pending_share ON person_share_pending(share_id);
        "#,
    )
}

/// Migration 5: composite `(place_id, created)` index on `photo`.
///
/// The Collections overview picks a representative photo per place with
/// `ORDER BY created DESC LIMIT 1`. With only the single-column
/// `idx_photo_place` index SQLite had to read every matching row — including
/// the large base64 `encoded` thumbnail blob — and sort them in a temp B-tree.
/// On a library where one place holds thousands of photos that made
/// `get_album_sections` take tens of seconds, leaving the Collections page on
/// a spinner. The composite index lets the lookup walk rows already ordered by
/// newest first and stop after one, so only a single thumbnail blob is read.
fn migration_v5(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_photo_place_created ON photo(place_id, created);",
    )
}

/// Migration 7: adds `depth` and `audio_tagging` columns to `ai_status` for
/// the new depth-estimation and audio-tagging models.
///
/// Uses `PRAGMA table_info` to check whether each column already exists
/// (idempotent: the test rewinds `user_version` to 1 on a v7-created DB, so
/// `ALTER TABLE ADD COLUMN` would otherwise fail on the second application).
fn migration_v7(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    let existing: Vec<String> = conn
        .prepare("PRAGMA table_info(ai_status)")?
        .query_map([], |row| row.get::<_, String>(1))?
        .filter_map(Result::ok)
        .collect();
    if !existing.iter().any(|c| c == "depth") {
        conn.execute(
            "ALTER TABLE ai_status ADD COLUMN depth INTEGER DEFAULT 0",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_ai_status_depth ON ai_status(depth) WHERE depth = 0",
            [],
        )?;
    }
    if !existing.iter().any(|c| c == "audio_tagging") {
        conn.execute(
            "ALTER TABLE ai_status ADD COLUMN audio_tagging INTEGER DEFAULT 0",
            [],
        )?;
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_ai_status_audio_tagging ON ai_status(audio_tagging) WHERE audio_tagging = 0",
            [],
        )?;
    }
    Ok(())
}

/// Migration 6: sidecar-derived identity/place hints plus a one-time repair of
/// video `ai_status` rows that the old frame aggregator marked complete for
/// `clip`/`nsfw`/`aesthetics` even though those models had been skipped by the
/// memory budget (and therefore produced no scores or embeddings).
fn migration_v6(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS photo_person_hint (
            photo_id TEXT NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            PRIMARY KEY (photo_id, name)
        );
        CREATE INDEX IF NOT EXISTS idx_photo_person_hint_name ON photo_person_hint(name);
        CREATE TABLE IF NOT EXISTS photo_place_hint (
            photo_id TEXT NOT NULL REFERENCES photo(id) ON DELETE CASCADE,
            name TEXT NOT NULL,
            admin TEXT NOT NULL DEFAULT '',
            country TEXT NOT NULL DEFAULT '',
            latitude REAL NOT NULL DEFAULT 0,
            longitude REAL NOT NULL DEFAULT 0,
            source TEXT NOT NULL DEFAULT 'takeout',
            PRIMARY KEY (photo_id, name, source)
        );
        CREATE INDEX IF NOT EXISTS idx_photo_place_hint_name ON photo_place_hint(name);",
    )?;
    let videos = video_sql_like();
    conn.execute(
        &format!(
            "UPDATE ai_status SET clip = 0, nsfw = 0, aesthetics = 0
             WHERE clip = 1 AND nsfw = 1 AND aesthetics = 1
               AND photo_id IN (
                   SELECT p.id FROM photo p
                   WHERE {videos}
                     AND p.nsfw_score IS NULL
                     AND p.aesthetics_score IS NULL
                     AND p.clip_embedding IS NULL
               )"
        ),
        [],
    )?;
    Ok(())
}

/// Decode a stored data-URL thumbnail into JPEG bytes. The stored value is
/// either a full `data:image/jpeg;base64,…` URL or a bare base64 string.
fn decode_stored_thumbnail(encoded: &str) -> Option<Vec<u8>> {
    let b64 = encoded
        .strip_prefix("data:image/jpeg;base64,")
        .unwrap_or(encoded);
    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, b64).ok()
}

/// A suggested name match for an unnamed face group, produced by comparing
/// the group's embedding centroid against named people's centroids.
#[derive(Debug, Clone, Serialize)]
pub struct FaceNameSuggestion {
    pub unnamed_person_id: String,
    pub suggested_person_id: String,
    pub suggested_person_name: String,
    pub similarity: f32,
    pub face_count: i32,
    pub representative_crop: Option<String>,
    pub representative_encoded: Option<String>,
    /// A real face id belonging to the unnamed group. Needed to apply the
    /// suggested name through `assign_name_to_face`, which is keyed by face id.
    pub representative_face_id: Option<String>,
}

/// Result of auto-applying high-confidence suggestions: how many groups were
/// named automatically, plus the lower-confidence ones left for review.
#[derive(Debug, Clone, Serialize)]
pub struct NameSuggestionReview {
    pub applied: usize,
    pub suggestions: Vec<FaceNameSuggestion>,
}

/// Decode a stored little-endian f32 embedding blob into a Vec<f32>.
fn decode_embedding(bytes: &[u8]) -> Option<Vec<f32>> {
    if bytes.is_empty() || bytes.len() % 4 != 0 {
        return None;
    }
    Some(
        bytes
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect(),
    )
}

/// Compute the L2-normalized centroid of multiple embeddings (all same dim).
fn embedding_centroid(embeddings: &[Vec<f32>]) -> Option<Vec<f32>> {
    if embeddings.is_empty() {
        return None;
    }
    let dim = embeddings[0].len();
    let mut sum = vec![0.0f32; dim];
    let mut used = 0;
    for emb in embeddings {
        if emb.len() != dim {
            continue;
        }
        for (s, v) in sum.iter_mut().zip(emb.iter()) {
            *s += v;
        }
        used += 1;
    }
    if used == 0 {
        return None;
    }
    let count = used as f32;
    for v in sum.iter_mut() {
        *v /= count;
    }
    let norm: f32 = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for v in sum.iter_mut() {
            *v /= norm;
        }
    }
    Some(sum)
}

impl Database {
    /// Get all photos (with their detected objects and faces) for device sync.
    /// Includes every scanned photo so sync works immediately after a scan, plus
    /// photos received over sync (stored under a 'siegu' folder). The manifest is
    /// "what this device has", so it must include received files: otherwise a
    /// sync-only device reports an empty library and re-requests everything it
    /// already received on every reconnect.
    ///
    /// The manifest is used purely to compare photo ids, so the bulky face-crop
    /// images (`faces.encoded`, base64 JPEGs up to 100KB+) are dropped here.
    /// They travel with the per-file `FileHeader` at transfer time instead;
    /// keeping them out of the manifest keeps every manifest chunk below the
    /// data channel's ~64KiB message limit (an oversized message makes the
    /// receiver close the channel, which aborts the whole sync).
    pub fn get_photo_sync_info(&self) -> Vec<PhotoSyncInfo> {
        let mut results = Vec::new();
        let sql = "SELECT id, location, created, latitude, longitude, caption, aesthetics_score FROM photo p";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            let iter = stmt.query_map([], |row| {
                let id: String = row.get(0)?;

                // Fetch objects for this photo
                let mut objects = Vec::new();
                if let Ok(mut obj_stmt) = self.connection.prepare(
                    "SELECT t.name, CAST(pt.probability AS TEXT) FROM photo_tag pt \
                         JOIN tag t ON t.id = pt.tag_id WHERE pt.photo_id = ?1",
                ) {
                    if let Ok(obj_rows) = obj_stmt.query_map([&id], |r| {
                        Ok(SyncObject {
                            class: r.get(0)?,
                            probability: r.get(1)?,
                        })
                    }) {
                        for obj in obj_rows.flatten() {
                            objects.push(obj);
                        }
                    }
                }

                // Fetch faces for this photo
                let mut faces = Vec::new();
                if let Ok(mut face_stmt) = self.connection.prepare(
                    "SELECT face_id, crop_path, encoded, person_id FROM faces WHERE photo_id = ?1",
                ) {
                    if let Ok(face_rows) = face_stmt.query_map([&id], |r| {
                        Ok(SyncFace {
                            face_id: r.get(0)?,
                            crop_path: r.get(1)?,
                            encoded: r.get(2)?,
                            person_id: r.get(3)?,
                        })
                    }) {
                        for mut face in face_rows.flatten() {
                            // See the doc comment above: the manifest is
                            // id-comparison only, so drop the face crop bytes.
                            face.encoded = String::new();
                            faces.push(face);
                        }
                    }
                }

                Ok(PhotoSyncInfo {
                    id,
                    location: row.get(1)?,
                    created: row.get(2).unwrap_or_default(),
                    latitude: row.get(3).ok(),
                    longitude: row.get(4).ok(),
                    objects: serde_json::to_string(&objects).unwrap_or("[]".to_string()),
                    faces: serde_json::to_string(&faces).unwrap_or("[]".to_string()),
                    caption: row.get(5).ok(),
                    aesthetics_score: row.get(6).ok(),
                })
            });
            if let Ok(iter) = iter {
                for p in iter.flatten() {
                    results.push(p);
                }
            }
        }
        results
    }

    /// Sync info for every photo in an album: manual albums read
    /// `album_item` rows; smart/trip albums resolve their stored rule through
    /// the same filtered-query machinery the UI uses. Deleted photos are
    /// excluded either way.
    pub fn get_album_photo_sync_info(&self, album_id: &str) -> Vec<PhotoSyncInfo> {
        let ids = self.album_photo_ids(album_id);
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Ok(info) = self.get_photo_sync_info_by_id(&id) {
                out.push(info);
            }
        }
        out
    }

    /// Member photo ids of an album, ordered by created DESC (matching the
    /// grid ordering guests see elsewhere).
    pub fn album_photo_ids(&self, album_id: &str) -> Vec<String> {
        let Some(album) = self.get_album(album_id) else {
            return Vec::new();
        };
        let mut ids = Vec::new();
        if album.kind == AlbumKind::Manual {
            let sql = "SELECT ai.photo_id FROM album_item ai \
                 JOIN photo p ON p.id = ai.photo_id \
                 WHERE ai.album_id = ?1 AND p.deleted_at IS NULL \
                 ORDER BY p.created DESC";
            if let Ok(mut stmt) = self.connection.prepare(sql) {
                if let Ok(iter) = stmt.query_map([album_id], |row| row.get::<_, String>(0)) {
                    for id in iter.flatten() {
                        ids.push(id);
                    }
                }
            }
        } else if let Some(filter) = Self::album_rule_filter(&album) {
            // Page through the rule's matches: LIMIT ?2 with a huge single
            // bound is fragile, and albums are small relative to libraries.
            const PAGE: usize = 500;
            loop {
                let page = {
                    let query = filter.query.as_deref().unwrap_or("");
                    let videos = filter.videos.unwrap_or(false);
                    let offset = ids.len();
                    self.list_photos_filtered(query, offset, PAGE, false, videos, &filter, false)
                        .into_iter()
                        .map(|p| p.id)
                        .collect::<Vec<_>>()
                };
                let done = page.len() < PAGE;
                ids.extend(page);
                if done {
                    break;
                }
            }
        }
        // Created-timestamp ties can reorder rows across paged queries;
        // drop any repeats while keeping first-seen (display) order.
        let mut seen = std::collections::HashSet::new();
        ids.retain(|id| seen.insert(id.clone()));
        ids
    }

    /// Get sync info for a single photo by its ID.
    pub fn get_photo_sync_info_by_id(&self, photo_id: &str) -> Result<PhotoSyncInfo, String> {
        let sql = "SELECT id, location, created, latitude, longitude, caption, aesthetics_score FROM photo WHERE id = ?1";
        self.connection
            .query_row(sql, [photo_id], |row| {
                let id: String = row.get(0)?;

                // Fetch objects for this photo
                let mut objects = Vec::new();
                if let Ok(mut obj_stmt) = self.connection.prepare(
                    "SELECT t.name, CAST(pt.probability AS TEXT) FROM photo_tag pt \
                         JOIN tag t ON t.id = pt.tag_id WHERE pt.photo_id = ?1",
                ) {
                    if let Ok(obj_rows) = obj_stmt.query_map([&id], |r| {
                        Ok(SyncObject {
                            class: r.get(0)?,
                            probability: r.get(1)?,
                        })
                    }) {
                        for obj in obj_rows.flatten() {
                            objects.push(obj);
                        }
                    }
                }

                // Fetch faces for this photo
                let mut faces = Vec::new();
                if let Ok(mut face_stmt) = self.connection.prepare(
                    "SELECT face_id, crop_path, encoded, person_id FROM faces WHERE photo_id = ?1",
                ) {
                    if let Ok(face_rows) = face_stmt.query_map([&id], |r| {
                        Ok(SyncFace {
                            face_id: r.get(0)?,
                            crop_path: r.get(1)?,
                            encoded: r.get(2)?,
                            person_id: r.get(3)?,
                        })
                    }) {
                        for face in face_rows.flatten() {
                            faces.push(face);
                        }
                    }
                }

                Ok(PhotoSyncInfo {
                    id,
                    location: row.get(1)?,
                    created: row.get(2).unwrap_or_default(),
                    latitude: row.get(3).ok(),
                    longitude: row.get(4).ok(),
                    objects: serde_json::to_string(&objects).unwrap_or("[]".to_string()),
                    faces: serde_json::to_string(&faces).unwrap_or("[]".to_string()),
                    caption: row.get(5).ok(),
                    aesthetics_score: row.get(6).ok(),
                })
            })
            .map_err(|e| e.to_string())
    }

    /// Open or create the database at the given config directory, running schema migrations.
    ///
    /// Legacy compatibility wrapper: panics when the database cannot be
    /// opened. New code must use [`Self::open`] and report the error instead
    /// of aborting the process; the remaining `new` call sites are the sync
    /// paths, which have not been migrated yet.
    pub fn new(config_path: &str) -> Self {
        Self::open(config_path).unwrap_or_else(|e| panic!("failed to open the Siegu database: {e}"))
    }

    /// Fallible counterpart to [`Self::new`]. Filesystem failures, a corrupt
    /// SQLite file and failed migrations are returned instead of aborting the
    /// process, so UI adapters can report the error and offer recovery.
    pub fn open(config_path: &str) -> crate::Result<Self> {
        let path = format!("{config_path}/siegu.db");
        fs::create_dir_all(config_path)?;

        // Serialize the whole open: the detect -> replace -> migrate sequence
        // must be atomic so the many startup threads can't each replay it (the
        // legacy file would be idempotently re-parked by every thread that
        // grabbed a handle before the rename, and dropping/recreating tables on
        // a half-open library is what we must avoid). Opening under the latch
        // also means every caller evaluates the *current* file state, so
        // exactly one thread performs the clean install.
        let _guard = MIGRATION_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let conn = Connection::open(&path)?;
        let conn = Self::configure_connection(conn);
        let mut db = Self { connection: conn };

        let already_current = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get::<_, i64>(0))
            .unwrap_or(0)
            == DB_SCHEMA_VERSION as i64;

        // Back up before any migration — and before a legacy-schema
        // replacement, which is the branch below. The copy is taken while
        // the migration lock is held, so no other opener can race the
        // migration, and the WAL is checkpointed first so the copy is
        // self-contained. Best-effort: a failed backup is logged and the
        // open continues; the migration itself still either succeeds or
        // returns an error. A fresh database has no tables yet, so there
        // is nothing worth backing up; `create_backup` also returns
        // `None` for a zero-length file.
        if !already_current && db.has_user_tables() {
            db.create_backup(config_path, "pre-migration");
        }

        if !already_current && legacy_pre_normalize_schema_present(&db.connection) {
            // Clean install (no data migration from the pre-normalization
            // schema): park the legacy file for manual recovery and start over
            // with a fresh, normalized database. The library must re-scan /
            // re-sync to repopulate.
            drop(db);
            let backup = format!("{path}.pre-normalize");
            // Parking is best-effort: if the rename fails (e.g. a previous
            // park is already there) the legacy file stays in place and the
            // migration below runs against it, returning an error if it
            // cannot proceed. Log it so a half-migrated library is visible
            // instead of silently continuing.
            if let Err(e) = fs::rename(&path, &backup) {
                tracing::warn!(
                    "could not park legacy database at {path} as {backup}: {e}; continuing with the existing file"
                );
            }
            for suffix in ["-wal", "-shm"] {
                let _ = fs::remove_file(format!("{path}{suffix}"));
            }
            tracing::info!("replaced legacy database schema (clean install)");
            let conn = Connection::open(&path)?;
            let conn = Self::configure_connection(conn);
            let mut db = Self { connection: conn };
            ensure_schema_version(&mut db.connection)?;
            // Startup integrity check (once per process; see
            // `verify_startup_integrity`). A corrupt replacement must not
            // be handed to callers as a healthy library.
            db.verify_startup_integrity(&path)?;
            return Ok(db);
        }

        ensure_schema_version(&mut db.connection)?;
        // Startup integrity check (once per process). Do not delete or
        // replace the database on failure: the error is returned to the
        // caller, which reports it and can offer a restore from a backup.
        db.verify_startup_integrity(&path)?;
        Ok(db)
    }

    /// Shared per-connection tuning: WAL, busy timeout, write/read parameters
    /// and foreign-key enforcement. Every connection the app opens goes through
    /// here so normalized FKs and FTS-external-content tables behave uniformly.
    fn configure_connection(conn: Connection) -> Connection {
        // Enable WAL mode for better concurrency and set a busy timeout
        let _ = conn.execute("PRAGMA journal_mode=WAL;", ());
        let _ = conn.busy_timeout(std::time::Duration::from_secs(5));
        // Write/read tuning: with WAL, NORMAL only fsyncs on checkpoint. The page
        // cache helps repeated queries; mmap is capped at 64 MiB per connection —
        // the app opens many short-lived connections and each mapping counts
        // toward RSS once touched, which showed up as multi-GB bloat on large
        // libraries.
        let _ = conn.execute("PRAGMA synchronous=NORMAL;", ());
        let _ = conn.execute("PRAGMA cache_size=-32768;", ());
        let _ = conn.execute("PRAGMA mmap_size=67108864;", ());
        // Cap the residual WAL size (64 MiB) so a long session on a nearly-full
        // disk can never grow a multi-GB WAL before the exit checkpoint runs.
        let _ = conn.execute("PRAGMA journal_size_limit=67108864;", ());
        let _ = conn.pragma_update(None, "foreign_keys", "ON").ok();
        conn
    }

    /// Run `PRAGMA integrity_check` and return true if the database is healthy.
    pub fn check_integrity(&self) -> crate::Result<bool> {
        let result: String = self
            .connection
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if result == "ok" {
            Ok(true)
        } else {
            tracing::error!(result = %result, "Database integrity check failed");
            Ok(false)
        }
    }

    /// Verify the library with `PRAGMA integrity_check`, returning an error
    /// instead of a boolean so callers can surface it. A failed check means
    /// the library file is corrupt: do not keep using it — restore a backup
    /// with [`Self::restore_from_backup`] instead of continuing with this
    /// file. The error message says so.
    pub fn verify_integrity(&self, db_path: &str) -> crate::Result<()> {
        match self.check_integrity() {
            Ok(true) => Ok(()),
            Ok(false) => Err(crate::SieguError::config(format!(
                "database integrity check failed for {db_path}: the library file is corrupt; \
                 restore a backup from the backups/ folder with Database::restore_from_backup \
                 instead of continuing with this file"
            ))),
            Err(e) => Err(e),
        }
    }

    /// The once-per-process startup integrity check used by [`Self::open`].
    /// The first opener in the process runs the check; later openers skip
    /// it (a full check scans the whole library, and `open` is called on
    /// every RPC command). The flag is only set after a passing check, so a
    /// failed check is retried by the next opener instead of being skipped.
    /// Two threads can both run it once at startup; the check is read-only,
    /// so that is harmless. Callers that need a fresh check can call
    /// [`Self::verify_integrity`] directly.
    fn verify_startup_integrity(&self, db_path: &str) -> crate::Result<()> {
        if STARTUP_INTEGRITY_CHECK_DONE.load(Ordering::SeqCst) {
            return Ok(());
        }
        // Mark done either way: retrying a failing full check on every open
        // only makes each command slower.
        STARTUP_INTEGRITY_CHECK_DONE.store(true, Ordering::SeqCst);
        if let Err(error) = self.verify_integrity(db_path) {
            // Log loudly but keep the library open. Failing every open here
            // bricked the whole app (onboarding again, no folders, scan
            // no-op) with no way for the user to see or fix it; a library
            // that opens with a logged warning can still be read, backed
            // up, and repaired. `verify_integrity` stays strict for the
            // restore path.
            tracing::error!(
                "startup integrity check failed for {db_path}: {error}.                  Continuing with the existing library file; it was not deleted."
            );
        }
        Ok(())
    }

    /// True when the file already holds a schema (any non-sqlite table).
    /// A fresh database has none, so there is nothing worth backing up
    /// before its first migration. An unreadable file also returns false;
    /// the migration will fail on it anyway, and the file itself is left
    /// in place (it is never deleted by `open`).
    fn has_user_tables(&self) -> bool {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
                [],
                |row| row.get::<_, i64>(0),
            )
            .unwrap_or(0)
            > 0
    }

    /// How many timestamped backups are kept in `<config>/backups/`.
    pub const MAX_BACKUPS: usize = 3;

    /// Create a timestamped copy of the live database file in
    /// `<config_path>/backups/` (e.g. `siegu-<unix-millis>-<n>-pre-migration.db`),
    /// keeping only the newest [`Self::MAX_BACKUPS`]. The WAL is checkpointed
    /// into the main file first, so the copy is self-contained and the
    /// `-wal`/`-shm` sidecars do not need to be copied.
    ///
    /// Best-effort by design: returns `None` (and logs a warning) instead of
    /// failing the open when the copy cannot be made — a missing backup must
    /// be visible in the log, but it is not a reason to refuse to open the
    /// library. A zero-length or missing file is also a `None`, not an error.
    pub fn create_backup(&self, config_path: &str, reason: &str) -> Option<PathBuf> {
        let db_path = format!("{config_path}/siegu.db");
        // Merge the WAL into the main file so the copy taken below is a
        // complete, consistent snapshot on its own.
        let _ = self
            .connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                row.get::<_, i32>(0)
            });
        Self::copy_backup_file(config_path, &db_path, reason)
    }

    /// Copy `db_path` into `<config_path>/backups/` and prune old backups.
    /// Kept separate from [`Self::create_backup`] so the copy/prune logic
    /// can be reused without a live connection.
    fn copy_backup_file(config_path: &str, db_path: &str, reason: &str) -> Option<PathBuf> {
        let source = Path::new(db_path);
        let Ok(metadata) = fs::metadata(source) else {
            return None;
        };
        if metadata.len() == 0 {
            return None;
        }
        let backups_dir = Path::new(config_path).join("backups");
        if let Err(e) = fs::create_dir_all(&backups_dir) {
            tracing::warn!(
                "could not create database backup directory {}: {e}",
                backups_dir.display()
            );
            return None;
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let n = BACKUP_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dest = backups_dir.join(format!("siegu-{stamp}-{n}-{reason}.db"));
        match fs::copy(source, &dest) {
            Ok(_) => {
                Self::prune_backups(&backups_dir);
                tracing::info!("backed up database to {}", dest.display());
                Some(dest)
            }
            Err(e) => {
                tracing::warn!(
                    "could not back up database {} to {}: {e}",
                    source.display(),
                    dest.display()
                );
                None
            }
        }
    }

    /// Delete all but the newest [`Self::MAX_BACKUPS`] `siegu-*.db` files in
    /// `backups_dir`. Best-effort: failures are ignored, so a stale backup
    /// is never a reason to fail an open.
    fn prune_backups(backups_dir: &Path) {
        let Ok(entries) = fs::read_dir(backups_dir) else {
            return;
        };
        let mut backups: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .map(|name| {
                        let name = name.to_string_lossy();
                        name.starts_with("siegu-") && name.ends_with(".db")
                    })
                    .unwrap_or(false)
            })
            .collect();
        // Filenames start with a millisecond timestamp, so lexical order is
        // chronological order.
        backups.sort();
        while backups.len() > Self::MAX_BACKUPS {
            if let Some(oldest) = backups.first() {
                let _ = fs::remove_file(oldest);
            }
            backups.remove(0);
        }
    }

    /// Restore the library from a backup file previously created by
    /// [`Self::create_backup`] (or by a pre-migration backup in
    /// `<config>/backups/`).
    ///
    /// The backup is verified with `PRAGMA integrity_check` before anything
    /// is overwritten, and the live `-wal`/`-shm` sidecars are removed so a
    /// stale WAL cannot resurrect the corrupt file. Returns the path of the
    /// restored `siegu.db`.
    ///
    /// Call this while the app is stopped, or at least while no `Database`
    /// handle to the same library is open, then open the library normally
    /// with [`Self::open`]. There is no CLI wrapper yet — restoring is done
    /// by pointing this at a file in `<config>/backups/` (see
    /// `docs/database.md`).
    pub fn restore_from_backup(config_path: &str, backup_path: &Path) -> crate::Result<PathBuf> {
        if !backup_path.exists() {
            return Err(crate::SieguError::config(format!(
                "database backup does not exist: {}",
                backup_path.display()
            )));
        }
        {
            // Verify the backup itself first, on a throwaway connection that
            // does not touch the live library (and does not enable WAL on
            // the backup file).
            let conn = Connection::open(backup_path)?;
            let result: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
            if result != "ok" {
                return Err(crate::SieguError::config(format!(
                    "database backup {} failed its integrity check: {result}",
                    backup_path.display()
                )));
            }
        }
        let db_path = Path::new(config_path).join("siegu.db");
        for suffix in ["-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{suffix}", db_path.display()));
        }
        fs::copy(backup_path, &db_path)?;
        tracing::info!("restored database from backup {}", backup_path.display());
        Ok(db_path)
    }

    /// Read all config key-value pairs from the config table.
    pub fn get_state(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        if let Ok(mut stmt) = self.connection.prepare("SELECT key, value FROM config") {
            if let Ok(rows) = stmt.query_map([], |row| {
                let key = Self::sql_value_to_string(row.get::<_, rusqlite::types::Value>(0)?);
                let value = Self::sql_value_to_string(row.get::<_, rusqlite::types::Value>(1)?);
                Ok((key, value))
            }) {
                for row in rows.flatten() {
                    map.insert(row.0, row.1);
                }
            }
        }
        map
    }

    /// Convert any SQLite storage class to its string representation.
    fn sql_value_to_string(value: rusqlite::types::Value) -> String {
        match value {
            rusqlite::types::Value::Null => String::new(),
            rusqlite::types::Value::Integer(i) => i.to_string(),
            rusqlite::types::Value::Real(f) => f.to_string(),
            rusqlite::types::Value::Text(s) => s,
            rusqlite::types::Value::Blob(b) => String::from_utf8_lossy(&b).into_owned(),
        }
    }

    /// Write config key-value pairs, replacing any existing keys.
    pub fn set_state(&self, state: HashMap<String, String>) {
        for (key, value) in state {
            let _ = self
                .connection
                .execute("DELETE FROM config WHERE key = ?1", [&key]);
            let _ = self.connection.execute(
                "INSERT INTO config (key, value) VALUES(?1, ?2)",
                (&key, &value),
            );
        }
    }

    /// Get the timestamp of the last directory scan.
    pub fn get_last_scan_time(&self) -> Option<String> {
        self.get_state().get("last_scan_time").cloned()
    }

    /// Set the timestamp of the last directory scan.
    pub fn set_last_scan_time(&self, timestamp: String) {
        let _ = self.connection.execute(
            "INSERT OR REPLACE INTO config (key, value) VALUES('last_scan_time', ?1)",
            [&timestamp],
        );
    }

    /// Write a single config key-value pair, replacing any existing value.
    pub fn set_state_value(&self, key: &str, value: &str) {
        let _ = self.set_state_value_checked(key, value);
    }

    /// Fallible [`Self::set_state_value`].
    pub fn set_state_value_checked(&self, key: &str, value: &str) -> rusqlite::Result<()> {
        self.connection.execute(
            "INSERT OR REPLACE INTO config (key, value) VALUES(?1, ?2)",
            (key, value),
        )?;
        Ok(())
    }

    /// Save a sync session for auto-reconnect on next startup.
    /// The passphrase is encrypted with AES-256-GCM using a device-derived key.
    pub fn save_session(&self, session: &SavedSession) {
        let encrypted = session.encrypt();
        let mut state = self.get_state();
        state.insert("session_room_id".to_string(), session.room_id.clone());
        state.insert(
            "session_signaling_url".to_string(),
            session.signaling_url.clone(),
        );
        state.insert("session_port".to_string(), session.port.to_string());
        state.insert(
            "session_is_initiator".to_string(),
            session.is_initiator.to_string(),
        );
        state.insert("session_encrypted_passphrase".to_string(), encrypted);
        self.set_state(state);
    }

    /// Load the saved session, if any. Returns None if no session exists or decryption fails.
    pub fn load_session(&self) -> Option<SavedSession> {
        let state = self.get_state();
        let room_id = state.get("session_room_id")?.clone();
        let signaling_url = state.get("session_signaling_url")?.clone();
        let port = state
            .get("session_port")
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(0);
        let is_initiator = state
            .get("session_is_initiator")
            .and_then(|v| v.parse::<bool>().ok())
            .unwrap_or(false);
        let encrypted = state.get("session_encrypted_passphrase")?.clone();
        let passphrase = SavedSession::decrypt(&encrypted).ok()?;
        Some(SavedSession {
            room_id,
            signaling_url,
            port,
            is_initiator,
            passphrase,
        })
    }

    /// Clear any saved session. `set_state` merges keys, so removal has to be
    /// explicit or a stale session would keep auto-reconnecting after sign-out.
    pub fn clear_session(&self) {
        for key in [
            "session_room_id",
            "session_signaling_url",
            "session_port",
            "session_is_initiator",
            "session_encrypted_passphrase",
        ] {
            let _ = self
                .connection
                .execute("DELETE FROM config WHERE key = ?1", [key]);
        }
    }

    /// Rebuild every FTS5 search index from its source table (issue #53).
    /// Use it after a bulk import, a restore, or whenever the indexes are
    /// suspected of drifting out of sync. Day-to-day sync is handled by the
    /// per-table triggers, so this is a maintenance operation, not part of
    /// opening the database.
    pub fn rebuild_fts_indexes(&self) -> crate::Result<()> {
        rebuild_fts_indexes(&self.connection)
            .map_err(|e| crate::SieguError::config(format!("failed to rebuild FTS indexes: {e}")))
    }

    /// Search for object tags, location names, people, and month suggestions matching the query.
    pub fn list_objects(&self, query: &str) -> Vec<SearchSuggestion> {
        let mut objects = Vec::new();
        // Suggestions come from the FTS5 name indexes first (prefix terms),
        // so typing no longer LIKE-scans the dictionary tables. If MATCH
        // finds nothing — e.g. an infix like "nset" for "sunset" — fall back
        // to the old LIKE query so those suggestions still appear.
        let mut fetch = |sql: &str, param: String, objects: &mut Vec<SearchSuggestion>| {
            if let Ok(mut stmt) = self.connection.prepare(sql) {
                if let Ok(iter) = stmt.query_map([param], |row| {
                    Ok(SearchSuggestion {
                        title: row.get(0)?,
                        suggestion_type: row.get(1)?,
                    })
                }) {
                    for item in iter.flatten() {
                        objects.push(item);
                    }
                }
            }
        };
        if let Some(terms) = fts_match_terms(query) {
            fetch(
                "SELECT name, 'tag' FROM fts_tag WHERE fts_tag MATCH ?1 \
                 UNION SELECT name, 'location' FROM fts_place WHERE fts_place MATCH ?1 \
                 UNION SELECT name, 'person' FROM fts_person WHERE fts_person MATCH ?1 \
                 LIMIT 20",
                terms,
                &mut objects,
            );
        }
        if objects.is_empty() {
            fetch(
                "SELECT name, 'tag' FROM tag WHERE name LIKE ?1 \
                 UNION SELECT name, 'location' FROM place WHERE name LIKE ?1 \
                 UNION SELECT name, 'person' FROM people WHERE name IS NOT NULL AND name LIKE ?1 \
                 LIMIT 20",
                format!("%{query}%"),
                &mut objects,
            );
        }

        let q = query.trim();
        if q.len() >= 2 {
            let q_lower = q.to_lowercase();
            for &(num, full, abbr) in MONTH_NAMES {
                if full.starts_with(&q_lower) || abbr.starts_with(&q_lower) {
                    objects.push(SearchSuggestion {
                        title: full.to_string(),
                        suggestion_type: "date".to_string(),
                    });
                }

                if q_lower.contains(full) || q_lower.contains(abbr) {
                    let ym_sql = "SELECT DISTINCT substr(created, 1, 7) FROM photo WHERE created LIKE ?1 ORDER BY 1 DESC LIMIT 5";
                    if let Ok(mut stmt) = self.connection.prepare(ym_sql) {
                        let pat = format!("%-{:02}-%", num);
                        if let Ok(iter) = stmt.query_map([&pat], |row| row.get::<_, String>(0)) {
                            for ym in iter.flatten() {
                                if let Some((year, _)) = ym.split_once('-') {
                                    objects.push(SearchSuggestion {
                                        title: format!("{} {}", full, year),
                                        suggestion_type: "date".to_string(),
                                    });
                                }
                            }
                        }
                    }
                    break;
                }
            }
        }

        objects
    }

    fn enrich_objects(&self, photos: &mut [Photo]) {
        if photos.is_empty() {
            return;
        }
        let index: std::collections::HashMap<String, usize> = photos
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();
        let placeholders: Vec<String> = photos
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();
        let sql = format!(
            "SELECT pt.photo_id, t.name, pt.probability FROM photo_tag pt \
             JOIN tag t ON t.id = pt.tag_id WHERE pt.photo_id IN ({})",
            placeholders.join(",")
        );
        let params: Vec<&dyn rusqlite::types::ToSql> = photos
            .iter()
            .map(|p| &p.id as &dyn rusqlite::types::ToSql)
            .collect();
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map(params.as_slice(), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, f64>(2)?,
                ))
            }) {
                for row in iter.flatten() {
                    if let Some(&i) = index.get(&row.0) {
                        photos[i].objects.insert(row.1, row.2);
                    }
                }
            }
        }
    }

    /// Rebuild the legacy `properties` map on each photo from the normalized
    /// schema (generic metadata keyed via `photo_meta`, plus the typed columns
    /// folded back as `location_name` / `Make` / `Model` / `nsfw` / `favorite` /
    /// `transcript`). Keeps the JSON wire contract byte-for-byte compatible.
    fn enrich_properties(&self, photos: &mut [Photo]) {
        if photos.is_empty() {
            return;
        }
        let index: std::collections::HashMap<String, usize> = photos
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();
        let placeholders: Vec<String> = photos
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();

        let build_params = |photos: &[Photo]| -> Vec<Box<dyn rusqlite::ToSql>> {
            photos
                .iter()
                .map(|p| Box::new(p.id.clone()) as Box<dyn rusqlite::ToSql>)
                .collect()
        };

        // 1) Generic metadata (arbitrary EXIF keys and uncategorized values).
        let meta_sql = format!(
            "SELECT pm.photo_id, mk.name, mv.text FROM photo_meta pm \
             JOIN meta_key mk ON mk.id = pm.meta_key_id \
             JOIN meta_value mv ON mv.id = pm.meta_value_id \
             WHERE pm.photo_id IN ({})",
            placeholders.join(",")
        );
        {
            let mut rows: Vec<(String, String, String)> = Vec::new();
            if let Ok(mut stmt) = self.connection.prepare(&meta_sql) {
                let owned: Vec<Box<dyn rusqlite::ToSql>> = build_params(photos);
                let param_refs: Vec<&dyn rusqlite::ToSql> =
                    owned.iter().map(|p| p.as_ref()).collect();
                if let Ok(iter) = stmt.query_map(param_refs.as_slice(), |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                    ))
                }) {
                    rows.extend(iter.flatten());
                }
            }
            for (photo_id, key, value) in rows {
                if let Some(&i) = index.get(&photo_id) {
                    photos[i].properties.insert(key, value);
                }
            }
        }

        // 2) Typed columns, folded back into the legacy map.
        let typed_sql = format!(
            "SELECT p.id, COALESCE(pl.name, ''), COALESCE(mk.name, ''), \
             COALESCE(mdl.name, ''), COALESCE(CAST(p.nsfw_score AS TEXT), '') \
             FROM photo p \
             LEFT JOIN place pl ON pl.id = p.place_id \
             LEFT JOIN camera_make mk ON mk.id = p.make_id \
             LEFT JOIN camera_model mdl ON mdl.id = p.model_id \
             WHERE p.id IN ({})",
            placeholders.join(",")
        );
        {
            let mut rows: Vec<(String, String, String, String, String)> = Vec::new();
            if let Ok(mut stmt) = self.connection.prepare(&typed_sql) {
                let owned: Vec<Box<dyn rusqlite::ToSql>> = build_params(photos);
                let param_refs: Vec<&dyn rusqlite::ToSql> =
                    owned.iter().map(|p| p.as_ref()).collect();
                if let Ok(iter) = stmt.query_map(param_refs.as_slice(), |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                }) {
                    rows.extend(iter.flatten());
                }
            }
            for (id, place, make, model, nsfw) in rows {
                let Some(&i) = index.get(&id) else {
                    continue;
                };
                if !place.is_empty() {
                    photos[i]
                        .properties
                        .insert("location_name".to_string(), place);
                }
                if !make.is_empty() {
                    photos[i].properties.insert("Make".to_string(), make);
                }
                if !model.is_empty() {
                    photos[i].properties.insert("Model".to_string(), model);
                }
                if !nsfw.is_empty() {
                    photos[i].properties.insert("nsfw".to_string(), nsfw);
                }
                if photos[i].favorite {
                    photos[i]
                        .properties
                        .insert("favorite".to_string(), "true".to_string());
                }
            }
        }

        // 3) Whisper transcripts.
        let tr_sql = format!(
            "SELECT photo_id, text FROM transcript WHERE photo_id IN ({})",
            placeholders.join(",")
        );
        {
            let mut rows: Vec<(String, String)> = Vec::new();
            if let Ok(mut stmt) = self.connection.prepare(&tr_sql) {
                let owned: Vec<Box<dyn rusqlite::ToSql>> = build_params(photos);
                let param_refs: Vec<&dyn rusqlite::ToSql> =
                    owned.iter().map(|p| p.as_ref()).collect();
                if let Ok(iter) = stmt.query_map(param_refs.as_slice(), |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                }) {
                    rows.extend(iter.flatten());
                }
            }
            for (photo_id, text) in rows {
                if let Some(&i) = index.get(&photo_id) {
                    photos[i].properties.insert("transcript".to_string(), text);
                }
            }
        }
    }

    /// List photos with search, pagination, and optional favorite/video filters.
    pub fn list_photos(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
        favorites_only: bool,
        videos_only: bool,
    ) -> Vec<Photo> {
        self.list_photos_filtered(
            query,
            offset,
            limit,
            favorites_only,
            videos_only,
            &PhotoFilter::default(),
            true,
        )
    }

    /// Build the "WHERE 1=1 ..." clause and bound parameters for a filtered
    /// photo query. Params begin with ?1 = offset, ?2 = limit so the same
    /// parameter vector works for both paged listings and COUNT(*) queries
    /// (callers pass offset 0 / limit -1 for an unbounded count).
    #[allow(clippy::too_many_arguments)]
    fn photo_where_clause(
        &self,
        query: &str,
        favorites_only: bool,
        videos_only: bool,
        filter: &PhotoFilter,
        offset: usize,
        limit: i64,
    ) -> (String, Vec<Box<dyn rusqlite::ToSql>>) {
        let fav_filter = if favorites_only {
            "AND p.favorite = 1"
        } else {
            ""
        };
        let video_filter = if videos_only {
            "AND p.is_video = 1"
        } else {
            ""
        };

        let is_uuid = query.len() == 36 && query.chars().all(|c| c.is_alphanumeric() || c == '-');

        let month_like = month_name_to_like(query);
        let month_param = month_like.as_ref().map(|p| p.to_string());

        // FTS5 MATCH expression for the query. Built for month queries too:
        // the month branch now answers its text part from the indexes as
        // well, instead of LIKE-scanning every source table.
        let fts_terms: Option<String> = if !is_uuid && !query.trim().is_empty() {
            fts_match_terms(query)
        } else {
            None
        };
        // A date-looking query ("2024", "2024-05") also matches `created`
        // by prefix, which can use idx_photo_created.
        let created_prefix: Option<String> = if !is_uuid && month_param.is_none() {
            created_prefix_pattern(query)
        } else {
            None
        };

        let q_filter: String = if !query.is_empty() {
            if is_uuid {
                "AND (p.id = ?3 OR EXISTS(SELECT 1 FROM faces WHERE photo_id=p.id AND person_id = ?3))".to_string()
            } else if month_param.is_some() {
                // Month queries: text part from FTS, date part from the
                // month pattern on `created`. The old branch LIKE-scanned
                // caption, tags, OCR, people, places and transcript too.
                match &fts_terms {
                    Some(_) => format!("AND ({} OR p.created LIKE ?4)", fts_photo_match_sql("?3")),
                    // A month name always contains alphanumeric tokens, so
                    // this arm is unreachable in practice; keep the date
                    // match working on its own if it ever fires.
                    None => "AND (p.created LIKE ?3)".to_string(),
                }
            } else if fts_terms.is_some() {
                // The text branch is now pure FTS5 MATCH plus an optional
                // date-prefix match on `created`. The old
                // `p.location/p.id/p.created LIKE '%term%'` forced a full
                // scan of the photo table (plus a correlated EXISTS scan
                // per row for the month branch) on every search, even
                // though the indexes could answer it. File paths are
                // covered by fts_location; a full UUID is handled by the
                // uuid branch above, and substring UUID matching was never
                // a user-facing feature. One deliberate trade-off: FTS
                // prefix terms match word starts ("sunse" finds "sunset")
                // but not infixes ("nset" no longer finds "sunset").
                match &created_prefix {
                    Some(_) => format!("AND ({} OR p.created LIKE ?4)", fts_photo_match_sql("?3")),
                    None => format!("AND ({})", fts_photo_match_sql("?3")),
                }
            } else if created_prefix.is_some() {
                "AND (p.created LIKE ?3)".to_string()
            } else {
                // No searchable tokens and not a date: nothing can match.
                "AND (1 = 0)".to_string()
            }
        } else {
            String::new()
        };

        // Build facet filters using the next available parameter slots.
        let mut facet_filters = String::new();
        let mut extra_params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        let mut slot = 2usize; // ?1 offset, ?2 limit
        if !query.is_empty() {
            if is_uuid {
                slot += 1; // ?3 exact id
            } else if month_param.is_some() {
                // ?3 MATCH terms (or the month pattern when there are no
                // terms), ?4 month pattern when terms were bound.
                slot += 1;
                if fts_terms.is_some() {
                    slot += 1;
                }
            } else if fts_terms.is_some() {
                slot += 1; // ?3 MATCH terms
                if created_prefix.is_some() {
                    slot += 1; // ?4 created prefix
                }
            } else if created_prefix.is_some() {
                slot += 1; // ?3 created prefix
            }
            // No terms and no date prefix: the filter is `1 = 0` and binds
            // no query parameter.
        }
        if !filter.person_ids.is_empty() {
            let n = filter.person_ids.len();
            let placeholders: Vec<String> = (1..=n).map(|i| format!("?{}", slot + i)).collect();
            let joined = placeholders.join(",");
            if filter.person_alone {
                facet_filters.push_str(&format!(
                    " AND p.id IN (SELECT f.photo_id FROM faces f WHERE f.person_id IN ({joined}) \
                     GROUP BY f.photo_id HAVING COUNT(DISTINCT f.person_id) = {n}) \
                     AND (SELECT COUNT(*) FROM faces f WHERE f.photo_id = p.id) = {n}"
                ));
            } else if filter.person_match == PersonMatch::Or {
                facet_filters.push_str(&format!(
                    " AND EXISTS(SELECT 1 FROM faces f WHERE f.photo_id = p.id AND f.person_id IN ({joined}))"
                ));
            } else {
                facet_filters.push_str(&format!(
                    " AND p.id IN (SELECT f.photo_id FROM faces f WHERE f.person_id IN ({joined}) \
                     GROUP BY f.photo_id HAVING COUNT(DISTINCT f.person_id) = {n})"
                ));
            }
            for id in &filter.person_ids {
                extra_params.push(Box::new(id.clone()));
            }
            slot += n;
        }
        if !filter.person_exclude_ids.is_empty() {
            let n = filter.person_exclude_ids.len();
            let placeholders: Vec<String> = (1..=n).map(|i| format!("?{}", slot + i)).collect();
            let joined = placeholders.join(",");
            facet_filters.push_str(&format!(
                " AND NOT EXISTS(SELECT 1 FROM faces f WHERE f.photo_id = p.id AND f.person_id IN ({joined}))"
            ));
            for id in &filter.person_exclude_ids {
                extra_params.push(Box::new(id.clone()));
            }
            slot += n;
        }
        if let Some(ref location) = filter.location {
            slot += 1;
            facet_filters.push_str(&format!(
                " AND p.place_id IN (SELECT id FROM place WHERE name = ?{slot})"
            ));
            extra_params.push(Box::new(location.clone()));
        }
        if let Some(ref tag) = filter.tag {
            slot += 1;
            facet_filters.push_str(&format!(
                " AND p.id IN (SELECT pt.photo_id FROM photo_tag pt JOIN tag t ON t.id = pt.tag_id WHERE t.name = ?{slot})"
            ));
            extra_params.push(Box::new(tag.clone()));
        }
        if let Some(ref date_from) = filter.date_from {
            slot += 1;
            facet_filters.push_str(&format!(" AND p.created >= ?{slot}"));
            extra_params.push(Box::new(date_from.clone()));
        }
        if let Some(ref date_to) = filter.date_to {
            slot += 1;
            facet_filters.push_str(&format!(" AND p.created <= ?{slot}"));
            extra_params.push(Box::new(date_to.clone()));
        }
        if filter.favorite {
            facet_filters.push_str(" AND p.favorite = 1");
        }
        if filter.has_faces {
            facet_filters.push_str(" AND EXISTS(SELECT 1 FROM faces WHERE photo_id=p.id)");
        }
        if let Some(ref aesthetics_min) = filter.aesthetics_min {
            slot += 1;
            facet_filters.push_str(&format!(" AND p.aesthetics_score >= ?{slot}"));
            extra_params.push(Box::new(*aesthetics_min));
        }
        if let Some(ref camera) = filter.camera {
            slot += 1;
            facet_filters.push_str(&format!(
                " AND (p.make_id IN (SELECT id FROM camera_make WHERE name LIKE ?{slot}) \
                 OR p.model_id IN (SELECT id FROM camera_model WHERE name LIKE ?{slot}))"
            ));
            extra_params.push(Box::new(format!("%{camera}%")));
        }
        if filter.papers {
            facet_filters.push_str(&format!(
                " AND p.id IN (SELECT pt.photo_id FROM photo_tag pt JOIN tag t ON t.id = pt.tag_id WHERE t.name IN ({paper_in}))",
                paper_in = paper_class_in_clause()
            ));
        }
        if filter.nsfw_only {
            facet_filters.push_str(" AND p.nsfw_score IS NOT NULL AND p.nsfw_score >= 0.8");
        }
        if let Some(ref album_id) = filter.album_id {
            slot += 1;
            facet_filters.push_str(&format!(
                " AND EXISTS(SELECT 1 FROM album_item WHERE album_id=?{slot} AND photo_id=p.id)"
            ));
            extra_params.push(Box::new(album_id.clone()));
        }
        if filter.stored_only {
            facet_filters.push_str(" AND COALESCE(p.view_only, 0) = 0");
        }
        if filter.not_stored_only {
            facet_filters.push_str(" AND COALESCE(p.view_only, 0) = 1");
        }

        let where_clause =
            format!("WHERE 1=1 AND p.deleted_at IS NULL {fav_filter} {video_filter} {q_filter} {facet_filters}");
        // Bound in exactly the order the placeholders in `q_filter` expect:
        // ?3 is the MATCH expression (or the created/month pattern when the
        // MATCH expression does not exist), ?4 the month pattern or created
        // prefix. Facet parameters follow from `slot`.
        let mut params: Vec<Box<dyn rusqlite::ToSql>> =
            vec![Box::new(offset as i64), Box::new(limit)];
        if !query.is_empty() {
            if is_uuid {
                params.push(Box::new(query.to_string()));
            } else if let Some(ref mp) = month_param {
                if let Some(ref terms) = fts_terms {
                    params.push(Box::new(terms.clone()));
                }
                params.push(Box::new(mp.clone()));
            } else if let Some(ref terms) = fts_terms {
                params.push(Box::new(terms.clone()));
                if let Some(ref prefix) = created_prefix {
                    params.push(Box::new(prefix.clone()));
                }
            } else if let Some(ref prefix) = created_prefix {
                params.push(Box::new(prefix.clone()));
            }
        }
        params.extend(extra_params);
        (where_clause, params)
    }

    /// Count photos matching a search + facet filter without loading any rows.
    /// Used for smart-album membership and section totals.
    pub fn count_photos_filtered(
        &self,
        query: &str,
        favorites_only: bool,
        videos_only: bool,
        filter: &PhotoFilter,
    ) -> i64 {
        let (where_clause, params) =
            self.photo_where_clause(query, favorites_only, videos_only, filter, 0, -1);
        // Keep ?1/?2 bound (offset 0, limit -1 = unbounded in SQLite) so the
        // same parameter vector and placeholder numbering as paged lists works.
        let sql =
            format!("SELECT COUNT(*) FROM (SELECT p.id FROM photo p {where_clause} LIMIT ?1, ?2)");
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        self.connection
            .prepare(&sql)
            .ok()
            .and_then(|mut stmt| stmt.query_row(param_refs.as_slice(), |row| row.get(0)).ok())
            .unwrap_or(0)
    }

    /// Count matching photos per day without loading any photo rows. Used by
    /// date-grouped library grids to place month/day headers before paging in
    /// thumbnails.
    pub fn list_photo_date_groups(
        &self,
        query: &str,
        favorites_only: bool,
        videos_only: bool,
        filter: &PhotoFilter,
    ) -> Vec<PhotoDateGroup> {
        let (where_clause, params) =
            self.photo_where_clause(query, favorites_only, videos_only, filter, 0, -1);
        let sql = format!(
            "SELECT CASE WHEN length(p.created) >= 10 \
                          AND substr(p.created, 5, 1) = '-' \
                          AND substr(p.created, 8, 1) = '-' \
                     THEN substr(p.created, 1, 10) ELSE '' END AS day, \
                    COUNT(*) \
             FROM photo p {where_clause} \
             GROUP BY day ORDER BY day DESC LIMIT ?1, ?2"
        );
        let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
        self.connection
            .prepare(&sql)
            .ok()
            .and_then(|mut stmt| {
                stmt.query_map(param_refs.as_slice(), |row| {
                    Ok(PhotoDateGroup {
                        key: row.get(0).unwrap_or_default(),
                        count: row.get::<_, i64>(1).unwrap_or(0).max(0) as usize,
                    })
                })
                .ok()
                .map(|rows| rows.flatten().collect())
            })
            .unwrap_or_default()
    }

    /// List photos with search, pagination, favorite/video filters, and facet
    /// filters (person, location, tag, date range) combined with AND.
    #[allow(clippy::too_many_arguments)]
    pub fn list_photos_filtered(
        &self,
        query: &str,
        offset: usize,
        limit: usize,
        favorites_only: bool,
        videos_only: bool,
        filter: &PhotoFilter,
        include_encoded: bool,
    ) -> Vec<Photo> {
        let mut photos = Vec::new();
        let (where_clause, params) = self.photo_where_clause(
            query,
            favorites_only,
            videos_only,
            filter,
            offset,
            limit as i64,
        );

        // `relevance` ranks by number of matching FTS5 sources. It is only valid when the
        // query has FTS terms (so ?3 is the MATCH expression bound by the
        // WHERE clause) and is not a UUID lookup; otherwise it falls back
        // to newest-first.
        let is_uuid_query =
            query.len() == 36 && query.chars().all(|c| c.is_alphanumeric() || c == '-');
        let order_by = if let Some(order) = filter.order_by.as_deref() {
            match order {
                "oldest" => "ORDER BY p.created ASC".to_string(),
                "best" => "ORDER BY p.aesthetics_score DESC NULLS LAST, p.created DESC".to_string(),
                "random" => "ORDER BY RANDOM()".to_string(),
                "relevance" if !is_uuid_query && fts_match_terms(query).is_some() => {
                    relevance_order_sql().to_string()
                }
                _ => "ORDER BY p.created DESC".to_string(),
            }
        } else if filter.random {
            "ORDER BY RANDOM()".to_string()
        } else {
            "ORDER BY p.created DESC".to_string()
        };

        let encoded_col = if include_encoded {
            "p.encoded"
        } else {
            "NULL AS encoded"
        };
        let sql = format!("SELECT p.id, p.location, {encoded_col}, p.latitude, p.longitude, p.created, p.favorite, p.indexed, p.caption, p.aesthetics_score,
            s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, s.whisper, s.sam, s.superres, p.sync_needed, p.received, COALESCE(p.view_only, 0), COALESCE(p.last_opened, 0)
            FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id {where_clause} {order_by} LIMIT ?1, ?2");
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            let param_refs: Vec<&dyn rusqlite::ToSql> = params.iter().map(|p| p.as_ref()).collect();
            if let Ok(iter) = stmt.query_map(param_refs.as_slice(), |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row
                        .get::<_, Option<String>>(2)
                        .ok()
                        .flatten()
                        .unwrap_or_default(),
                    created: row.get(5).unwrap_or_default(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    latitude: row.get(3).unwrap_or(0.0),
                    longitude: row.get(4).unwrap_or(0.0),
                    favorite: row.get(6).unwrap_or(false),
                    indexed: row.get(7).unwrap_or(0),
                    caption: row.get(8).ok(),
                    aesthetics_score: row.get(9).ok(),
                    ai_status: AiStatus {
                        clip: row.get(10).unwrap_or(0),
                        face: row.get(11).unwrap_or(0),
                        ocr: row.get(12).unwrap_or(0),
                        nsfw: row.get(13).unwrap_or(0),
                        aesthetics: row.get(14).unwrap_or(0),
                        yolo: row.get(15).unwrap_or(0),
                        blip: row.get(16).unwrap_or(0),
                        arcface: row.get(17).unwrap_or(0),
                        midas: row.get(18).unwrap_or(0),
                        whisper: row.get(19).unwrap_or(0),
                        sam: row.get(20).unwrap_or(0),
                        superres: row.get(21).unwrap_or(0),
                        ..Default::default()
                    },
                    sync_needed: row.get(22).unwrap_or(false),
                    received: row.get(23).unwrap_or(false),
                    view_only: row.get(24).unwrap_or(false),
                    #[allow(dead_code)]
                    last_opened: row.get(25).unwrap_or(0),
                })
            }) {
                for p in iter.flatten() {
                    photos.push(p);
                }
            }
        }
        self.enrich_objects(&mut photos);
        self.enrich_properties(&mut photos);
        photos
    }

    /// Named people with a representative face thumbnail, ordered by the number
    /// of distinct photos that contain them.
    pub fn get_search_people(&self, limit: i64) -> Vec<SearchPerson> {
        let mut people = Vec::new();
        let sql = "SELECT p.id, p.name, f.crop_path, f.encoded, \
            (SELECT COUNT(DISTINCT photo_id) FROM faces WHERE person_id = p.id) \
            FROM people p LEFT JOIN faces f ON p.id = f.person_id \
            WHERE p.name IS NOT NULL AND TRIM(p.name) != '' \
            GROUP BY p.id ORDER BY 5 DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok(SearchPerson {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    representative_crop: row.get(2).ok(),
                    encoded: row.get(3).ok(),
                    photo_count: row.get(4)?,
                })
            }) {
                for p in iter.flatten() {
                    people.push(p);
                }
            }
        }
        people
    }

    /// Distinct resolved location names with photo counts, most common first.
    pub fn get_location_counts(&self, limit: i64) -> Vec<(String, i64)> {
        let mut counts = Vec::new();
        let sql = "SELECT pl.name, COUNT(*) FROM photo p JOIN place pl ON pl.id = p.place_id \
            GROUP BY pl.name ORDER BY COUNT(*) DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            }) {
                for c in iter.flatten() {
                    counts.push(c);
                }
            }
        }
        counts
    }

    /// Detected object classes with photo counts, most common first.
    pub fn get_tag_counts(&self, limit: i64) -> Vec<(String, i64)> {
        let mut counts = Vec::new();
        let sql = "SELECT t.name, COUNT(*) FROM photo_tag pt JOIN tag t ON t.id = pt.tag_id \
            GROUP BY t.name ORDER BY COUNT(*) DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            }) {
                for c in iter.flatten() {
                    counts.push(c);
                }
            }
        }
        counts
    }

    /// Year-month buckets ("2026-03") with photo counts, newest first.
    pub fn get_month_counts(&self, limit: i64) -> Vec<(String, i64)> {
        let mut counts = Vec::new();
        let sql = "SELECT substr(created, 1, 7) AS ym, COUNT(*) FROM photo \
            WHERE created IS NOT NULL AND created != '' GROUP BY ym ORDER BY ym DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            }) {
                for c in iter.flatten() {
                    counts.push(c);
                }
            }
        }
        counts
    }

    /// Library-wide counts used by the search dropdown footer.
    pub fn get_search_stats(&self) -> SearchStats {
        let query_count = |sql: &str| -> i64 {
            self.connection
                .query_row(sql, [], |r| r.get(0))
                .unwrap_or(0)
        };
        let video_like = video_sql_like();
        SearchStats {
            photos: query_count("SELECT COUNT(*) FROM photo"),
            videos: query_count(&format!("SELECT COUNT(*) FROM photo WHERE {video_like}")),
            favorites: query_count("SELECT COUNT(*) FROM photo WHERE favorite = 1"),
            ocr_photos: query_count("SELECT COUNT(DISTINCT photo_id) FROM ocr"),
            faces: query_count("SELECT COUNT(*) FROM faces"),
            named_people: query_count("SELECT COUNT(*) FROM people WHERE name IS NOT NULL"),
            face_photos: query_count("SELECT COUNT(DISTINCT photo_id) FROM faces"),
            nsfw_photos: query_count(
                "SELECT COUNT(*) FROM photo WHERE nsfw_score IS NOT NULL AND nsfw_score >= 0.8",
            ),
        }
    }

    /// Highest-rated photos by aesthetics score, for the "Best of your library" rail.
    /// Best-scored photo of each day, most recent day first, for the Best Shots rail.
    pub fn get_best_photos(&self, limit: i64) -> Vec<SearchPhotoTile> {
        let mut tiles = Vec::new();
        let sql = "SELECT p.id, p.location, p.encoded, p.created, p.aesthetics_score, p.favorite \
            FROM photo p \
            WHERE p.deleted_at IS NULL \
            ORDER BY p.aesthetics_score DESC NULLS LAST, p.created DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok(SearchPhotoTile {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2).unwrap_or_default(),
                    created: row.get(3).unwrap_or_default(),
                    aesthetics_score: row.get(4).ok(),
                    favorite: row.get(5).unwrap_or(false),
                })
            }) {
                for t in iter.flatten() {
                    tiles.push(t);
                }
            }
        }
        tiles
    }

    /// Favorited photos, newest first, for the Favorites rail.
    pub fn get_favorite_photos(&self, limit: i64) -> Vec<SearchPhotoTile> {
        let mut tiles = Vec::new();
        let sql = "SELECT p.id, p.location, p.encoded, p.created, p.aesthetics_score, 1 \
            FROM photo p WHERE p.deleted_at IS NULL AND p.favorite = 1 \
            ORDER BY p.created DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok(SearchPhotoTile {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2).unwrap_or_default(),
                    created: row.get(3).unwrap_or_default(),
                    aesthetics_score: row.get(4).ok(),
                    favorite: row.get(5).unwrap_or(false),
                })
            }) {
                for t in iter.flatten() {
                    tiles.push(t);
                }
            }
        }
        tiles
    }

    /// Videos worth watching, ranked by aesthetics score and transcript
    /// richness. A short, well-rated clip with a transcript outranks an
    /// equally rated silent one; unscored videos still qualify. Only videos
    /// with a stored thumbnail are returned so every rail card has a preview.
    /// View-only rows are skipped because their originals live on a peer.
    pub fn get_videos_worth_watching(&self, limit: i64) -> Vec<SearchPhotoTile> {
        let mut tiles = Vec::new();
        let sql = "SELECT p.id, p.location, p.encoded, p.created, p.aesthetics_score, p.favorite \
            FROM photo p LEFT JOIN transcript t ON t.photo_id = p.id \
            WHERE p.is_video = 1 AND p.deleted_at IS NULL AND p.view_only = 0 \
                AND p.encoded LIKE 'data:image%' \
            ORDER BY COALESCE(p.aesthetics_score, 0.0) \
                + 0.5 * CASE WHEN length(trim(COALESCE(t.text, ''))) = 0 THEN 0.0 \
                    ELSE MIN((length(trim(COALESCE(t.text, ''))) \
                        - length(replace(trim(COALESCE(t.text, '')), ' ', '')) + 1) / 50.0, 1.0) \
                    END DESC, \
                COALESCE(p.aesthetics_score, 0.0) DESC, \
                length(COALESCE(t.text, '')) DESC, \
                p.created DESC \
            LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok(SearchPhotoTile {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2).unwrap_or_default(),
                    created: row.get(3).unwrap_or_default(),
                    aesthetics_score: row.get(4).ok(),
                    favorite: row.get(5).unwrap_or(false),
                })
            }) {
                for tile in iter.flatten() {
                    tiles.push(tile);
                }
            }
        }
        tiles
    }

    /// Most recently added photos for the Recent rail.
    pub fn get_recent_photos(&self, limit: i64) -> Vec<SearchPhotoTile> {
        let mut tiles = Vec::new();
        let sql = "SELECT p.id, p.location, p.encoded, p.created, p.aesthetics_score, \
            p.favorite \
            FROM photo p ORDER BY p.created DESC, p.id DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok(SearchPhotoTile {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2).unwrap_or_default(),
                    created: row.get(3).unwrap_or_default(),
                    aesthetics_score: row.get(4).ok(),
                    favorite: row.get(5).unwrap_or(false),
                })
            }) {
                for t in iter.flatten() {
                    tiles.push(t);
                }
            }
        }
        tiles
    }

    /// Most recent year that has photos in any of `months`, used when a query
    /// says "summer" without a year. Falls back to the current year.
    fn latest_year_for_months(&self, months: &[u8]) -> Option<i32> {
        if months.is_empty() {
            return None;
        }
        let placeholders = vec!["?"; months.len()].join(",");
        let sql = format!(
            "SELECT MAX(substr(created, 1, 4)) FROM photo \
             WHERE deleted_at IS NULL AND substr(created, 6, 2) IN ({placeholders})"
        );
        let mut stmt = self.connection.prepare(&sql).ok()?;
        let values: Vec<String> = months.iter().map(|month| format!("{month:02}")).collect();
        let year: Option<String> = stmt
            .query_row(rusqlite::params_from_iter(values.iter()), |row| row.get(0))
            .ok()
            .flatten();
        year.and_then(|value| value.parse().ok())
    }

    /// Parse a natural query such as "this summer at the beach with Ana, best
    /// shots" into the facets the library already knows how to filter on.
    pub fn parse_story_query(&self, raw: &str) -> StoryQuery {
        let mut remaining = raw.trim().to_lowercase();
        let mut labels: Vec<String> = Vec::new();
        let mut filter = PhotoFilter::default();

        let explicit_year = story_words(raw).into_iter().find_map(|token| {
            if token.len() == 4 && token.bytes().all(|b| b.is_ascii_digit()) {
                token
                    .parse::<i32>()
                    .ok()
                    .filter(|y| (1900..=2100).contains(y))
            } else {
                None
            }
        });

        let mut months: Vec<u8> = MONTH_NAMES
            .iter()
            .filter(|(_, full, abbr)| {
                story_contains_word(&remaining, full) || story_contains_word(&remaining, abbr)
            })
            .map(|(num, _, _)| *num)
            .collect();
        let mut month_words: Vec<String> = Vec::new();
        for month in &months {
            month_words.push(story_month_label(*month).to_string());
        }
        if months.is_empty() {
            const SEASONS: &[(&str, &[u8])] = &[
                ("spring", &[3, 4, 5]),
                ("summer", &[6, 7, 8]),
                ("autumn", &[9, 10, 11]),
                ("fall", &[9, 10, 11]),
                ("winter", &[12, 1, 2]),
            ];
            for (name, season_months) in SEASONS {
                if story_contains_word(&remaining, name) {
                    months = season_months.to_vec();
                    month_words.push((*name).to_string());
                    break;
                }
            }
        }
        remaining = story_remove_words(&remaining, &month_words);

        if !months.is_empty() {
            months.sort_unstable();
            months.dedup();
            let year = explicit_year
                .or_else(|| self.latest_year_for_months(&months))
                .unwrap_or_else(|| chrono::Utc::now().year());
            if months == [1, 2, 12] {
                filter.date_from = Some(format!("{}-12-01", year - 1));
                filter.date_to = Some(format!("{}-02-28", year));
            } else {
                let from = months.first().copied().unwrap_or(1);
                let to = months.last().copied().unwrap_or(from);
                filter.date_from = Some(format!("{year}-{from:02}-01"));
                filter.date_to = Some(format!("{year}-{to:02}-31"));
            }
            let label = if months == [1, 2, 12] {
                format!("Winter {year}")
            } else if months.first() == months.last() {
                format!("{} {year}", story_month_label(months[0]))
            } else {
                format!(
                    "{} – {} {year}",
                    story_month_label(months[0]),
                    story_month_label(*months.last().unwrap())
                )
            };
            labels.push(label);
        }

        // Resolve the longest matching place name first; "Beach" also matches
        // "Bondi Beach" through its meaningful words when the query is terse.
        let mut best_place: Option<(String, usize)> = None;
        for (name, _) in self.get_location_counts(200) {
            let lower = name.to_lowercase();
            let words = story_words(&lower);
            let score = if remaining.contains(&lower) {
                words.len() * 10 + 20
            } else {
                words
                    .iter()
                    .filter(|word| story_contains_word(&remaining, word))
                    .count()
            };
            if score > 0 && best_place.as_ref().is_none_or(|(_, best)| score > *best) {
                best_place = Some((name.clone(), score));
            }
        }
        if let Some((place, _)) = best_place {
            labels.push(place.clone());
            filter.location = Some(place.clone());
            remaining = story_remove_words(&remaining, &story_words(&place));
        }

        let mut best_person: Option<(String, String)> = None;
        for person in self.get_people() {
            if person.name.trim().is_empty() {
                continue;
            }
            let lower = person.name.to_lowercase();
            let first = lower
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_string();
            let matched = remaining.contains(&lower)
                || (first.chars().count() >= 3 && story_contains_word(&remaining, &first));
            if matched
                && best_person
                    .as_ref()
                    .is_none_or(|(_, name)| lower.len() > name.len())
            {
                best_person = Some((person.id, lower));
            }
        }
        if let Some((id, name)) = best_person {
            labels.push(name.clone());
            filter.person_ids = vec![id];
            remaining = story_remove_words(&remaining, &story_words(&name));
        }

        if ["best", "top", "beautiful", "great", "high quality"]
            .iter()
            .any(|word| story_contains_word(&remaining, word))
        {
            filter.aesthetics_min = Some(0.6);
            labels.push("Best shots".to_string());
        }
        if story_contains_word(&remaining, "favorite")
            || story_contains_word(&remaining, "favourite")
        {
            filter.favorite = true;
            labels.push("Favorites".to_string());
        }
        remaining = story_remove_words(
            &remaining,
            &[
                "best",
                "top",
                "beautiful",
                "great",
                "quality",
                "favorite",
                "favourite",
            ]
            .iter()
            .map(|word| word.to_string())
            .collect::<Vec<_>>(),
        );

        let residual = story_words(&remaining).join(" ");
        if !residual.is_empty() {
            filter.query = Some(residual.clone());
        }
        let title = if labels.is_empty() {
            raw.trim().to_string()
        } else {
            labels.join(" · ")
        };
        StoryQuery {
            raw: raw.trim().to_string(),
            title,
            residual,
            filter,
        }
    }

    /// Find events matching a natural query. Place, person, season and quality
    /// are resolved into SQLite filters first; nearby days in the result are
    /// then clustered into story cards with a cover and drill-down ids.
    pub fn find_stories(&self, raw: &str, limit: usize) -> Vec<StoryCard> {
        let parsed = self.parse_story_query(raw);
        let photos = self.list_photos_filtered(
            &parsed.residual,
            0,
            STORY_LOOKBACK_PHOTOS,
            false,
            false,
            &parsed.filter,
            true,
        );
        if photos.len() < STORY_MIN_PHOTOS {
            return Vec::new();
        }

        let mut places: HashMap<String, String> = HashMap::new();
        let ids: Vec<String> = photos.iter().map(|photo| photo.id.clone()).collect();
        let placeholders = vec!["?"; ids.len()].join(",");
        let sql = format!(
            "SELECT p.id, COALESCE(pl.name, '') FROM photo p \
             LEFT JOIN place pl ON pl.id = p.place_id WHERE p.id IN ({placeholders})"
        );
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(rows) = stmt.query_map(rusqlite::params_from_iter(ids.iter()), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }) {
                for row in rows.flatten() {
                    places.insert(row.0, row.1);
                }
            }
        }

        struct StoryRow {
            id: String,
            day: i64,
            place: String,
            lat: Option<f64>,
            lon: Option<f64>,
            aesthetics: f64,
        }
        let mut rows: Vec<StoryRow> = photos
            .into_iter()
            .filter_map(|photo| {
                let day = date_day_index(&photo.created)?;
                let has_coords = photo.latitude != 0.0 || photo.longitude != 0.0;
                let place = places.get(&photo.id).cloned().unwrap_or_default();
                Some(StoryRow {
                    id: photo.id,
                    day,
                    place,
                    lat: has_coords.then_some(photo.latitude),
                    lon: has_coords.then_some(photo.longitude),
                    aesthetics: photo.aesthetics_score.unwrap_or(0.0),
                })
            })
            .collect();
        rows.sort_by_key(|row| row.day);

        let mut clusters: Vec<Vec<StoryRow>> = Vec::new();
        let mut current: Vec<StoryRow> = Vec::new();
        for row in rows {
            let too_long = current
                .first()
                .is_some_and(|first| row.day - first.day > STORY_MAX_DAYS);
            let same_event = current.last().is_some_and(|prev| {
                let gap = row.day - prev.day;
                if !(0..=STORY_GAP_DAYS).contains(&gap) {
                    return false;
                }
                if row.place == prev.place {
                    return true;
                }
                if row.place.is_empty() || prev.place.is_empty() {
                    return false;
                }
                if location_country(&row.place) == location_country(&prev.place) {
                    return true;
                }
                match (row.lat, row.lon, prev.lat, prev.lon) {
                    (Some(lat1), Some(lon1), Some(lat2), Some(lon2)) => {
                        haversine_km((lat1, lon1), (lat2, lon2)) <= 100.0
                    }
                    _ => false,
                }
            });
            if current.is_empty() || too_long || !same_event {
                if current.len() >= STORY_MIN_PHOTOS {
                    clusters.push(std::mem::take(&mut current));
                } else {
                    current.clear();
                }
            }
            current.push(row);
        }
        if current.len() >= STORY_MIN_PHOTOS {
            clusters.push(current);
        }

        let mut cards: Vec<StoryCard> = clusters
            .into_iter()
            .map(|cluster| {
                let first = cluster.first().unwrap();
                let last = cluster.last().unwrap();
                let mut place_counts: HashMap<&str, usize> = HashMap::new();
                for row in &cluster {
                    if !row.place.is_empty() {
                        *place_counts.entry(&row.place).or_default() += 1;
                    }
                }
                let place = place_counts
                    .into_iter()
                    .max_by_key(|(_, count)| *count)
                    .map(|(name, _)| name.to_string())
                    .unwrap_or_default();
                let title = if place.is_empty() {
                    parsed.title.clone()
                } else {
                    place.clone()
                };
                let cover = cluster
                    .iter()
                    .max_by(|a, b| {
                        a.aesthetics
                            .total_cmp(&b.aesthetics)
                            .then_with(|| a.day.cmp(&b.day))
                    })
                    .unwrap();
                let score =
                    cluster.iter().map(|row| row.aesthetics).sum::<f64>() / cluster.len() as f64;
                let from = day_index_to_date(first.day).unwrap_or_default();
                let to = day_index_to_date(last.day).unwrap_or_default();
                let slug = story_words(&place)
                    .into_iter()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join("-");
                StoryCard {
                    id: format!("story:{from}:{to}:{slug}:{}", cover.id),
                    title,
                    date_range: story_date_range(first.day, last.day),
                    count: cluster.len(),
                    score,
                    cover_photo_id: Some(cover.id.clone()),
                    photo_ids: cluster.into_iter().map(|row| row.id).collect(),
                }
            })
            .collect();
        cards.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.count.cmp(&a.count))
                .then_with(|| b.id.cmp(&a.id))
        });
        cards.truncate(limit);
        cards
    }

    /// Document/screenshot classes (CLIP zero-shot) with photo counts.
    pub fn get_paper_counts(&self, limit: i64) -> Vec<(String, i64)> {
        let mut counts = Vec::new();
        let sql = format!(
            "SELECT t.name, COUNT(*) FROM photo_tag pt JOIN tag t ON t.id = pt.tag_id \
            WHERE t.name IN ({paper_in}) \
            GROUP BY t.name ORDER BY COUNT(*) DESC LIMIT ?1",
            paper_in = paper_class_in_clause()
        );
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
            }) {
                for c in iter.flatten() {
                    counts.push(c);
                }
            }
        }
        counts
    }

    /// CLIP category buckets: maps a human-readable category name to the
    /// CLIP classes that belong to it.
    pub fn clip_category_buckets() -> Vec<(&'static str, Vec<&'static str>)> {
        vec![
            ("Animals", vec!["cat", "dog", "pet", "animal"]),
            ("Vehicles", vec!["car", "vehicle", "motorcycle", "bicycle"]),
            ("Food", vec!["food", "meal", "drink", "coffee"]),
            (
                "Nature",
                vec!["landscape", "nature", "mountain", "beach", "water"],
            ),
            (
                "Architecture",
                vec!["building", "house", "architecture", "city"],
            ),
            ("Selfies", vec!["selfie"]),
            ("Screenshots", vec!["screenshot", "meme", "text message"]),
            (
                "Electronics",
                vec!["laptop", "computer", "phone", "screen", "electronics"],
            ),
            ("Art", vec!["art", "drawing", "painting"]),
            ("Indoors", vec!["room interior", "piece of furniture"]),
            ("People", vec!["person", "group of people", "crowd"]),
            ("Sky", vec!["sunset", "sky", "clouds"]),
        ]
    }

    /// CLIP auto-categories: groups photos by CLIP label buckets with counts
    /// and preview photo thumbnails. Returns categories sorted by count descending.
    pub fn get_clip_auto_categories(&self) -> Vec<ClipCategory> {
        let buckets = Self::clip_category_buckets();
        let mut categories: Vec<ClipCategory> = Vec::new();

        for (name, classes) in buckets {
            let class_in: String = classes
                .iter()
                .map(|c| format!("'{}'", c.replace('\'', "''")))
                .collect::<Vec<_>>()
                .join(",");

            let sql = format!(
                "SELECT COUNT(DISTINCT pt.photo_id) FROM photo_tag pt JOIN tag t ON t.id = pt.tag_id \
                 WHERE t.name IN ({classes})",
                classes = class_in
            );
            let count: i64 = self
                .connection
                .query_row(&sql, (), |row| row.get(0))
                .unwrap_or(0);

            if count == 0 {
                continue;
            }

            // Get 4 preview photos (highest aesthetics first)
            let preview_sql = format!(
                "SELECT DISTINCT p.id, p.encoded FROM photo p \
                 JOIN photo_tag pt ON pt.photo_id = p.id \
                 JOIN tag t ON t.id = pt.tag_id \
                 WHERE t.name IN ({classes}) AND p.deleted_at IS NULL \
                 ORDER BY p.aesthetics_score DESC NULLS LAST \
                 LIMIT 4",
                classes = class_in
            );
            let mut previews: Vec<String> = Vec::new();
            if let Ok(mut stmt) = self.connection.prepare(&preview_sql) {
                if let Ok(iter) =
                    stmt.query_map([], |row| Ok(row.get::<_, String>(1).unwrap_or_default()))
                {
                    for enc in iter.flatten() {
                        if !enc.is_empty() {
                            previews.push(enc);
                        }
                    }
                }
            }

            categories.push(ClipCategory {
                name: name.to_string(),
                count,
                previews,
            });
        }

        categories.sort_by_key(|b| std::cmp::Reverse(b.count));
        categories
    }

    /// Camera identifiers (Make + Model from EXIF) with photo counts, most common first.
    pub fn get_camera_counts(&self, limit: i64) -> Vec<(String, i64)> {
        let mut by_photo: std::collections::HashMap<String, (Option<String>, Option<String>)> =
            std::collections::HashMap::new();
        let sql = "SELECT p.id, COALESCE(mk.name, ''), COALESCE(mdl.name, '') \
                FROM photo p LEFT JOIN camera_make mk ON mk.id = p.make_id \
                LEFT JOIN camera_model mdl ON mdl.id = p.model_id";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            }) {
                for r in iter.flatten() {
                    let (pid, make, model) = r;
                    by_photo.insert(
                        pid,
                        (
                            if make.is_empty() { None } else { Some(make) },
                            if model.is_empty() { None } else { Some(model) },
                        ),
                    );
                }
            }
        }
        let mut counts: std::collections::HashMap<String, i64> = std::collections::HashMap::new();
        for (_, (make, model)) in by_photo {
            let brand = match (make, model) {
                (Some(m), _) if !m.trim().is_empty() => m.trim().to_lowercase(),
                (_, Some(md)) if !md.trim().is_empty() => {
                    md.split_whitespace().next().unwrap_or("").to_lowercase()
                }
                _ => continue,
            };
            if brand.is_empty() {
                continue;
            }
            *counts.entry(brand).or_insert(0) += 1;
        }
        let mut sorted: Vec<(String, i64)> = counts.into_iter().collect();
        sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        sorted.truncate(limit as usize);
        sorted
    }

    /// Locations with counts and a representative photo thumbnail for the rail.
    /// Ordered by most photos (used for search facets).
    pub fn get_location_groups(&self, limit: i64) -> Vec<LocationGroup> {
        let mut groups = Vec::new();
        let sql = "SELECT pl.name AS name, COUNT(*) AS cnt, \
            (SELECT p2.location FROM photo p2 WHERE p2.place_id = pl.id \
                ORDER BY (p2.encoded != '') DESC, p2.created DESC LIMIT 1) AS rep_loc, \
            (SELECT p2.encoded FROM photo p2 WHERE p2.place_id = pl.id \
                ORDER BY (p2.encoded != '') DESC, p2.created DESC LIMIT 1) AS rep_enc \
            FROM place pl JOIN photo p ON p.place_id = pl.id \
            GROUP BY pl.id ORDER BY cnt DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok(LocationGroup {
                    name: row.get(0)?,
                    count: row.get(1)?,
                    photo_location: row.get(2).ok(),
                    encoded: row.get(3).ok(),
                })
            }) {
                for g in iter.flatten() {
                    groups.push(g);
                }
            }
        }
        groups
    }

    /// Lightweight variant of `get_location_groups` that omits the `encoded`
    /// subquery, avoiding megabytes of base64 data in the payload.  Used by
    /// `get_album_sections` where only name / count / cover path are needed.
    pub fn get_location_groups_light(&self, limit: i64) -> Vec<LocationGroup> {
        let mut groups = Vec::new();
        let sql = "SELECT pl.name AS name, COUNT(*) AS cnt, \
            (SELECT p2.location FROM photo p2 WHERE p2.place_id = pl.id \
                ORDER BY p2.created DESC LIMIT 1) AS rep_loc, \
            (SELECT p2.encoded FROM photo p2 WHERE p2.place_id = pl.id \
                ORDER BY p2.created DESC LIMIT 1) AS rep_encoded \
            FROM place pl JOIN photo p ON p.place_id = pl.id \
            GROUP BY pl.id ORDER BY cnt DESC LIMIT ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([limit], |row| {
                Ok(LocationGroup {
                    name: row.get(0)?,
                    count: row.get(1)?,
                    photo_location: row.get(2).ok(),
                    encoded: row.get(3).ok(),
                })
            }) {
                for g in iter.flatten() {
                    groups.push(g);
                }
            }
        }
        groups
    }

    /// Day-level photo/video counts within a date range (inclusive, `YYYY-MM-DD`).
    pub fn get_day_counts(&self, from: &str, to: &str) -> Vec<DayCount> {
        let mut counts = Vec::new();
        let sql = format!(
            "SELECT substr(created, 1, 10) AS day, COUNT(*) AS cnt, \
             SUM(CASE WHEN {} THEN 1 ELSE 0 END) AS videos \
             FROM photo WHERE substr(created, 1, 10) BETWEEN ?1 AND ?2 \
             GROUP BY day ORDER BY day",
            video_sql_like()
        );
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map([from, to], |row| {
                Ok(DayCount {
                    date: row.get(0)?,
                    photos: row.get(1)?,
                    videos: row.get(2).unwrap_or(0),
                })
            }) {
                for d in iter.flatten() {
                    counts.push(d);
                }
            }
        }
        counts
    }

    /// Toggle the favorite status of a photo. Returns true if now favorited.
    pub fn toggle_favorite(&self, photo_id: &str) -> bool {
        let changed = self
            .connection
            .execute(
                "UPDATE photo SET favorite = 1 - favorite WHERE id = ?1",
                [photo_id],
            )
            .unwrap_or(0);
        if changed == 0 {
            return false;
        }
        matches!(
            self.connection.query_row(
                "SELECT favorite FROM photo WHERE id = ?1",
                [photo_id],
                |r| r.get::<_, i64>(0),
            ),
            Ok(1)
        )
    }

    /// Set the favorite flag for many photos in a single transaction.
    /// Returns the number of photos affected.
    pub fn set_favorites(&self, photo_ids: &[String], favorite: bool) -> usize {
        if photo_ids.is_empty() {
            return 0;
        }
        let placeholders: Vec<String> = (1..=photo_ids.len()).map(|i| format!("?{i}")).collect();
        let in_clause = placeholders.join(", ");
        let params: Vec<&dyn rusqlite::ToSql> = photo_ids
            .iter()
            .map(|id| id as &dyn rusqlite::ToSql)
            .collect();
        let affected = if favorite {
            let sql =
                format!("UPDATE photo SET favorite = 1 WHERE id IN ({in_clause}) AND favorite = 0");
            self.connection
                .execute(&sql, params.as_slice())
                .unwrap_or(0)
        } else {
            let sql =
                format!("UPDATE photo SET favorite = 0 WHERE id IN ({in_clause}) AND favorite = 1");
            self.connection
                .execute(&sql, params.as_slice())
                .unwrap_or(0)
        };
        affected as usize
    }

    /// Get all photos that have non-zero GPS coordinates, for map heatmap display.
    pub fn get_heatmap_points(&self) -> Vec<MapPoint> {
        let mut points = Vec::new();
        // `photo.location` is the original file path, not a place name. Read
        // the resolved place instead so map labels and route names are human.
        let sql = "SELECT p.id, p.latitude, p.longitude, p.location, \
            COALESCE((SELECT pl.name FROM place pl WHERE pl.id = p.place_id LIMIT 1), ''), \
            p.created, p.favorite, p.aesthetics_score FROM photo p \
            WHERE (p.latitude != 0.0 OR p.longitude != 0.0) AND p.deleted_at IS NULL";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([], |row| {
                Ok(MapPoint {
                    id: row.get(0)?,
                    latitude: row.get(1).unwrap_or(0.0),
                    longitude: row.get(2).unwrap_or(0.0),
                    photo_path: row.get(3).unwrap_or_default(),
                    location: row.get(4).unwrap_or_default(),
                    created: row.get(5).ok(),
                    favorite: row.get(6).unwrap_or(false),
                    aesthetics_score: row.get(7).ok(),
                })
            }) {
                for p in iter.flatten() {
                    points.push(p);
                }
            }
        }
        points
    }

    /// Fetch multiple photos by their IDs in a single query.
    pub fn get_photos_by_ids(&self, photo_ids: &[String]) -> Vec<Photo> {
        if photo_ids.is_empty() {
            return Vec::new();
        }
        let mut photos = Vec::new();
        let placeholders: Vec<String> = photo_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();
        let sql = format!(
            "SELECT p.id, p.location, p.encoded, p.latitude, p.longitude, p.created, p.favorite, p.indexed, p.caption, p.aesthetics_score, \
             s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, s.whisper, s.sam, s.superres, p.sync_needed, p.received, COALESCE(p.view_only, 0), COALESCE(p.last_opened, 0) \
             FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id WHERE p.id IN ({})",
            placeholders.join(",")
        );
        let params: Vec<&dyn rusqlite::types::ToSql> = photo_ids
            .iter()
            .map(|id| id as &dyn rusqlite::types::ToSql)
            .collect();
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map(params.as_slice(), |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2)?,
                    created: row.get(5).unwrap_or_default(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    latitude: row.get(3).unwrap_or(0.0),
                    longitude: row.get(4).unwrap_or(0.0),
                    favorite: row.get(6).unwrap_or(false),
                    indexed: row.get(7).unwrap_or(0),
                    caption: row.get(8).ok(),
                    aesthetics_score: row.get(9).ok(),
                    ai_status: AiStatus {
                        clip: row.get(10).unwrap_or(0),
                        face: row.get(11).unwrap_or(0),
                        ocr: row.get(12).unwrap_or(0),
                        nsfw: row.get(13).unwrap_or(0),
                        aesthetics: row.get(14).unwrap_or(0),
                        yolo: row.get(15).unwrap_or(0),
                        blip: row.get(16).unwrap_or(0),
                        arcface: row.get(17).unwrap_or(0),
                        midas: row.get(18).unwrap_or(0),
                        whisper: row.get(19).unwrap_or(0),
                        sam: row.get(20).unwrap_or(0),
                        superres: row.get(21).unwrap_or(0),
                        ..Default::default()
                    },
                    sync_needed: row.get(22).unwrap_or(false),
                    received: row.get(23).unwrap_or(false),
                    view_only: row.get(24).unwrap_or(false),
                    #[allow(dead_code)]
                    last_opened: row.get(25).unwrap_or(0),
                })
            }) {
                for p in iter.flatten() {
                    photos.push(p);
                }
            }
        }
        self.enrich_objects(&mut photos);
        self.enrich_properties(&mut photos);
        photos
    }

    /// Fetch a single photo by its ID, with objects and properties populated.
    /// Concatenated OCR text for a photo (all detected text rows).
    pub fn get_photo_ocr(&self, photo_id: &str) -> String {
        let mut parts = Vec::new();
        if let Ok(mut stmt) = self
            .connection
            .prepare("SELECT text FROM ocr WHERE photo_id = ?1 ORDER BY n")
        {
            if let Ok(rows) = stmt.query_map([photo_id], |r| r.get::<_, String>(0)) {
                for row in rows.flatten() {
                    let t = row.trim();
                    if !t.is_empty() {
                        parts.push(t.to_string());
                    }
                }
            }
        }
        parts.join(" ")
    }

    /// Fetch the Whisper transcript for a video (single value in properties).
    pub fn get_photo_transcript(&self, photo_id: &str) -> String {
        if let Ok(value) = self.connection.query_row(
            "SELECT text FROM transcript WHERE photo_id = ?1 LIMIT 1",
            [photo_id],
            |r| r.get::<_, String>(0),
        ) {
            return value.trim().to_string();
        }
        String::new()
    }

    /// Resolve an indexed file path to its photo row. Used when the OS opens a
    /// media file in the GPUI desktop so the viewer keeps the library's AI and
    /// face metadata instead of a freshly extracted stub.
    pub fn find_photo_id_by_location(&self, location: &str) -> Option<String> {
        self.connection
            .query_row(
                "SELECT id FROM photo WHERE location = ?1 LIMIT 1",
                [location],
                |row| row.get(0),
            )
            .ok()
    }

    pub fn get_photo_by_id(&self, photo_id: &str) -> Option<Photo> {
        let sql = "SELECT p.id, p.location, p.encoded, p.latitude, p.longitude, p.created, p.favorite, p.indexed, p.caption, p.aesthetics_score, \
             s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, s.whisper, s.sam, s.superres, p.sync_needed, p.received, COALESCE(p.view_only, 0), COALESCE(p.last_opened, 0) \
             FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id WHERE p.id = ?1";
        let mut stmt = self.connection.prepare(sql).ok()?;
        let mut rows = stmt
            .query_map([photo_id], |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2)?,
                    created: row.get(5).unwrap_or_default(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    latitude: row.get(3).unwrap_or(0.0),
                    longitude: row.get(4).unwrap_or(0.0),
                    favorite: row.get(6).unwrap_or(false),
                    indexed: row.get(7).unwrap_or(0),
                    caption: row.get(8).ok(),
                    aesthetics_score: row.get(9).ok(),
                    ai_status: AiStatus {
                        clip: row.get(10).unwrap_or(0),
                        face: row.get(11).unwrap_or(0),
                        ocr: row.get(12).unwrap_or(0),
                        nsfw: row.get(13).unwrap_or(0),
                        aesthetics: row.get(14).unwrap_or(0),
                        yolo: row.get(15).unwrap_or(0),
                        blip: row.get(16).unwrap_or(0),
                        arcface: row.get(17).unwrap_or(0),
                        midas: row.get(18).unwrap_or(0),
                        whisper: row.get(19).unwrap_or(0),
                        sam: row.get(20).unwrap_or(0),
                        superres: row.get(21).unwrap_or(0),
                        ..Default::default()
                    },
                    sync_needed: row.get(22).unwrap_or(false),
                    received: row.get(23).unwrap_or(false),
                    view_only: row.get(24).unwrap_or(false),
                    #[allow(dead_code)]
                    last_opened: row.get(25).unwrap_or(0),
                })
            })
            .ok()?;
        let mut photo = rows.next()?.ok()?;
        self.enrich_objects(std::slice::from_mut(&mut photo));
        self.enrich_properties(std::slice::from_mut(&mut photo));
        Some(photo)
    }

    /// Slim photo row for the ML worker: only the fields inference needs
    /// (id, location, ai_status). Avoids loading base64 thumbnails, captions,
    /// aesthetics, objects and properties that the indexing path never reads.
    pub fn get_photo_for_indexing(&self, photo_id: &str) -> Option<Photo> {
        let sql = "SELECT p.id, p.location, p.created, \
             s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, \
             s.whisper, s.sam, s.superres \
             FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id WHERE p.id = ?1";
        let mut stmt = self.connection.prepare(sql).ok()?;
        let mut rows = stmt
            .query_map([photo_id], |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: String::new(),
                    created: row.get(2).unwrap_or_default(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    latitude: 0.0,
                    longitude: 0.0,
                    favorite: false,
                    indexed: 0,
                    caption: None,
                    aesthetics_score: None,
                    ai_status: AiStatus {
                        clip: row.get(3).unwrap_or(0),
                        face: row.get(4).unwrap_or(0),
                        ocr: row.get(5).unwrap_or(0),
                        nsfw: row.get(6).unwrap_or(0),
                        aesthetics: row.get(7).unwrap_or(0),
                        yolo: row.get(8).unwrap_or(0),
                        blip: row.get(9).unwrap_or(0),
                        arcface: row.get(10).unwrap_or(0),
                        midas: row.get(11).unwrap_or(0),
                        whisper: row.get(12).unwrap_or(0),
                        sam: row.get(13).unwrap_or(0),
                        superres: row.get(14).unwrap_or(0),
                        ..Default::default()
                    },
                    sync_needed: false,
                    received: false,
                    view_only: false,
                    last_opened: 0,
                })
            })
            .ok()?;
        rows.next()?.ok()
    }

    /// Get base64-encoded thumbnails for a batch of photo IDs.
    pub fn get_photo_encoded_batch(&self, photo_ids: &[String]) -> HashMap<String, String> {
        let mut result = HashMap::new();
        if photo_ids.is_empty() {
            return result;
        }
        let placeholders: Vec<String> = photo_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();
        let sql = format!(
            "SELECT id, encoded FROM photo WHERE id IN ({})",
            placeholders.join(",")
        );
        let params: Vec<&dyn rusqlite::types::ToSql> = photo_ids
            .iter()
            .map(|id| id as &dyn rusqlite::types::ToSql)
            .collect();
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map(params.as_slice(), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }) {
                for row in iter.flatten() {
                    result.insert(row.0, row.1);
                }
            }
        }
        result
    }

    /// Store or replace a detected face with its embedding and optional person assignment.
    pub fn store_face(&self, face: Face) {
        let embedding_bytes: Vec<u8> = face
            .embedding
            .iter()
            .flat_map(|f| f.to_le_bytes())
            .collect();
        if let Err(e) = self.connection.execute("INSERT OR REPLACE INTO faces(photo_id, face_id, crop_path, encoded, embedding, person_id) VALUES(?1, ?2, ?3, ?4, ?5, ?6)", (&face.photo_id, &face.face_id, &face.crop_path, &face.encoded, &embedding_bytes, &face.person_id)) {
            tracing::warn!("store_face: failed to store face {}: {e}", face.face_id);
        }
    }

    /// List all named people with a representative face and face count.
    pub fn get_people(&self) -> Vec<PersonWithFace> {
        let mut people = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare("SELECT p.id, p.name, f.crop_path, f.face_id, f.encoded, (SELECT COUNT(*) FROM faces WHERE person_id = p.id) FROM people p LEFT JOIN faces f ON p.id = f.person_id WHERE p.name IS NOT NULL GROUP BY p.id") {
            if let Ok(iter) = stmt.query_map([], |row| {
                Ok(PersonWithFace { id: row.get(0)?, name: row.get(1)?, representative_crop: row.get(2).ok(), representative_face_id: row.get(3).ok(), encoded: row.get(4).ok(), embedding: None, face_count: row.get(5)? })
            }) {
                for p in iter.flatten() { people.push(p); }
            }
        }
        people
    }

    /// Assign a name to a face, creating or merging people as needed. Returns the person ID.
    pub fn assign_name_to_face(&self, face_id: &str, name: &str) -> String {
        let existing_id: Option<String> = self
            .connection
            .query_row("SELECT id FROM people WHERE name = ?1", [name], |row| {
                row.get(0)
            })
            .ok();
        let current_person_id: Option<String> = self
            .connection
            .query_row(
                "SELECT person_id FROM faces WHERE face_id = ?1",
                [face_id],
                |row| row.get(0),
            )
            .ok();

        let target_id = match existing_id {
            Some(id) => {
                if let Some(anon_id) = current_person_id {
                    if anon_id != id {
                        let _ = self.connection.execute(
                            "UPDATE faces SET person_id = ?1 WHERE person_id = ?2",
                            (&id, &anon_id),
                        );
                        let _ = self
                            .connection
                            .execute("DELETE FROM people WHERE id = ?1", [&anon_id]);
                    }
                } else {
                    let _ = self.connection.execute(
                        "UPDATE faces SET person_id = ?1 WHERE face_id = ?2",
                        (&id, face_id),
                    );
                }
                id
            }
            None => {
                if let Some(id) = current_person_id {
                    let _ = self
                        .connection
                        .execute("UPDATE people SET name = ?1 WHERE id = ?2", (name, &id));
                    id
                } else {
                    let new_id = uuid::Uuid::new_v4().to_string();
                    let _ = self.connection.execute(
                        "INSERT INTO people (id, name) VALUES (?1, ?2)",
                        (&new_id, name),
                    );
                    let _ = self.connection.execute(
                        "UPDATE faces SET person_id = ?1 WHERE face_id = ?2",
                        (&new_id, face_id),
                    );
                    new_id
                }
            }
        };

        self.update_person_centroid(&target_id);
        target_id
    }

    /// Create an unnamed person record from a face embedding. Returns the new person ID.
    pub fn create_anonymous_person(&self, embedding: &[f32]) -> String {
        let id = uuid::Uuid::new_v4().to_string();
        let embedding_bytes: Vec<u8> = embedding.iter().flat_map(|f| f.to_le_bytes()).collect();
        let _ = self.connection.execute(
            "INSERT INTO people (id, name, embedding) VALUES (?1, NULL, ?2)",
            (&id, &embedding_bytes),
        );
        id
    }

    /// Create multiple unnamed people records using one prepared statement.
    pub fn create_anonymous_people(&self, people: &[(String, Vec<f32>)]) {
        let Ok(mut stmt) = self
            .connection
            .prepare("INSERT INTO people (id, name, embedding) VALUES (?1, NULL, ?2)")
        else {
            tracing::warn!("create_anonymous_people: failed to prepare statement");
            return;
        };
        for (id, embedding) in people {
            let embedding_bytes: Vec<u8> = embedding.iter().flat_map(|f| f.to_le_bytes()).collect();
            if let Err(e) = stmt.execute((id, &embedding_bytes)) {
                tracing::warn!("create_anonymous_people: failed to insert person {id}: {e}");
            }
        }
    }

    /// Recompute the average face embedding (centroid) for a person.
    pub fn update_person_centroid(&self, person_id: &str) {
        let mut embeddings = Vec::new();
        if let Ok(mut stmt) = self
            .connection
            .prepare("SELECT embedding FROM faces WHERE person_id = ?1")
        {
            if let Ok(rows) = stmt.query_map([person_id], |row| row.get::<_, Vec<u8>>(0)) {
                for row in rows.flatten() {
                    let emb: Vec<f32> = row
                        .chunks_exact(4)
                        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                        .collect();
                    if emb.len() == 512 {
                        embeddings.push(emb);
                    }
                }
            }
        }

        if embeddings.is_empty() {
            return;
        }

        let count = embeddings.len() as f32;
        let mut centroid = vec![0.0f32; 512];
        for emb in embeddings {
            for (sum, value) in centroid.iter_mut().zip(emb.iter()).take(512) {
                *sum += value;
            }
        }
        for value in centroid.iter_mut().take(512) {
            *value /= count;
        }

        let norm: f32 = centroid.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for v in centroid.iter_mut() {
                *v /= norm;
            }
        }

        let centroid_bytes: Vec<u8> = centroid.iter().flat_map(|f| f.to_le_bytes()).collect();
        let _ = self.connection.execute(
            "UPDATE people SET embedding = ?1 WHERE id = ?2",
            (centroid_bytes, person_id),
        );
    }

    /// Suggest names for unnamed face groups by comparing their embedding
    /// centroids against named people's centroids using cosine similarity
    /// (dot product of L2-normalized vectors). Returns matches above `threshold`,
    /// sorted by similarity descending.
    pub fn suggest_names_for_unnamed_faces(&self, threshold: f32) -> Vec<FaceNameSuggestion> {
        // Load named people with their stored centroid embeddings.
        let mut named: Vec<(String, String, Vec<f32>)> = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(
            "SELECT p.id, p.name, p.embedding
             FROM people p
             WHERE p.name IS NOT NULL AND p.name != '' AND p.embedding IS NOT NULL",
        ) {
            if let Ok(iter) = stmt.query_map([], |row| {
                let id: String = row.get(0)?;
                let name: String = row.get(1)?;
                let emb_bytes: Option<Vec<u8>> = row.get(2).ok();
                let emb = emb_bytes.and_then(|b| decode_embedding(&b));
                Ok((id, name, emb.unwrap_or_default()))
            }) {
                for r in iter.flatten() {
                    if r.2.len() == 512 {
                        named.push(r);
                    }
                }
            }
        }
        if named.is_empty() {
            return Vec::new();
        }

        // Load unnamed person groups with representative info and face count.
        let mut unnamed: Vec<(String, Option<String>, Option<String>, i32, Option<String>)> =
            Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(
            "SELECT p.id, MIN(f.crop_path), MIN(f.encoded), COUNT(*), MIN(f.face_id)
             FROM people p
             JOIN faces f ON p.id = f.person_id
             WHERE (p.name IS NULL OR p.name = '')
             GROUP BY p.id
             ORDER BY COUNT(*) DESC
             LIMIT 200",
        ) {
            if let Ok(iter) = stmt.query_map([], |row| {
                let id: String = row.get(0)?;
                let crop: Option<String> = row.get(1).ok();
                let encoded: Option<String> = row.get(2).ok();
                let count: i32 = row.get(3)?;
                let face_id: Option<String> = row.get(4).ok();
                Ok((id, crop, encoded, count, face_id))
            }) {
                for r in iter.flatten() {
                    unnamed.push(r);
                }
            }
        }

        let mut suggestions: Vec<FaceNameSuggestion> = Vec::new();
        for (uid, crop, encoded, count, face_id) in unnamed {
            // Load all face embeddings for this unnamed person.
            let mut embeddings = Vec::new();
            if let Ok(mut stmt) = self.connection.prepare(
                "SELECT embedding FROM faces WHERE person_id = ?1 AND embedding IS NOT NULL",
            ) {
                if let Ok(iter) = stmt.query_map([&uid], |row| {
                    let b: Option<Vec<u8>> = row.get(0).ok();
                    Ok(b.and_then(|bytes| decode_embedding(&bytes))
                        .unwrap_or_default())
                }) {
                    for r in iter.flatten() {
                        if r.len() == 512 {
                            embeddings.push(r);
                        }
                    }
                }
            }
            if embeddings.is_empty() {
                continue;
            }
            let centroid = match embedding_centroid(&embeddings[..]) {
                Some(c) => c,
                None => continue,
            };

            // Find the best matching named person above threshold.
            let mut best_sim = 0.0f32;
            let mut best_id = String::new();
            let mut best_name = String::new();
            for (pid, pname, pemb) in &named {
                if pemb.len() != 512 {
                    continue;
                }
                let sim: f32 = centroid.iter().zip(pemb.iter()).map(|(x, y)| x * y).sum();
                if sim > threshold && sim > best_sim {
                    best_sim = sim;
                    best_id = pid.clone();
                    best_name = pname.clone();
                }
            }
            if !best_id.is_empty() {
                suggestions.push(FaceNameSuggestion {
                    unnamed_person_id: uid,
                    suggested_person_id: best_id,
                    suggested_person_name: best_name,
                    similarity: best_sim,
                    face_count: count,
                    representative_crop: crop,
                    representative_encoded: encoded,
                    representative_face_id: face_id,
                });
            }
        }

        suggestions.sort_by(|a, b| {
            b.similarity
                .partial_cmp(&a.similarity)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        suggestions
    }

    /// Apply the name for every suggestion at or above `auto_threshold`, then
    /// return the lower-confidence matches that still need a human decision.
    ///
    /// The clustering pipeline itself merges faces at cosine similarity `0.5`,
    /// so a cross-cluster match in the 0.8+ range is almost always the same
    /// person. Merging those automatically keeps the review queue focused on
    /// genuinely ambiguous faces instead of forcing confirmation of obvious
    /// ones.
    pub fn auto_apply_name_suggestions(
        &self,
        review_threshold: f32,
        auto_threshold: f32,
    ) -> NameSuggestionReview {
        let suggestions = self.suggest_names_for_unnamed_faces(review_threshold);
        let mut review = Vec::new();
        let mut applied = 0usize;
        for suggestion in suggestions {
            if suggestion.similarity >= auto_threshold {
                if let Some(face_id) = suggestion.representative_face_id.as_deref() {
                    self.assign_name_to_face(face_id, &suggestion.suggested_person_name);
                    applied += 1;
                }
            } else {
                review.push(suggestion);
            }
        }
        NameSuggestionReview {
            applied,
            suggestions: review,
        }
    }

    /// List all unnamed people grouped by face similarity, ordered by face count.
    pub fn get_anonymous_people_groups(&self) -> Vec<PersonWithFace> {
        self.get_anonymous_people_groups_limit(None)
    }

    /// List unnamed people groups, optionally limited. Embeddings are not loaded
    /// because API responses skip them and UI does not need them.
    pub fn get_anonymous_people_groups_limit(&self, limit: Option<usize>) -> Vec<PersonWithFace> {
        match limit {
            Some(limit) => self.get_anonymous_people_groups_page(0, limit),
            None => self.query_anonymous_people_groups(""),
        }
    }

    /// List one page of unnamed people groups. Every group carries the base64
    /// crop of its representative face, so a library with thousands of unnamed
    /// clusters is tens of megabytes of JSON — callers must page through them
    /// instead of fetching the whole list up front.
    pub fn get_anonymous_people_groups_page(
        &self,
        offset: usize,
        limit: usize,
    ) -> Vec<PersonWithFace> {
        if limit == 0 {
            return Vec::new();
        }
        let clause = format!(" LIMIT {limit} OFFSET {offset}");
        self.query_anonymous_people_groups(&clause)
    }

    /// Total number of unnamed people groups, for "page X of Y" style pagination.
    /// Counts people without a name that still own at least one face, matching
    /// the JOIN in `query_anonymous_people_groups`.
    pub fn count_anonymous_people_groups(&self) -> usize {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM people p \
                 WHERE p.name IS NULL \
                 AND EXISTS (SELECT 1 FROM faces f WHERE f.person_id = p.id)",
                [],
                |row| row.get::<_, i64>(0),
            )
            .map(|count| count.max(0) as usize)
            .unwrap_or(0)
    }

    fn query_anonymous_people_groups(&self, pagination: &str) -> Vec<PersonWithFace> {
        let mut results = Vec::new();
        let sql = format!(
            "SELECT p.id, f.crop_path, f.face_id, f.encoded, COUNT(*) \
             FROM people p JOIN faces f ON p.id = f.person_id \
             WHERE p.name IS NULL GROUP BY p.id ORDER BY COUNT(*) DESC{pagination}"
        );
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map([], |row| {
                Ok(PersonWithFace {
                    id: row.get(0)?,
                    name: "Unnamed Person".to_string(),
                    representative_crop: row.get(1).ok(),
                    representative_face_id: row.get(2).ok(),
                    encoded: row.get(3).ok(),
                    embedding: None,
                    face_count: row.get(4)?,
                })
            }) {
                for p in iter.flatten() {
                    results.push(p);
                }
            }
        }
        results
    }

    /// Get all detected faces in a photo, with person names if assigned.
    pub fn get_faces_for_photo(&self, photo_id: &str) -> Vec<FaceWithPerson> {
        let mut faces = Vec::new();
        let sql = "SELECT f.photo_id, f.face_id, f.crop_path, f.encoded, f.person_id, p.name FROM faces f LEFT JOIN people p ON f.person_id = p.id WHERE f.photo_id = ?1";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([photo_id], |row| {
                Ok(FaceWithPerson {
                    photo_id: row.get(0)?,
                    face_id: row.get(1)?,
                    crop_path: row.get(2)?,
                    encoded: row.get(3)?,
                    person_id: row.get(4)?,
                    person_name: row.get(5)?,
                })
            }) {
                for f in iter.flatten() {
                    faces.push(f);
                }
            }
        }
        faces
    }

    /// Get all face records belonging to a person.
    pub fn get_person_faces(&self, person_id: &str) -> Vec<Face> {
        let mut faces = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare("SELECT photo_id, face_id, crop_path, encoded, person_id FROM faces WHERE person_id = ?1") {
            if let Ok(iter) = stmt.query_map([person_id], |row| {
                Ok(Face {
                    photo_id: row.get(0)?,
                    face_id: row.get(1)?,
                    crop_path: row.get(2)?,
                    encoded: row.get(3)?,
                    embedding: Vec::new(), // Not needed for UI
                    person_id: row.get(4)?,
                })
            }) {
                for f in iter.flatten() { faces.push(f); }
            }
        }
        faces
    }

    /// Other people who co-occur in photos with `person_id`, ranked by shared
    /// photo count. Used to build "filter by these people too" chips in the
    /// person gallery.
    pub fn get_person_cooccurrences(&self, person_id: &str) -> Vec<PersonCooccurrence> {
        let mut cooccurrences = Vec::new();
        let sql = "SELECT f2.person_id, p.name, MIN(f2.crop_path) as representative_crop, MIN(f2.encoded) as representative_encoded, COUNT(DISTINCT f2.photo_id) as photo_count, COUNT(*) as face_count
                   FROM faces f1
                   JOIN faces f2 ON f1.photo_id = f2.photo_id AND f2.person_id != f1.person_id
                   LEFT JOIN people p ON f2.person_id = p.id
                   WHERE f1.person_id = ?1
                   GROUP BY f2.person_id, p.name
                   ORDER BY photo_count DESC, face_count DESC";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([person_id], |row| {
                Ok(PersonCooccurrence {
                    person_id: row.get(0)?,
                    person_name: row.get(1)?,
                    representative_crop: row.get(2)?,
                    representative_encoded: row.get(3)?,
                    photo_count: row.get::<_, i64>(4)?,
                    face_count: row.get::<_, i64>(5)?,
                })
            }) {
                for c in iter.flatten() {
                    cooccurrences.push(c);
                }
            }
        }
        cooccurrences
    }

    /// Get all photos that contain a given person, newest first.
    pub fn get_photos_for_person(
        &self,
        person_id: &str,
        offset: usize,
        limit: usize,
    ) -> Vec<Photo> {
        self.person_photos(person_id, "", "p.created DESC", offset, limit)
    }

    /// The highest-aesthetics photos of a person, with unscored shots last.
    pub fn get_best_of_person(&self, person_id: &str, limit: usize) -> Vec<Photo> {
        self.get_best_photos_for_person(person_id, 0, limit)
    }

    /// Paged highest-aesthetics photos of a person.
    pub fn get_best_photos_for_person(
        &self,
        person_id: &str,
        offset: usize,
        limit: usize,
    ) -> Vec<Photo> {
        self.person_photos(
            person_id,
            "",
            "p.aesthetics_score DESC NULLS LAST, p.created DESC",
            offset,
            limit,
        )
    }

    /// Photos where this person is the only detected face, best first.
    pub fn get_solo_photos_for_person(
        &self,
        person_id: &str,
        offset: usize,
        limit: usize,
    ) -> Vec<Photo> {
        self.person_photos(
            person_id,
            "AND NOT EXISTS (SELECT 1 FROM faces other WHERE other.photo_id = p.id AND other.face_id <> f.face_id)",
            "p.aesthetics_score DESC NULLS LAST, p.created DESC",
            offset,
            limit,
        )
    }

    fn person_photos(
        &self,
        person_id: &str,
        extra_filter: &str,
        order_by: &str,
        offset: usize,
        limit: usize,
    ) -> Vec<Photo> {
        let sql = format!(
            "SELECT p.id, p.location, p.encoded, p.latitude, p.longitude, p.created, p.favorite, p.indexed, p.caption, p.aesthetics_score, \
             s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, s.whisper, s.sam, s.superres, COALESCE(p.view_only,0) \
             FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id JOIN faces f ON p.id = f.photo_id \
             WHERE f.person_id = ?1 {extra_filter} GROUP BY p.id ORDER BY {order_by} LIMIT ?2 OFFSET ?3"
        );
        let mut photos = Vec::new();
        let params: [&dyn rusqlite::types::ToSql; 3] =
            [&person_id, &(limit as i64), &(offset as i64)];
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map(params.as_slice(), |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2)?,
                    created: row.get(5).unwrap_or_default(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    latitude: row.get(3).unwrap_or(0.0),
                    longitude: row.get(4).unwrap_or(0.0),
                    favorite: row.get(6).unwrap_or(false),
                    indexed: row.get(7).unwrap_or(2),
                    caption: row.get(8).ok(),
                    aesthetics_score: row.get(9).ok(),
                    ai_status: AiStatus {
                        clip: row.get(10).unwrap_or(0),
                        face: row.get(11).unwrap_or(0),
                        ocr: row.get(12).unwrap_or(0),
                        nsfw: row.get(13).unwrap_or(0),
                        aesthetics: row.get(14).unwrap_or(0),
                        yolo: row.get(15).unwrap_or(0),
                        blip: row.get(16).unwrap_or(0),
                        arcface: row.get(17).unwrap_or(0),
                        midas: row.get(18).unwrap_or(0),
                        whisper: row.get(19).unwrap_or(0),
                        sam: row.get(20).unwrap_or(0),
                        superres: row.get(21).unwrap_or(0),
                        ..Default::default()
                    },
                    sync_needed: false,
                    received: false,
                    view_only: row.get(23).unwrap_or(false),
                    last_opened: 0,
                })
            }) {
                for p in iter.flatten() {
                    photos.push(p);
                }
            }
        }
        photos
    }

    /// List all monitored directory paths.
    pub fn list_directories(&self) -> Vec<String> {
        let mut results = Vec::new();
        if let Ok(mut stm) = self.connection.prepare("SELECT name FROM directory") {
            if let Ok(iter) = stm.query_map((), |row| row.get(0)) {
                for val in iter.flatten() {
                    results.push(val);
                }
            }
        }
        results
    }

    /// All stored media locations, used to skip already-indexed files during a
    /// scan. Uses the existing connection so a scan never opens a fresh
    /// connection while other components are writing concurrently.
    pub fn existing_locations(&self) -> std::collections::HashSet<String> {
        let mut stmt = match self.connection.prepare("SELECT location FROM photo") {
            Ok(s) => s,
            Err(_) => return std::collections::HashSet::new(),
        };
        stmt.query_map([], |row| row.get::<_, String>(0))
            .map(|iter| iter.flatten().collect())
            .unwrap_or_default()
    }

    /// Remove a monitored directory path from the config.
    pub fn remove_directory(&self, path: String) {
        if let Err(e) = self
            .connection
            .execute("DELETE FROM directory WHERE name = ?1", [&path])
        {
            tracing::warn!("remove_directory: failed to remove '{path}': {e}");
        }
    }

    /// Add a directory path to the monitored directories list.
    pub fn add_directory(&self, path: &str) {
        if let Err(e) = self.add_directory_checked(path) {
            tracing::warn!("add_directory: failed to add '{path}': {e}");
        }
    }

    /// Fallible [`Self::add_directory`]: a folder that could not be stored
    /// must be reported, not silently dropped (the user would see it in
    /// Settings for the session, then lose it on restart).
    pub fn add_directory_checked(&self, path: &str) -> rusqlite::Result<()> {
        self.connection
            .execute("INSERT INTO directory (name) VALUES(?1)", [&path])?;
        self.checkpoint_wal();
        Ok(())
    }

    /// Fold the WAL back into the main database file. Setup writes (folder
    /// added, onboarding done) call this so the state is durable in
    /// `siegu.db` itself, not only in a `-wal` sidecar that a killed mobile
    /// process may never checkpoint. Best-effort.
    pub fn checkpoint_wal(&self) {
        let _ = self
            .connection
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| {
                row.get::<_, i64>(0)
            });
    }

    /// Mark onboarding as complete so the app does not show first-run setup again
    /// even when no scan directory was configured (e.g. an Android device that only
    /// receives photos over sync).
    pub fn set_onboarding_complete(&self) {
        if let Err(e) = self.set_onboarding_complete_checked() {
            tracing::warn!("set_onboarding_complete failed: {e}");
        }
    }

    /// Fallible [`Self::set_onboarding_complete`].
    pub fn set_onboarding_complete_checked(&self) -> rusqlite::Result<()> {
        self.set_state_value_checked("onboarding_complete", "1")?;
        self.checkpoint_wal();
        Ok(())
    }

    /// Whether onboarding has been completed.
    pub fn is_onboarding_complete(&self) -> bool {
        self.get_state()
            .get("onboarding_complete")
            .map(|v| v == "1")
            .unwrap_or(false)
    }

    /// Whether any photo exists in the library at all.
    pub fn has_any_photos(&self) -> bool {
        self.connection
            .query_row("SELECT EXISTS(SELECT 1 FROM photo)", [], |r| r.get(0))
            .unwrap_or(false)
    }

    /// Delete every row from all user tables, leaving the schema intact.
    ///
    /// Unlike deleting `siegu.db` on disk, this works while the connection is
    /// open and does not depend on OS file locks, so it is safe on Windows
    /// where removing an open database file fails. The WAL sidecars stay
    /// consistent because the connection itself performs the deletes.
    pub fn wipe_all_data(&self) -> rusqlite::Result<()> {
        let tables: Vec<String> = {
            let mut stmt = self.connection.prepare(
                "SELECT name FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%'",
            )?;
            let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
            rows.flatten().collect()
        };
        // Tables are deleted in schema order, which is not dependency order
        // (photos reference places, faces reference people, and so on). The
        // scan guard already serializes writers, so suspend FK enforcement for
        // this one wipe and restore it before returning.
        self.connection.pragma_update(None, "foreign_keys", "OFF")?;
        let result = (|| {
            // Single atomic transaction: concurrent writers either land before
            // this begins (and are wiped with everything else) or wait until it
            // commits. VACUUM cannot run inside a transaction, so it follows.
            self.connection.execute_batch("BEGIN IMMEDIATE")?;
            let deletes = (|| {
                for table in &tables {
                    self.connection
                        .execute(&format!("DELETE FROM \"{table}\""), [])?;
                }
                Ok(())
            })();
            match deletes {
                Ok(()) => self.connection.execute_batch("COMMIT")?,
                Err(e) => {
                    let _ = self.connection.execute_batch("ROLLBACK");
                    return Err(e);
                }
            }
            self.connection.execute("VACUUM", [])?;
            Ok(())
        })();
        let restored = self.connection.pragma_update(None, "foreign_keys", "ON");
        result.and(restored)
    }

    /// Merge all faces from `from_id` into `to_id`, then delete the source person.
    pub fn merge_people(&self, from_id: &str, to_id: &str) {
        if let Err(e) = self.connection.execute(
            "UPDATE faces SET person_id = ?1 WHERE person_id = ?2",
            (to_id, from_id),
        ) {
            tracing::warn!("merge_people: failed to update faces from {from_id} to {to_id}: {e}");
            return;
        }
        if let Err(e) = self
            .connection
            .execute("DELETE FROM people WHERE id = ?1", [from_id])
        {
            tracing::warn!("merge_people: failed to delete {from_id}: {e}");
            return;
        }
        self.update_person_centroid(to_id);
    }

    /// Repair order-dependent oversplits after an analysis session.
    ///
    /// The streaming per-photo assignment joins a face to an existing person
    /// only when cosine similarity to that person's centroid exceeds the match
    /// threshold, and the centroid is initially the first face's embedding.
    /// When two photos of the same person land just under/over the boundary in
    /// different orders, the person can be split across anonymous groups. This
    /// merges those split groups back together using averaged group centroids,
    /// which are far more reliable than any single face.
    ///
    /// Only people in `person_ids` that still exist and are unnamed are ever
    /// merged (named people are never modified). Returns the surviving
    /// `(id, averaged centroid)` pairs and the ids that were merged away so
    /// callers can keep in-memory state consistent.
    pub fn merge_similar_anonymous_people(
        &self,
        person_ids: &[String],
        threshold: f32,
    ) -> (Vec<(String, Vec<f32>)>, Vec<String>) {
        let centroid_of = |embs: &[Vec<f32>]| -> Option<Vec<f32>> {
            let len = embs.first()?.len();
            let mut sum = vec![0.0f32; len];
            for emb in embs {
                for (s, v) in sum.iter_mut().zip(emb.iter()) {
                    *s += v;
                }
            }
            let norm: f32 = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
            if norm <= 0.0 {
                return None;
            }
            for s in sum.iter_mut() {
                *s /= norm;
            }
            Some(sum)
        };
        let cosine =
            |a: &[f32], b: &[f32]| -> f32 { a.iter().zip(b.iter()).map(|(x, y)| x * y).sum() };

        let mut candidates: Vec<(String, Vec<Vec<f32>>)> = Vec::new();
        {
            let Ok(mut name_stmt) = self
                .connection
                .prepare("SELECT name FROM people WHERE id = ?1")
            else {
                return (Vec::new(), Vec::new());
            };
            let Ok(mut face_stmt) = self
                .connection
                .prepare("SELECT embedding FROM faces WHERE person_id = ?1")
            else {
                return (Vec::new(), Vec::new());
            };
            for pid in person_ids {
                // Missing people and named people are never merged.
                let Ok(None) = name_stmt.query_row([pid], |r| r.get::<_, Option<String>>(0)) else {
                    continue;
                };
                let mut embeddings = Vec::new();
                if let Ok(rows) = face_stmt.query_map([pid], |r| r.get::<_, Vec<u8>>(0)) {
                    for row in rows.flatten() {
                        let emb: Vec<f32> = row
                            .chunks_exact(4)
                            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                            .collect();
                        if emb.len() == 512 {
                            embeddings.push(emb);
                        }
                    }
                }
                if !embeddings.is_empty() {
                    candidates.push((pid.to_string(), embeddings));
                }
            }
        }

        if candidates.len() < 2 {
            let single: Vec<(String, Vec<f32>)> = candidates
                .into_iter()
                .filter_map(|(id, embs)| centroid_of(&embs).map(|c| (id, c)))
                .collect();
            return (single, Vec::new());
        }

        // Seed from the largest groups first: their averaged centroid is the
        // most reliable reference to absorb the (smaller) oversplit pieces.
        candidates.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

        let mut groups: Vec<(String, Vec<f32>, usize)> = Vec::new();
        let mut dropped: Vec<String> = Vec::new();
        for (pid, embs) in &candidates {
            let Some(centroid) = centroid_of(embs) else {
                continue;
            };
            let count = embs.len();
            let mut best: Option<(usize, f32)> = None;
            for (gi, (_, gcentroid, _)) in groups.iter().enumerate() {
                let sim = cosine(&centroid, gcentroid);
                if best.map_or(true, |(_, bs)| sim > bs) {
                    best = Some((gi, sim));
                }
            }
            if let Some((gi, sim)) = best {
                if sim > threshold {
                    let (gid, gcentroid, gcount) = &mut groups[gi];
                    self.merge_people(pid, gid);
                    let total = *gcount + count;
                    for k in 0..gcentroid.len() {
                        gcentroid[k] = (gcentroid[k] * *gcount as f32 + centroid[k] * count as f32)
                            / total as f32;
                    }
                    let gnorm: f32 = gcentroid.iter().map(|x| x * x).sum::<f32>().sqrt();
                    if gnorm > 0.0 {
                        for v in gcentroid.iter_mut() {
                            *v /= gnorm;
                        }
                    }
                    *gcount = total;
                    dropped.push(pid.clone());
                    continue;
                }
            }
            groups.push((pid.clone(), centroid, count));
        }

        let survivors: Vec<(String, Vec<f32>)> =
            groups.into_iter().map(|(id, c, _)| (id, c)).collect();
        (survivors, dropped)
    }

    /// Rename a person record.
    pub fn rename_person(&self, id: &str, new_name: &str) {
        if let Err(e) = self
            .connection
            .execute("UPDATE people SET name = ?1 WHERE id = ?2", (new_name, id))
        {
            tracing::warn!("rename_person: failed to rename {id} to {new_name}: {e}");
        }
    }

    /// Remove a directory and all its photos, objects, faces, and properties in a transaction.
    pub fn remove_directory_full(&mut self, path: &str) {
        let tx = match self.connection.transaction() {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("remove_directory_full: failed to start transaction: {e}");
                return;
            }
        };

        let mut photo_ids = Vec::new();
        if let Ok(mut stmt) = tx.prepare("SELECT id FROM photo WHERE location LIKE ?1") {
            if let Ok(rows) = stmt.query_map([format!("{path}%")], |row| row.get::<_, String>(0)) {
                for id in rows.flatten() {
                    photo_ids.push(id);
                }
            }
        }
        for id in &photo_ids {
            let _ = tx.execute("DELETE FROM faces WHERE photo_id = ?1", [&id]);
            let _ = tx.execute("DELETE FROM photo WHERE id = ?1", [&id]);
        }
        let _ = tx.execute("DELETE FROM directory WHERE name = ?1", [path]);
        if let Err(e) = tx.commit() {
            tracing::warn!("remove_directory_full: failed to commit: {e}");
        }
    }

    /// Delete rows whose media file no longer exists on disk (immediate prune).
    /// Only rows rooted at `dir` are considered. Removing the row drops the file
    /// from the sync manifest, so the next manifest exchange re-requests and
    /// restores it from any peer that still holds a copy. Returns the number of
    /// rows removed.
    pub fn prune_missing_files(&mut self, dir: &str) -> usize {
        let mut gone: Vec<String> = Vec::new();
        let prefix = format!("{dir}{}", std::path::MAIN_SEPARATOR);
        if let Ok(mut stmt) = self
            .connection
            .prepare("SELECT id, location FROM photo WHERE location = ?1 OR location LIKE ?2")
        {
            if let Ok(rows) = stmt.query_map(rusqlite::params![dir, format!("{prefix}%")], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            }) {
                for r in rows.flatten() {
                    if !std::path::Path::new(&r.1).exists() {
                        gone.push(r.0);
                    }
                }
            }
        }
        if gone.is_empty() {
            return 0;
        }
        let tx = match self.connection.transaction() {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("prune_missing_files: failed to start transaction: {e}");
                return 0;
            }
        };
        let mut removed = 0;
        for id in &gone {
            let _ = tx.execute("DELETE FROM faces WHERE photo_id = ?1", [id]);
            if tx
                .execute("DELETE FROM photo WHERE id = ?1", [id])
                .map(|n| n > 0)
                .unwrap_or(false)
            {
                removed += 1;
            }
        }
        if let Err(e) = tx.commit() {
            tracing::warn!("prune_missing_files: failed to commit: {e}");
        }
        removed
    }

    /// Import a photo with its objects and faces within a transaction (for device sync).
    pub fn import_photo(&mut self, photo: ImportedPhoto<'_>) {
        let tx = match self.connection.transaction() {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!("import_photo: failed to start transaction: {e}");
                return;
            }
        };

        if let Err(e) = tx.execute(
            "INSERT INTO photo (id, location, created, latitude, longitude, encoded, caption, aesthetics_score, received) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
             ON CONFLICT(id) DO UPDATE SET \
               location = excluded.location, created = excluded.created, \
               latitude = excluded.latitude, longitude = excluded.longitude, \
               encoded = excluded.encoded, caption = excluded.caption, \
               aesthetics_score = excluded.aesthetics_score, received = excluded.received",
            (photo.id, photo.location, photo.created, photo.latitude, photo.longitude, photo.encoded, photo.caption, photo.aesthetics_score, photo.received),
        ) {
            tracing::warn!("import_photo: failed to upsert photo {}: {e}", photo.id);
            return;
        }

        if let Err(e) = tx.execute("DELETE FROM photo_tag WHERE photo_id = ?1", [photo.id]) {
            tracing::warn!("import_photo: failed to clear tags for {}: {e}", photo.id);
        }
        if let Err(e) = tx.execute("DELETE FROM faces WHERE photo_id = ?1", [photo.id]) {
            tracing::warn!("import_photo: failed to clear faces for {}: {e}", photo.id);
        }

        if let Ok(objects) = serde_json::from_str::<Vec<SyncObject>>(photo.objects_json) {
            for obj in &objects {
                if let Err(e) = tx.execute(
                    "INSERT INTO tag (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                    [&obj.class],
                ) {
                    tracing::warn!("import_photo: failed to insert tag: {e}");
                    continue;
                }
                if let Err(e) = tx.execute(
                    "INSERT OR REPLACE INTO photo_tag (photo_id, tag_id, probability) \
                     SELECT ?1, id, ?2 FROM tag WHERE name = ?3",
                    (photo.id, &obj.probability, &obj.class),
                ) {
                    tracing::warn!(
                        "import_photo: failed to insert tag link for {}: {e}",
                        photo.id
                    );
                }
            }
        }

        if let Ok(faces) = serde_json::from_str::<Vec<SyncFace>>(photo.faces_json) {
            for face in &faces {
                if let Err(e) = tx.execute(
                    "INSERT OR REPLACE INTO faces (photo_id, face_id, crop_path, encoded, person_id) VALUES (?1, ?2, ?3, ?4, ?5)",
                    (photo.id, &face.face_id, &face.crop_path, &face.encoded, &face.person_id),
                ) {
                    tracing::warn!("import_photo: failed to insert face for {}: {e}", photo.id);
                }
            }
        }

        if let Err(e) = tx.commit() {
            tracing::warn!(
                "import_photo: failed to commit transaction for {}: {e}",
                photo.id
            );
        }
    }

    /// Return (photo_count, video_count) based on file extensions.
    pub fn get_media_counts(&self) -> (i64, i64) {
        let not_video = video_sql_not_like();
        let is_video = video_sql_like();
        let photo_count: i64 = self
            .connection
            .query_row(
                &format!("SELECT COUNT(*) FROM photo WHERE {not_video}"),
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let video_count: i64 = self
            .connection
            .query_row(
                &format!("SELECT COUNT(*) FROM photo WHERE {is_video}"),
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        (photo_count, video_count)
    }

    /// Every photo/video source-file path currently in the library (excluding
    /// rows with no location), used for on-disk size accounting.
    pub fn all_photo_locations(&self) -> Vec<String> {
        let mut stmt = self
            .connection
            .prepare("SELECT location FROM photo WHERE location IS NOT NULL AND location != ''")
            .unwrap_or_else(|e| panic!("prepare failed: {e}"));
        let locations = stmt
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap_or_else(|e| panic!("query failed: {e}"))
            .filter_map(Result::ok)
            .collect();
        locations
    }

    /// Return (pending_photo_count, pending_video_count) of items that still need
    /// to be backed up to another device (originals not yet received by a peer).
    pub fn get_pending_sync_counts(&self) -> (i64, i64) {
        let not_video = video_sql_not_like();
        let is_video = video_sql_like();
        let photo_count: i64 = self
            .connection
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM photo WHERE {not_video} AND sync_needed = 1 AND received = 0"
                ),
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let video_count: i64 = self
            .connection
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM photo WHERE {is_video} AND sync_needed = 1 AND received = 0"
                ),
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        (photo_count, video_count)
    }
    pub fn get_all_people_with_embeddings(&self) -> Vec<(String, Vec<f32>)> {
        let mut results = Vec::new();
        if let Ok(mut stmt) = self
            .connection
            .prepare("SELECT id, embedding FROM people WHERE embedding IS NOT NULL")
        {
            if let Ok(iter) = stmt.query_map([], |row| {
                let id: String = row.get(0)?;
                let bytes: Vec<u8> = row.get(1)?;
                let emb: Vec<f32> = bytes
                    .chunks_exact(4)
                    .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                Ok((id, emb))
            }) {
                for p in iter.flatten() {
                    results.push(p);
                }
            }
        }
        results
    }

    /// Batch-insert photos with their properties, ignoring duplicates.
    pub fn store_photo_batch(&mut self, photos: &[Photo]) -> Result<(), String> {
        let tx = self.connection.transaction().map_err(|e| e.to_string())?;
        {
            let mut stmt = tx.prepare_cached("INSERT OR IGNORE INTO photo(id, location, encoded, created, latitude, longitude, indexed, sync_needed, caption) VALUES(?1, ?2, ?3, ?4, ?5, ?6, 1, 1, ?7)").map_err(|e| e.to_string())?;
            for p in photos {
                let _ = stmt.execute((
                    &p.id,
                    &p.location,
                    &p.encoded,
                    &p.created,
                    &p.latitude,
                    &p.longitude,
                    &p.caption,
                ));
            }
        }
        {
            let mut fav_stmt = tx
                .prepare_cached("UPDATE photo SET favorite = ?2 WHERE id = ?1")
                .map_err(|e| e.to_string())?;
            let mut place_stmt = tx
                .prepare_cached(
                    "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = ?2) WHERE id = ?1",
                )
                .map_err(|e| e.to_string())?;
            let mut make_stmt = tx
                .prepare_cached(
                    "UPDATE photo SET make_id = (SELECT id FROM camera_make WHERE name = ?2) WHERE id = ?1",
                )
                .map_err(|e| e.to_string())?;
            let mut model_stmt = tx
                .prepare_cached(
                    "UPDATE photo SET model_id = (SELECT id FROM camera_model WHERE name = ?2) WHERE id = ?1",
                )
                .map_err(|e| e.to_string())?;
            let mut place_dict_stmt = tx
                .prepare_cached("INSERT INTO place (name) VALUES (?1) ON CONFLICT(name) DO NOTHING")
                .map_err(|e| e.to_string())?;
            let mut make_dict_stmt = tx
                .prepare_cached(
                    "INSERT INTO camera_make (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                )
                .map_err(|e| e.to_string())?;
            let mut model_dict_stmt = tx
                .prepare_cached(
                    "INSERT INTO camera_model (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                )
                .map_err(|e| e.to_string())?;
            let mut nsfw_stmt = tx
                .prepare_cached("UPDATE photo SET nsfw_score = ?2 WHERE id = ?1")
                .map_err(|e| e.to_string())?;
            let mut tr_stmt = tx
                .prepare_cached(
                    "INSERT OR REPLACE INTO transcript (photo_id, text) VALUES (?1, ?2)",
                )
                .map_err(|e| e.to_string())?;
            let mut meta_key_stmt = tx
                .prepare_cached(
                    "INSERT INTO meta_key (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                )
                .map_err(|e| e.to_string())?;
            let mut meta_val_stmt = tx
                .prepare_cached(
                    "INSERT INTO meta_value (text) VALUES (?1) ON CONFLICT(text) DO NOTHING",
                )
                .map_err(|e| e.to_string())?;
            let mut meta_stmt = tx
                .prepare_cached(
                    "INSERT OR REPLACE INTO photo_meta (photo_id, meta_key_id, meta_value_id) \
                     VALUES (?1, (SELECT id FROM meta_key WHERE name = ?2), (SELECT id FROM meta_value WHERE text = ?3))",
                )
                .map_err(|e| e.to_string())?;
            for p in photos {
                for (key, value) in &p.properties {
                    match key.as_str() {
                        "favorite" => {
                            let _ = fav_stmt.execute((&p.id, "1"));
                        }
                        "location_name" => {
                            let _ = place_dict_stmt.execute((value,));
                            let _ = place_stmt.execute((&p.id, value));
                        }
                        "Make" => {
                            let _ = make_dict_stmt.execute((value,));
                            let _ = make_stmt.execute((&p.id, value));
                        }
                        "Model" => {
                            let _ = model_dict_stmt.execute((value,));
                            let _ = model_stmt.execute((&p.id, value));
                        }
                        "nsfw" => {
                            let _ = nsfw_stmt.execute((&p.id, value));
                        }
                        "transcript" => {
                            let _ = tr_stmt.execute((&p.id, value));
                        }
                        _ => {
                            let _ = meta_key_stmt.execute((key,));
                            let _ = meta_val_stmt.execute((value,));
                            let _ = meta_stmt.execute((&p.id, key, value));
                        }
                    }
                }
                if p.favorite {
                    let _ = fav_stmt.execute((&p.id, "1"));
                }
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }

    /// Set the indexed level for a photo (0=new, 1=metadata, 2=fully processed).
    pub fn update_photo_indexed(&self, id: &str, indexed: i32) {
        if let Err(e) = self
            .connection
            .execute("UPDATE photo SET indexed = ?1 WHERE id = ?2", (indexed, id))
        {
            tracing::warn!("update_photo_indexed: failed for {id}: {e}");
        }
    }

    /// Whether the photo already has a stored thumbnail (non-empty `encoded`).
    pub fn has_thumbnail(&self, id: &str) -> bool {
        self.connection
            .query_row("SELECT encoded FROM photo WHERE id = ?1", [id], |r| {
                r.get::<_, String>(0)
            })
            .map(|encoded| !encoded.is_empty())
            .unwrap_or(false)
    }

    /// IDs and file locations of photos that have no stored thumbnail yet, up to
    /// `limit` rows. Used by the background thumbnail warm-up; processed rows are
    /// excluded on the next call because `update_photo_thumbnail` fills `encoded`.
    pub fn photos_missing_thumbnails(&self, limit: i64) -> Vec<(String, String)> {
        self.connection
            .prepare(
                "SELECT id, location FROM photo WHERE encoded IS NULL OR encoded = '' LIMIT ?1",
            )
            .map(|mut stmt| {
                stmt.query_map([limit], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// Locations (not IDs) of every photo missing a thumbnail, split by
    /// thumbnail decode kind. Drives the machine-calibrated ETA so the UI knows
    /// how many stills/HEIC/videos still need a preview without loading every
    /// row's base64 blob twice.
    pub fn missing_thumbnail_locations(&self) -> Vec<String> {
        self.connection
            .prepare("SELECT location FROM photo WHERE encoded IS NULL OR encoded = ''")
            .map(|mut stmt| {
                stmt.query_map([], |row| row.get::<_, String>(0))
                    .map(|rows| rows.flatten().collect())
                    .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// Store a generated thumbnail for a photo. Only writes when the photo has no
    /// thumbnail yet. Returns true if the thumbnail was actually stored.
    pub fn update_photo_thumbnail(&self, id: &str, encoded: &str) -> bool {
        self.connection
            .execute(
                "UPDATE photo SET encoded = ?1 WHERE id = ?2 AND (encoded IS NULL OR encoded = '')",
                (encoded, id),
            )
            .map(|affected| affected > 0)
            .unwrap_or(false)
    }

    /// Decode a stored data-URL thumbnail into JPEG bytes. The stored value is
    /// either a full `data:image/jpeg;base64,…` URL or a bare base64 string.
    /// Raw stored thumbnail (base64 data URL) for view-only serving.
    pub fn get_photo_thumbnail_bytes(&self, id: &str) -> Option<Vec<u8>> {
        let encoded: String = self
            .connection
            .query_row("SELECT encoded FROM photo WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .ok()?;
        decode_stored_thumbnail(&encoded)
    }

    /// Raw stored thumbnail for a photo identified by its filesystem location.
    ///
    /// The media server resolves `/thumb/<path>` through this so it can stream
    /// the 320px JPEG already stored at import time instead of decoding the
    /// original on every cold cache miss. `location` is unique-indexed.
    pub fn get_photo_thumbnail_bytes_by_location(&self, location: &str) -> Option<Vec<u8>> {
        let encoded: String = self
            .connection
            .query_row(
                "SELECT encoded FROM photo WHERE location = ?1",
                [location],
                |row| row.get(0),
            )
            .ok()?;
        decode_stored_thumbnail(&encoded)
    }

    /// Filesystem location recorded for a photo, if any.
    pub fn get_photo_location(&self, id: &str) -> Option<String> {
        self.connection
            .query_row("SELECT location FROM photo WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .ok()
    }

    // ── Duplicate detection (Stage 0) ─────────────────────────────────

    /// Photos that still need an exact (file SHA-256) hash computed, up to
    /// `limit` rows. Perceptual dHash is a separate, best-effort pass that may
    /// stay empty when no thumbnail is stored, so the file hash alone decides
    /// whether a photo has been visited. Used by the duplicate scanner to
    /// lazily compute hashes without re-reading every file each time.
    pub fn photos_missing_dup_hashes(&self, limit: i64) -> Vec<(String, String)> {
        self.connection
            .prepare(
                "SELECT id, location FROM photo WHERE deleted_at IS NULL AND location IS NOT NULL AND location <> '' AND file_sha256 IS NULL LIMIT ?1",
            )
            .map(|mut stmt| {
                stmt.query_map([limit], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// Persist a photo's exact (file SHA-256) and perceptual (dHash) hashes.
    pub fn upsert_dup_hashes(&self, id: &str, file_sha256: &str, dup_hash: &str) {
        self.upsert_dup_hashes_partial(id, Some(file_sha256), Some(dup_hash));
    }

    /// Persist whichever of the exact/perceptual hashes were computed this run,
    /// leaving previously stored values untouched. Either hash may be `None`
    /// (e.g. the file was unreadable or no thumbnail existed), but storing the
    /// file hash alone is enough to mark the photo as visited so future scans
    /// do not re-read it.
    pub fn upsert_dup_hashes_partial(
        &self,
        id: &str,
        file_sha256: Option<&str>,
        dup_hash: Option<&str>,
    ) {
        let _ = self.connection.execute(
            "UPDATE photo SET file_sha256 = COALESCE(?1, file_sha256), dup_hash = COALESCE(?2, dup_hash) WHERE id = ?3",
            rusqlite::params![file_sha256, dup_hash, id],
        );
    }

    /// Load (id, file_sha256, dup_hash, aesthetics_score, location, created)
    /// for every non-deleted photo that has an exact hash computed. `dup_hash`
    /// is empty when the perceptual hash could not be produced (no stored
    /// thumbnail). `created` powers burst/screenshot-series grouping.
    pub fn all_dup_data(&self) -> Vec<(String, String, String, Option<f64>, String, String)> {
        self.connection
            .prepare(
                "SELECT id, file_sha256, COALESCE(dup_hash, ''), aesthetics_score, location, created FROM photo WHERE deleted_at IS NULL AND file_sha256 IS NOT NULL",
            )
            .map(|mut stmt| {
                stmt.query_map([], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, Option<f64>>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5).unwrap_or_default(),
                    ))
                })
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// Persist a photo's CLIP embedding (raw f32 LE bytes), or clear it when
    /// `bytes` is None. `state` records which media type produced it (still vs
    /// video — see `DupClipState` in `duplicates`), which is tracked separately
    /// from `ai_status.clip` (that only means CLIP *classification* ran).
    pub fn set_clip_embedding(&self, id: &str, state: i32, bytes: Option<&[u8]>) {
        let _ = self.connection.execute(
            "UPDATE photo SET clip_embedding = ?1, dup_clip_state = ?2 WHERE id = ?3",
            rusqlite::params![bytes, state, id],
        );
    }

    /// Legacy single-state setter used by callers that don't distinguish media
    /// type (kept for compatibility); marks the embedding as a still.
    pub fn set_clip_embedding_legacy(&self, id: &str, bytes: Option<&[u8]>) {
        self.set_clip_embedding(id, 1, bytes);
    }

    /// Photos that still need a Space-Saver CLIP embedding, restricted to a
    /// media type. `is_video` selects videos (1) vs stills (0). A photo is
    /// returned only while it has no embedding yet — once `clip_embedding` is
    /// set (any `dup_clip_state`), it counts as covered. `dup_clip_state` just
    /// records which media type last ran its backfill. Limited to `limit`.
    pub fn photos_missing_clip_embedding(
        &self,
        is_video: bool,
        limit: i64,
    ) -> Vec<(String, String)> {
        self.connection
            .prepare(
                "SELECT id, location FROM photo \
                 WHERE deleted_at IS NULL AND location IS NOT NULL AND location <> '' \
                 AND (dup_clip_state = 0 OR (dup_clip_state <> ?1 AND clip_embedding IS NULL)) \
                 AND is_video = ?2 LIMIT ?3",
            )
            .map(|mut stmt| {
                stmt.query_map(
                    rusqlite::params![if is_video { 2 } else { 1 }, is_video, limit],
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
                )
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// Number of photos still needing a Space-Saver CLIP embedding for the
    /// given media type (see `photos_missing_clip_embedding`).
    pub fn count_photos_missing_clip_embedding(&self, is_video: bool) -> i64 {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM photo \
                 WHERE deleted_at IS NULL AND location IS NOT NULL AND location <> '' \
                 AND (dup_clip_state = 0 OR (dup_clip_state <> ?1 AND clip_embedding IS NULL)) \
                 AND is_video = ?2",
                rusqlite::params![if is_video { 2 } else { 1 }, is_video],
                |row| row.get(0),
            )
            .unwrap_or(0)
    }

    /// Load (id, embedding, state) for every non-deleted photo that has a
    /// stored CLIP embedding. Embeddings are L2-normalized 512-dim f32 vectors.
    /// `is_video: Option<bool>` restricts to stills/videos; `None` loads all.
    pub fn list_clip_embeddings_filtered(
        &self,
        is_video: Option<bool>,
    ) -> Vec<(String, Vec<f32>, i32)> {
        let sql = match is_video {
            Some(v) => format!(
                "SELECT id, clip_embedding, dup_clip_state FROM photo WHERE deleted_at IS NULL AND clip_embedding IS NOT NULL AND is_video = {}",
                if v { 1 } else { 0 }
            ),
            None => {
                "SELECT id, clip_embedding, dup_clip_state FROM photo WHERE deleted_at IS NULL AND clip_embedding IS NOT NULL".to_string()
            }
        };
        self.connection
            .prepare(&sql)
            .map(|mut stmt| {
                stmt.query_map([], |row| {
                    let id: String = row.get(0)?;
                    let bytes: Option<Vec<u8>> = row.get(1)?;
                    let state: i32 = row.get(2).unwrap_or(0);
                    let emb = bytes
                        .map(|b| {
                            b.chunks_exact(4)
                                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                                .collect()
                        })
                        .unwrap_or_default();
                    Ok((id, emb, state))
                })
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
            })
            .unwrap_or_default()
    }

    /// Load (id, embedding) for every non-deleted photo that has a stored CLIP
    /// embedding. Embeddings are L2-normalized 512-dim f32 vectors.
    pub fn list_clip_embeddings(&self) -> Vec<(String, Vec<f32>)> {
        self.list_clip_embeddings_filtered(None)
            .into_iter()
            .map(|(id, emb, _)| (id, emb))
            .collect()
    }

    /// Top-N photos with CLIP embeddings closest to `photo_id`, excluding the
    /// photo itself. Returns an empty list when the target has no embedding or
    /// CLIP has not been run for the library yet.
    pub fn find_similar_photos(&self, photo_id: &str, limit: usize) -> Vec<SimilarPhoto> {
        let all = self.list_clip_embeddings();
        let Some(target) = all
            .iter()
            .find(|(id, _)| id == photo_id)
            .map(|(_, emb)| emb.clone())
        else {
            return Vec::new();
        };
        let mut scored: Vec<SimilarPhoto> = all
            .into_iter()
            .filter(|(id, _)| id != photo_id)
            .map(|(id, emb)| SimilarPhoto {
                id,
                score: crate::duplicates::cosine_similarity(&target, &emb),
            })
            .filter(|candidate| candidate.score.is_finite() && candidate.score > 0.0)
            .collect();
        scored.sort_by(|a, b| b.score.total_cmp(&a.score));
        scored.truncate(limit);
        scored
    }

    /// Number of non-deleted photos that have a CLIP embedding stored.
    pub fn count_photos_with_clip_embedding(&self) -> i64 {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM photo WHERE deleted_at IS NULL AND clip_embedding IS NOT NULL",
                (),
                |row| row.get(0),
            )
            .unwrap_or(0)
    }

    /// Map of id -> aesthetics score for every non-deleted photo that has one.
    /// Used to rank duplicate groups and pick the "best" photo to keep.
    pub fn quality_scores(&self) -> std::collections::HashMap<String, f64> {
        let mut map = std::collections::HashMap::new();
        if let Ok(mut stmt) = self
            .connection
            .prepare("SELECT id, aesthetics_score FROM photo WHERE deleted_at IS NULL AND aesthetics_score IS NOT NULL")
        {
            if let Ok(iter) = stmt.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?))
            }) {
                for r in iter.flatten() {
                    map.insert(r.0, r.1);
                }
            }
        }
        map
    }

    /// Update caption, aesthetics_score, and indexed level for a photo.
    pub fn clear_sync_needed(&self, id: &str) {
        if let Err(e) = self
            .connection
            .execute("UPDATE photo SET sync_needed = 0 WHERE id = ?1", [id])
        {
            tracing::warn!("clear_sync_needed: failed for {id}: {e}");
        }
    }

    /// Mark a photo's local original as evicted: the DB row and
    /// thumbnail stay, only the full-size file is gone.
    pub fn mark_view_only(&self, id: &str) {
        if let Err(e) = self
            .connection
            .execute("UPDATE photo SET view_only = 1 WHERE id = ?1", [id])
        {
            tracing::warn!("mark_view_only: failed for {id}: {e}");
        }
    }

    /// Clear the evicted flag after an on-demand re-fetch materialized the
    /// original again, and stamp it as recently opened.
    pub fn clear_view_only(&self, id: &str) {
        if let Err(e) = self.connection.execute(
            "UPDATE photo SET view_only = 0, last_opened = strftime('%s','now') WHERE id = ?1",
            [id],
        ) {
            tracing::warn!("clear_view_only: failed for {id}: {e}");
        }
    }

    /// Stamp "recently opened" for LRU eviction ordering.
    pub fn touch_photo_opened(&self, id: &str) {
        if let Err(e) = self.connection.execute(
            "UPDATE photo SET last_opened = strftime('%s','now') WHERE id = ?1",
            [id],
        ) {
            tracing::warn!("touch_photo_opened: failed for {id}: {e}");
        }
    }

    /// Candidates for storage-cap eviction. ONLY peer-received copies
    /// are ever evictable — originals imported by this device's user exist
    /// nowhere else and must never be deleted. Least-recently-opened first;
    /// never-opened rows (last_opened = 0) fall back to oldest created.
    pub fn list_eviction_candidates(&self) -> Vec<(String, String)> {
        let mut stmt = match self.connection.prepare(
            "SELECT p.id, p.location FROM photo p
             WHERE COALESCE(p.received, 0) = 1
               AND COALESCE(p.view_only, 0) = 0
               AND p.deleted_at IS NULL
             ORDER BY COALESCE(p.last_opened, 0) ASC, p.created ASC",
        ) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("list_eviction_candidates: query failed: {e}");
                return Vec::new();
            }
        };
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        });
        match rows {
            Ok(iter) => iter.filter_map(|r| r.ok()).collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn update_photo_metadata(
        &self,
        id: &str,
        caption: Option<&str>,
        aesthetics_score: Option<f64>,
        indexed: i32,
    ) {
        if let Err(e) = self.connection.execute(
            "UPDATE photo SET caption = ?1, aesthetics_score = ?2, indexed = ?3 WHERE id = ?4",
            (caption, aesthetics_score, indexed, id),
        ) {
            tracing::warn!("update_photo_metadata: failed for {id}: {e}");
        }
    }

    /// Record that a specific ML model has processed a photo.
    pub fn update_ai_status(&self, photo_id: &str, model: &str, status: i32) {
        match model {
            "clip" | "face" | "ocr" | "nsfw" | "aesthetics" | "yolo" | "blip" | "arcface"
            | "midas" | "whisper" | "sam" | "superres" | "depth" | "audio_tagging" => {}
            _ => {
                tracing::warn!("Invalid model name: {model}");
                return;
            }
        }
        let sql = format!("INSERT INTO ai_status (photo_id, {model}) VALUES (?1, ?2) ON CONFLICT(photo_id) DO UPDATE SET {model} = ?2");
        let _ = self.connection.execute(&sql, (photo_id, status));
    }

    /// Persist per-model inference timings (ms) for a photo, upserting by photo+model.
    pub fn store_model_timings(
        &self,
        photo_id: &str,
        timings: &std::collections::HashMap<String, f64>,
    ) {
        for (model, ms) in timings {
            let _ = self.connection.execute(
                "INSERT OR REPLACE INTO model_timings (photo_id, model, ms) VALUES(?1, ?2, ?3)",
                (photo_id, model, *ms),
            );
        }
    }

    /// Fetch per-model inference timings (ms) for a photo.
    pub fn get_model_timings(&self, photo_id: &str) -> std::collections::HashMap<String, f64> {
        let mut out = std::collections::HashMap::new();
        if let Ok(mut stmt) = self
            .connection
            .prepare("SELECT model, ms FROM model_timings WHERE photo_id = ?1")
        {
            if let Ok(rows) = stmt.query_map([photo_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
            }) {
                for row in rows.flatten() {
                    out.insert(row.0, row.1);
                }
            }
        }
        out
    }

    /// Aggregate timing averages (ms) per model across all persisted analyses.
    pub fn get_model_timing_averages(&self) -> Vec<(String, f64, i64)> {
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(
            "SELECT model, AVG(ms), COUNT(*) FROM model_timings GROUP BY model ORDER BY AVG(ms) DESC",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?, r.get::<_, i64>(2)?))
            }) {
                for row in rows.flatten() {
                    out.push(row);
                }
            }
        }
        out
    }

    /// Get up to 50 photos that have not yet been fully AI-processed.
    pub fn get_unindexed_photos(&self) -> Vec<Photo> {
        let mut photos = Vec::new();
        let sql = "SELECT p.id, p.location, p.encoded, p.latitude, p.longitude, p.created, p.indexed, p.caption, p.aesthetics_score, 
            s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, s.whisper, s.sam, s.superres 
            FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id WHERE p.indexed < 2 LIMIT 50";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([], |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2)?,
                    created: row.get(5).unwrap_or_default(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    latitude: row.get(3).unwrap_or(0.0),
                    longitude: row.get(4).unwrap_or(0.0),
                    favorite: false,
                    indexed: row.get(6).unwrap_or(0),
                    caption: row.get(7).ok(),
                    aesthetics_score: row.get(8).ok(),
                    ai_status: AiStatus {
                        clip: row.get(9).unwrap_or(0),
                        face: row.get(10).unwrap_or(0),
                        ocr: row.get(11).unwrap_or(0),
                        nsfw: row.get(12).unwrap_or(0),
                        aesthetics: row.get(13).unwrap_or(0),
                        yolo: row.get(14).unwrap_or(0),
                        blip: row.get(15).unwrap_or(0),
                        arcface: row.get(16).unwrap_or(0),
                        midas: row.get(17).unwrap_or(0),
                        whisper: row.get(18).unwrap_or(0),
                        sam: row.get(19).unwrap_or(0),
                        superres: row.get(20).unwrap_or(0),
                        ..Default::default()
                    },
                    sync_needed: false,
                    received: false,
                    view_only: false,
                    last_opened: 0,
                })
            }) {
                for p in iter.flatten() {
                    photos.push(p);
                }
            }
        }
        photos
    }

    /// Get a paginated batch of unindexed photos.
    pub fn get_unindexed_photos_batch(&self, offset: usize, limit: usize) -> Vec<Photo> {
        let mut photos = Vec::new();
        let sql = "SELECT p.id, p.location, p.latitude, p.longitude, p.created, p.indexed, 
            s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, s.whisper, s.sam, s.superres 
            FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id WHERE p.indexed < 2 LIMIT ?1 OFFSET ?2";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) =
                stmt.query_map(rusqlite::params![limit as i64, offset as i64], |row| {
                    Ok(Photo {
                        id: row.get(0)?,
                        location: row.get(1)?,
                        encoded: String::new(),
                        created: row.get(4).unwrap_or_default(),
                        objects: HashMap::new(),
                        properties: HashMap::new(),
                        latitude: row.get(2).unwrap_or(0.0),
                        longitude: row.get(3).unwrap_or(0.0),
                        favorite: false,
                        indexed: row.get(5).unwrap_or(0),
                        caption: None,
                        aesthetics_score: None,
                        ai_status: AiStatus {
                            clip: row.get(6).unwrap_or(0),
                            face: row.get(7).unwrap_or(0),
                            ocr: row.get(8).unwrap_or(0),
                            nsfw: row.get(9).unwrap_or(0),
                            aesthetics: row.get(10).unwrap_or(0),
                            yolo: row.get(11).unwrap_or(0),
                            blip: row.get(12).unwrap_or(0),
                            arcface: row.get(13).unwrap_or(0),
                            midas: row.get(14).unwrap_or(0),
                            whisper: row.get(15).unwrap_or(0),
                            sam: row.get(16).unwrap_or(0),
                            superres: row.get(17).unwrap_or(0),
                            ..Default::default()
                        },
                        sync_needed: false,
                        received: false,
                        view_only: false,
                        last_opened: 0,
                    })
                })
            {
                for p in iter.flatten() {
                    photos.push(p);
                }
            }
        }
        photos
    }

    /// Ids of photos awaiting analysis, restricted to rows inserted after
    /// `min_rowid` (0 = no restriction). Backs the "skip existing library"
    /// option: ProcessAll filters its backlog through the cutoff captured
    /// when the user enabled it, so only photos added afterwards are analyzed.
    pub fn get_unindexed_photo_ids_after(&self, min_rowid: i64, limit: usize) -> Vec<String> {
        let mut ids = Vec::new();
        let sql = "SELECT p.id FROM photo p WHERE p.indexed < 2 AND p.rowid > ?1 LIMIT ?2";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map(rusqlite::params![min_rowid, limit as i64], |row| {
                row.get::<_, String>(0)
            }) {
                for id in iter.flatten() {
                    ids.push(id);
                }
            }
        }
        ids
    }

    /// Like [`Self::get_unindexed_photo_ids_after`], but returns still images
    /// before videos.
    ///
    /// Video analysis is serialized (one decode at a time, see
    /// `VIDEO_DECODE_GATE`), so draining images first keeps every rayon worker
    /// busy instead of having them all block on the video gate. Videos then
    /// drain in a single tail lane.
    pub fn get_unindexed_photo_ids_images_first_after(
        &self,
        min_rowid: i64,
        limit: usize,
    ) -> Vec<String> {
        let mut ids = Vec::new();
        let sql = format!(
            "SELECT p.id FROM photo p WHERE p.indexed < 2 AND p.rowid > ?1 \
             ORDER BY CASE WHEN {} THEN 1 ELSE 0 END, p.rowid LIMIT ?2",
            video_sql_like()
        );
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map(rusqlite::params![min_rowid, limit as i64], |row| {
                row.get::<_, String>(0)
            }) {
                for id in iter.flatten() {
                    ids.push(id);
                }
            }
        }
        ids
    }

    /// Count of photos awaiting analysis above a rowid cutoff (see
    /// [`Self::get_unindexed_photo_ids_after`]).
    pub fn count_unindexed_after(&self, min_rowid: i64) -> i64 {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM photo p WHERE p.indexed < 2 AND p.rowid > ?1",
                [min_rowid],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }

    /// Highest rowid in the photo table; snapshotted as the cutoff when the
    /// "skip existing library" option is enabled.
    pub fn max_photo_rowid(&self) -> i64 {
        self.connection
            .query_row("SELECT COALESCE(MAX(rowid), 0) FROM photo", [], |r| {
                r.get(0)
            })
            .unwrap_or(0)
    }

    /// Get photo IDs that have not been processed by the given model.
    ///
    /// Explicit `{model} = 0` rows are served by a partial index
    /// (`idx_ai_status_{model}`); photos with no status row are found via an
    /// anti-join. Results are ordered by creation time and optionally paginated.
    pub fn get_photos_missing_model(
        &self,
        model: &str,
        limit: Option<u32>,
        offset: Option<u32>,
    ) -> Vec<String> {
        let mut ids = Vec::new();
        match model {
            "clip" | "face" | "ocr" | "nsfw" | "aesthetics" | "yolo" | "blip" | "arcface"
            | "midas" | "whisper" | "sam" | "superres" | "depth" | "audio_tagging" => {}
            _ => {
                tracing::warn!("Invalid model name: {model}");
                return ids;
            }
        }
        let sql = format!(
            "SELECT p.id, p.created FROM ai_status s JOIN photo p ON p.id = s.photo_id WHERE s.{model} = 0 \
             UNION ALL \
             SELECT p.id, p.created FROM photo p WHERE NOT EXISTS (SELECT 1 FROM ai_status s WHERE s.photo_id = p.id) \
             ORDER BY 2 DESC, 1 DESC \
             LIMIT ?1 OFFSET ?2"
        );
        let limit_val = limit.unwrap_or(u32::MAX);
        let offset_val = offset.unwrap_or(0);
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map(rusqlite::params![limit_val, offset_val], |row| {
                row.get::<_, String>(0)
            }) {
                for id in iter.flatten() {
                    ids.push(id);
                }
            }
        }
        ids
    }
}

#[derive(Debug, Clone, Serialize, serde::Deserialize, Default)]
pub struct AiStatus {
    pub clip: i32,
    pub face: i32,
    pub ocr: i32,
    pub nsfw: i32,
    pub aesthetics: i32,
    pub yolo: i32,
    pub blip: i32,
    pub arcface: i32,
    pub midas: i32,
    pub whisper: i32,
    pub sam: i32,
    pub superres: i32,
    pub depth: i32,
    pub audio_tagging: i32,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct Photo {
    pub id: String,
    pub location: String,
    pub encoded: String,
    pub created: String,
    pub objects: HashMap<String, f64>,
    pub properties: HashMap<String, String>,
    pub latitude: f64,
    pub longitude: f64,
    pub favorite: bool,
    pub indexed: i32, // 0: new, 1: metadata only, 2: fully processed
    pub caption: Option<String>,
    pub aesthetics_score: Option<f64>,
    pub ai_status: AiStatus,
    /// True until any peer has received the file (drives the "not backed up" badge).
    #[serde(default)]
    pub sync_needed: bool,
    /// True when this row was imported from a peer (a backup copy).
    #[serde(default)]
    pub received: bool,
    /// True when the local original was evicted: metadata + thumbnail
    /// stay, the full-size file is pulled on demand from a peer.
    #[serde(default)]
    pub view_only: bool,
    /// Unix seconds of the last full-size open; drives LRU eviction order.
    #[serde(default)]
    pub last_opened: i64,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct MapPoint {
    pub id: String,
    pub latitude: f64,
    pub longitude: f64,
    /// The photo's file path on disk — used to resolve thumbnail URLs.
    pub photo_path: String,
    /// The resolved place name (e.g. "New York") — used for map labels only,
    /// never for media URL resolution.
    pub location: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub created: Option<String>,
    /// Whether the photo is favourited. Used to pick the "best" photo that
    /// represents a map cluster when no aesthetics score is available.
    #[serde(default)]
    pub favorite: bool,
    /// Aesthetics score (higher is better), when the model has run. Map
    /// clusters prefer the best-scored photo as their cover image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aesthetics_score: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Face {
    pub photo_id: String,
    pub face_id: String,
    pub crop_path: String,
    pub encoded: String,
    pub embedding: Vec<f32>,
    pub person_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PersonWithFace {
    pub id: String,
    pub name: String,
    pub representative_crop: Option<String>,
    pub representative_face_id: Option<String>,
    pub encoded: Option<String>,
    /// Raw face embedding; omitted from API responses to keep payloads small.
    #[serde(skip_serializing)]
    pub embedding: Option<Vec<f32>>,
    pub face_count: i32,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeviceInfo {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub up_to_date: bool,
    pub host: bool,
    pub photo_count: i64,
    pub video_count: i64,
    /// Peer's self-reported library size; 0 until the peer announces it.
    pub remote_photo_count: i64,
    pub remote_video_count: i64,
    pub os: String,
    /// Storage used/cap in bytes (0 until reported/backfilled).
    pub storage_used: u64,
    pub storage_capacity: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerDevice {
    pub device_id: String,
    pub name: String,
    pub ip: String,
    pub port: u16,
    pub device_type: String,
    pub os: String,
    pub models_enabled: Vec<String>,
    pub protocol_version: u8,
    pub storage_used: i64,
    pub storage_capacity: i64,
    pub last_seen: String,
    /// Media received from this peer (running total).
    pub photo_count: i64,
    pub video_count: i64,
    /// The peer's full library size as it reported it.
    #[serde(default)]
    pub remote_photo_count: i64,
    #[serde(default)]
    pub remote_video_count: i64,
}

/// One person-based live share (issue #17, paid tier): every current and
/// future photo of `person_id` is auto-pushed to `recipient_device_id` as a
/// persistent backup. `person_name` / `recipient_name` are display joins
/// (people / peer_device tables); `pending_count` is how many photos are
/// queued for push and not yet sent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonShare {
    pub id: i64,
    pub person_id: String,
    pub person_name: Option<String>,
    pub recipient_device_id: String,
    pub recipient_name: Option<String>,
    pub active: bool,
    pub created_at: String,
    #[serde(default)]
    pub pending_count: i64,
}

/// One queued auto-push: photo `photo_id` matched active share `share_id`
/// and is waiting for a data channel to that share's recipient.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonSharePush {
    pub share_id: i64,
    pub person_id: String,
    pub recipient_device_id: String,
    pub photo_id: String,
}

impl Database {
    pub fn upsert_peer_device(&self, device: &PeerDevice) {
        let _ = self.connection.execute(
            "INSERT INTO peer_device(device_id, name, ip, port, device_type, os, models_enabled, protocol_version, storage_used, storage_capacity, last_seen, photo_count, video_count) \
             VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, datetime('now'), ?11, ?12) \
             ON CONFLICT(device_id) DO UPDATE SET \
             name=excluded.name, ip=excluded.ip, port=excluded.port, \
             device_type=excluded.device_type, os=excluded.os, \
             models_enabled=excluded.models_enabled, protocol_version=excluded.protocol_version, \
             storage_used=excluded.storage_used, storage_capacity=excluded.storage_capacity, \
             photo_count=excluded.photo_count, video_count=excluded.video_count, \
             last_seen=datetime('now')",
            rusqlite::params![
                device.device_id, device.name, device.ip, device.port as i32,
                device.device_type, device.os,
                serde_json::to_string(&device.models_enabled).unwrap_or_else(|_| "[]".to_string()),
                device.protocol_version as i32, device.storage_used, device.storage_capacity,
                device.photo_count, device.video_count,
            ],
        );
    }

    /// Persist the library size the peer announced about itself. Deliberately
    /// separate from upsert_peer_device so reconnects never clobber it.
    pub fn set_peer_remote_counts(&self, device_id: &str, photo_count: i64, video_count: i64) {
        let _ = self.connection.execute(
            "UPDATE peer_device SET remote_photo_count = ?2, remote_video_count = ?3 WHERE device_id = ?1",
            rusqlite::params![device_id, photo_count, video_count],
        );
    }

    pub fn update_peer_device_seen(&self, device_id: &str) {
        let _ = self.connection.execute(
            "UPDATE peer_device SET last_seen = datetime('now') WHERE device_id = ?1",
            rusqlite::params![device_id],
        );
    }

    pub fn update_peer_device_storage(&self, device_id: &str, used: i64, capacity: i64) {
        let _ = self.connection.execute(
            "UPDATE peer_device SET storage_used = ?2, storage_capacity = ?3 WHERE device_id = ?1",
            rusqlite::params![device_id, used, capacity],
        );
    }

    pub fn list_peer_devices(&self) -> Vec<PeerDevice> {
        let mut results = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(
            "SELECT device_id, name, ip, port, device_type, os, models_enabled, protocol_version, storage_used, storage_capacity, last_seen, photo_count, video_count, remote_photo_count, remote_video_count \
             FROM peer_device ORDER BY last_seen DESC"
        ) {
            if let Ok(iter) = stmt.query_map([], |row| {
                let models_str: String = row.get(6).unwrap_or_else(|_| "[]".to_string());
                let models: Vec<String> = serde_json::from_str(&models_str).unwrap_or_default();
                Ok(PeerDevice {
                    device_id: row.get(0)?,
                    name: row.get(1)?,
                    ip: row.get(2)?,
                    port: row.get::<_, i32>(3).unwrap_or(0) as u16,
                    device_type: row.get(4)?,
                    os: row.get(5)?,
                    models_enabled: models,
                    protocol_version: row.get::<_, i32>(7).unwrap_or(1) as u8,
                    storage_used: row.get(8)?,
                    storage_capacity: row.get(9)?,
                    last_seen: row.get(10)?,
                    photo_count: row.get(11)?,
                    video_count: row.get(12)?,
                    remote_photo_count: row.get::<_, i64>(13).unwrap_or(0),
                    remote_video_count: row.get::<_, i64>(14).unwrap_or(0),
                })
            }) {
                for d in iter.flatten() {
                    results.push(d);
                }
            }
        }
        results
    }

    pub fn get_peer_device(&self, device_id: &str) -> Option<PeerDevice> {
        self.connection.query_row(
            "SELECT device_id, name, ip, port, device_type, os, models_enabled, protocol_version, storage_used, storage_capacity, last_seen, photo_count, video_count, remote_photo_count, remote_video_count \
             FROM peer_device WHERE device_id = ?1",
            rusqlite::params![device_id],
            |row| {
                let models_str: String = row.get(6).unwrap_or_else(|_| "[]".to_string());
                let models: Vec<String> = serde_json::from_str(&models_str).unwrap_or_default();
                Ok(PeerDevice {
                    device_id: row.get(0)?,
                    name: row.get(1)?,
                    ip: row.get(2)?,
                    port: row.get::<_, i32>(3).unwrap_or(0) as u16,
                    device_type: row.get(4)?,
                    os: row.get(5)?,
                    models_enabled: models,
                    protocol_version: row.get::<_, i32>(7).unwrap_or(1) as u8,
                    storage_used: row.get(8)?,
                    storage_capacity: row.get(9)?,
                    last_seen: row.get(10)?,
                    photo_count: row.get(11)?,
                    video_count: row.get(12)?,
                    remote_photo_count: row.get::<_, i64>(13).unwrap_or(0),
                    remote_video_count: row.get::<_, i64>(14).unwrap_or(0),
                })
            },
        ).ok()
    }

    /// Rename a peer device by its id. Leaves every other field untouched.
    pub fn rename_peer_device(&self, device_id: &str, new_name: &str) {
        let _ = self.connection.execute(
            "UPDATE peer_device SET name = ?2 WHERE device_id = ?1",
            rusqlite::params![device_id, new_name],
        );
    }

    /// Add to a peer's running photo/video totals.
    pub fn increment_peer_device_counts(&self, device_id: &str, photos: i64, videos: i64) {
        let _ = self.connection.execute(
            "UPDATE peer_device SET photo_count = photo_count + ?2, video_count = video_count + ?3 WHERE device_id = ?1",
            rusqlite::params![device_id, photos, videos],
        );
    }

    pub fn remove_peer_device(&self, device_id: &str) {
        let _ = self.connection.execute(
            "DELETE FROM peer_device WHERE device_id = ?1",
            rusqlite::params![device_id],
        );
    }

    // ---------- Person-based live sharing (issue #17, paid tier) ----------
    //
    // A share is (person_id, recipient_device_id, active). The match hook
    // (`enqueue_person_share_pushes`, called after face detection writes
    // `faces` rows) queues matching photos in `person_share_pending`; the
    // mesh layer drains the queue over the existing data-channel file
    // transfer. Revoking a share stops future pushes — already-sent files
    // stay with the recipient, like any backup. Face embeddings never leave
    // this device: the wire format only ever carries face ids, crop paths
    // and person ids (see `PhotoSyncInfo`).

    /// True when `person_id` names a known person (a row in `people`, or at
    /// least one face assigned to it).
    pub fn person_exists(&self, person_id: &str) -> bool {
        let in_people: i64 = self
            .connection
            .query_row(
                "SELECT COUNT(*) FROM people WHERE id = ?1",
                [person_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if in_people > 0 {
            return true;
        }
        let in_faces: i64 = self
            .connection
            .query_row(
                "SELECT COUNT(*) FROM faces WHERE person_id = ?1",
                [person_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        in_faces > 0
    }

    /// Create a person share and backfill it: every photo the person already
    /// appears in is queued for push, so the recipient gets the current
    /// library as well as future photos. Errors on an unknown person, an
    /// unknown recipient device (shares are only ever to explicitly trusted,
    /// already-linked devices), or a duplicate active share. Tier gating
    /// lives with the caller (`MeshManager::is_pro`): this method only
    /// records the share.
    pub fn create_person_share(
        &self,
        person_id: &str,
        recipient_device_id: &str,
    ) -> Result<i64, String> {
        let person_id = person_id.trim();
        let recipient_device_id = recipient_device_id.trim();
        if person_id.is_empty() {
            return Err("person_id must not be empty".to_string());
        }
        if recipient_device_id.is_empty() {
            return Err("recipient_device_id must not be empty".to_string());
        }
        if !self.person_exists(person_id) {
            return Err(format!("unknown person '{person_id}'"));
        }
        if self.get_peer_device(recipient_device_id).is_none() {
            return Err(format!(
                "unknown recipient device '{recipient_device_id}': share only to a linked device"
            ));
        }
        let existing: Option<(i64, i64)> = self
            .connection
            .query_row(
                "SELECT id, active FROM shared_scope WHERE scope_type = 'person' AND person_id = ?1 AND recipient_device_id = ?2",
                rusqlite::params![person_id, recipient_device_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .ok();
        if let Some((id, active)) = existing {
            if active == 1 {
                return Err(format!(
                    "person '{person_id}' is already shared with device '{recipient_device_id}'"
                ));
            }
            // Re-activate a previously revoked share and re-queue its photos.
            let _ = self.connection.execute(
                "UPDATE shared_scope SET active = 1, created_at = datetime('now') WHERE id = ?1",
                [id],
            );
            self.enqueue_share_backfill(id, person_id);
            return Ok(id);
        }
        self.connection
            .execute(
                "INSERT INTO shared_scope (scope_type, person_id, recipient_device_id, active) VALUES ('person', ?1, ?2, 1)",
                rusqlite::params![person_id, recipient_device_id],
            )
            .map_err(|e| e.to_string())?;
        let id = self.connection.last_insert_rowid();
        self.enqueue_share_backfill(id, person_id);
        Ok(id)
    }

    /// Queue every current photo of `person_id` for the given share (the
    /// backfill half of `create_person_share` / re-activation).
    fn enqueue_share_backfill(&self, share_id: i64, person_id: &str) {
        let ids: Vec<String> = self
            .get_photos_for_person(person_id, 0, usize::MAX)
            .into_iter()
            .map(|p| p.id)
            .collect();
        for photo_id in ids {
            let _ = self.connection.execute(
                "INSERT OR IGNORE INTO person_share_pending (share_id, photo_id) VALUES (?1, ?2)",
                rusqlite::params![share_id, photo_id],
            );
        }
    }

    /// All person shares (active first, newest first), with display names
    /// and pending-push counts joined in.
    pub fn list_person_shares(&self) -> Vec<PersonShare> {
        let sql = "SELECT s.id, s.person_id, p.name, s.recipient_device_id, d.name, s.active, s.created_at, \
             (SELECT COUNT(*) FROM person_share_pending pp WHERE pp.share_id = s.id) \
             FROM shared_scope s \
             LEFT JOIN people p ON p.id = s.person_id \
             LEFT JOIN peer_device d ON d.device_id = s.recipient_device_id \
             WHERE s.scope_type = 'person' ORDER BY s.active DESC, s.created_at DESC";
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok(PersonShare {
                    id: row.get(0)?,
                    person_id: row.get(1)?,
                    person_name: row.get(2).ok(),
                    recipient_device_id: row.get(3)?,
                    recipient_name: row.get(4).ok(),
                    active: row.get::<_, i64>(5).unwrap_or(0) == 1,
                    created_at: row.get(6)?,
                    pending_count: row.get(7)?,
                })
            }) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        out
    }

    /// Active person shares only.
    pub fn list_active_person_shares(&self) -> Vec<PersonShare> {
        self.list_person_shares()
            .into_iter()
            .filter(|s| s.active)
            .collect()
    }

    /// Revoke a share: no future pushes for it. Pending rows are deleted;
    /// already-sent files stay with the recipient. Returns false when there
    /// is no active share with that id (missing, or already revoked).
    pub fn revoke_person_share(&self, share_id: i64) -> Result<bool, String> {
        let changed = self
            .connection
            .execute(
                "UPDATE shared_scope SET active = 0 WHERE id = ?1 AND scope_type = 'person' AND active = 1",
                [share_id],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Ok(false);
        }
        let _ = self.connection.execute(
            "DELETE FROM person_share_pending WHERE share_id = ?1",
            [share_id],
        );
        Ok(true)
    }

    /// Active shares whose person appears in `photo_id` (i.e. the photo
    /// matches the share's person). The match hook calls this after face
    /// detection writes `faces` rows for a newly indexed photo.
    pub fn person_shares_for_photo(&self, photo_id: &str) -> Vec<PersonShare> {
        let sql = "SELECT s.id, s.person_id, p.name, s.recipient_device_id, d.name, s.active, s.created_at, 0 \
             FROM shared_scope s \
             LEFT JOIN people p ON p.id = s.person_id \
             LEFT JOIN peer_device d ON d.device_id = s.recipient_device_id \
             WHERE s.scope_type = 'person' AND s.active = 1 \
             AND EXISTS (SELECT 1 FROM faces f WHERE f.photo_id = ?1 AND f.person_id = s.person_id) \
             ORDER BY s.created_at DESC";
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(rows) = stmt.query_map([photo_id], |row| {
                Ok(PersonShare {
                    id: row.get(0)?,
                    person_id: row.get(1)?,
                    person_name: row.get(2).ok(),
                    recipient_device_id: row.get(3)?,
                    recipient_name: row.get(4).ok(),
                    active: row.get::<_, i64>(5).unwrap_or(0) == 1,
                    created_at: row.get(6)?,
                    pending_count: row.get(7)?,
                })
            }) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        out
    }

    /// The match hook (issue #17): after face detection writes `faces` rows
    /// for a newly indexed photo, queue the photo for push to every active
    /// person share it matches. Returns the share ids it queued for.
    /// Best-effort by design — callers ignore the result so a share-queue
    /// failure can never fail face analysis itself.
    pub fn enqueue_person_share_pushes(&self, photo_id: &str) -> Vec<i64> {
        let mut enqueued = Vec::new();
        for share in self.person_shares_for_photo(photo_id) {
            if self
                .connection
                .execute(
                    "INSERT OR IGNORE INTO person_share_pending (share_id, photo_id) VALUES (?1, ?2)",
                    rusqlite::params![share.id, photo_id],
                )
                .is_ok()
            {
                enqueued.push(share.id);
            }
        }
        enqueued
    }

    /// All queued pushes, oldest first, with their share's person/recipient.
    pub fn list_pending_person_pushes(&self) -> Vec<PersonSharePush> {
        let sql = "SELECT pp.share_id, s.person_id, s.recipient_device_id, pp.photo_id \
             FROM person_share_pending pp JOIN shared_scope s ON s.id = pp.share_id \
             WHERE s.active = 1 ORDER BY pp.created_at ASC, pp.id ASC";
        let mut out = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(rows) = stmt.query_map([], |row| {
                Ok(PersonSharePush {
                    share_id: row.get(0)?,
                    person_id: row.get(1)?,
                    recipient_device_id: row.get(2)?,
                    photo_id: row.get(3)?,
                })
            }) {
                for r in rows.flatten() {
                    out.push(r);
                }
            }
        }
        out
    }

    /// Drop one queued push (after it was sent, or when the photo is gone).
    pub fn clear_pending_person_push(&self, share_id: i64, photo_id: &str) {
        let _ = self.connection.execute(
            "DELETE FROM person_share_pending WHERE share_id = ?1 AND photo_id = ?2",
            rusqlite::params![share_id, photo_id],
        );
    }

    /// Sync info for every photo of a person (the person-scoped manifest a
    /// share serves). Uses the same `PhotoSyncInfo` as full-library sync, so
    /// face embeddings — which live only in the `faces.embedding` BLOB — are
    /// never included: the wire format carries face ids, crop paths and
    /// person ids only.
    pub fn get_person_share_photos(&self, person_id: &str) -> Vec<PhotoSyncInfo> {
        let ids: Vec<String> = self
            .get_photos_for_person(person_id, 0, usize::MAX)
            .into_iter()
            .map(|p| p.id)
            .collect();
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Ok(info) = self.get_photo_sync_info_by_id(&id) {
                out.push(info);
            }
        }
        out
    }

    // ---------- Albums (local, free tier) ----------

    /// Create a new empty album and return the persisted row.
    pub fn create_album(&self, name: &str) -> Result<Album, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Album name cannot be empty".to_string());
        }
        let id = uuid::Uuid::new_v4().to_string();
        let sort_order: i64 = self
            .connection
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM album",
                [],
                |r| r.get(0),
            )
            .unwrap_or(1);
        self.connection
            .execute(
                "INSERT INTO album(id, name, sort_order) VALUES (?1, ?2, ?3)",
                rusqlite::params![id, name, sort_order],
            )
            .map_err(|e| e.to_string())?;
        self.get_album(&id)
            .ok_or_else(|| "Failed to create album".to_string())
    }

    /// Rename an existing album. Rejects blank names.
    pub fn rename_album(&self, album_id: &str, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Album name cannot be empty".to_string());
        }
        self.connection
            .execute(
                "UPDATE album SET name = ?1 WHERE id = ?2",
                rusqlite::params![name, album_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Delete an album and all of its items. Deleting an auto-detected trip
    /// dismisses it so it does not reappear on the next trip sync.
    pub fn delete_album(&self, album_id: &str) -> Result<(), String> {
        if let Ok(kind) = self.connection.query_row(
            "SELECT kind FROM album WHERE id = ?1",
            rusqlite::params![album_id],
            |r| r.get::<_, String>(0),
        ) {
            if AlbumKind::parse(&kind) == AlbumKind::Trip {
                let _ = self.connection.execute(
                    "INSERT OR IGNORE INTO dismissed_trip(id) VALUES (?1)",
                    rusqlite::params![album_id],
                );
            }
        }
        self.connection
            .execute(
                "DELETE FROM album_item WHERE album_id = ?1",
                rusqlite::params![album_id],
            )
            .map_err(|e| e.to_string())?;
        self.connection
            .execute(
                "DELETE FROM album WHERE id = ?1",
                rusqlite::params![album_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Forget every dismissed trip so previously deleted trips are re-detected
    /// on the next sync. Returns the number of dismissals removed.
    pub fn clear_dismissed_trips(&self) -> i64 {
        self.connection
            .execute("DELETE FROM dismissed_trip", ())
            .map(|n| n as i64)
            .unwrap_or(0)
    }

    /// Move a photo to trash by setting its deleted_at timestamp.
    pub fn trash_photo(&self, photo_id: &str) -> Result<(), String> {
        self.connection
            .execute(
                "UPDATE photo SET deleted_at = datetime('now') WHERE id = ?1",
                rusqlite::params![photo_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Restore a photo from trash.
    pub fn restore_photo(&self, photo_id: &str) -> Result<(), String> {
        self.connection
            .execute(
                "UPDATE photo SET deleted_at = NULL WHERE id = ?1",
                rusqlite::params![photo_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Delete photos that have been in trash for more than 30 days.
    /// Returns the number of photos permanently deleted.
    pub fn empty_trash(&self) -> i64 {
        // Get photo ids and file paths for cleanup
        let ids: Vec<(String, String)> = self
            .connection
            .prepare("SELECT id, location FROM photo WHERE deleted_at IS NOT NULL AND deleted_at < datetime('now', '-30 days')")
            .and_then(|mut stmt| {
                let rows = stmt.query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })?;
                Ok(rows.filter_map(|r| r.ok()).collect())
            })
            .unwrap_or_default();

        let count = ids.len() as i64;

        // Delete associated data
        for (id, _) in &ids {
            let _ = self.connection.execute(
                "DELETE FROM model_timings WHERE photo_id = ?1",
                rusqlite::params![id],
            );
            let _ = self
                .connection
                .execute("DELETE FROM ocr WHERE photo_id = ?1", rusqlite::params![id]);
            let _ = self.connection.execute(
                "DELETE FROM faces WHERE photo_id = ?1",
                rusqlite::params![id],
            );
            let _ = self.connection.execute(
                "DELETE FROM ai_status WHERE photo_id = ?1",
                rusqlite::params![id],
            );
            let _ = self.connection.execute(
                "DELETE FROM album_item WHERE photo_id = ?1",
                rusqlite::params![id],
            );
        }

        // Delete the photo rows
        if !ids.is_empty() {
            let _ = self.connection.execute(
                "DELETE FROM photo WHERE deleted_at IS NOT NULL AND deleted_at < datetime('now', '-30 days')",
                (),
            );
        }

        // Delete actual files from disk
        for (_, path) in &ids {
            let _ = std::fs::remove_file(path);
        }

        count
    }

    /// Permanently delete one photo row (and its extracted data + file),
    /// bypassing trash. Used by the trash UI's "delete forever" action.
    pub fn purge_photo(&self, photo_id: &str) -> Result<(), String> {
        let location: Option<String> = self
            .connection
            .query_row(
                "SELECT location FROM photo WHERE id = ?1",
                rusqlite::params![photo_id],
                |row| row.get(0),
            )
            .ok();
        for sql in [
            "DELETE FROM model_timings WHERE photo_id = ?1",
            "DELETE FROM ocr WHERE photo_id = ?1",
            "DELETE FROM faces WHERE photo_id = ?1",
            "DELETE FROM ai_status WHERE photo_id = ?1",
            "DELETE FROM album_item WHERE photo_id = ?1",
        ] {
            let _ = self.connection.execute(sql, rusqlite::params![photo_id]);
        }
        self.connection
            .execute(
                "DELETE FROM photo WHERE id = ?1",
                rusqlite::params![photo_id],
            )
            .map_err(|e| e.to_string())?;
        if let Some(path) = location {
            let _ = std::fs::remove_file(&path);
        }
        Ok(())
    }

    /// Count photos currently in trash.
    pub fn list_devices(&self) -> Vec<RegisteredPeer> {
        let mut results = Vec::new();
        if let Ok(mut stm) = self.connection.prepare(
            "SELECT device_id, name, ip, port, device_type, os, \
                    COALESCE(photo_count,0), COALESCE(video_count,0), \
                    COALESCE(remote_photo_count,0), COALESCE(remote_video_count,0), \
                    COALESCE(storage_used,0), COALESCE(storage_capacity,0), \
                    COALESCE(last_seen,'') \
             FROM peer_device ORDER BY last_seen DESC",
        ) {
            if let Ok(iter) = stm.query_map((), |row| {
                Ok(RegisteredPeer {
                    device_id: row.get(0)?,
                    name: row.get(1)?,
                    ip: row.get(2)?,
                    port: row.get(3)?,
                    device_type: row.get(4)?,
                    os: row.get(5)?,
                    photo_count: row.get(6)?,
                    video_count: row.get(7)?,
                    remote_photo_count: row.get(8)?,
                    remote_video_count: row.get(9)?,
                    storage_used: row.get(10)?,
                    storage_capacity: row.get(11)?,
                    last_seen: row.get(12)?,
                })
            }) {
                for val in iter.flatten() {
                    results.push(val);
                }
            }
        }
        results
    }

    pub fn count_trash(&self) -> i64 {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM photo WHERE deleted_at IS NOT NULL",
                (),
                |row| row.get(0),
            )
            .unwrap_or(0)
    }

    /// List photos currently in trash (for display).
    pub fn list_trash(&self, limit: i64) -> Vec<Photo> {
        let mut stmt = match self.connection.prepare(
            "SELECT id, location, encoded, created, latitude, longitude, indexed, caption, aesthetics_score FROM photo WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        let rows = stmt
            .query_map(rusqlite::params![limit], |row| {
                Ok(Photo {
                    id: row.get(0)?,
                    location: row.get(1)?,
                    encoded: row.get(2)?,
                    created: row.get(3)?,
                    latitude: row.get(4).unwrap_or_default(),
                    longitude: row.get(5).unwrap_or_default(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    favorite: false,
                    indexed: row.get(6)?,
                    caption: row.get(7)?,
                    aesthetics_score: row.get(8)?,
                    ai_status: AiStatus::default(),
                    sync_needed: false,
                    received: false,
                    view_only: false,
                    last_opened: 0,
                })
            })
            .unwrap();
        rows.filter_map(|r| r.ok()).collect()
    }

    fn album_from_row(row: &rusqlite::Row) -> rusqlite::Result<Album> {
        Ok(Album {
            id: row.get(0)?,
            name: row.get(1)?,
            created_at: row.get(2)?,
            cover_photo_id: row.get(3)?,
            sort_order: row.get(4)?,
            item_count: row.get(5)?,
            kind: AlbumKind::parse(&row.get::<_, String>(6).unwrap_or_default()),
            rule: row.get(7)?,
            updated_at: row.get(8)?,
            share_count: row.get(9).unwrap_or(0),
        })
    }

    /// Parse a stored smart-album rule into a filter, or None if it is unset
    /// or malformed.
    fn album_rule_filter(album: &Album) -> Option<PhotoFilter> {
        if album.kind == AlbumKind::Manual {
            return None;
        }
        let rule = album.rule.as_deref()?;
        serde_json::from_str(rule).ok()
    }

    /// Fill in live counts and covers for smart/trip albums (which are computed
    /// from their rule rather than stored album_item rows).
    fn resolve_album_metrics(&self, albums: &mut [Album]) {
        // Separate trip albums from smart albums so we can batch-trip counts.
        let (mut trips, smart): (Vec<&mut Album>, Vec<&mut Album>) =
            albums.iter_mut().partition(|a| a.kind == AlbumKind::Trip);

        // Batch-trip: count all photos for every trip date-range in a single
        // query using UNION ALL.  Each sub-query is a simple indexed range scan
        // so the total cost is O(N_trips) instead of O(N_trips × N_photos).
        if !trips.is_empty() {
            let mut parts: Vec<String> = Vec::with_capacity(trips.len());
            let mut all_params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
            for (i, trip) in trips.iter().enumerate() {
                if let Some(filter) = Self::album_rule_filter(trip) {
                    parts.push(
                        "SELECT ? AS idx, COUNT(*) AS cnt FROM photo p WHERE p.created >= ? AND p.created <= ?".to_string()
                    );
                    all_params.push(Box::new(i as i64));
                    all_params.push(Box::new(filter.date_from.clone().unwrap_or_default()));
                    all_params.push(Box::new(filter.date_to.clone().unwrap_or_default()));
                }
            }
            if !parts.is_empty() {
                let sql = format!("SELECT idx, cnt FROM ({})", parts.join(" UNION ALL "));
                if let Ok(mut stmt) = self.connection.prepare(&sql) {
                    let param_refs: Vec<&dyn rusqlite::ToSql> =
                        all_params.iter().map(|p| p.as_ref()).collect();
                    if let Ok(rows) = stmt.query_map(param_refs.as_slice(), |row| {
                        Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
                    }) {
                        for row in rows.flatten() {
                            let idx = row.0 as usize;
                            if idx < trips.len() {
                                trips[idx].item_count = row.1;
                            }
                        }
                    }
                }
            }
            // Still need covers for trips that lack them.
            for trip in trips.iter_mut() {
                if trip.cover_photo_id.is_none() {
                    if let Some(filter) = Self::album_rule_filter(trip) {
                        let query = filter.query.as_deref().unwrap_or("");
                        let videos = filter.videos.unwrap_or(false);
                        let mut cover_filter = filter.clone();
                        cover_filter.order_by = Some("best".to_string());
                        let first = self.list_photos_filtered(
                            query,
                            0,
                            1,
                            false,
                            videos,
                            &cover_filter,
                            false,
                        );
                        if let Some(photo) = first.first() {
                            trip.cover_photo_id = Some(photo.id.clone());
                        }
                    }
                }
            }
        }

        // Smart albums: process individually (there are only a handful).
        for album in smart {
            if let Some(filter) = Self::album_rule_filter(album) {
                let query = filter.query.as_deref().unwrap_or("");
                let videos = filter.videos.unwrap_or(false);
                album.item_count = self.count_photos_filtered(query, false, videos, &filter);
                if album.cover_photo_id.is_none() {
                    let mut cover_filter = filter.clone();
                    cover_filter.order_by = Some("best".to_string());
                    let first =
                        self.list_photos_filtered(query, 0, 1, false, videos, &cover_filter, false);
                    if let Some(photo) = first.first() {
                        album.cover_photo_id = Some(photo.id.clone());
                    }
                }
            }
        }
    }

    /// List all albums ordered by sort_order, with live item counts.
    pub fn list_albums(&self) -> Vec<Album> {
        let sql = "SELECT a.id, a.name, a.created_at, a.cover_photo_id, a.sort_order, \
            CASE WHEN a.kind IN ('smart','trip') THEN 0 \
            ELSE (SELECT COUNT(*) FROM album_item WHERE album_id = a.id) END AS item_count, \
            a.kind, a.rule, a.updated_at, a.share_count \
            FROM album a ORDER BY a.sort_order ASC, a.created_at ASC";
        let mut albums = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([], Self::album_from_row) {
                for album in iter.flatten() {
                    albums.push(album);
                }
            }
        }
        self.resolve_album_metrics(&mut albums);
        albums
    }

    /// Fetch a single album by id, or None if it does not exist.
    pub fn get_album(&self, album_id: &str) -> Option<Album> {
        let sql = "SELECT a.id, a.name, a.created_at, a.cover_photo_id, a.sort_order, \
            CASE WHEN a.kind IN ('smart','trip') THEN 0 \
            ELSE (SELECT COUNT(*) FROM album_item WHERE album_id = a.id) END AS item_count, \
            a.kind, a.rule, a.updated_at, a.share_count \
            FROM album a WHERE a.id = ?1";
        let mut album = self
            .connection
            .query_row(sql, rusqlite::params![album_id], Self::album_from_row)
            .ok();
        if let Some(ref mut album) = album {
            let slice = std::slice::from_mut(album);
            self.resolve_album_metrics(slice);
        }
        album
    }

    /// Bump the number of times an album has been viewed through a share link.
    /// No-op if the album doesn't exist.
    pub fn increment_album_share_count(&self, album_id: &str) -> i64 {
        let _ = self.connection.execute(
            "UPDATE album SET share_count = share_count + 1 WHERE id = ?1",
            rusqlite::params![album_id],
        );
        self.connection
            .query_row(
                "SELECT share_count FROM album WHERE id = ?1",
                rusqlite::params![album_id],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0)
    }

    /// Create a rule-based album. `kind` must be Smart or Trip (Manual albums
    /// go through [`Self::create_album`]). The rule is stored as JSON and its
    /// membership is computed on demand.
    pub fn create_smart_album(
        &self,
        name: &str,
        rule: &PhotoFilter,
        kind: AlbumKind,
    ) -> Result<Album, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Album name cannot be empty".to_string());
        }
        if kind == AlbumKind::Manual {
            return self.create_album(name);
        }
        let rule_json = serde_json::to_string(rule).map_err(|e| e.to_string())?;
        let id = uuid::Uuid::new_v4().to_string();
        let sort_order: i64 = self
            .connection
            .query_row(
                "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM album",
                [],
                |r| r.get(0),
            )
            .unwrap_or(1);
        self.connection
            .execute(
                "INSERT INTO album(id, name, sort_order, kind, rule, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, datetime('now'))",
                rusqlite::params![id, name, sort_order, kind.as_str(), rule_json],
            )
            .map_err(|e| e.to_string())?;
        self.get_album(&id)
            .ok_or_else(|| "Failed to create album".to_string())
    }

    /// Replace a smart/trip album's rule, bumping its updated_at.
    pub fn update_smart_album_rule(
        &self,
        album_id: &str,
        rule: &PhotoFilter,
    ) -> Result<(), String> {
        let rule_json = serde_json::to_string(rule).map_err(|e| e.to_string())?;
        self.connection
            .execute(
                "UPDATE album SET rule = ?1, updated_at = datetime('now') WHERE id = ?2",
                rusqlite::params![rule_json, album_id],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn list_albums_by_kind(&self, kind: AlbumKind) -> Vec<Album> {
        let sql = "SELECT a.id, a.name, a.created_at, a.cover_photo_id, a.sort_order, \
            CASE WHEN a.kind IN ('smart','trip') THEN 0 \
            ELSE (SELECT COUNT(*) FROM album_item WHERE album_id = a.id) END AS item_count, \
            a.kind, a.rule, a.updated_at, a.share_count \
            FROM album a WHERE a.kind = ?1 \
            ORDER BY a.sort_order ASC, a.created_at ASC";
        let mut albums = Vec::new();
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map(rusqlite::params![kind.as_str()], Self::album_from_row)
            {
                for album in iter.flatten() {
                    albums.push(album);
                }
            }
        }
        self.resolve_album_metrics(&mut albums);
        albums
    }

    /// Batch-fetch cover locations for many albums in a single query.
    /// Returns a map from album_id → cover photo filesystem path.
    fn album_cover_locations_batch(
        &self,
        albums: &[Album],
    ) -> std::collections::HashMap<String, (Option<String>, Option<String>)> {
        use std::collections::HashMap;
        let mut map = HashMap::new();
        let cover_ids: Vec<String> = albums
            .iter()
            .filter_map(|a| a.cover_photo_id.clone())
            .collect();
        if cover_ids.is_empty() {
            return map;
        }
        // Pre-populate with (None, None) so albums without covers are represented.
        for a in albums {
            map.insert(a.id.clone(), (None, None));
        }
        let placeholders: Vec<String> = cover_ids
            .iter()
            .enumerate()
            .map(|(i, _)| format!("?{}", i + 1))
            .collect();
        let sql = format!(
            "SELECT id, location, encoded FROM photo WHERE id IN ({})",
            placeholders.join(",")
        );
        if let Ok(mut stmt) = self.connection.prepare(&sql) {
            if let Ok(iter) = stmt.query_map(rusqlite::params_from_iter(cover_ids.iter()), |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1).ok(),
                    row.get::<_, Option<String>>(2).ok().flatten(),
                ))
            }) {
                // Build a reverse map: photo_id → album_id.
                let photo_to_album: HashMap<String, String> = albums
                    .iter()
                    .filter_map(|a| a.cover_photo_id.as_ref().map(|c| (c.clone(), a.id.clone())))
                    .collect();
                for row in iter.flatten() {
                    if let Some(album_id) = photo_to_album.get(&row.0) {
                        map.insert(album_id.clone(), (Some(row.1.unwrap_or_default()), row.2));
                    }
                }
            }
        }
        map
    }

    /// Turn one qualified cluster of photos into a trip: a display name, a
    /// `from|to` date range, and the photo ids. Returns None for clusters that
    /// are too small (fewer than `TRIP_MIN_PHOTOS`).
    fn finalize_trip(&self, acc: &TripAcc) -> Option<(String, String, Vec<String>)> {
        if acc.photos.len() < TRIP_MIN_PHOTOS {
            return None;
        }
        let date_from = day_index_to_date(acc.first_day)?;
        let date_to = day_index_to_date(acc.last_day)?;
        let loc_name = acc.display_name();
        let name = if loc_name.is_empty() {
            acc.date_range_name()
        } else {
            let year = &date_from[..4];
            format!("{loc_name} · {year}")
        };
        Some((name, format!("{date_from}|{date_to}"), acc.photos.clone()))
    }

    /// Recompute trips from photo timestamps and upsert them as `trip` albums
    /// under stable signatures (so re-scanning never duplicates a trip and
    /// manual edits to a trip's name survive). Returns the number of trips
    /// synced. Gaps of more than `TRIP_GAP_DAYS` between consecutive photos
    /// split trips; adjacent clusters that revisit the same country within
    /// `TRIP_MERGE_DAYS` are then folded into a single trip (Rome → Florence
    /// → Venice shows as one "Italy" trip). A cluster only qualifies when it
    /// has at least `TRIP_MIN_PHOTOS` photos and at least
    /// `TRIP_MIN_AWAY_PHOTOS` of them were taken away from the library's home
    /// place; date-only runs are not trips.
    pub fn sync_trips(&self) -> i64 {
        let mut rows: Vec<TripRow> = Vec::new();
        let sql = "SELECT p.id, p.created, COALESCE( \
            (SELECT pl.name FROM place pl WHERE pl.id = p.place_id LIMIT 1), ''), \
            p.latitude, p.longitude \
            FROM photo p WHERE p.created IS NOT NULL AND p.created != ''";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map([], |r| {
                let created: String = r.get(1)?;
                Ok((
                    r.get::<_, String>(0)?,
                    date_day_index(&created).unwrap_or(i64::MIN),
                    r.get::<_, String>(2).unwrap_or_default(),
                    r.get(3).ok(),
                    r.get(4).ok(),
                ))
            }) {
                for row in iter.flatten() {
                    if row.1 != i64::MIN {
                        rows.push(row);
                    }
                }
            }
        }
        rows.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));

        let home = detect_home_place(&rows);

        // Stage 1: cluster photos into time runs separated by large gaps.
        let mut time_clusters: Vec<Vec<TripRow>> = Vec::new();
        let mut current: Vec<TripRow> = Vec::new();
        let mut prev_day: Option<i64> = None;
        for row in rows {
            if let Some(prev) = prev_day {
                if row.1 - prev > TRIP_GAP_DAYS {
                    time_clusters.push(std::mem::take(&mut current));
                }
            }
            prev_day = Some(row.1);
            current.push(row);
        }
        if !current.is_empty() {
            time_clusters.push(current);
        }

        // Stage 2: fold adjacent clusters back together when they revisit the
        // same country within a short window (one trip spanning several cities).
        let mut merged: Vec<TripAcc> = Vec::new();
        for cluster in time_clusters {
            let acc = TripAcc::from_cluster(&cluster, home.as_ref());
            if let Some(prev) = merged.last_mut() {
                if acc.first_day - prev.last_day <= TRIP_MERGE_DAYS
                    && prev.shares_country_with(&acc)
                {
                    prev.merge(acc);
                    continue;
                }
            }
            merged.push(acc);
        }

        let mut trip_ids: Vec<String> = Vec::new();
        for acc in merged {
            if !acc.qualifies_as_trip() {
                continue;
            }
            let Some((name, range, _photo_ids)) = self.finalize_trip(&acc) else {
                continue;
            };
            let (date_from, date_to) = match range.split_once('|') {
                Some((f, t)) => (f.to_string(), t.to_string()),
                _ => continue,
            };
            let id = format!("trip:{date_from}:{date_to}");
            // Skip trips the user dismissed.
            let dismissed: bool = self
                .connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM dismissed_trip WHERE id = ?1)",
                    rusqlite::params![id],
                    |r| r.get(0),
                )
                .unwrap_or(false);
            if dismissed {
                continue;
            }
            trip_ids.push(id.clone());
            let rule = PhotoFilter {
                date_from: Some(date_from),
                // Inclusive end: `p.created <= ?` compares the full timestamp,
                // so append a late time to cover the whole final day.
                date_to: Some(format!("{date_to} 23:59:59")),
                order_by: Some("oldest".to_string()),
                ..PhotoFilter::default()
            };
            let rule_json = serde_json::to_string(&rule).unwrap_or_default();
            let _ = self.connection.execute(
                // `name` is only set on insert so a user rename survives resyncs.
                "INSERT INTO album(id, name, sort_order, kind, rule, created_at, updated_at) \
                 VALUES (?1, ?2, 1000000, 'trip', ?3, datetime('now'), datetime('now')) \
                 ON CONFLICT(id) DO UPDATE SET \
                 rule = excluded.rule, updated_at = datetime('now')",
                rusqlite::params![id, name, rule_json],
            );
        }

        // Drop trip rows whose signature no longer matches a current cluster.
        if trip_ids.is_empty() {
            let _ = self
                .connection
                .execute("DELETE FROM album WHERE kind = 'trip'", ());
        } else {
            let placeholders: Vec<String> = (1..=trip_ids.len()).map(|i| format!("?{i}")).collect();
            let sql = format!(
                "DELETE FROM album WHERE kind = 'trip' AND id NOT IN ({})",
                placeholders.join(",")
            );
            let _ = self
                .connection
                .execute(&sql, rusqlite::params_from_iter(trip_ids.iter()));
        }
        trip_ids.len() as i64
    }

    /// Full data for the Collections view: Favorites, Trash, People, Trips,
    /// Albums, Places, and Documents, in that order.
    pub fn get_album_sections(&self) -> Vec<AlbumSection> {
        use std::time::Instant;
        let t0 = Instant::now();
        let mut sections = Vec::new();

        // Favorites
        let fav_count = self.count_photos_filtered("", true, false, &PhotoFilter::default());
        tracing::info!("[perf] favorites count: {:?}", t0.elapsed());
        if fav_count > 0 {
            let fav_photos = self.get_favorite_photos(4);
            let items: Vec<AlbumSectionItem> = fav_photos
                .into_iter()
                .map(|p| AlbumSectionItem {
                    id: p.id.clone(),
                    name: "Favorites".to_string(),
                    count: fav_count,
                    cover_encoded: if p.encoded.is_empty() {
                        None
                    } else {
                        Some(p.encoded.clone())
                    },
                    cover_location: Some(p.location.clone()),
                    cover_crop: None,
                    kind: "favorites".to_string(),
                    album: None,
                })
                .collect();
            sections.push(AlbumSection {
                id: "favorites".to_string(),
                items,
            });
        }

        // Trash — show a real trashed photo as the section cover instead of
        // just an icon.
        let trash_count = self.count_trash();
        tracing::info!("[perf] trash count: {:?}", t0.elapsed());

        if trash_count > 0 {
            let trash_photos = self.list_trash(1);
            let cover = trash_photos.first();
            sections.push(AlbumSection {
                id: "trash".to_string(),
                items: vec![AlbumSectionItem {
                    id: "trash".to_string(),
                    name: "Trash".to_string(),
                    count: trash_count,
                    cover_encoded: cover.and_then(|p| {
                        if p.encoded.is_empty() {
                            None
                        } else {
                            Some(p.encoded.clone())
                        }
                    }),
                    cover_location: cover.map(|p| p.location.clone()),
                    cover_crop: None,
                    kind: "trash".to_string(),
                    album: None,
                }],
            });
        }

        // People
        let people: Vec<AlbumSectionItem> = self
            .get_search_people(20)
            .into_iter()
            .map(|p| AlbumSectionItem {
                id: format!("person:{}", p.id),
                name: p.name,
                count: p.photo_count,
                cover_encoded: p.encoded.clone(),
                cover_location: None,
                cover_crop: p.representative_crop,
                kind: "person".to_string(),
                album: None,
            })
            .collect();
        tracing::info!("[perf] people ({}): {:?}", people.len(), t0.elapsed());
        if !people.is_empty() {
            sections.push(AlbumSection {
                id: "people".to_string(),
                items: people,
            });
        }

        // Trips — read persisted trip albums
        let mut trip_albums = self.list_albums_by_kind(AlbumKind::Trip);
        let trip_covers = self.album_cover_locations_batch(&trip_albums);
        let mut trips: Vec<AlbumSectionItem> = trip_albums
            .drain(..)
            .map(|album| {
                let (cover_location, cover_encoded) =
                    trip_covers.get(&album.id).cloned().unwrap_or_default();
                AlbumSectionItem {
                    id: album.id.clone(),
                    name: album.name.clone(),
                    count: album.item_count,
                    cover_encoded,
                    cover_location,
                    cover_crop: None,
                    kind: "trip".to_string(),
                    album: Some(album),
                }
            })
            .collect();
        trips.sort_by_key(|item| trip_sort_key(&item.id));
        tracing::info!("[perf] trips ({}): {:?}", trips.len(), t0.elapsed());
        if !trips.is_empty() {
            sections.push(AlbumSection {
                id: "trips".to_string(),
                items: trips,
            });
        }

        // Smart albums — batch cover query
        let smart_albums = self.list_albums_by_kind(AlbumKind::Smart);
        let smart_covers = self.album_cover_locations_batch(&smart_albums);
        let smart: Vec<AlbumSectionItem> = smart_albums
            .into_iter()
            .map(|album| {
                let (cover_location, cover_encoded) =
                    smart_covers.get(&album.id).cloned().unwrap_or_default();
                AlbumSectionItem {
                    id: album.id.clone(),
                    name: album.name.clone(),
                    count: album.item_count,
                    cover_encoded,
                    cover_location,
                    cover_crop: None,
                    kind: "smart".to_string(),
                    album: Some(album),
                }
            })
            .collect();
        tracing::info!("[perf] smart albums: {:?}", t0.elapsed());
        if !smart.is_empty() {
            sections.push(AlbumSection {
                id: "smart".to_string(),
                items: smart,
            });
        }

        // Manual albums — batch cover query
        let manual_albums = self.list_albums_by_kind(AlbumKind::Manual);
        let manual_covers = self.album_cover_locations_batch(&manual_albums);
        let manual: Vec<AlbumSectionItem> = manual_albums
            .into_iter()
            .map(|album| {
                let (cover_location, cover_encoded) =
                    manual_covers.get(&album.id).cloned().unwrap_or_default();
                AlbumSectionItem {
                    id: album.id.clone(),
                    name: album.name.clone(),
                    count: album.item_count,
                    cover_encoded,
                    cover_location,
                    cover_crop: None,
                    kind: "manual".to_string(),
                    album: Some(album),
                }
            })
            .collect();
        tracing::info!("[perf] manual albums: {:?}", t0.elapsed());
        if !manual.is_empty() {
            sections.push(AlbumSection {
                id: "albums".to_string(),
                items: manual,
            });
        }

        // Places — no practical cap: show every place that has photos, matching
        // what the map shows. (The light query omits base64 covers, so a few
        // hundred rows are cheap.)
        let places = self.get_location_groups_light(1000);
        tracing::info!("[perf] places: {:?}", t0.elapsed());
        if !places.is_empty() {
            let items: Vec<AlbumSectionItem> = places
                .into_iter()
                .map(|g| AlbumSectionItem {
                    id: format!("location:{}", g.name),
                    name: g.name,
                    count: g.count,
                    cover_encoded: g.encoded.clone(),
                    cover_location: g.photo_location,
                    cover_crop: None,
                    kind: "location".to_string(),
                    album: None,
                })
                .collect();
            sections.push(AlbumSection {
                id: "places".to_string(),
                items,
            });
        }

        // Documents
        let doc_count = self.count_photos_filtered(
            "",
            false,
            false,
            &PhotoFilter {
                papers: true,
                ..Default::default()
            },
        );
        tracing::info!("[perf] documents: {:?}", t0.elapsed());
        if doc_count > 0 {
            let doc_photos = self.list_photos_filtered(
                "",
                0,
                6,
                false,
                false,
                &PhotoFilter {
                    papers: true,
                    ..Default::default()
                },
                false,
            );
            let items: Vec<AlbumSectionItem> = doc_photos
                .into_iter()
                .map(|p| AlbumSectionItem {
                    id: p.id.clone(),
                    name: "Document".to_string(),
                    count: 0,
                    cover_encoded: None,
                    cover_location: Some(p.location.clone()),
                    cover_crop: None,
                    kind: "document".to_string(),
                    album: None,
                })
                .collect();
            sections.push(AlbumSection {
                id: "documents".to_string(),
                items,
            });
        }

        tracing::info!(
            "[perf] get_album_sections TOTAL ({} sections): {:?}",
            sections.len(),
            t0.elapsed()
        );
        sections
    }

    /// Add photos to an album, appending them in position order. Duplicates are
    /// ignored (album_item PK is (album_id, photo_id)). The cover is updated to
    /// the last photo actually added.
    pub fn add_album_items(&self, album_id: &str, photo_ids: &[String]) -> Result<(), String> {
        let album_exists: bool = self
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM album WHERE id = ?1)",
                rusqlite::params![album_id],
                |r| r.get(0),
            )
            .unwrap_or(false);
        if !album_exists {
            return Err(format!("Album '{album_id}' does not exist"));
        }
        if let Ok(kind) = self.connection.query_row(
            "SELECT kind FROM album WHERE id = ?1",
            rusqlite::params![album_id],
            |r| r.get::<_, String>(0),
        ) {
            if AlbumKind::parse(&kind) != AlbumKind::Manual {
                return Err("Smart and trip albums are managed automatically".to_string());
            }
        }
        let mut max_position: i64 = self
            .connection
            .query_row(
                "SELECT COALESCE(MAX(position), 0) FROM album_item WHERE album_id = ?1",
                rusqlite::params![album_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let mut last_added: Option<String> = None;
        for photo_id in photo_ids {
            let inserted = self
                .connection
                .execute(
                    "INSERT OR IGNORE INTO album_item(album_id, photo_id, position) VALUES (?1, ?2, ?3)",
                    rusqlite::params![album_id, photo_id, max_position],
                )
                .map_err(|e| e.to_string())?;
            if inserted > 0 {
                max_position += 1;
                last_added = Some(photo_id.clone());
            }
        }
        if let Some(ref cover) = last_added {
            let _ = self.connection.execute(
                "UPDATE album SET cover_photo_id = ?1 WHERE id = ?2",
                rusqlite::params![cover, album_id],
            );
        }
        Ok(())
    }

    /// Remove photos from an album. If the current cover photo is removed, the
    /// most recently added remaining photo becomes the new cover.
    pub fn remove_album_items(&self, album_id: &str, photo_ids: &[String]) -> Result<(), String> {
        for photo_id in photo_ids {
            self.connection
                .execute(
                    "DELETE FROM album_item WHERE album_id = ?1 AND photo_id = ?2",
                    rusqlite::params![album_id, photo_id],
                )
                .map_err(|e| e.to_string())?;
        }
        let current_cover: Option<String> = self
            .connection
            .query_row(
                "SELECT cover_photo_id FROM album WHERE id = ?1",
                rusqlite::params![album_id],
                |r| r.get(0),
            )
            .ok()
            .flatten();
        if let Some(ref cover) = current_cover {
            if photo_ids.contains(cover) {
                let new_cover: Option<String> = self
                    .connection
                    .query_row(
                        "SELECT photo_id FROM album_item WHERE album_id = ?1 \
                         ORDER BY position DESC, added_at DESC LIMIT 1",
                        rusqlite::params![album_id],
                        |r| r.get(0),
                    )
                    .ok()
                    .flatten();
                let _ = self.connection.execute(
                    "UPDATE album SET cover_photo_id = ?1 WHERE id = ?2",
                    rusqlite::params![new_cover, album_id],
                );
            }
        }
        Ok(())
    }

    /// Reorder photos within an album. `ordered_ids` should contain the album's
    /// photo ids in the new order; ids not present in the album are ignored.
    pub fn reorder_album(&self, album_id: &str, ordered_ids: &[String]) -> Result<(), String> {
        for (position, photo_id) in ordered_ids.iter().enumerate() {
            self.connection
                .execute(
                    "UPDATE album_item SET position = ?1 WHERE album_id = ?2 AND photo_id = ?3",
                    rusqlite::params![position as i64, album_id, photo_id],
                )
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Paginated album contents. Manual albums use their stored item order;
    /// smart/trip albums compute membership from their rule on the fly.
    pub fn get_album_contents(&self, album_id: &str, offset: usize, limit: usize) -> Vec<Photo> {
        let Some(album) = self.get_album(album_id) else {
            return Vec::new();
        };
        if album.kind != AlbumKind::Manual {
            if let Some(filter) = Self::album_rule_filter(&album) {
                let query = filter.query.as_deref().unwrap_or("");
                let videos = filter.videos.unwrap_or(false);
                return self
                    .list_photos_filtered(query, offset, limit, false, videos, &filter, false);
            }
            return Vec::new();
        }
        let mut photos = Vec::new();
        let sql = "SELECT p.id, p.location, NULL AS encoded, p.latitude, p.longitude, p.created, \
            p.favorite, p.indexed, \
            p.caption, p.aesthetics_score, \
            s.clip, s.face, s.ocr, s.nsfw, s.aesthetics, s.yolo, s.blip, s.arcface, s.midas, \
            s.whisper, s.sam, s.superres, p.sync_needed, p.received, COALESCE(p.view_only, 0), COALESCE(p.last_opened, 0) \
            FROM photo p \
            JOIN album_item ai ON ai.photo_id = p.id \
            LEFT JOIN ai_status s ON p.id = s.photo_id \
            WHERE ai.album_id = ?3 \
            ORDER BY ai.position ASC, ai.added_at DESC \
            LIMIT ?1, ?2";
        if let Ok(mut stmt) = self.connection.prepare(sql) {
            if let Ok(iter) = stmt.query_map(
                rusqlite::params![offset as i64, limit as i64, album_id],
                |row| {
                    Ok(Photo {
                        id: row.get(0)?,
                        location: row.get(1)?,
                        encoded: String::new(),
                        created: row.get(5).unwrap_or_default(),
                        objects: HashMap::new(),
                        properties: HashMap::new(),
                        latitude: row.get(3).unwrap_or(0.0),
                        longitude: row.get(4).unwrap_or(0.0),
                        favorite: row.get(6).unwrap_or(false),
                        indexed: row.get(7).unwrap_or(0),
                        caption: row.get(8).ok(),
                        aesthetics_score: row.get(9).ok(),
                        ai_status: AiStatus {
                            clip: row.get(10).unwrap_or(0),
                            face: row.get(11).unwrap_or(0),
                            ocr: row.get(12).unwrap_or(0),
                            nsfw: row.get(13).unwrap_or(0),
                            aesthetics: row.get(14).unwrap_or(0),
                            yolo: row.get(15).unwrap_or(0),
                            blip: row.get(16).unwrap_or(0),
                            arcface: row.get(17).unwrap_or(0),
                            midas: row.get(18).unwrap_or(0),
                            whisper: row.get(19).unwrap_or(0),
                            sam: row.get(20).unwrap_or(0),
                            superres: row.get(21).unwrap_or(0),
                            ..Default::default()
                        },
                        sync_needed: row.get(22).unwrap_or(false),
                        received: row.get(23).unwrap_or(false),
                        view_only: row.get(24).unwrap_or(false),
                        #[allow(dead_code)]
                        last_opened: row.get(25).unwrap_or(0),
                    })
                },
            ) {
                for photo in iter.flatten() {
                    photos.push(photo);
                }
            }
        }
        self.enrich_objects(&mut photos);
        self.enrich_properties(&mut photos);
        photos
    }

    /// Number of items currently in an album (0 if the album does not exist).
    pub fn album_item_count(&self, album_id: &str) -> i64 {
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM album_item WHERE album_id = ?1",
                rusqlite::params![album_id],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicUsize, Ordering};
    static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn test_db() -> Database {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_test_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        Database::new(&dir.display().to_string())
    }

    fn insert_trip_photo(
        db: &Database,
        id: &str,
        created: &str,
        place: Option<&str>,
        coordinates: Option<(f64, f64)>,
        aesthetics: f64,
    ) {
        let (latitude, longitude) = match coordinates {
            Some((lat, lon)) => (Some(lat), Some(lon)),
            None => (None, None),
        };
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded, aesthetics_score, \
                 latitude, longitude) VALUES (?1, ?2, ?3, '', ?4, ?5, ?6)",
                rusqlite::params![
                    id,
                    format!("/{id}.jpg"),
                    created,
                    aesthetics,
                    latitude,
                    longitude
                ],
            )
            .unwrap();
        if let Some(name) = place {
            db.connection
                .execute(
                    "INSERT INTO place (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                    rusqlite::params![name],
                )
                .unwrap();
            db.connection
                .execute(
                    "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = ?1) WHERE id = ?2",
                    rusqlite::params![name, id],
                )
                .unwrap();
        }
    }

    #[test]
    fn test_database_creation() {
        let db = test_db();
        let (photos, videos) = db.get_media_counts();
        assert!(photos >= 0);
        assert!(videos >= 0);
    }

    #[test]
    fn wipe_all_data_succeeds_with_foreign_key_references() {
        let db = test_db();
        insert_trip_photo(
            &db,
            "p1",
            "2026-01-01",
            Some("Paris, France"),
            Some((48.8566, 2.3522)),
            0.5,
        );
        assert!(db.has_any_photos());

        db.wipe_all_data().unwrap();

        assert!(!db.has_any_photos());
        assert!(db.list_directories().is_empty());
    }

    #[test]
    fn test_fresh_install_schema_version() {
        let db = test_db();
        let v: i64 = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, DB_SCHEMA_VERSION as i64);
        for t in [
            "tag",
            "place",
            "camera_make",
            "camera_model",
            "meta_key",
            "meta_value",
            "photo_tag",
            "photo_meta",
            "transcript",
            "ocr",
            "fts_caption",
            "fts_ocr",
            "fts_transcript",
            "fts_tag",
            "fts_place",
            "fts_person",
            "fts_location",
        ] {
            let n: i64 = db
                .connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view') AND name=?1",
                    [t],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "missing schema object {t}");
        }
        let migrations = schema_migrations();
        assert!(!migrations.is_empty());
        assert_eq!(migrations.last().unwrap().0, DB_SCHEMA_VERSION);
        for (version, _) in &migrations {
            assert!(*version <= DB_SCHEMA_VERSION, "migration ahead of version");
        }
    }

    #[test]
    fn test_migration_v2_backfills_name_indexes() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_test_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db = Database::new(&dir.display().to_string());

        db.connection
            .execute("INSERT INTO tag (name) VALUES ('beach')", ())
            .unwrap();
        db.connection
            .execute("INSERT INTO place (name) VALUES ('Tokyo, Japan')", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Ada Lovelace')",
                (),
            )
            .unwrap();

        // Simulate a v1 database: remove the v2 objects and roll the version
        // back, while leaving the source rows in place.
        db.connection
            .execute_batch(
                r#"
                DROP TRIGGER IF EXISTS fts_tag_ai;
                DROP TRIGGER IF EXISTS fts_tag_ad;
                DROP TRIGGER IF EXISTS fts_tag_au;
                DROP TRIGGER IF EXISTS fts_place_ai;
                DROP TRIGGER IF EXISTS fts_place_ad;
                DROP TRIGGER IF EXISTS fts_place_au;
                DROP TRIGGER IF EXISTS fts_person_ai;
                DROP TRIGGER IF EXISTS fts_person_ad;
                DROP TRIGGER IF EXISTS fts_person_au;
                DROP TABLE IF EXISTS fts_tag;
                DROP TABLE IF EXISTS fts_place;
                DROP TABLE IF EXISTS fts_person;
                PRAGMA user_version = 1;
                "#,
            )
            .unwrap();
        drop(db);

        let db = Database::new(&dir.display().to_string());
        let version: i64 = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, DB_SCHEMA_VERSION as i64);
        for (sql, label) in [
            (
                "SELECT COUNT(*) FROM fts_tag WHERE fts_tag MATCH 'beach'",
                "tag",
            ),
            (
                "SELECT COUNT(*) FROM fts_place WHERE fts_place MATCH 'tokyo'",
                "place",
            ),
            (
                "SELECT COUNT(*) FROM fts_person WHERE fts_person MATCH 'lovelace'",
                "person",
            ),
        ] {
            let count: i64 = db.connection.query_row(sql, [], |r| r.get(0)).unwrap();
            assert!(count > 0, "migration did not backfill {label} index");
        }
    }

    #[test]
    fn test_migration_v1_backfills_external_content_fts() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_test_v1_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db = Database::new(&dir.display().to_string());

        // Insert source rows directly into content tables (simulating a
        // pre-FTS database where rows were added before FTS indexes existed).
        db.connection
            .execute(
                "INSERT INTO photo (id, location, caption, created) VALUES ('p1', '/a/img.jpg', 'sunset at the beach', '2026-01-01')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO ocr (photo_id, n, text) VALUES ('p1', 0, 'VACATION PHOTOS 2026')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO transcript (photo_id, text) VALUES ('p1', 'a video about beaches')",
                (),
            )
            .unwrap();

        // Simulate a v1 database: drop the external-content FTS5 tables and
        // their triggers, then roll user_version back to 1. On reopen,
        // migration v2 recreates them and runs 'rebuild' to backfill.
        db.connection
            .execute_batch(
                r#"
            DROP TRIGGER IF EXISTS fts_caption_ai;
            DROP TRIGGER IF EXISTS fts_caption_ad;
            DROP TRIGGER IF EXISTS fts_caption_au;
            DROP TRIGGER IF EXISTS fts_ocr_ai;
            DROP TRIGGER IF EXISTS fts_ocr_ad;
            DROP TRIGGER IF EXISTS fts_ocr_au;
            DROP TRIGGER IF EXISTS fts_transcript_ai;
            DROP TRIGGER IF EXISTS fts_transcript_ad;
            DROP TRIGGER IF EXISTS fts_transcript_au;
            DROP TABLE IF EXISTS fts_caption;
            DROP TABLE IF EXISTS fts_ocr;
            DROP TABLE IF EXISTS fts_transcript;
            PRAGMA user_version = 1;
            "#,
            )
            .unwrap();
        drop(db);

        // Reopen: migration v2 runs, recreating fts_caption/fts_ocr/fts_transcript
        // and backfilling them from the content tables.
        let db = Database::new(&dir.display().to_string());
        let version: i64 = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, DB_SCHEMA_VERSION as i64);
        for (sql, label) in [
            (
                "SELECT COUNT(*) FROM fts_caption WHERE fts_caption MATCH 'sunset'",
                "caption",
            ),
            (
                "SELECT COUNT(*) FROM fts_ocr WHERE fts_ocr MATCH 'vacation'",
                "ocr",
            ),
            (
                "SELECT COUNT(*) FROM fts_transcript WHERE fts_transcript MATCH 'beaches'",
                "transcript",
            ),
        ] {
            let count: i64 = db.connection.query_row(sql, [], |r| r.get(0)).unwrap();
            assert!(count > 0, "migration v2 did not backfill {label} index");
        }
    }

    #[test]
    fn test_legacy_pre_normalize_db_replaced_on_open() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_legacy_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("siegu.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "CREATE TABLE object (id INTEGER PRIMARY KEY, photo_id TEXT, class TEXT, probability REAL);
                 CREATE TABLE properties (photo_id TEXT, key TEXT, value TEXT);
                 INSERT INTO properties VALUES ('p1', 'Make', 'Nikon');",
            )
            .unwrap();
        }
        let db = Database::new(&dir.display().to_string());
        assert!(
            dir.join("siegu.db.pre-normalize").exists(),
            "legacy file must be parked, not lost"
        );
        let _ = db.get_media_counts();

        let v: i64 = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, DB_SCHEMA_VERSION as i64, "replaced db is normalized");
        let n: i64 = db
            .connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name IN ('object','properties')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0, "legacy tables absent from active db");
        let legacy = Connection::open(dir.join("siegu.db.pre-normalize")).unwrap();
        let rows: i64 = legacy
            .query_row("SELECT COUNT(*) FROM properties", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1, "parked file keeps legacy data");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_normalized_database_is_not_replaced() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_norm_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        {
            let db = Database::new(&dir.display().to_string());
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created) VALUES ('k1','/a.jpg','2024-01-01')",
                    (),
                )
                .unwrap();
        }
        let db = Database::new(&dir.display().to_string());
        assert!(
            !dir.join("siegu.db.pre-normalize").exists(),
            "normalized db must not be replaced"
        );
        let n: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM photo WHERE id='k1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "data survives reopen over same file");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[should_panic(expected = "database schema migration v2 failed")]
    fn test_failed_migration_is_fatal_and_rolls_back() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_failmig_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let path = dir.join("siegu.db");
        {
            let conn = Connection::open(&path).unwrap();
            // user_version 0 with a `tag` table whose shape conflicts with
            // the schema (no `name` column). Migration v1 is idempotent, so
            // the failure surfaces when v2 builds the FTS index over it;
            // either way a failed migration is fatal, never half-applied.
            conn.execute_batch("CREATE TABLE tag (id INTEGER PRIMARY KEY);")
                .unwrap();
        }
        let _ = Database::new(&dir.display().to_string());
    }

    #[test]
    fn test_concurrent_first_open_replaces_legacy_exactly_once() {
        // Same window as the fresh-install race, but with a pre-normalization
        // DB: every startup thread must survive, and exactly one clean install
        // must win (no replays, no panics, legacy parked, schema at v1).
        use std::sync::mpsc;
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_concleg_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        {
            let conn = Connection::open(dir.join("siegu.db")).unwrap();
            conn.execute_batch("CREATE TABLE object (id INTEGER PRIMARY KEY);")
                .unwrap();
        }
        let (tx, rx) = mpsc::channel();
        let thread_count = 8;
        for _ in 0..thread_count {
            let tx = tx.clone();
            let dir = dir.display().to_string();
            std::thread::spawn(move || {
                let _db = Database::new(&dir);
                tx.send(()).unwrap();
            });
        }
        drop(tx);
        for _ in 0..thread_count {
            rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        }
        assert!(dir.join("siegu.db.pre-normalize").exists());
        let db = Database::new(&dir.display().to_string());
        let v: i64 = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, DB_SCHEMA_VERSION as i64);
        let has_object: bool = db
            .connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name='object')",
                [],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
            == 1;
        assert!(!has_object, "clean install must drop legacy tables");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_concurrent_first_open_migrates_exactly_once() {
        // The app opens the database from many startup threads at once; every
        // connection must come back with a usable, fully-migrated schema and
        // no thread may panic racing the initial migration.
        use std::sync::mpsc;
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_conc_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let (tx, rx) = mpsc::channel();
        let thread_count = 8;
        for _ in 0..thread_count {
            let tx = tx.clone();
            let dir = dir.display().to_string();
            std::thread::spawn(move || {
                let _db = Database::new(&dir);
                tx.send(()).unwrap();
            });
        }
        drop(tx);
        for _ in 0..thread_count {
            rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap();
        }
        let db = Database::new(&dir.display().to_string());
        let v: i64 = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, DB_SCHEMA_VERSION as i64);
        let _ = fs::remove_dir_all(&dir);
    }

    /// 512-d unit vector lying in the first two coordinates at the given angle
    /// (degrees). Dot products between two helpers are the cosine of the angle
    /// difference, which makes similarity relationships easy to see.
    fn unit_embed(deg: f32) -> Vec<f32> {
        let rad = deg.to_radians();
        let mut v = vec![0.0f32; 512];
        v[0] = rad.cos();
        v[1] = rad.sin();
        v
    }

    fn store_face_embed(db: &Database, person: &str, face: &str, deg: f32) {
        db.store_face(Face {
            photo_id: "p".to_string(),
            face_id: face.to_string(),
            crop_path: String::new(),
            encoded: String::new(),
            embedding: unit_embed(deg),
            person_id: Some(person.to_string()),
        });
    }

    #[test]
    fn test_merge_similar_anonymous_people_repairs_oversplit() {
        let db = test_db();

        // Group A = {25°, -25°, -20°}: every face is > 0.5 similar to every
        // other (max 50° apart). Group B = {50°}: 0.54 similar to A's averaged
        // centroid (> 0.5, so it must merge) yet < 0.5 similar to two of A's
        // faces. That is exactly the order-dependent oversplit produced by the
        // streaming per-photo assignment when it seeds a group from a single
        // face, and what the merge pass must repair.
        store_face_embed(&db, "A", "f1", 25.0);
        store_face_embed(&db, "A", "f2", -25.0);
        store_face_embed(&db, "A", "f3", -20.0);
        store_face_embed(&db, "B", "f4", 50.0);
        db.create_anonymous_people(&[
            ("A".to_string(), unit_embed(25.0)),
            ("B".to_string(), unit_embed(50.0)),
        ]);

        let (kept, dropped) =
            db.merge_similar_anonymous_people(&["A".to_string(), "B".to_string()], 0.5);

        assert_eq!(dropped, vec!["B".to_string()]);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, "A");
        assert_eq!(db.get_anonymous_people_groups().len(), 1);

        let grouped: Vec<Option<String>> = db
            .connection
            .prepare("SELECT person_id FROM faces")
            .unwrap()
            .query_map([], |r| r.get::<_, Option<String>>(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(grouped.len(), 4);
        assert!(grouped.iter().all(|p| p.as_deref() == Some("A")));
    }

    #[test]
    fn test_merge_similar_anonymous_people_never_touches_named() {
        let db = test_db();
        store_face_embed(&db, "A", "f1", 25.0);
        store_face_embed(&db, "B", "f4", 50.0);
        db.create_anonymous_people(&[
            ("A".to_string(), unit_embed(25.0)),
            ("B".to_string(), unit_embed(50.0)),
        ]);
        db.rename_person("B", "Bob");

        let (_, dropped) =
            db.merge_similar_anonymous_people(&["A".to_string(), "B".to_string()], 0.5);

        assert!(dropped.is_empty(), "named person must never be merged");
        // A stays its own anonymous group; B stays named with its own face.
        assert_eq!(db.get_anonymous_people_groups().len(), 1);
        let b_owner: Option<String> = db
            .connection
            .query_row(
                "SELECT person_id FROM faces WHERE face_id = 'f4'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(b_owner.as_deref(), Some("B"));
    }

    #[test]
    fn test_merge_similar_anonymous_people_single_candidate_noop() {
        let db = test_db();
        store_face_embed(&db, "A", "f1", 25.0);
        db.create_anonymous_people(&[("A".to_string(), unit_embed(25.0))]);

        let (kept, dropped) = db.merge_similar_anonymous_people(&["A".to_string()], 0.5);

        assert!(dropped.is_empty());
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].0, "A");
        assert_eq!(db.get_anonymous_people_groups().len(), 1);
    }

    #[test]
    fn test_view_only_lifecycle_and_eviction_candidates() {
        let db = test_db();
        let insert = |id: &str, received: i64, location: &str| {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, received) VALUES (?1, ?2, '2024-01-01', '', ?3)",
                    (id, location, received),
                )
                .unwrap();
        };
        // Two evictable peer files (old first), one own import.
        insert("peer-old", 1, "/tmp/old.jpg");
        insert("peer-new", 1, "/tmp/new.jpg");
        insert("own", 0, "/tmp/own.jpg");

        let candidates = db.list_eviction_candidates();
        let ids: Vec<&str> = candidates.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(ids, vec!["peer-old", "peer-new"]);

        // Opening the older one bumps it to the back of the LRU queue.
        db.touch_photo_opened("peer-old");
        let ids: Vec<String> = db
            .list_eviction_candidates()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, vec!["peer-new", "peer-old"]);

        // Marking view_only removes it from candidates; clearing restores it.
        db.mark_view_only("peer-new");
        let ids: Vec<String> = db
            .list_eviction_candidates()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(ids, vec!["peer-old"]);

        let photo = db
            .list_photos("", 0, 10, false, false)
            .into_iter()
            .find(|p| p.id == "own")
            .unwrap();
        assert!(!photo.view_only);

        db.clear_view_only("peer-new");
        let photo = db
            .list_photos("", 0, 10, false, false)
            .into_iter()
            .find(|p| p.id == "peer-new")
            .unwrap();
        assert!(!photo.view_only);
    }

    #[test]
    fn test_sync_trips_merges_same_country_clusters() {
        let db = test_db();
        let insert = |id: &str, created: &str, location: &str| {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded) VALUES (?1, ?2, ?3, '')",
                    (id, format!("/{id}.jpg"), created),
                )
                .unwrap();
            db.connection
                .execute(
                    "INSERT INTO place (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                    (location,),
                )
                .unwrap();
            db.connection
                .execute(
                    "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = ?1) WHERE id = ?2",
                    (location, id),
                )
                .unwrap();
        };
        // Rome June 1–3, then Florence June 8–10: 5-day gap, same country.
        for (i, day) in [1, 2, 3].iter().enumerate() {
            insert(
                &format!("r{i}"),
                &format!("2023-06-{day:02} 10:00:00"),
                "Rome, Italy",
            );
        }
        for (i, day) in [8, 9, 10].iter().enumerate() {
            insert(
                &format!("f{i}"),
                &format!("2023-06-{day:02} 10:00:00"),
                "Florence, Italy",
            );
        }
        // Tokyo months later: a separate trip.
        for (i, day) in [1, 2, 3].iter().enumerate() {
            insert(
                &format!("t{i}"),
                &format!("2023-09-{day:02} 10:00:00"),
                "Tokyo, Japan",
            );
        }

        assert_eq!(db.sync_trips(), 2);
        let trips = db.list_albums_by_kind(AlbumKind::Trip);
        let mut names: Vec<&str> = trips.iter().map(|a| a.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, vec!["Italy · 2023", "Tokyo, Japan · 2023"]);
        let italy = trips.iter().find(|a| a.name == "Italy · 2023").unwrap();
        assert_eq!(italy.item_count, 6);
    }

    #[test]
    fn test_sync_trips_keeps_different_countries_separate() {
        let db = test_db();
        let insert = |id: &str, created: &str, location: &str| {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded) VALUES (?1, ?2, ?3, '')",
                    (id, format!("/{id}.jpg"), created),
                )
                .unwrap();
            db.connection
                .execute(
                    "INSERT INTO place (name) VALUES (?1) ON CONFLICT(name) DO NOTHING",
                    (location,),
                )
                .unwrap();
            db.connection
                .execute(
                    "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = ?1) WHERE id = ?2",
                    (location, id),
                )
                .unwrap();
        };
        for (i, day) in [1, 2, 3].iter().enumerate() {
            insert(
                &format!("r{i}"),
                &format!("2023-06-{day:02} 10:00:00"),
                "Rome, Italy",
            );
        }
        // Same window, different country: must stay a separate trip.
        for (i, day) in [8, 9, 10].iter().enumerate() {
            insert(
                &format!("p{i}"),
                &format!("2023-06-{day:02} 10:00:00"),
                "Paris, France",
            );
        }

        assert_eq!(db.sync_trips(), 2);
        let trips = db.list_albums_by_kind(AlbumKind::Trip);
        let mut names: Vec<&str> = trips.iter().map(|a| a.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, vec!["Paris, France · 2023", "Rome, Italy · 2023"]);
    }

    #[test]
    fn test_trip_cover_prefers_highest_aesthetics() {
        let db = test_db();
        for (id, aesthetics) in [("p1", 0.2f64), ("p2", 0.5), ("p3", 0.9)] {
            insert_trip_photo(
                &db,
                id,
                "2023-06-01 10:00:00",
                Some("Rome, Italy"),
                Some((41.9028, 12.4964)),
                aesthetics,
            );
        }
        // Two photos away from the dominant home place make this a trip.
        for (id, day, aesthetics) in [("p4", 4, 0.1f64), ("p5", 5, 0.2)] {
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                Some("Florence, Italy"),
                Some((43.7696, 11.2558)),
                aesthetics,
            );
        }

        assert_eq!(db.sync_trips(), 1);
        let trips = db.list_albums_by_kind(AlbumKind::Trip);
        assert_eq!(trips.len(), 1);
        assert_eq!(trips[0].cover_photo_id.as_deref(), Some("p3"));
    }

    #[test]
    fn test_sync_trips_dismissed_trip_is_skipped() {
        let db = test_db();
        for (id, day) in [("d1", 1), ("d2", 2), ("d3", 3)] {
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                Some("Home, Test"),
                Some((0.0, 0.0)),
                0.5,
            );
        }
        for (id, day) in [("a1", 4), ("a2", 5)] {
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                Some("Away, Test"),
                Some((10.0, 10.0)),
                0.5,
            );
        }

        assert_eq!(db.sync_trips(), 1);
        let id = db.list_albums_by_kind(AlbumKind::Trip)[0].id.clone();
        db.connection
            .execute("INSERT INTO dismissed_trip (id) VALUES (?1)", [&id])
            .unwrap();
        assert_eq!(db.sync_trips(), 0);
        assert!(db.list_albums_by_kind(AlbumKind::Trip).is_empty());
    }

    #[test]
    fn test_sync_trips_ignores_runs_without_location() {
        let db = test_db();
        for (id, day) in [("n1", 1), ("n2", 2), ("n3", 3)] {
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                None,
                None,
                0.5,
            );
        }

        assert_eq!(db.sync_trips(), 0);
        assert!(db.list_albums_by_kind(AlbumKind::Trip).is_empty());
    }

    #[test]
    fn test_sync_trips_ignores_single_place_library() {
        let db = test_db();
        for (id, day) in [("h1", 1), ("h2", 2), ("h3", 3)] {
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                Some("Home, Test"),
                Some((0.0, 0.0)),
                0.5,
            );
        }

        assert_eq!(db.sync_trips(), 0);
        assert!(db.list_albums_by_kind(AlbumKind::Trip).is_empty());
    }

    #[test]
    fn test_sync_trips_requires_enough_photos_away_from_home() {
        let db = test_db();
        for (id, day) in [("h1", 1), ("h2", 2), ("h3", 3)] {
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                Some("Home, Test"),
                Some((0.0, 0.0)),
                0.5,
            );
        }
        insert_trip_photo(
            &db,
            "a1",
            "2023-06-04 10:00:00",
            Some("Away, Test"),
            Some((10.0, 10.0)),
            0.5,
        );
        assert_eq!(db.sync_trips(), 0);

        insert_trip_photo(
            &db,
            "a2",
            "2023-06-05 10:00:00",
            Some("Away, Test"),
            Some((10.0, 10.0)),
            0.5,
        );
        assert_eq!(db.sync_trips(), 1);
    }

    #[test]
    fn test_sync_trips_uses_coordinates_to_ignore_nearby_places() {
        let db = test_db();
        for (id, day) in [("h1", 1), ("h2", 2), ("h3", 3)] {
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                Some("Home, Test"),
                Some((0.0, 0.0)),
                0.5,
            );
        }
        for (id, day) in [("n1", 4), ("n2", 5)] {
            // Different label, but only ~55 metres away: still home.
            insert_trip_photo(
                &db,
                id,
                &format!("2023-06-{day:02} 10:00:00"),
                Some("Nearby, Test"),
                Some((0.0005, 0.0)),
                0.5,
            );
        }

        assert_eq!(db.sync_trips(), 0);
        assert!(db.list_albums_by_kind(AlbumKind::Trip).is_empty());
    }

    #[test]
    fn test_state_set_get() {
        let db = test_db();
        let mut state = HashMap::new();
        state.insert("theme".to_string(), "dark".to_string());
        state.insert("tier".to_string(), "paid".to_string());
        db.set_state(state);

        let config = db.get_state();
        assert_eq!(config.get("theme").unwrap(), "dark");
        assert_eq!(config.get("tier").unwrap(), "paid");
    }

    #[test]
    fn test_state_overwrite() {
        let db = test_db();
        let mut state = HashMap::new();
        state.insert("theme".to_string(), "dark".to_string());
        db.set_state(state);

        let mut state2 = HashMap::new();
        state2.insert("theme".to_string(), "light".to_string());
        db.set_state(state2);

        let config = db.get_state();
        assert_eq!(config.get("theme").unwrap(), "light");
    }

    // ── Person-based live sharing (issue #17, paid tier) ──────────────────

    fn person_share_fixture(db: &Database) -> (String, String, String) {
        // Two people (A and B) and one linked recipient device.
        let person_a = db.create_anonymous_person(&[0.1; 128]);
        let person_b = db.create_anonymous_person(&[0.2; 128]);
        db.upsert_peer_device(&PeerDevice {
            device_id: "grandma-device".to_string(),
            name: "Grandma".to_string(),
            ip: "192.168.1.50".to_string(),
            port: 35225,
            device_type: "desktop".to_string(),
            os: "macOS".to_string(),
            models_enabled: vec![],
            protocol_version: 2,
            storage_used: 0,
            storage_capacity: 0,
            last_seen: "2026-01-01".to_string(),
            photo_count: 0,
            video_count: 0,
            remote_photo_count: 0,
            remote_video_count: 0,
        });
        (person_a, person_b, "grandma-device".to_string())
    }

    fn insert_share_photo(db: &Database, id: &str) {
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded, received) VALUES (?1, ?2, '2026-01-01', '', 0)",
                rusqlite::params![id, format!("/tmp/{id}.jpg")],
            )
            .unwrap();
    }

    fn store_share_face(db: &Database, photo_id: &str, face_id: &str, person_id: &str) {
        db.store_face(Face {
            photo_id: photo_id.to_string(),
            face_id: face_id.to_string(),
            crop_path: String::new(),
            encoded: String::new(),
            embedding: vec![0.0; 128],
            person_id: Some(person_id.to_string()),
        });
    }

    #[test]
    fn test_person_share_migration_v4_tables_exist() {
        let db = test_db();
        let v: i64 = db
            .connection
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(v, DB_SCHEMA_VERSION as i64);
        for table in ["shared_scope", "person_share_pending"] {
            let n: i64 = db
                .connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "migration v4 table {table} missing");
        }
    }

    #[test]
    fn test_person_share_create_list_revoke() {
        let db = test_db();
        let (person_a, _person_b, device) = person_share_fixture(&db);

        let share_id = db
            .create_person_share(&person_a, &device)
            .expect("create share");
        let shares = db.list_person_shares();
        assert_eq!(shares.len(), 1);
        assert_eq!(shares[0].id, share_id);
        assert_eq!(shares[0].person_id, person_a);
        assert_eq!(shares[0].recipient_device_id, device);
        assert!(shares[0].active);
        assert_eq!(shares[0].recipient_name.as_deref(), Some("Grandma"));

        // A duplicate active share for the same person + recipient is an error.
        assert!(db.create_person_share(&person_a, &device).is_err());

        // Revoke: the share is listed inactive and its pending rows are gone.
        assert!(db.revoke_person_share(share_id).unwrap());
        assert!(db.list_active_person_shares().is_empty());
        assert!(!db.list_person_shares()[0].active);
        assert!(db.list_pending_person_pushes().is_empty());

        // Revoking an unknown id is a clean false, not an error.
        assert!(!db.revoke_person_share(9999).unwrap());

        // Re-activating the same person + recipient reuses the row.
        let again = db
            .create_person_share(&person_a, &device)
            .expect("re-activate share");
        assert_eq!(again, share_id);
        assert_eq!(db.list_active_person_shares().len(), 1);
    }

    #[test]
    fn test_person_share_requires_known_person_and_device() {
        let db = test_db();
        let (person_a, _person_b, device) = person_share_fixture(&db);

        assert!(db
            .create_person_share("no-such-person", &device)
            .unwrap_err()
            .contains("unknown person"));
        assert!(db
            .create_person_share(&person_a, "no-such-device")
            .unwrap_err()
            .contains("unknown recipient device"));
    }

    #[test]
    fn test_person_share_match_hook_only_matching_person() {
        let db = test_db();
        let (person_a, person_b, device) = person_share_fixture(&db);
        insert_share_photo(&db, "photo_a");
        insert_share_photo(&db, "photo_b");
        store_share_face(&db, "photo_a", "face_a", &person_a);
        store_share_face(&db, "photo_b", "face_b", &person_b);

        let share_id = db.create_person_share(&person_a, &device).unwrap();
        // Backfill queued photo_a (already indexed) but not photo_b.
        let pending = db.list_pending_person_pushes();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].photo_id, "photo_a");

        // The match hook: a newly indexed photo of A queues, of B does not.
        db.clear_pending_person_push(share_id, "photo_a");
        assert_eq!(db.enqueue_person_share_pushes("photo_a"), vec![share_id]);
        assert!(db.enqueue_person_share_pushes("photo_b").is_empty());
        let pending = db.list_pending_person_pushes();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].photo_id, "photo_a");
        assert_eq!(pending[0].recipient_device_id, device);
    }

    #[test]
    fn test_person_share_backfill_enqueues_existing_photos() {
        let db = test_db();
        let (person_a, person_b, device) = person_share_fixture(&db);
        insert_share_photo(&db, "old_a1");
        insert_share_photo(&db, "old_a2");
        insert_share_photo(&db, "old_b1");
        store_share_face(&db, "old_a1", "f1", &person_a);
        store_share_face(&db, "old_a2", "f2", &person_a);
        store_share_face(&db, "old_b1", "f3", &person_b);

        db.create_person_share(&person_a, &device).unwrap();
        let mut queued: Vec<String> = db
            .list_pending_person_pushes()
            .into_iter()
            .map(|p| p.photo_id)
            .collect();
        queued.sort();
        assert_eq!(queued, vec!["old_a1".to_string(), "old_a2".to_string()]);

        // The person-scoped manifest lists only A's photos.
        let photos = db.get_person_share_photos(&person_a);
        let mut ids: Vec<String> = photos.into_iter().map(|p| p.id).collect();
        ids.sort();
        assert_eq!(ids, vec!["old_a1".to_string(), "old_a2".to_string()]);
        // And no embedding ever rides along: the wire faces are a JSON array
        // of {face_id, crop_path, encoded, person_id} — no embedding key.
        let info = db.get_photo_sync_info_by_id("old_a1").unwrap();
        assert!(
            !info.faces.contains("embedding"),
            "embeddings must never ride along: {}",
            info.faces
        );
        let faces: Vec<serde_json::Value> =
            serde_json::from_str(&info.faces).expect("faces JSON parses");
        assert_eq!(faces.len(), 1);
        assert_eq!(faces[0]["person_id"].as_str(), Some(person_a.as_str()));
    }

    #[test]
    fn test_person_share_revoke_stops_future_pushes() {
        let db = test_db();
        let (person_a, _person_b, device) = person_share_fixture(&db);
        insert_share_photo(&db, "photo_a");
        store_share_face(&db, "photo_a", "face_a", &person_a);

        let share_id = db.create_person_share(&person_a, &device).unwrap();
        assert_eq!(db.list_pending_person_pushes().len(), 1);
        db.revoke_person_share(share_id).unwrap();

        // A newly indexed photo of A after revocation queues nothing.
        assert!(db.enqueue_person_share_pushes("photo_a").is_empty());
        assert!(db.list_pending_person_pushes().is_empty());
        assert!(db.person_shares_for_photo("photo_a").is_empty());
    }

    #[test]
    fn test_add_list_remove_directory() {
        let db = test_db();
        db.add_directory("/home/test/photos");
        db.add_directory("/home/test/videos");

        let dirs = db.list_directories();
        assert!(dirs.contains(&"/home/test/photos".to_string()));
        assert!(dirs.contains(&"/home/test/videos".to_string()));

        db.remove_directory("/home/test/photos".to_string());
        let dirs = db.list_directories();
        assert!(!dirs.contains(&"/home/test/photos".to_string()));
        assert!(dirs.contains(&"/home/test/videos".to_string()));
    }

    #[test]
    fn test_check_integrity() {
        let db = test_db();
        assert!(db.check_integrity().unwrap_or(false));
    }

    #[test]
    fn verify_integrity_passes_on_a_healthy_database() {
        let db = test_db();
        db.verify_integrity("test siegu.db")
            .expect("a healthy database passes the integrity check");
    }

    #[test]
    fn verify_integrity_fails_on_a_truncated_database() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_trunc_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        {
            let db = Database::new(&dir.display().to_string());
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created) VALUES ('t1','/t.jpg','2024-01-01')",
                    (),
                )
                .unwrap();
        }
        // Truncate the file to its 100-byte header: the page data is gone,
        // so any read — including the integrity check — must fail instead
        // of reporting a healthy library. Drop the WAL sidecars first so
        // the check reads only the truncated main file.
        let path = dir.join("siegu.db");
        let _ = fs::remove_file(dir.join("siegu.db-wal"));
        let _ = fs::remove_file(dir.join("siegu.db-shm"));
        let file = fs::OpenOptions::new().write(true).open(&path).unwrap();
        file.set_len(100).unwrap();
        drop(file);
        let conn = Connection::open(&path).unwrap();
        let db = Database { connection: conn };
        assert!(
            db.verify_integrity(&path.display().to_string()).is_err(),
            "a truncated database must fail the integrity check"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_creates_a_backup_before_a_schema_migration() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_migbak_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        {
            // A current-schema library, then rewind its version so the next
            // open has a migration (v2) to run.
            let db = Database::new(&dir.display().to_string());
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created) VALUES ('m1','/m.jpg','2024-01-01')",
                    (),
                )
                .unwrap();
            db.connection
                .pragma_update(None, "user_version", 1)
                .unwrap();
        }
        assert!(
            !dir.join("backups").exists(),
            "no backup before the migration"
        );
        let db = Database::open(&dir.display().to_string()).expect("migration opens");
        let backups_dir = dir.join("backups");
        let backups: Vec<_> = fs::read_dir(&backups_dir)
            .expect("backups dir exists after a migration")
            .flatten()
            .map(|entry| entry.path())
            .collect();
        assert_eq!(backups.len(), 1, "exactly one pre-migration backup is made");
        assert!(
            backups[0]
                .file_name()
                .unwrap()
                .to_string_lossy()
                .contains("pre-migration"),
            "backup is labelled pre-migration: {}",
            backups[0].display()
        );
        // The backup holds the pre-migration file: schema v1, photo intact.
        let backup_conn = Connection::open(&backups[0]).unwrap();
        let version: i64 = backup_conn
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1, "backup predates the migration");
        let n: i64 = backup_conn
            .query_row("SELECT COUNT(*) FROM photo WHERE id='m1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "backup keeps the pre-migration data");
        // And the live library migrated and kept the photo.
        let n: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM photo WHERE id='m1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "migrated library keeps its data");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_does_not_back_up_a_database_that_needs_no_migration() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_nobak_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let _db = Database::new(&dir.display().to_string());
        // Reopening a current-schema library performs no migration, so no
        // backup is written (backups are only for pre-migration state).
        let _db = Database::open(&dir.display().to_string()).expect("reopen opens");
        assert!(
            !dir.join("backups").exists(),
            "no backup without a migration"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backups_are_pruned_to_the_most_recent_three() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_prune_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let config = dir.display().to_string();
        let db = Database::new(&config);
        for _ in 0..5 {
            assert!(
                db.create_backup(&config, "test").is_some(),
                "each backup is created"
            );
        }
        let kept: Vec<_> = fs::read_dir(dir.join("backups"))
            .expect("backups dir exists")
            .flatten()
            .map(|entry| entry.path())
            .collect();
        assert_eq!(
            kept.len(),
            Database::MAX_BACKUPS,
            "only the newest {} backups are kept, found {}",
            Database::MAX_BACKUPS,
            kept.len()
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_from_a_backup_recovers_the_library() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_restore_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let config = dir.display().to_string();
        let backup = {
            let db = Database::new(&config);
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created) VALUES ('r1','/r.jpg','2024-01-01')",
                    (),
                )
                .unwrap();
            db.create_backup(&config, "test")
                .expect("backup is created")
        };
        // Simulate losing the library: delete the photo, then wipe the file.
        {
            let db = Database::open(&config).expect("reopen opens");
            db.connection
                .execute("DELETE FROM photo WHERE id='r1'", ())
                .unwrap();
        }
        let restored = Database::restore_from_backup(&config, &backup).expect("restore succeeds");
        assert_eq!(restored, dir.join("siegu.db"));
        let db = Database::open(&config).expect("restored library opens");
        let n: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM photo WHERE id='r1'", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1, "restored library has the backed-up photo");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn restore_from_a_missing_backup_is_an_error() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "siegu_restore_missing_{}_{}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let config = dir.display().to_string();
        let missing = dir.join("backups").join("siegu-nope.db");
        let error = Database::restore_from_backup(&config, &missing)
            .expect_err("a missing backup must not restore");
        assert!(
            error.to_string().contains("does not exist"),
            "error names the missing backup: {error}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_toggle_favorite() {
        let mut db = test_db();
        let photo = Photo {
            id: "test_fav_1".to_string(),
            location: "/tmp/test_fav.jpg".to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let _ = db.store_photo_batch(&[photo]);

        let result = db.toggle_favorite("test_fav_1");
        assert!(result);
        let p = db.get_photo_by_id("test_fav_1").unwrap();
        assert!(p.favorite);

        let result = db.toggle_favorite("test_fav_1");
        assert!(!result);
        let p = db.get_photo_by_id("test_fav_1").unwrap();
        assert!(!p.favorite);
    }

    #[test]
    fn test_store_and_get_photo_properties() {
        let mut db = test_db();
        let mut props = HashMap::new();
        props.insert("Make".to_string(), "Apple".to_string());
        props.insert("Model".to_string(), "iPhone 15".to_string());

        let photo = Photo {
            id: "test_props_1".to_string(),
            location: "/tmp/test_props.jpg".to_string(),
            encoded: String::new(),
            created: "2024-06-01".to_string(),
            objects: HashMap::new(),
            properties: props,
            latitude: 40.7128,
            longitude: -74.0060,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let _ = db.store_photo_batch(&[photo]);

        let p = db.get_photo_by_id("test_props_1").unwrap();
        assert_eq!(p.latitude, 40.7128);
        assert_eq!(p.longitude, -74.0060);
    }

    #[test]
    fn test_get_heatmap_points() {
        let mut db = test_db();
        let photo = Photo {
            id: "test_heat_1".to_string(),
            location: "/tmp/test_heat.jpg".to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 52.3676,
            longitude: 4.9041,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let _ = db.store_photo_batch(&[photo]);
        let points = db.get_heatmap_points();
        assert!(points.iter().any(|p| p.id == "test_heat_1"));
        db.connection
            .execute(
                "UPDATE photo SET deleted_at = '2024-02-01' WHERE id = 'test_heat_1'",
                [],
            )
            .unwrap();
        let points = db.get_heatmap_points();
        assert!(!points.iter().any(|p| p.id == "test_heat_1"));
    }

    #[test]
    fn test_peer_device_upsert_and_list() {
        let db = test_db();
        db.upsert_peer_device(&PeerDevice {
            device_id: "test-id".to_string(),
            name: "test-device".to_string(),
            ip: "192.168.1.1".to_string(),
            port: 0,
            device_type: String::new(),
            os: "android".to_string(),
            models_enabled: vec![],
            protocol_version: 1,
            storage_used: 0,
            storage_capacity: 0,
            last_seen: String::new(),
            photo_count: 0,
            video_count: 0,
            remote_photo_count: 0,
            remote_video_count: 0,
        });
        let peers = db.list_peer_devices();
        assert!(peers.iter().any(|p| p.name == "test-device"));
    }

    #[test]
    fn test_peer_device_rename_and_counts() {
        let db = test_db();
        db.upsert_peer_device(&PeerDevice {
            device_id: "test-id".to_string(),
            name: "old-name".to_string(),
            ip: "192.168.1.1".to_string(),
            port: 0,
            device_type: String::new(),
            os: "android".to_string(),
            models_enabled: vec![],
            protocol_version: 1,
            storage_used: 0,
            storage_capacity: 0,
            last_seen: String::new(),
            photo_count: 0,
            video_count: 0,
            remote_photo_count: 0,
            remote_video_count: 0,
        });

        db.rename_peer_device("test-id", "new-name");
        let peer = db.get_peer_device("test-id").expect("peer exists");
        assert_eq!(peer.name, "new-name");
        assert_eq!(peer.os, "android");

        db.increment_peer_device_counts("test-id", 3, 2);
        let peer = db.get_peer_device("test-id").expect("peer exists");
        assert_eq!(peer.photo_count, 3);
        assert_eq!(peer.video_count, 2);

        db.increment_peer_device_counts("test-id", 1, 0);
        let peer = db.get_peer_device("test-id").expect("peer exists");
        assert_eq!(peer.photo_count, 4);
        assert_eq!(peer.video_count, 2);
    }

    #[test]
    fn test_is_video_path() {
        assert!(super::is_video_path("/DCIM/video.mp4"));
        assert!(super::is_video_path("/clip.MOV"));
        assert!(!super::is_video_path("/DCIM/photo.jpg"));
        assert!(!super::is_video_path("/photo.JPEG"));
    }

    #[test]
    fn test_last_scan_time() {
        let db = test_db();
        assert!(db.get_last_scan_time().is_none());

        db.set_last_scan_time("2024-06-01T12:00:00Z".to_string());
        assert_eq!(db.get_last_scan_time().unwrap(), "2024-06-01T12:00:00Z");
    }

    #[test]
    fn test_update_photo_indexed() {
        let mut db = test_db();
        let photo = Photo {
            id: "idx_1".to_string(),
            location: "/tmp/test_idx.jpg".to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let _ = db.store_photo_batch(&[photo]);

        db.update_photo_indexed("idx_1", 2);
        let loaded = db.get_photo_by_id("idx_1").expect("exists");
        assert_eq!(loaded.indexed, 2);
    }

    #[test]
    fn test_update_ai_status_and_missing_model() {
        let mut db = test_db();
        let photo = Photo {
            id: "ai_1".to_string(),
            location: "/tmp/test_ai.jpg".to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let _ = db.store_photo_batch(&[photo]);

        let missing = db.get_photos_missing_model("clip", None, None);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0], "ai_1");

        db.update_ai_status("ai_1", "clip", 1);
        let missing = db.get_photos_missing_model("clip", None, None);
        assert!(missing.is_empty());
    }

    #[test]
    fn test_get_photos_missing_model_paginates() {
        let mut db = test_db();
        let mut photos = Vec::new();
        for i in 0..5 {
            photos.push(Photo {
                id: format!("pg_{i}"),
                location: format!("/tmp/pg_{i}.jpg"),
                encoded: String::new(),
                created: format!("2024-01-0{}", i + 1),
                objects: HashMap::new(),
                properties: HashMap::new(),
                latitude: 0.0,
                longitude: 0.0,
                favorite: false,
                indexed: 0,
                caption: None,
                aesthetics_score: None,
                ai_status: AiStatus::default(),
                sync_needed: true,
                received: false,
                view_only: false,
                last_opened: 0,
            });
        }
        let _ = db.store_photo_batch(&photos);

        let page1 = db.get_photos_missing_model("clip", Some(2), Some(0));
        let page2 = db.get_photos_missing_model("clip", Some(2), Some(2));
        assert_eq!(page1.len(), 2);
        assert_eq!(page2.len(), 2);
        for id in page1.iter().chain(page2.iter()) {
            assert!(
                page1.contains(id) ^ page2.contains(id),
                "pages must not overlap"
            );
        }
    }

    #[test]
    fn test_get_unindexed_photos() {
        let mut db = test_db();
        let p1 = Photo {
            id: "unidx_1".to_string(),
            location: "/tmp/test_unidx1.jpg".to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let p2 = Photo {
            id: "unidx_2".to_string(),
            location: "/tmp/test_unidx2.jpg".to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 2,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let _ = db.store_photo_batch(&[p1, p2]);

        db.update_photo_indexed("unidx_1", 0);
        db.update_photo_indexed("unidx_2", 2);

        let unindexed = db.get_unindexed_photos();
        assert_eq!(unindexed.len(), 1);
        assert_eq!(unindexed[0].id, "unidx_1");
    }

    #[test]
    fn test_get_unindexed_photos_batch() {
        let mut db = test_db();
        let photos: Vec<Photo> = (0..10)
            .map(|i| Photo {
                id: format!("batch_{i}"),
                location: format!("/tmp/test_batch_{i}.jpg"),
                encoded: String::new(),
                created: "2024-01-01".to_string(),
                objects: HashMap::new(),
                properties: HashMap::new(),
                latitude: 0.0,
                longitude: 0.0,
                favorite: false,
                indexed: 0,
                caption: None,
                aesthetics_score: None,
                ai_status: AiStatus::default(),
                sync_needed: true,
                received: false,
                view_only: false,
                last_opened: 0,
            })
            .collect();
        let _ = db.store_photo_batch(&photos);

        let batch1 = db.get_unindexed_photos_batch(0, 3);
        assert_eq!(batch1.len(), 3);

        let batch2 = db.get_unindexed_photos_batch(3, 3);
        assert_eq!(batch2.len(), 3);

        let batch_end = db.get_unindexed_photos_batch(9, 3);
        assert_eq!(batch_end.len(), 1);

        let batch_past = db.get_unindexed_photos_batch(20, 3);
        assert!(batch_past.is_empty());
    }

    #[test]
    fn test_unindexed_rowid_cutoff() {
        let mut db = test_db();
        let photos: Vec<Photo> = (0..5)
            .map(|i| Photo {
                id: format!("cutoff_{i}"),
                location: format!("/tmp/test_cutoff_{i}.jpg"),
                encoded: String::new(),
                created: "2024-01-01".to_string(),
                objects: HashMap::new(),
                properties: HashMap::new(),
                latitude: 0.0,
                longitude: 0.0,
                favorite: false,
                indexed: 1,
                caption: None,
                aesthetics_score: None,
                ai_status: AiStatus::default(),
                sync_needed: true,
                received: false,
                view_only: false,
                last_opened: 0,
            })
            .collect();
        let _ = db.store_photo_batch(&photos);

        let max_before = db.max_photo_rowid();
        assert!(max_before > 0);

        // Cutoff at the current max excludes the whole existing backlog.
        assert_eq!(db.count_unindexed_after(max_before), 0);
        assert!(db.get_unindexed_photo_ids_after(max_before, 100).is_empty());

        // Photos inserted after the cutoff are picked up.
        let mut newer = photos[0].clone();
        newer.id = "cutoff_new".to_string();
        newer.location = "/tmp/test_cutoff_new.jpg".to_string();
        let _ = db.store_photo_batch(&[newer]);

        assert_eq!(db.count_unindexed_after(max_before), 1);
        let ids = db.get_unindexed_photo_ids_after(max_before, 100);
        assert_eq!(ids, vec!["cutoff_new".to_string()]);

        // Cutoff 0 (option off) sees everything.
        assert_eq!(db.count_unindexed_after(0), 6);

        // Fully analyzed rows drop out of the filtered set too.
        db.update_photo_indexed("cutoff_new", 2);
        assert_eq!(db.count_unindexed_after(max_before), 0);
    }

    #[test]
    fn test_unindexed_images_first_orders_videos_last() {
        let mut db = test_db();
        let make = |id: &str, location: &str| Photo {
            id: id.to_string(),
            location: location.to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 1,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        };
        let photos = vec![
            make("vid_1", "/tmp/a.mp4"),
            make("img_1", "/tmp/b.jpg"),
            make("vid_2", "/tmp/c.MOV"),
            make("img_2", "/tmp/d.png"),
        ];
        let _ = db.store_photo_batch(&photos);

        // Images are returned first (in rowid order), then videos.
        assert_eq!(
            db.get_unindexed_photo_ids_images_first_after(0, 100),
            vec![
                "img_1".to_string(),
                "img_2".to_string(),
                "vid_1".to_string(),
                "vid_2".to_string(),
            ]
        );
        // The limit is still honoured after ordering.
        assert_eq!(
            db.get_unindexed_photo_ids_images_first_after(0, 2),
            vec!["img_1".to_string(), "img_2".to_string()]
        );
    }

    #[test]
    fn test_update_ai_status_invalid_model() {
        let db = test_db();
        db.update_ai_status("photo_1", "invalid_model", 1);
    }

    #[test]
    fn test_video_sql_like_contains_all_extensions() {
        let sql = super::video_sql_like();
        for ext in super::scanner::VIDEO_EXTENSIONS {
            assert!(sql.contains(ext), "SQL should contain extension: {ext}");
        }
    }

    #[test]
    fn test_video_sql_not_like() {
        let sql = super::video_sql_not_like();
        assert!(sql.starts_with("NOT ("), "should start with NOT (");
        assert!(sql.ends_with(')'), "should end with )");
    }

    #[test]
    fn test_get_media_counts_includes_all_video_extensions() {
        let mut db = test_db();
        let extensions = [
            "mp4", "mkv", "mov", "avi", "webm", "flv", "wmv", "m4v", "3gp",
        ];
        let mut photos: Vec<Photo> = extensions
            .iter()
            .enumerate()
            .map(|(i, ext)| Photo {
                id: format!("vid_{i}"),
                location: format!("/tmp/video_{i}.{ext}"),
                encoded: String::new(),
                created: String::new(),
                objects: HashMap::new(),
                properties: HashMap::new(),
                latitude: 0.0,
                longitude: 0.0,
                favorite: false,
                indexed: 0,
                caption: None,
                aesthetics_score: None,
                ai_status: AiStatus::default(),
                sync_needed: true,
                received: false,
                view_only: false,
                last_opened: 0,
            })
            .collect();
        photos.push(Photo {
            id: "img_1".to_string(),
            location: "/tmp/photo.jpg".to_string(),
            encoded: String::new(),
            created: String::new(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        });
        let _ = db.store_photo_batch(&photos);

        let (photo_count, video_count) = db.get_media_counts();
        assert_eq!(
            video_count, 9,
            "should count all 9 video extensions, got {video_count}"
        );
        assert_eq!(photo_count, 1, "should count 1 photo, got {photo_count}");
    }

    #[test]
    fn test_get_pending_sync_counts_filters_received() {
        let mut db = test_db();
        let photos: Vec<Photo> = (0..6)
            .map(|i| Photo {
                id: format!("pending_{i}"),
                location: if i % 2 == 0 {
                    format!("/tmp/p_{i}.jpg")
                } else {
                    format!("/tmp/p_{i}.mp4")
                },
                encoded: String::new(),
                created: String::new(),
                objects: HashMap::new(),
                properties: HashMap::new(),
                latitude: 0.0,
                longitude: 0.0,
                favorite: false,
                indexed: 0,
                caption: None,
                aesthetics_score: None,
                ai_status: AiStatus::default(),
                sync_needed: true,
                received: false,
                view_only: false,
                last_opened: 0,
            })
            .collect();
        let _ = db.store_photo_batch(&photos);
        db.import_photo(ImportedPhoto {
            id: "pending_0",
            location: "/tmp/p_0.jpg",
            created: "2024-01-01",
            latitude: None,
            longitude: None,
            objects_json: "[]",
            faces_json: "[]",
            encoded: "",
            caption: None,
            aesthetics_score: None,
            received: true,
        });
        db.clear_sync_needed("pending_1");

        let (pending_photos, pending_videos) = db.get_pending_sync_counts();
        assert_eq!(pending_photos, 2, "should count 2 pending photos");
        assert_eq!(pending_videos, 2, "should count 2 pending videos");
    }

    #[test]
    fn test_list_photos_videos_only() {
        let mut db = test_db();
        let photos: Vec<Photo> = (0..5)
            .map(|i| {
                let ext = if i % 2 == 0 { "mp4" } else { "jpg" };
                Photo {
                    id: format!("media_{i}"),
                    location: format!("/tmp/file_{i}.{ext}"),
                    encoded: String::new(),
                    created: String::new(),
                    objects: HashMap::new(),
                    properties: HashMap::new(),
                    latitude: 0.0,
                    longitude: 0.0,
                    favorite: false,
                    indexed: 0,
                    caption: None,
                    aesthetics_score: None,
                    ai_status: AiStatus::default(),
                    sync_needed: true,
                    received: false,
                    view_only: false,
                    last_opened: 0,
                }
            })
            .collect();
        let _ = db.store_photo_batch(&photos);

        let all = db.list_photos("", 0, 100, false, false);
        assert_eq!(all.len(), 5);

        let videos = db.list_photos("", 0, 100, false, true);
        assert_eq!(videos.len(), 3, "should return only mp4 files");
        for v in &videos {
            assert!(v.location.ends_with(".mp4"), "expected mp4: {}", v.location);
        }
    }

    #[test]
    fn test_list_photos_facet_filters() {
        let db = test_db();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Alice')",
                (),
            )
            .unwrap();
        for (id, created) in [
            ("p1", "2026-03-05"),
            ("p2", "2026-02-10"),
            ("p3", "2025-12-20"),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded) VALUES (?1, ?2, ?3, '')",
                    (id, format!("/{id}.jpg"), created),
                )
                .unwrap();
        }
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, crop_path, encoded, person_id) VALUES ('p1', 'f1', '', 'enc', 'person-1')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO tag (name) VALUES ('beach') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                 VALUES ('p2', (SELECT id FROM tag WHERE name = 'beach'), 0.9)",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO place (name) VALUES ('Paris, France') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO place (name) VALUES ('Tokyo, Japan') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = 'Paris, France') WHERE id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = 'Tokyo, Japan') WHERE id = 'p3'",
                (),
            )
            .unwrap();

        let filter = |f: PhotoFilter| db.list_photos_filtered("", 0, 100, false, false, &f, true);

        let by_person = filter(PhotoFilter {
            person_ids: vec!["person-1".into()],
            ..Default::default()
        });
        assert_eq!(by_person.len(), 1);
        assert_eq!(by_person[0].id, "p1");

        let by_location = filter(PhotoFilter {
            location: Some("Tokyo, Japan".into()),
            ..Default::default()
        });
        assert_eq!(by_location.len(), 1);
        assert_eq!(by_location[0].id, "p3");

        let by_tag = filter(PhotoFilter {
            tag: Some("beach".into()),
            ..Default::default()
        });
        assert_eq!(by_tag.len(), 1);
        assert_eq!(by_tag[0].id, "p2");

        let by_date = filter(PhotoFilter {
            date_from: Some("2026-01-01".into()),
            date_to: Some("2026-03-31".into()),
            ..Default::default()
        });
        assert_eq!(by_date.len(), 2);

        let combined = filter(PhotoFilter {
            person_ids: vec!["person-1".into()],
            location: Some("Paris, France".into()),
            ..Default::default()
        });
        assert_eq!(combined.len(), 1);

        let empty = filter(PhotoFilter {
            person_ids: vec!["person-1".into()],
            tag: Some("beach".into()),
            ..Default::default()
        });
        assert!(empty.is_empty());
    }

    #[test]
    fn test_fts_search_covers_tag_place_person_and_caption() {
        let db = test_db();
        for (id, created) in [
            ("p1", "2026-03-05"),
            ("p2", "2026-02-10"),
            ("p3", "2025-12-20"),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded) VALUES (?1, ?2, ?3, '')",
                    (id, format!("/{id}.jpg"), created),
                )
                .unwrap();
        }
        db.connection
            .execute(
                "UPDATE photo SET caption = 'Quiet sunrise over the bay' WHERE id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute("INSERT INTO tag (name) VALUES ('sunset')", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                 VALUES ('p2', (SELECT id FROM tag WHERE name = 'sunset'), 0.9)",
                (),
            )
            .unwrap();
        db.connection
            .execute("INSERT INTO place (name) VALUES ('Tokyo, Japan')", ())
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = 'Tokyo, Japan') WHERE id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Ada Lovelace')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, crop_path, encoded, person_id) \
                 VALUES ('p3', 'f1', '', '', 'person-1')",
                (),
            )
            .unwrap();

        let ids_for = |query: &str| {
            db.list_photos_filtered(query, 0, 10, false, false, &PhotoFilter::default(), false)
                .into_iter()
                .map(|photo| photo.id)
                .collect::<Vec<_>>()
        };
        assert!(ids_for("sunrise").contains(&"p1".to_string()));
        assert!(ids_for("sunset").contains(&"p2".to_string()));
        assert!(ids_for("tokyo").contains(&"p1".to_string()));
        assert!(ids_for("lovelace").contains(&"p3".to_string()));
    }

    #[test]
    fn test_fts_search_covers_ocr_transcript_location_and_dates() {
        let db = test_db();
        for (id, location, created) in [
            ("p1", "/beach-trip/sunrise.jpg", "2026-03-05"),
            ("p2", "/p2.jpg", "2026-02-10"),
            ("p3", "/p3.jpg", "2025-12-20"),
            ("p4", "/p4.jpg", "2024-05-12"),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded) VALUES (?1, ?2, ?3, '')",
                    (id, location, created),
                )
                .unwrap();
        }
        db.connection
            .execute(
                "UPDATE photo SET caption = 'Quiet sunrise over the bay' WHERE id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO ocr (photo_id, n, text) VALUES ('p2', 0, 'menu from the cafe')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO transcript (photo_id, text) VALUES ('p3', 'we talked about the mountains')",
                (),
            )
            .unwrap();

        let ids_for = |query: &str| {
            db.list_photos_filtered(query, 0, 10, false, false, &PhotoFilter::default(), false)
                .into_iter()
                .map(|photo| photo.id)
                .collect::<Vec<_>>()
        };
        // OCR and transcript words are searchable via FTS.
        assert!(ids_for("cafe").contains(&"p2".to_string()));
        assert!(ids_for("mountains").contains(&"p3".to_string()));
        // File-path tokens are searchable via fts_location.
        assert!(ids_for("beach-trip").contains(&"p1".to_string()));
        assert!(ids_for("sunrise.jpg").contains(&"p1".to_string()));
        // Date prefixes match `created` without a LIKE scan.
        assert_eq!(ids_for("2024"), vec!["p4".to_string()]);
        assert_eq!(ids_for("2024-05"), vec!["p4".to_string()]);
        assert_eq!(ids_for("2026"), vec!["p1".to_string(), "p2".to_string()]);
        // Month names still resolve to the month.
        assert!(ids_for("march").contains(&"p1".to_string()));
        // Prefix terms match word starts; infixes deliberately do not
        // (the LIKE-scan trade-off of issue #53).
        assert!(ids_for("sunri").contains(&"p1".to_string()));
        assert!(ids_for("nset").is_empty());
    }

    #[test]
    fn test_fts_index_stays_in_sync_on_update_and_delete() {
        let db = test_db();
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded, caption) \
                 VALUES ('p1', '/beach/sunrise.jpg', '2026-03-05', '', 'Quiet sunrise')",
                (),
            )
            .unwrap();
        let ids_for = |query: &str| {
            db.list_photos_filtered(query, 0, 10, false, false, &PhotoFilter::default(), false)
                .into_iter()
                .map(|photo| photo.id)
                .collect::<Vec<_>>()
        };
        assert!(ids_for("sunrise").contains(&"p1".to_string()));
        assert!(ids_for("beach").contains(&"p1".to_string()));

        db.connection
            .execute(
                "UPDATE photo SET caption = 'Moonlight over the lake', location = '/lake/moon.jpg' WHERE id = 'p1'",
                (),
            )
            .unwrap();
        assert!(!ids_for("sunrise").contains(&"p1".to_string()));
        assert!(!ids_for("beach").contains(&"p1".to_string()));
        assert!(ids_for("moonlight").contains(&"p1".to_string()));
        assert!(ids_for("lake").contains(&"p1".to_string()));

        db.connection
            .execute("DELETE FROM photo WHERE id = 'p1'", ())
            .unwrap();
        assert!(ids_for("moonlight").is_empty());
        assert!(ids_for("lake").is_empty());
    }

    #[test]
    fn test_fts_relevance_orders_multi_source_matches_first() {
        let db = test_db();
        // p2 is newer, so newest-first returns p2 before p1; relevance must
        // put p1 first because "beach" matches it in two sources (caption
        // and tag) instead of one.
        for (id, created) in [("p1", "2026-01-10"), ("p2", "2026-03-05")] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, caption) VALUES (?1, ?2, ?3, '', 'beach')",
                    (id, format!("/{id}.jpg"), created),
                )
                .unwrap();
        }
        db.connection
            .execute("INSERT INTO tag (name) VALUES ('beach')", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                 VALUES ('p1', (SELECT id FROM tag WHERE name = 'beach'), 0.9)",
                (),
            )
            .unwrap();

        let newest = db
            .list_photos_filtered("beach", 0, 10, false, false, &PhotoFilter::default(), false)
            .into_iter()
            .map(|photo| photo.id)
            .collect::<Vec<_>>();
        assert_eq!(newest, vec!["p2".to_string(), "p1".to_string()]);

        let relevance_filter = PhotoFilter {
            order_by: Some("relevance".to_string()),
            ..PhotoFilter::default()
        };
        let relevant = db
            .list_photos_filtered("beach", 0, 10, false, false, &relevance_filter, false)
            .into_iter()
            .map(|photo| photo.id)
            .collect::<Vec<_>>();
        assert_eq!(relevant, vec!["p1".to_string(), "p2".to_string()]);
    }

    #[test]
    fn test_list_objects_uses_fts_prefix_with_like_fallback() {
        let db = test_db();
        db.connection
            .execute("INSERT INTO tag (name) VALUES ('sunset')", ())
            .unwrap();
        db.connection
            .execute("INSERT INTO place (name) VALUES ('Tokyo, Japan')", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Ada Lovelace')",
                (),
            )
            .unwrap();

        let titles_for = |query: &str| {
            db.list_objects(query)
                .into_iter()
                .map(|s| s.title)
                .collect::<Vec<_>>()
        };
        assert!(titles_for("sun").contains(&"sunset".to_string()));
        assert!(titles_for("tok").contains(&"Tokyo, Japan".to_string()));
        assert!(titles_for("lov").contains(&"Ada Lovelace".to_string()));
        // Infixes find nothing in FTS, so the LIKE fallback still applies.
        assert!(titles_for("nset").contains(&"sunset".to_string()));
    }

    #[test]
    fn test_migration_v3_backfills_location_index() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_test_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let db = Database::new(&dir.display().to_string());

        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded) VALUES ('p1', '/trips/beach-house/IMG_2024.jpg', '2024-06-01', '')",
                (),
            )
            .unwrap();

        // Simulate a v2 database: remove the v3 objects and roll the version
        // back, while leaving the source row in place.
        db.connection
            .execute_batch(
                r#"
                DROP TRIGGER IF EXISTS fts_location_ai;
                DROP TRIGGER IF EXISTS fts_location_ad;
                DROP TRIGGER IF EXISTS fts_location_au;
                DROP TABLE IF EXISTS fts_location;
                PRAGMA user_version = 2;
                "#,
            )
            .unwrap();
        drop(db);

        let db = Database::new(&dir.display().to_string());
        let version: i64 = db
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(version, DB_SCHEMA_VERSION as i64);
        let count: i64 = db
            .connection
            .query_row(
                "SELECT COUNT(*) FROM fts_location WHERE fts_location MATCH 'beach'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(count > 0, "migration v3 did not backfill fts_location");
        // And the rebuilt index answers a real search.
        let ids = db
            .list_photos_filtered(
                "beach-house",
                0,
                10,
                false,
                false,
                &PhotoFilter::default(),
                false,
            )
            .into_iter()
            .map(|photo| photo.id)
            .collect::<Vec<_>>();
        assert!(ids.contains(&"p1".to_string()));
    }

    #[test]
    fn test_parse_story_query_resolves_place_person_season_and_quality() {
        let db = test_db();
        db.connection
            .execute(
                "INSERT INTO place (name) VALUES ('Bondi Beach, Australia')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Ana Silva')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded) \
                 VALUES ('p1', '/p1.jpg', '2024-01-10', '')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = 'Bondi Beach, Australia') WHERE id = 'p1'",
                (),
            )
            .unwrap();

        let parsed = db.parse_story_query("this summer 2024 at Bondi Beach with Ana, best shots");
        assert_eq!(
            parsed.filter.location.as_deref(),
            Some("Bondi Beach, Australia")
        );
        assert_eq!(parsed.filter.person_ids, vec!["person-1"]);
        assert_eq!(parsed.filter.aesthetics_min, Some(0.6));
        assert_eq!(parsed.filter.date_from.as_deref(), Some("2024-06-01"));
        assert_eq!(parsed.filter.date_to.as_deref(), Some("2024-08-31"));
        assert!(
            parsed.title.contains("Bondi Beach"),
            "title should explain the resolved filters: {}",
            parsed.title
        );
    }

    #[test]
    fn test_find_stories_clusters_events_that_are_not_trips() {
        let db = test_db();
        let cases = [
            ("s1", "2024-06-01 10:00:00", "Beach", 0.9),
            ("s2", "2024-06-02 10:00:00", "Beach", 0.8),
            ("s3", "2024-06-03 10:00:00", "Beach", 0.7),
            ("other", "2024-06-20 10:00:00", "Beach", 0.6),
        ];
        for (id, created, place, aesthetics) in cases {
            insert_trip_photo(&db, id, created, Some(place), None, aesthetics);
        }

        let stories = db.find_stories("summer at the beach", 8);
        assert_eq!(stories.len(), 1);
        assert_eq!(stories[0].count, 3);
        assert_eq!(stories[0].title, "Beach");
        assert!(stories[0].photo_ids.contains(&"s1".to_string()));
        assert_eq!(stories[0].cover_photo_id.as_deref(), Some("s1"));
    }

    #[test]
    fn test_list_photo_date_groups() {
        let db = test_db();
        for (id, created, favorite) in [
            ("p1", "2026-03-05 10:00:00", 0),
            ("p2", "2026-03-20", 0),
            ("p3", "2025-12-31T12:00:00", 1),
            ("p4", "", 0),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, favorite) \
                     VALUES (?1, ?2, ?3, '', ?4)",
                    (id, format!("/{id}.jpg"), created, favorite),
                )
                .unwrap();
        }

        assert_eq!(
            db.list_photo_date_groups("", false, false, &PhotoFilter::default()),
            vec![
                PhotoDateGroup {
                    key: "2026-03-20".into(),
                    count: 1,
                },
                PhotoDateGroup {
                    key: "2026-03-05".into(),
                    count: 1,
                },
                PhotoDateGroup {
                    key: "2025-12-31".into(),
                    count: 1,
                },
                PhotoDateGroup {
                    key: String::new(),
                    count: 1,
                },
            ]
        );

        assert_eq!(
            db.list_photo_date_groups("", true, false, &PhotoFilter::default()),
            vec![PhotoDateGroup {
                key: "2025-12-31".into(),
                count: 1,
            }]
        );
    }

    #[test]
    fn test_search_facet_counts() {
        let db = test_db();
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded) VALUES ('p1', '/a.jpg', '2026-03-01', '')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded) VALUES ('p2', '/b.jpg', '2026-03-15', '')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded) VALUES ('p3', '/c.mp4', '2026-02-01', '')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO place (name) VALUES ('Paris, France') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = 'Paris, France') WHERE id IN ('p1', 'p2')",
                (),
            )
            .unwrap();
        db.connection
            .execute("UPDATE photo SET favorite = 1 WHERE id = 'p1'", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO tag (name) VALUES ('cat') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                 SELECT p.id, (SELECT id FROM tag WHERE name = 'cat'), 0.9 FROM photo p WHERE p.id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                 SELECT p.id, (SELECT id FROM tag WHERE name = 'cat'), 0.8 FROM photo p WHERE p.id = 'p2'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO ocr (photo_id, n, text) VALUES ('p2', 0, 'hello')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO people (id, name) VALUES ('person-1', 'Alice')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, person_id) VALUES ('p1', 'f1', 'person-1')",
                (),
            )
            .unwrap();

        let locations = db.get_location_counts(10);
        assert_eq!(locations, vec![("Paris, France".to_string(), 2)]);

        let tags = db.get_tag_counts(10);
        assert_eq!(tags, vec![("cat".to_string(), 2)]);

        let months = db.get_month_counts(10);
        assert_eq!(
            months,
            vec![("2026-03".to_string(), 2), ("2026-02".to_string(), 1)]
        );

        let people = db.get_search_people(10);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name, "Alice");
        assert_eq!(people[0].photo_count, 1);

        let stats = db.get_search_stats();
        assert_eq!(stats.photos, 3);
        assert_eq!(stats.videos, 1);
        assert_eq!(stats.favorites, 1);
        assert_eq!(stats.ocr_photos, 1);
        assert_eq!(stats.faces, 1);
        assert_eq!(stats.named_people, 1);
        assert_eq!(stats.face_photos, 1);

        assert_eq!(
            db.count_photos_filtered("", false, false, &PhotoFilter::default()),
            3
        );
        assert_eq!(
            db.count_photos_filtered("", false, true, &PhotoFilter::default()),
            1
        );
        assert_eq!(
            db.count_photos_filtered("", true, false, &PhotoFilter::default()),
            1
        );
    }

    #[test]
    fn test_find_photo_id_by_location() {
        let db = test_db();
        let _ = db.connection.execute(
            "INSERT INTO photo (id, location, created, encoded) VALUES ('p1', '/a.jpg', '2026-01-01', '')",
            (),
        );
        assert_eq!(
            db.find_photo_id_by_location("/a.jpg").as_deref(),
            Some("p1")
        );
        assert_eq!(db.find_photo_id_by_location("/missing.jpg"), None);
    }

    #[test]
    fn test_get_photo_ocr_concatenates_rows() {
        let db = test_db();
        let _ = db.connection.execute(
            "INSERT INTO photo (id, location, created, encoded) VALUES ('p1', '/a.jpg', '2026-01-01', '')",
            (),
        );
        let _ = db.connection.execute(
            "INSERT INTO ocr (photo_id, n, text) VALUES ('p1', 0, 'hello'), ('p1', 1, 'world')",
            (),
        );
        let result = db.get_photo_ocr("p1");
        assert_eq!(result, "hello world");
        assert_eq!(db.get_photo_ocr("missing"), "");
    }

    #[test]
    fn test_get_photo_transcript_reads_property() {
        let db = test_db();
        let _ = db.connection.execute(
            "INSERT INTO photo (id, location, created, encoded) VALUES ('p1', '/a.mp4', '2026-01-01', '')",
            (),
        );
        let _ = db.connection.execute(
            "INSERT INTO transcript (photo_id, text) VALUES ('p1', '  hello from the video  ')",
            (),
        );
        assert_eq!(db.get_photo_transcript("p1"), "hello from the video");
        assert_eq!(db.get_photo_transcript("missing"), "");
    }

    #[test]
    fn test_model_timings_persist_and_aggregate() {
        let db = test_db();
        let mut map = std::collections::HashMap::new();
        map.insert("clip".to_string(), 120.5);
        map.insert("yolo".to_string(), 80.25);
        db.store_model_timings("p1", &map);

        let read = db.get_model_timings("p1");
        assert_eq!(read.get("clip"), Some(&120.5));
        assert_eq!(read.get("yolo"), Some(&80.25));
        assert!(db.get_model_timings("missing").is_empty());

        db.store_model_timings("p2", &map);
        let avgs = db.get_model_timing_averages();
        let clip = avgs.iter().find(|(m, _, _)| m == "clip").unwrap();
        assert_eq!(clip.1, 120.5);
        assert_eq!(clip.2, 2);
    }

    #[test]
    fn test_discovery_photo_rails_and_groups() {
        let db = test_db();
        for (id, created, aesthetics) in [
            ("p1", "2026-03-01", Some(0.9)),
            ("p2", "2026-02-10", Some(0.5)),
            ("p3", "2026-01-05", None),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, aesthetics_score) VALUES (?1, ?2, ?3, '', ?4)",
                    (id, format!("/{id}.jpg"), created, aesthetics),
                )
                .unwrap();
        }
        db.connection
            .execute("UPDATE photo SET favorite = 1 WHERE id = 'p2'", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO place (name) VALUES ('Paris, France') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET place_id = (SELECT id FROM place WHERE name = 'Paris, France') WHERE id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO camera_make (name) VALUES ('Apple') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO camera_model (name, make_id) VALUES ('iPhone 15 Pro', (SELECT id FROM camera_make WHERE name = 'Apple')) ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET make_id = (SELECT id FROM camera_make WHERE name = 'Apple'), \
                 model_id = (SELECT id FROM camera_model WHERE name = 'iPhone 15 Pro') WHERE id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO tag (name) VALUES ('a receipt') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                 VALUES ('p1', (SELECT id FROM tag WHERE name = 'a receipt'), 0.9)",
                (),
            )
            .unwrap();

        let best = db.get_best_photos(10);
        assert_eq!(best.len(), 3);
        assert_eq!(best[0].id, "p1");
        assert_eq!(best[0].aesthetics_score, Some(0.9));
        assert_eq!(best[1].id, "p2");
        assert_eq!(best[2].id, "p3");
        // Unscored photos still surface so the discover rail is never empty.
        assert!(best[2].aesthetics_score.is_none());

        let favs = db.get_favorite_photos(10);
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].id, "p2");
        assert!(favs[0].favorite);

        let recent = db.get_recent_photos(10);
        assert_eq!(recent.len(), 3);
        assert_eq!(recent[0].id, "p1");

        let papers = db.get_paper_counts(10);
        assert_eq!(papers, vec![("a receipt".to_string(), 1)]);

        let cameras = db.get_camera_counts(10);
        assert_eq!(cameras, vec![("apple".to_string(), 1)]);

        let groups = db.get_location_groups(10);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].name, "Paris, France");
        assert_eq!(groups[0].count, 1);
    }

    #[test]
    fn test_get_best_photos_ranks_scored_first_then_recent() {
        let db = test_db();
        for (id, created, aesthetics) in [
            ("d1a", "2026-03-10 09:00:00", Some(0.7)),
            ("d1b", "2026-03-10 18:00:00", Some(0.95)),
            ("d1c", "2026-03-10 12:00:00", Some(0.8)),
            ("d2", "2026-03-09", Some(0.5)),
            ("d3", "2026-03-08", None),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, aesthetics_score) VALUES (?1, ?2, ?3, '', ?4)",
                    (id, format!("/{id}.jpg"), created, aesthetics),
                )
                .unwrap();
        }

        let best = db.get_best_photos(10);
        assert_eq!(
            best.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(),
            vec!["d1b", "d1c", "d1a", "d2", "d3"],
            "scored photos first by score desc, then recent; unscored last"
        );
        assert_eq!(best[0].id, "d1b");
        assert_eq!(best[0].aesthetics_score, Some(0.95));
        assert_eq!(best.last().unwrap().id, "d3");
        assert!(best.last().unwrap().aesthetics_score.is_none());
    }

    #[test]
    fn test_videos_worth_watching_ranks_aesthetics_and_transcript() {
        let db = test_db();
        for (id, location, aesthetics) in [
            ("silent", "/silent.mp4", 0.9),
            ("talking", "/talking.mp4", 0.8),
            ("short", "/short.mov", 0.2),
            ("still", "/still.jpg", 1.0),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, aesthetics_score) VALUES (?1, ?2, '2026-03-01', 'data:image/png;base64,AAAA', ?3)",
                    (id, location, aesthetics),
                )
                .unwrap();
        }
        let words = (0..60).map(|_| "word").collect::<Vec<_>>().join(" ");
        db.connection
            .execute(
                "INSERT INTO transcript (photo_id, text) VALUES ('talking', ?1)",
                [words],
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO transcript (photo_id, text) VALUES ('short', 'a few words')",
                (),
            )
            .unwrap();

        let ranked = db.get_videos_worth_watching(10);
        assert_eq!(
            ranked
                .iter()
                .map(|tile| tile.id.as_str())
                .collect::<Vec<_>>(),
            vec!["talking", "silent", "short"],
            "transcript richness breaks the tie against a higher aesthetics score"
        );
        assert_eq!(ranked[0].aesthetics_score, Some(0.8));
    }

    #[test]
    fn test_best_and_solo_photos_for_person() {
        let db = test_db();
        for (id, created, aesthetics) in [
            ("p1", "2026-03-01", 0.5),
            ("p2", "2026-03-02", 0.9),
            ("p3", "2026-03-03", 0.7),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, aesthetics_score) VALUES (?1, ?2, ?3, '', ?4)",
                    (id, format!("/{id}.jpg"), created, aesthetics),
                )
                .unwrap();
        }
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, crop_path, encoded, person_id) VALUES \
                 ('p1', 'f1', '', '', 'alice'), \
                 ('p2', 'f2', '', '', 'alice'), \
                 ('p3', 'f3', '', '', 'alice'), \
                 ('p2', 'f4', '', '', 'bob')",
                (),
            )
            .unwrap();

        let newest = db.get_photos_for_person("alice", 0, 10);
        assert_eq!(
            newest.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            vec!["p3", "p2", "p1"]
        );

        let best = db.get_best_of_person("alice", 10);
        assert_eq!(
            best.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            vec!["p2", "p3", "p1"]
        );

        let solo = db.get_solo_photos_for_person("alice", 0, 10);
        assert_eq!(
            solo.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            vec!["p3", "p1"],
            "the group photo with bob is not a solo portrait"
        );
    }

    #[test]
    fn test_get_day_counts() {
        let db = test_db();
        for (id, created, location) in [
            ("p1", "2026-03-01T10:00:00", "/a.jpg"),
            ("p2", "2026-03-01T18:00:00", "/b.jpg"),
            ("v1", "2026-03-02T09:00:00", "/c.MP4"),
            ("p3", "2026-04-10T09:00:00", "/d.jpg"),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded) VALUES (?1, ?2, ?3, '')",
                    (id, location, created),
                )
                .unwrap();
        }

        let counts = db.get_day_counts("2026-03-01", "2026-03-31");
        assert_eq!(counts.len(), 2);
        assert_eq!(counts[0].date, "2026-03-01");
        assert_eq!(counts[0].photos, 2);
        assert_eq!(counts[0].videos, 0);
        assert_eq!(counts[1].date, "2026-03-02");
        assert_eq!(counts[1].photos, 1);
        assert_eq!(counts[1].videos, 1);

        let empty = db.get_day_counts("2025-01-01", "2025-01-31");
        assert!(empty.is_empty());
    }

    #[test]
    fn test_list_photos_new_facet_filters() {
        let db = test_db();
        for (id, created, aesthetics) in [
            ("p1", "2026-03-01", Some(0.9)),
            ("p2", "2026-02-10", Some(0.4)),
        ] {
            db.connection
                .execute(
                    "INSERT INTO photo (id, location, created, encoded, aesthetics_score) VALUES (?1, ?2, ?3, '', ?4)",
                    (id, format!("/{id}.jpg"), created, aesthetics),
                )
                .unwrap();
        }
        db.connection
            .execute("UPDATE photo SET favorite = 1 WHERE id = 'p1'", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO camera_make (name) VALUES ('Sony') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "UPDATE photo SET make_id = (SELECT id FROM camera_make WHERE name = 'Sony') WHERE id = 'p1'",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id) VALUES ('p1', 'f1')",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO tag (name) VALUES ('a screenshot') ON CONFLICT(name) DO NOTHING",
                (),
            )
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO photo_tag (photo_id, tag_id, probability) \
                 VALUES ('p1', (SELECT id FROM tag WHERE name = 'a screenshot'), 0.9)",
                (),
            )
            .unwrap();

        let filter = |f: PhotoFilter| db.list_photos_filtered("", 0, 100, false, false, &f, true);

        let favs = filter(PhotoFilter {
            favorite: true,
            ..Default::default()
        });
        assert_eq!(favs.len(), 1);
        assert_eq!(favs[0].id, "p1");

        let faces = filter(PhotoFilter {
            has_faces: true,
            ..Default::default()
        });
        assert_eq!(faces.len(), 1);

        let quality = filter(PhotoFilter {
            aesthetics_min: Some(0.6),
            ..Default::default()
        });
        assert_eq!(quality.len(), 1);
        assert_eq!(quality[0].id, "p1");

        let sony = filter(PhotoFilter {
            camera: Some("Sony".into()),
            ..Default::default()
        });
        assert_eq!(sony.len(), 1);

        let papers = filter(PhotoFilter {
            papers: true,
            ..Default::default()
        });
        assert_eq!(papers.len(), 1);

        let random = filter(PhotoFilter {
            random: true,
            ..Default::default()
        });
        assert_eq!(random.len(), 2);
    }

    #[test]
    fn test_stored_not_stored_filter() {
        let mut db = test_db();
        db.store_photo_batch(&[
            make_photo("stored_1", "/tmp/stored.jpg"),
            make_photo("stored_2", "/tmp/stored2.jpg"),
            make_photo("mirror_1", "/mnt/mirror.jpg"),
        ]);
        // `mirror_1` has no originals on this device (view-only).
        db.mark_view_only("mirror_1");

        let stored = db.list_photos_filtered(
            "",
            0,
            100,
            false,
            false,
            &PhotoFilter {
                stored_only: true,
                ..Default::default()
            },
            true,
        );
        let mut stored_ids: Vec<&str> = stored.iter().map(|p| p.id.as_str()).collect();
        stored_ids.sort_unstable();
        assert_eq!(stored_ids, vec!["stored_1", "stored_2"]);

        let not_stored = db.list_photos_filtered(
            "",
            0,
            100,
            false,
            false,
            &PhotoFilter {
                not_stored_only: true,
                ..Default::default()
            },
            true,
        );
        assert_eq!(not_stored.len(), 1);
        assert_eq!(not_stored[0].id, "mirror_1");
    }

    fn make_photo(id: &str, location: &str) -> Photo {
        Photo {
            id: id.to_string(),
            location: location.to_string(),
            encoded: String::new(),
            created: "2024-01-01".to_string(),
            objects: HashMap::new(),
            properties: HashMap::new(),
            latitude: 0.0,
            longitude: 0.0,
            favorite: false,
            indexed: 0,
            caption: None,
            aesthetics_score: None,
            ai_status: AiStatus::default(),
            sync_needed: true,
            received: false,
            view_only: false,
            last_opened: 0,
        }
    }

    #[test]
    fn test_has_thumbnail_and_update_photo_thumbnail() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[make_photo("thumb_1", "/tmp/thumb.jpg")]);

        assert!(!db.has_thumbnail("thumb_1"), "fresh photo has no thumbnail");
        assert!(
            db.update_photo_thumbnail("thumb_1", "data:image/jpeg;base64,abc"),
            "first thumbnail write should succeed"
        );
        assert!(db.has_thumbnail("thumb_1"));

        let photo = db.get_photo_by_id("thumb_1").unwrap();
        assert_eq!(photo.encoded, "data:image/jpeg;base64,abc");

        assert!(
            !db.update_photo_thumbnail("thumb_1", "data:image/jpeg;base64,overwrite"),
            "existing thumbnail must not be overwritten"
        );
        let photo = db.get_photo_by_id("thumb_1").unwrap();
        assert_eq!(photo.encoded, "data:image/jpeg;base64,abc");
    }

    #[test]
    fn test_get_photo_sync_info_includes_unindexed_and_received() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[
            make_photo("sync_plain", "/home/test/plain.jpg"),
            make_photo("sync_indexed", "/home/test/indexed.jpg"),
            make_photo("sync_siegu", "/home/test/siegu/received.jpg"),
        ]);
        db.import_photo(ImportedPhoto {
            id: "sync_indexed",
            location: "/home/test/indexed.jpg",
            created: "2024-01-01",
            latitude: None,
            longitude: None,
            objects_json: r#"[{"class":"person","probability":0.9}]"#,
            faces_json: "[]",
            encoded: "",
            caption: None,
            aesthetics_score: None,
            received: true,
        });

        let info = db.get_photo_sync_info();
        let ids: Vec<&str> = info.iter().map(|p| p.id.as_str()).collect();

        assert!(
            ids.contains(&"sync_plain"),
            "unindexed photo must appear in sync info immediately"
        );
        assert!(ids.contains(&"sync_indexed"));
        assert!(
            ids.contains(&"sync_siegu"),
            "received files under /siegu/ are part of this device's library and must be in the manifest"
        );
    }

    #[test]
    fn test_get_photo_sync_info_drops_face_crops_so_entries_fit_the_channel() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[make_photo("face_photo", "/home/test/face.jpg")]);
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, crop_path, encoded, person_id) \
                 VALUES ('face_photo', 'f1', 'crop.jpg', ?1, 'person-1')",
                ["data:image/jpeg;base64,".to_string() + &"A".repeat(120_000)],
            )
            .unwrap();

        let info = db.get_photo_sync_info();
        let photo = info
            .iter()
            .find(|p| p.id == "face_photo")
            .expect("photo must be in the manifest");

        assert!(
            !photo.faces.contains('A'),
            "manifest must not carry the bulky face crop bytes"
        );
        let serialized = serde_json::to_string(photo).unwrap();
        assert!(
            serialized.len() < 60_000,
            "manifest entry must fit in a single data channel message, got {} bytes",
            serialized.len()
        );
    }

    #[test]
    fn test_prune_missing_files_removes_only_gone_rows() {
        let mut db = test_db();
        let dir = std::env::temp_dir().join(format!(
            "siegu_prune_{}_{}",
            std::process::id(),
            TEST_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::create_dir_all(&dir);
        let existing = dir.join("still_here.jpg");
        fs::write(&existing, b"jpeg").expect("create existing file");

        let existing_path = existing.display().to_string();
        let gone_path = dir.join("deleted.jpg").display().to_string();
        let _ = db.store_photo_batch(&[
            make_photo("prune_existing", &existing_path),
            make_photo("prune_gone", &gone_path),
        ]);

        let removed = db.prune_missing_files(&dir.display().to_string());
        assert_eq!(removed, 1, "only the deleted file's row should be pruned");
        assert!(db.get_photo_by_id("prune_existing").is_some());
        assert!(db.get_photo_by_id("prune_gone").is_none());
    }

    #[test]
    fn test_ingest_marks_sync_needed_and_import_marks_received() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[make_photo("orig_1", "/tmp/orig.jpg")]);
        db.import_photo(ImportedPhoto {
            id: "recv_1",
            location: "/tmp/siegu/recv.jpg",
            created: "2024-01-01",
            latitude: None,
            longitude: None,
            objects_json: "[]",
            faces_json: "[]",
            encoded: "",
            caption: None,
            aesthetics_score: None,
            received: true,
        });

        let pending: i64 = db
            .connection
            .query_row(
                "SELECT COUNT(*) FROM photo WHERE sync_needed = 1 AND received = 0",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        assert_eq!(pending, 1, "only the scanned original awaits sync");

        let received: i64 = db
            .connection
            .query_row("SELECT COUNT(*) FROM photo WHERE received = 1", [], |r| {
                r.get(0)
            })
            .unwrap_or(0);
        assert_eq!(received, 1, "imported photo must be flagged as received");
    }

    #[test]
    fn open_is_fallible_when_the_database_path_cannot_be_used() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("siegu_open_err_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("siegu.db")).expect("create a directory named siegu.db");

        let error = match Database::open(&dir.display().to_string()) {
            Ok(_) => panic!("a directory cannot be opened as a SQLite database"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("Database error"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_creates_and_migrates_a_fresh_library() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("siegu_open_ok_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);

        let db = Database::open(&dir.display().to_string()).expect("fresh library opens");
        assert!(dir.join("siegu.db").exists());
        assert!(db.check_integrity().unwrap_or(false));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_returns_an_error_for_a_corrupt_database_file() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("siegu_open_corrupt_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create config dir");
        // A file that is not a SQLite database at all: opening it must
        // return an error instead of panicking.
        fs::write(dir.join("siegu.db"), b"this is not a sqlite database")
            .expect("write corrupt siegu.db");

        let error = match Database::open(&dir.display().to_string()) {
            Ok(_) => panic!("a corrupt database file must not open"),
            Err(error) => error,
        };
        // The corrupt file is only detected when the first migration runs
        // its DDL against it, so the failure surfaces as a migration error.
        assert!(error.to_string().contains("migration"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn open_returns_an_error_when_the_config_path_is_a_file() {
        let id = TEST_COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir =
            std::env::temp_dir().join(format!("siegu_open_notadir_{}_{}", std::process::id(), id));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        // The config path itself is a regular file, so create_dir_all inside
        // open() cannot create the library directory.
        let file_path = dir.join("not-a-directory");
        fs::write(&file_path, b"").expect("write placeholder file");

        let error = match Database::open(&file_path.display().to_string()) {
            Ok(_) => panic!("a file cannot be used as the config directory"),
            Err(error) => error,
        };
        assert!(error.to_string().contains("IO error"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_onboarding_complete_flag() {
        let db = test_db();
        assert!(!db.is_onboarding_complete(), "fresh DB is not initialized");

        db.set_onboarding_complete();
        assert!(db.is_onboarding_complete());
    }

    #[test]
    fn test_legacy_config_numeric_value_reads_as_string() {
        let db = test_db();
        db.connection.execute("DROP TABLE config", ()).unwrap();
        db.connection
            .execute("CREATE TABLE config(key STRING, value STRING)", ())
            .unwrap();
        db.connection
            .execute(
                "INSERT INTO config (key, value) VALUES('session_port', '35225')",
                (),
            )
            .unwrap();
        assert_eq!(
            db.get_state().get("session_port").map(String::as_str),
            Some("35225")
        );
    }

    #[test]
    fn test_has_any_photos() {
        let mut db = test_db();
        assert!(!db.has_any_photos(), "fresh DB has no photos");

        let _ = db.store_photo_batch(&[make_photo("p_any", "/tmp/any.jpg")]);
        assert!(db.has_any_photos());
    }

    #[test]
    fn test_hot_queries_use_indexes() {
        let db = test_db();

        // The faces/people indexes were previously created before their tables
        // and silently failed on fresh databases. Guard the schema directly so
        // that ordering bug cannot regress.
        let mut stmt = db
            .connection
            .prepare("SELECT name FROM sqlite_master WHERE type='index' AND name LIKE 'idx_%'")
            .unwrap();
        let mut rows = stmt.query([]).unwrap();
        let mut indexes = Vec::new();
        while let Ok(Some(row)) = rows.next() {
            indexes.push(row.get::<_, String>(0).unwrap());
        }
        for expected in [
            "idx_photo_indexed",
            "idx_photo_created",
            "idx_faces_person_id",
            "idx_faces_person_photo",
            "idx_faces_photo_id",
            "idx_people_name",
            "idx_photo_tag_tag",
            "idx_photo_place",
        ] {
            assert!(
                indexes.iter().any(|i| i == expected),
                "missing schema index {expected}; have: {indexes:?}"
            );
        }

        // And the hot paths must actually reach them, so accidental SQL changes
        // that fall back to full scans fail loudly on CI.
        let cases: [(&str, &str, &str); 8] = [
            (
                "scan batch (WHERE indexed<2)",
                "SELECT p.id FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id WHERE p.indexed < 2 LIMIT ?1 OFFSET ?2",
                "idx_photo_indexed",
            ),
            (
                "photo by id",
                "SELECT id, location FROM photo WHERE id = ?1",
                "sqlite_autoindex_photo_1",
            ),
            (
                "photo grid (ORDER BY created)",
                "SELECT p.id FROM photo p LEFT JOIN ai_status s ON p.id = s.photo_id WHERE 1=1 ORDER BY p.created DESC LIMIT ?1, ?2",
                "idx_photo_created",
            ),
            (
                "person filter (EXISTS faces)",
                "SELECT p.id FROM photo p WHERE EXISTS(SELECT 1 FROM faces WHERE photo_id=p.id AND person_id = ?1)",
                "idx_faces_person_photo",
            ),
            (
                "person photo count",
                "SELECT COUNT(DISTINCT photo_id) FROM faces WHERE person_id = ?1",
                "idx_faces_person_photo",
            ),
            (
                "person embeddings",
                "SELECT embedding FROM faces WHERE person_id = ?1",
                "idx_faces_person_photo",
            ),
            (
                "photo_tag by photo",
                "SELECT pt.tag_id FROM photo_tag pt WHERE pt.photo_id = ?1",
                "sqlite_autoindex_photo_tag_1",
            ),
            (
                "photo_tag by tag",
                "SELECT pt.photo_id FROM photo_tag pt WHERE pt.tag_id = ?1",
                "idx_photo_tag_tag",
            ),
        ];
        for (name, sql, index) in cases {
            let plan = db_explain(&db.connection, sql);
            assert!(
                plan.contains(index),
                "{name} should reach index {index} but plan was:\n{plan}"
            );
        }
    }

    fn import_test_photo(db: &mut Database, id: &str, created: &str) {
        db.import_photo(ImportedPhoto {
            id,
            location: Box::leak(format!("/tmp/{id}.jpg").into_boxed_str()),
            created,
            latitude: None,
            longitude: None,
            objects_json: "[]",
            faces_json: "[]",
            encoded: "",
            caption: None,
            aesthetics_score: None,
            received: false,
        });
    }

    #[test]
    fn test_album_photo_sync_info_scopes_to_manual_album() {
        let mut db = test_db();
        import_test_photo(&mut db, "in_1", "2024-01-01 10:00:00");
        import_test_photo(&mut db, "in_2", "2024-01-02 10:00:00");
        import_test_photo(&mut db, "out", "2024-01-03 10:00:00");

        let album = db.create_album("Shared").unwrap();
        db.add_album_items(&album.id, &["in_1".into(), "in_2".into()])
            .unwrap();

        let infos = db.get_album_photo_sync_info(&album.id);
        let mut ids: Vec<String> = infos.iter().map(|i| i.id.clone()).collect();
        ids.sort();
        assert_eq!(
            ids,
            vec!["in_1", "in_2"],
            "must scope to album members only"
        );

        assert!(
            db.get_album_photo_sync_info("missing-album").is_empty(),
            "unknown album must yield an empty manifest"
        );
    }

    #[test]
    fn test_album_photo_ids_respect_smart_rule() {
        let mut db = test_db();
        import_test_photo(&mut db, "fav_1", "2024-01-01 10:00:00");
        import_test_photo(&mut db, "fav_2", "2024-01-02 10:00:00");
        import_test_photo(&mut db, "plain", "2024-01-03 10:00:00");
        db.set_favorites(&["fav_1".to_string(), "fav_2".to_string()], true);

        let rule = PhotoFilter {
            favorite: true,
            ..PhotoFilter::default()
        };
        let album = db
            .create_smart_album("Favourites", &rule, AlbumKind::Smart)
            .unwrap();

        let mut ids = db.album_photo_ids(&album.id);
        ids.sort();
        assert_eq!(ids, vec!["fav_1", "fav_2"], "rule-based membership only");

        // Membership is computed on demand: un-favouriting drops the photo.
        db.set_favorites(&["fav_2".to_string()], false);
        assert_eq!(db.album_photo_ids(&album.id), vec!["fav_1".to_string()]);
    }

    #[test]
    fn test_album_photo_ids_skip_missing_photos() {
        let mut db = test_db();
        import_test_photo(&mut db, "alive", "2024-01-01 10:00:00");
        let album = db.create_album("Stale").unwrap();
        db.add_album_items(&album.id, &["alive".into()]).unwrap();
        // A foreign key makes stale memberships impossible, so adding a
        // non-existent photo is rejected rather than silently recorded.
        assert!(db
            .add_album_items(&album.id, &["ghost-photo".into()])
            .is_err());

        let ids = db.album_photo_ids(&album.id);
        assert_eq!(ids, vec!["alive".to_string()]);
        assert_eq!(db.get_album_photo_sync_info(&album.id).len(), 1);
    }

    #[test]
    fn test_album_share_count_starts_zero_and_increments() {
        let mut db = test_db();
        let album = db.create_album("Views").unwrap();
        assert_eq!(db.get_album(&album.id).unwrap().share_count, 0);
        assert_eq!(db.increment_album_share_count(&album.id), 1);
        assert_eq!(db.increment_album_share_count(&album.id), 2);
        assert_eq!(db.get_album(&album.id).unwrap().share_count, 2);

        // Unknown album increments to 0 (no-op) without error.
        assert_eq!(db.increment_album_share_count("missing-album"), 0);
        assert_eq!(
            db.list_albums()
                .iter()
                .find(|a| a.id == album.id)
                .unwrap()
                .share_count,
            2
        );
    }

    fn db_explain(connection: &rusqlite::Connection, sql: &str) -> String {
        let mut stmt = connection
            .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
            .unwrap();
        let param_count = sql.matches('?').count();
        let params: Vec<i64> = (0..param_count).map(|_| 0).collect();
        let mut rows = stmt.query(rusqlite::params_from_iter(params)).unwrap();
        let mut out = String::new();
        while let Ok(Some(row)) = rows.next() {
            let detail: String = row.get(3).unwrap();
            out.push_str(&detail);
            out.push('\n');
        }
        out
    }

    fn emb_bytes(deg: f32) -> Vec<u8> {
        // L2-normalized 512-dim f32 vector in the first two coordinates.
        unit_embed(deg)
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect()
    }

    #[test]
    fn test_clip_embedding_state_separates_stills_and_videos() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[
            make_photo("still_1", "/tmp/still.jpg"),
            make_photo("still_2", "/tmp/other.jpg"),
            make_photo("video_1", "/tmp/clip.mp4"),
        ]);

        // Still embedding (state 1) and video embedding (state 2).
        db.set_clip_embedding("still_1", 1, Some(&emb_bytes(0.0)));
        db.set_clip_embedding("still_2", 1, Some(&emb_bytes(30.0)));
        db.set_clip_embedding("video_1", 2, Some(&emb_bytes(60.0)));

        // list_clip_embeddings_filtered respects the media type.
        let stills = db.list_clip_embeddings_filtered(Some(false));
        assert_eq!(stills.len(), 2);
        assert!(stills.iter().all(|(_, _, s)| *s == 1));

        let videos = db.list_clip_embeddings_filtered(Some(true));
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0].0, "video_1");
        assert_eq!(videos[0].2, 2);

        // Unfiltered returns everything with its state intact.
        let all = db.list_clip_embeddings_filtered(None);
        assert_eq!(all.len(), 3);
        assert_eq!(all.iter().find(|(id, ..)| id == "video_1").unwrap().2, 2);

        // The legacy shim keeps the original single-item shape.
        assert_eq!(db.list_clip_embeddings().len(), 3);
        assert_eq!(db.list_clip_embeddings()[0].1.len(), 512);
    }

    #[test]
    fn test_find_similar_photos_ranks_by_cosine() {
        let mut db = test_db();
        for (id, path, deg) in [
            ("target", "/target.jpg", 0.0),
            ("near", "/near.jpg", 10.0),
            ("far", "/far.jpg", 180.0),
        ] {
            db.store_photo_batch(&[make_photo(id, path)]).unwrap();
            db.set_clip_embedding(id, 1, Some(&emb_bytes(deg)));
        }
        let similar = db.find_similar_photos("target", 2);
        assert_eq!(similar.len(), 1, "negative-similarity photos are filtered");
        assert_eq!(similar[0].id, "near");
        assert!(similar[0].score > 0.9);
        assert!(db.find_similar_photos("missing", 2).is_empty());
    }

    #[test]
    fn test_set_clip_embedding_legacy_marks_still() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[make_photo("solo", "/tmp/legacy.jpg")]);
        db.set_clip_embedding_legacy("solo", Some(&emb_bytes(10.0)));

        let all = db.list_clip_embeddings_filtered(None);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].2, 1);
    }

    #[test]
    fn test_photos_missing_clip_embedding_respects_media_and_state() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[
            make_photo("s1", "/tmp/a.jpg"),
            make_photo("s2", "/tmp/b.jpg"),
            make_photo("v1", "/tmp/c.mp4"),
            make_photo("v2", "/tmp/d.mp4"),
        ]);

        // s1 and v1 already have embeddings of the right type.
        db.set_clip_embedding("s1", 1, Some(&emb_bytes(0.0)));
        db.set_clip_embedding("v1", 2, Some(&emb_bytes(0.0)));

        let missing_stills = db.photos_missing_clip_embedding(false, 100);
        assert_eq!(
            missing_stills
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            vec!["s2".to_string()]
        );

        let missing_videos = db.photos_missing_clip_embedding(true, 100);
        assert_eq!(
            missing_videos
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            vec!["v2".to_string()]
        );

        // A still embedding does NOT satisfy the video backlog and vice versa:
        // a photo with the wrong state still counts as missing.
        db.set_clip_embedding("s2", 1, Some(&emb_bytes(20.0)));
        db.set_clip_embedding("v2", 2, Some(&emb_bytes(20.0)));
        assert!(db.photos_missing_clip_embedding(false, 100).is_empty());
        assert!(db.photos_missing_clip_embedding(true, 100).is_empty());

        // Any stored embedding — even under the "wrong" state — counts as
        // covered, since the same CLIP vector feeds grouping regardless of
        // which media type's backfill wrote it.
        let _ = db.store_photo_batch(&[make_photo("mix", "/tmp/mixed.jpg")]);
        db.set_clip_embedding("mix", 2, Some(&emb_bytes(40.0)));
        assert!(db.photos_missing_clip_embedding(false, 100).is_empty());
        assert!(db.photos_missing_clip_embedding(true, 100).is_empty());

        // But a state-marked photo with no saved embedding is still missing:
        // the state records which backfill ran, not that one succeeded.
        let _ = db.store_photo_batch(&[make_photo("stale", "/tmp/stale.jpg")]);
        db.set_clip_embedding("stale", 2, None);
        let missing = db.photos_missing_clip_embedding(false, 100);
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].0, "stale");
    }

    #[test]
    fn test_count_photos_missing_clip_embedding_matches_rows() {
        let mut db = test_db();
        let _ = db.store_photo_batch(&[
            make_photo("x1", "/tmp/1.jpg"),
            make_photo("x2", "/tmp/2.mp4"),
        ]);
        assert_eq!(db.count_photos_missing_clip_embedding(false), 1);
        assert_eq!(db.count_photos_missing_clip_embedding(true), 1);

        db.set_clip_embedding("x1", 1, Some(&emb_bytes(0.0)));
        assert_eq!(db.count_photos_missing_clip_embedding(false), 0);
        assert_eq!(db.count_photos_missing_clip_embedding(true), 1);
    }

    #[test]
    fn suggest_names_apply_via_representative_face_renames_group() {
        let db = test_db();

        let mut emb = vec![0.0f32; 512];
        emb[0] = 1.0;
        let emb_bytes: Vec<u8> = emb.iter().flat_map(|f| f.to_le_bytes()).collect();
        db.connection
            .execute(
                "INSERT INTO people (id, name, embedding) VALUES ('person-named', 'Luis', ?1)",
                rusqlite::params![emb_bytes],
            )
            .unwrap();
        let anon_id = db.create_anonymous_person(&emb);

        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded) \
                 VALUES ('p1', '/p1.jpg', '2026-01-01', '')",
                (),
            )
            .unwrap();
        let face_emb: Vec<u8> = emb.iter().flat_map(|f| f.to_le_bytes()).collect();
        db.connection
            .execute(
                "INSERT INTO faces (photo_id, face_id, crop_path, encoded, embedding, person_id) \
                 VALUES ('p1', 'face-1', '/crop.jpg', 'enc', ?1, ?2)",
                rusqlite::params![face_emb, anon_id],
            )
            .unwrap();

        let suggestions = db.suggest_names_for_unnamed_faces(0.5);
        assert_eq!(suggestions.len(), 1);
        assert_eq!(suggestions[0].suggested_person_name, "Luis");
        assert_eq!(
            suggestions[0].representative_face_id.as_deref(),
            Some("face-1")
        );

        // Applying the suggestion through its representative face id must name
        // the whole group, so it no longer appears as an unnamed suggestion.
        db.assign_name_to_face("face-1", "Luis");

        assert!(
            db.suggest_names_for_unnamed_faces(0.5).is_empty(),
            "a named group must not keep being suggested"
        );
        let person_id: String = db
            .connection
            .query_row(
                "SELECT person_id FROM faces WHERE face_id = 'face-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(person_id, "person-named");
    }

    #[test]
    fn auto_apply_name_suggestions_merges_only_high_confidence() {
        let db = test_db();

        let mut high = vec![0.0f32; 512];
        high[0] = 1.0;
        let high_bytes: Vec<u8> = high.iter().flat_map(|f| f.to_le_bytes()).collect();
        db.connection
            .execute(
                "INSERT INTO people (id, name, embedding) VALUES ('person-named', 'Luis', ?1)",
                rusqlite::params![high_bytes],
            )
            .unwrap();

        // Cosine 0.7 against the named centroid: below the 0.8 auto cutoff.
        let mut mid = vec![0.0f32; 512];
        mid[0] = 0.7;
        mid[1] = (1.0f32 - 0.49).sqrt();

        let high_id = db.create_anonymous_person(&high);
        let mid_id = db.create_anonymous_person(&mid);

        db.connection
            .execute(
                "INSERT INTO photo (id, location, created, encoded) \
                 VALUES ('p1', '/p1.jpg', '2026-01-01', '')",
                (),
            )
            .unwrap();
        for (face_id, emb, person_id) in
            [("face-high", &high, &high_id), ("face-mid", &mid, &mid_id)]
        {
            let bytes: Vec<u8> = emb.iter().flat_map(|f| f.to_le_bytes()).collect();
            db.connection
                .execute(
                    "INSERT INTO faces (photo_id, face_id, crop_path, encoded, embedding, person_id) \
                     VALUES ('p1', ?1, '/crop.jpg', 'enc', ?2, ?3)",
                    rusqlite::params![face_id, bytes, person_id],
                )
                .unwrap();
        }

        let review = db.auto_apply_name_suggestions(0.5, 0.8);
        assert_eq!(review.applied, 1, "only the >= 0.8 match auto-applies");
        assert_eq!(review.suggestions.len(), 1, "0.7 match stays for review");
        assert_eq!(review.suggestions[0].unnamed_person_id, mid_id);

        let named_faces: i64 = db
            .connection
            .query_row(
                "SELECT COUNT(*) FROM faces WHERE person_id = 'person-named'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(named_faces, 1);
    }
}
