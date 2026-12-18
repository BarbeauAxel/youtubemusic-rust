//! Home page customization: `HomeLayout` is the single source of truth, stored in the same
//! `plugin-store` file as the settings. Everything coming from the page or from an imported
//! file goes through `validate` before it is accepted.

use crate::settings::STORE_FILE;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_store::StoreExt;

pub const SCHEMA_VERSION: u32 = 1;
const LAYOUT_KEY: &str = "homeLayout";
const REGISTRY_KEY: &str = "homeRegistry";

pub const MAX_KEYS: usize = 300;
pub const MAX_KEY_LEN: usize = 200;
pub const MAX_LABEL_LEN: usize = 80;
/// One emoji can be a sequence of several characters.
pub const MAX_EMOJI_LEN: usize = 16;
pub const MAX_ROWS: usize = 20;
pub const MAX_ITEMS_PER_ROW: usize = 50;
pub const MAX_URL_LEN: usize = 2000;
pub const MAX_IMPORT_BYTES: usize = 256 * 1024;
const MAX_REGISTRY: usize = 200;

/// Key prefix of user-created rows inside `section_order` / `hidden_sections`.
pub const CUSTOM_PREFIX: &str = "custom:";

/// Sections kept by the "Minimal" preset (normalized titles, FR and EN).
const MINIMAL_KEEP: &[&str] = &[
    "ecouter a nouveau",
    "reecouter",
    "listen again",
    "selection rapide",
    "quick picks",
    "raccourcis",
    "speed dial",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    #[default]
    Default,
    Minimal,
    Complete,
    Custom,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NewSections {
    #[default]
    Show,
    Hide,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TagSettings {
    pub hide_bar: bool,
    pub hidden: Vec<String>,
    pub order: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PinnedItem {
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub cover: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomRow {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub items: Vec<PinnedItem>,
    /// Experimental: show the tracks of this playlist instead of the shortcuts.
    #[serde(default)]
    pub playlist_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct HomeLayout {
    pub version: u32,
    pub preset: Preset,
    pub section_order: Vec<String>,
    pub hidden_sections: Vec<String>,
    /// Sections explicitly shown; only matters when `new_sections` is `hide`.
    pub shown_sections: Vec<String>,
    /// Display-only renames: section key -> label.
    pub labels: BTreeMap<String, String>,
    /// Shown before a section title: section key -> emoji.
    pub emojis: BTreeMap<String, String>,
    pub tags: TagSettings,
    pub new_sections: NewSections,
    pub custom_rows: Vec<CustomRow>,
    /// Experimental playlist content rows (internal YouTube API). Off by default.
    pub live_rows: bool,
}

impl Default for HomeLayout {
    fn default() -> Self {
        Self {
            version: SCHEMA_VERSION,
            preset: Preset::Default,
            section_order: Vec::new(),
            hidden_sections: Vec::new(),
            shown_sections: Vec::new(),
            labels: BTreeMap::new(),
            emojis: BTreeMap::new(),
            tags: TagSettings::default(),
            new_sections: NewSections::Show,
            custom_rows: Vec::new(),
            live_rows: false,
        }
    }
}

// ---------------------------------------------------------------- validation

fn check_text(what: &str, s: &str, max: usize) -> Result<(), String> {
    if s.chars().count() > max {
        return Err(format!("{what} is longer than {max} characters"));
    }
    if s.chars().any(char::is_control) {
        return Err(format!("{what} contains control characters"));
    }
    Ok(())
}

fn check_keys(what: &str, keys: &[String]) -> Result<(), String> {
    if keys.len() > MAX_KEYS {
        return Err(format!("{what}: more than {MAX_KEYS} entries"));
    }
    keys.iter()
        .try_for_each(|k| check_text(what, k, MAX_KEY_LEN))
}

/// Pages we accept to pin: only `https://music.youtube.com/...`.
pub fn is_page_url(s: &str) -> bool {
    s.len() <= MAX_URL_LEN
        && url::Url::parse(s).is_ok_and(|u| {
            u.scheme() == "https"
                && u.host_str() == Some("music.youtube.com")
                && u.username().is_empty()
                && u.password().is_none()
                && u.port().is_none()
        })
}

/// Cover art lives on Google's image hosts, not on music.youtube.com.
pub fn is_cover_url(s: &str) -> bool {
    s.is_empty()
        || (s.len() <= MAX_URL_LEN
            && url::Url::parse(s).is_ok_and(|u| {
                u.scheme() == "https"
                    && u.host_str().is_some_and(|h| {
                        [
                            "googleusercontent.com",
                            "ggpht.com",
                            "ytimg.com",
                            "gstatic.com",
                        ]
                        .iter()
                        .any(|d| h.ends_with(&format!(".{d}")))
                            || h == "music.youtube.com"
                    })
            }))
}

fn valid_id(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

impl HomeLayout {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != SCHEMA_VERSION {
            return Err(format!("unsupported layout version {}", self.version));
        }
        check_keys("sectionOrder", &self.section_order)?;
        check_keys("hiddenSections", &self.hidden_sections)?;
        check_keys("shownSections", &self.shown_sections)?;
        check_keys("tags.hidden", &self.tags.hidden)?;
        check_keys("tags.order", &self.tags.order)?;
        if self.labels.len() > MAX_KEYS {
            return Err("too many renamed sections".into());
        }
        for (k, v) in &self.labels {
            check_text("section key", k, MAX_KEY_LEN)?;
            check_text("label", v, MAX_LABEL_LEN)?;
        }
        if self.emojis.len() > MAX_KEYS {
            return Err("too many emojis".into());
        }
        for (k, v) in &self.emojis {
            check_text("section key", k, MAX_KEY_LEN)?;
            check_text("emoji", v, MAX_EMOJI_LEN)?;
        }
        if self.custom_rows.len() > MAX_ROWS {
            return Err(format!("more than {MAX_ROWS} custom rows"));
        }
        let mut ids = BTreeSet::new();
        for row in &self.custom_rows {
            if !valid_id(&row.id, 40) || !ids.insert(&row.id) {
                return Err("custom row ids must be unique and alphanumeric".into());
            }
            check_text("row name", &row.name, MAX_LABEL_LEN)?;
            if row.items.len() > MAX_ITEMS_PER_ROW {
                return Err(format!("more than {MAX_ITEMS_PER_ROW} items in a row"));
            }
            if row.playlist_id.as_deref().is_some_and(|p| !valid_id(p, 80)) {
                return Err("invalid playlist id".into());
            }
            for item in &row.items {
                if !is_page_url(&item.url) {
                    return Err(format!(
                        "only https://music.youtube.com/ addresses can be pinned: {}",
                        item.url.chars().take(100).collect::<String>()
                    ));
                }
                if !is_cover_url(&item.cover) {
                    return Err("cover must be an https image from Google".into());
                }
                check_text("item title", &item.title, 200)?;
            }
        }
        Ok(())
    }

    /// Same layout, ignoring the preset tag.
    fn same_content(&self, other: &Self) -> bool {
        let mut a = self.clone();
        a.preset = other.preset;
        a == *other
    }

    /// A change made by the user: the active preset becomes "custom".
    pub fn edited_from(mut self, current: &Self) -> Self {
        self.preset = if self.same_content(current) {
            current.preset
        } else {
            Preset::Custom
        };
        self
    }

    /// Presets reset sections and tags but never delete the user's pinned rows.
    pub fn preset(preset: Preset, current: &Self) -> Self {
        let base = Self {
            preset,
            custom_rows: current.custom_rows.clone(),
            live_rows: current.live_rows,
            ..Self::default()
        };
        let row_keys: Vec<String> = current
            .custom_rows
            .iter()
            .map(|r| format!("{CUSTOM_PREFIX}{}", r.id))
            .collect();
        match preset {
            // Untouched YouTube Music: our rows are kept but hidden.
            Preset::Default => Self {
                hidden_sections: row_keys,
                ..base
            },
            Preset::Minimal => Self {
                new_sections: NewSections::Hide,
                shown_sections: MINIMAL_KEEP.iter().map(|s| (*s).to_owned()).collect(),
                tags: TagSettings {
                    hide_bar: true,
                    ..TagSettings::default()
                },
                ..base
            },
            // Everything, with the user's rows on top.
            Preset::Complete => Self {
                section_order: row_keys,
                ..base
            },
            Preset::Custom => Self {
                preset: Preset::Custom,
                ..current.clone()
            },
        }
    }

    pub fn is_visible(&self, key: &str) -> bool {
        if self.hidden_sections.iter().any(|k| k == key) {
            return false;
        }
        self.new_sections == NewSections::Show
            || key.starts_with(CUSTOM_PREFIX)
            || self.shown_sections.iter().any(|k| k == key)
    }
}

/// Display order: saved order first (keys that exist), then everything new, as discovered.
pub fn merge_order(saved: &[String], present: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    saved
        .iter()
        .filter(|k| present.contains(k))
        .chain(present.iter())
        .filter(|k| seen.insert(k.as_str()))
        .cloned()
        .collect()
}

// ---------------------------------------------------------------- migration / import

/// Upgrades older documents to the current schema before strict parsing.
pub fn migrate(mut v: Value) -> Result<Value, String> {
    let obj = v
        .as_object_mut()
        .ok_or("the layout must be a JSON object")?;
    let version = match obj.get("version") {
        None => 0,
        Some(n) => n.as_u64().ok_or("version must be a number")?,
    };
    if version > u64::from(SCHEMA_VERSION) {
        return Err(format!(
            "this layout comes from a newer application (version {version})"
        ));
    }
    // v0 (pre-release) had no version field; every other field has the same meaning.
    obj.insert("version".into(), Value::from(SCHEMA_VERSION));
    Ok(v)
}

/// Parses and validates a layout from untrusted text (import).
pub fn parse_layout(text: &str) -> Result<HomeLayout, String> {
    if text.len() > MAX_IMPORT_BYTES {
        return Err("file too large (256 KB maximum)".into());
    }
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let layout: HomeLayout =
        serde_json::from_value(migrate(v)?).map_err(|e| format!("not a home layout: {e}"))?;
    layout.validate()?;
    Ok(layout)
}

// ---------------------------------------------------------------- registry

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub key: String,
    pub title: String,
    /// Unix seconds.
    #[serde(default)]
    pub last_seen: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Registry {
    pub sections: Vec<Seen>,
    pub tags: Vec<Seen>,
}

const DAY: u64 = 86_400;

fn merge_seen(list: &mut Vec<Seen>, reported: Vec<Seen>, now: u64) -> bool {
    let mut changed = false;
    for r in reported.into_iter().take(MAX_REGISTRY) {
        if r.key.is_empty()
            || check_text("key", &r.key, MAX_KEY_LEN).is_err()
            || check_text("title", &r.title, MAX_KEY_LEN).is_err()
        {
            continue;
        }
        match list.iter_mut().find(|s| s.key == r.key) {
            Some(s) => {
                if s.title != r.title || now.saturating_sub(s.last_seen) > DAY {
                    s.title = r.title;
                    s.last_seen = now;
                    changed = true;
                }
            }
            None => {
                list.push(Seen {
                    last_seen: now,
                    ..r
                });
                changed = true;
            }
        }
    }
    if list.len() > MAX_REGISTRY {
        list.sort_by_key(|s| std::cmp::Reverse(s.last_seen));
        list.truncate(MAX_REGISTRY);
    }
    changed
}

impl Registry {
    /// Returns `true` when something worth saving changed.
    pub fn record(&mut self, sections: Vec<Seen>, tags: Vec<Seen>, now: u64) -> bool {
        let a = merge_seen(&mut self.sections, sections, now);
        let b = merge_seen(&mut self.tags, tags, now);
        a || b
    }
}

// ---------------------------------------------------------------- state & commands

#[derive(Default)]
pub struct HomeState(Mutex<(HomeLayout, Registry)>);

impl HomeState {
    fn lock(&self) -> std::sync::MutexGuard<'_, (HomeLayout, Registry)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn layout(&self) -> HomeLayout {
        self.lock().0.clone()
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn persist<T: Serialize>(app: &AppHandle, key: &str, value: &T) {
    let r = app
        .store(STORE_FILE)
        .map_err(|e| e.to_string())
        .and_then(|st| {
            st.set(key, serde_json::to_value(value).map_err(|e| e.to_string())?);
            st.save().map_err(|e| e.to_string())
        });
    if let Err(e) = r {
        tracing::error!("home layout save: {e}");
    }
}

/// Startup: a broken stored layout is ignored (and left on disk), never fatal.
pub fn load(app: &AppHandle) {
    let Ok(store) = app.store(STORE_FILE) else {
        return;
    };
    let layout = store
        .get(LAYOUT_KEY)
        .and_then(|v| match parse_layout(&v.to_string()) {
            Ok(l) => Some(l),
            Err(e) => {
                tracing::warn!("stored home layout ignored: {e}");
                None
            }
        })
        .unwrap_or_default();
    let registry = store
        .get(REGISTRY_KEY)
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    *app.state::<HomeState>().lock() = (layout, registry);
}

/// Stores a validated layout, then updates the page and the settings window.
fn commit(app: &AppHandle, layout: HomeLayout) -> HomeLayout {
    app.state::<HomeState>().lock().0 = layout.clone();
    persist(app, LAYOUT_KEY, &layout);
    match serde_json::to_string(&layout) {
        Ok(json) => crate::player::eval_in_ytm(
            app,
            &format!("window.__ytmr&&window.__ytmr.home&&window.__ytmr.home.setLayout({json})"),
        ),
        Err(e) => tracing::error!("home layout serialize: {e}"),
    }
    let _ = app.emit_to("settings", "home-changed", ());
    layout
}

#[tauri::command]
pub fn home_layout_get(state: State<'_, HomeState>) -> HomeLayout {
    state.layout()
}

#[tauri::command]
pub fn home_layout_set(app: AppHandle, layout: Value) -> Result<HomeLayout, String> {
    // Same path as an import: size limit, strict types, validation.
    let new = parse_layout(&layout.to_string())?;
    let current = app.state::<HomeState>().layout();
    Ok(commit(&app, new.edited_from(&current)))
}

#[tauri::command]
pub fn home_registry_report(
    app: AppHandle,
    state: State<'_, HomeState>,
    sections: Vec<Seen>,
    tags: Vec<Seen>,
    on_home: bool,
) {
    // The title bar only shows "Customize" on the home page.
    let _ = app.emit_to("titlebar", "home-page", on_home);
    let changed = {
        let mut g = state.lock();
        g.1.record(sections, tags, now()).then(|| g.1.clone())
    };
    if let Some(registry) = changed {
        persist(&app, REGISTRY_KEY, &registry);
        let _ = app.emit_to("settings", "home-changed", ());
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionView {
    key: String,
    title: String,
    visible: bool,
    custom: bool,
}

#[derive(Serialize)]
pub struct HomeView {
    layout: HomeLayout,
    sections: Vec<SectionView>,
    tags: Vec<SectionView>,
}

pub fn view(layout: &HomeLayout, registry: &Registry) -> (Vec<String>, BTreeMap<String, String>) {
    let mut titles: BTreeMap<String, String> = BTreeMap::new();
    let mut present: Vec<String> = Vec::new();
    for s in &registry.sections {
        present.push(s.key.clone());
        titles.insert(s.key.clone(), s.title.clone());
    }
    for r in &layout.custom_rows {
        let key = format!("{CUSTOM_PREFIX}{}", r.id);
        present.push(key.clone());
        titles.insert(key, r.name.clone());
    }
    (merge_order(&layout.section_order, &present), titles)
}

/// Everything the settings tab needs, already in display order.
#[tauri::command]
pub fn home_view(state: State<'_, HomeState>) -> HomeView {
    let (layout, registry) = state.lock().clone();
    let (order, titles) = view(&layout, &registry);
    let sections = order
        .into_iter()
        .map(|key| SectionView {
            title: titles.get(&key).cloned().unwrap_or_else(|| key.clone()),
            visible: layout.is_visible(&key),
            custom: key.starts_with(CUSTOM_PREFIX),
            key,
        })
        .collect();
    let tag_keys: Vec<String> = registry.tags.iter().map(|t| t.key.clone()).collect();
    let tags = merge_order(&layout.tags.order, &tag_keys)
        .into_iter()
        .map(|key| SectionView {
            title: registry
                .tags
                .iter()
                .find(|t| t.key == key)
                .map_or_else(|| key.clone(), |t| t.title.clone()),
            visible: !layout.tags.hidden.contains(&key),
            custom: false,
            key,
        })
        .collect();
    HomeView {
        layout,
        sections,
        tags,
    }
}

#[tauri::command]
pub fn home_preset(app: AppHandle, preset: Preset) -> HomeLayout {
    let current = app.state::<HomeState>().layout();
    commit(&app, HomeLayout::preset(preset, &current))
}

#[tauri::command]
pub fn home_reset(app: AppHandle) -> HomeLayout {
    commit(&app, HomeLayout::default())
}

/// Writes the layout to the Downloads folder and returns the file path.
#[tauri::command]
pub fn home_export(app: AppHandle) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let path = dir.join("ytmr-home-layout.json");
    let json = serde_json::to_string_pretty(&app.state::<HomeState>().layout())
        .map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

/// Replaces the layout with an imported one; an invalid file changes nothing.
#[tauri::command]
pub fn home_import(app: AppHandle, json: String) -> Result<HomeLayout, String> {
    Ok(commit(&app, parse_layout(&json)?))
}

/// "Customize" button of the title bar.
#[tauri::command]
pub fn home_edit_toggle(app: AppHandle) {
    crate::player::eval_in_ytm(
        &app,
        "window.__ytmr&&window.__ytmr.home&&window.__ytmr.home.toggleEdit()",
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emojis_are_short_and_optional() {
        let l = parse_layout(r#"{"version":1,"emojis":{"a":"👨‍👩‍👧"}}"#).unwrap();
        assert_eq!(l.emojis["a"], "👨‍👩‍👧");
        assert!(parse_layout(r#"{"version":1}"#).unwrap().emojis.is_empty());
        let long = format!(r#"{{"version":1,"emojis":{{"a":"{}"}}}}"#, "x".repeat(17));
        assert!(parse_layout(&long).is_err());
    }

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| (*x).to_owned()).collect()
    }

    fn row(id: &str) -> CustomRow {
        CustomRow {
            id: id.into(),
            name: "Mes pins".into(),
            items: vec![PinnedItem {
                url: "https://music.youtube.com/playlist?list=PL1".into(),
                title: "P".into(),
                cover: "https://lh3.googleusercontent.com/x=w120".into(),
            }],
            playlist_id: None,
        }
    }

    #[test]
    fn order_keeps_saved_then_appends_new() {
        let out = merge_order(&s(&["c", "a", "gone"]), &s(&["a", "b", "c", "d"]));
        assert_eq!(out, s(&["c", "a", "b", "d"]));
        assert_eq!(merge_order(&[], &s(&["a", "a"])), s(&["a"]));
    }

    #[test]
    fn visibility_and_new_sections_policy() {
        let mut l = HomeLayout {
            hidden_sections: s(&["h"]),
            ..Default::default()
        };
        assert!(l.is_visible("new") && !l.is_visible("h"));
        l.new_sections = NewSections::Hide;
        l.shown_sections = s(&["kept"]);
        assert!(!l.is_visible("new"));
        assert!(l.is_visible("kept") && l.is_visible("custom:1"));
    }

    #[test]
    fn validation_rejects_bad_input() {
        let ok = HomeLayout {
            custom_rows: vec![row("r1")],
            ..Default::default()
        };
        assert!(ok.validate().is_ok());

        for bad_url in [
            "http://music.youtube.com/x",
            "https://music.youtube.com.evil.io/x",
            "https://user@music.youtube.com/x",
            "javascript:alert(1)",
        ] {
            let mut l = ok.clone();
            l.custom_rows[0].items[0].url = bad_url.into();
            assert!(l.validate().is_err(), "{bad_url}");
        }
        let mut l = ok.clone();
        l.custom_rows[0].items[0].cover = "https://evil.io/a.png".into();
        assert!(l.validate().is_err());
        let mut l = ok.clone();
        l.labels.insert("k".into(), "x".repeat(MAX_LABEL_LEN + 1));
        assert!(l.validate().is_err());
        let mut l = ok.clone();
        l.section_order = vec!["k".into(); MAX_KEYS + 1];
        assert!(l.validate().is_err());
        let mut l = ok.clone();
        l.custom_rows.push(row("r1"));
        assert!(l.validate().is_err(), "duplicate row id");
    }

    #[test]
    fn migration_and_versions() {
        let v0 = parse_layout(r#"{"hiddenSections":["a"]}"#).unwrap();
        assert_eq!(v0.version, SCHEMA_VERSION);
        assert_eq!(v0.hidden_sections, s(&["a"]));
        assert!(parse_layout(r#"{"version":2}"#)
            .unwrap_err()
            .contains("newer"));
        assert!(parse_layout(r#"{"version":1,"surprise":true}"#).is_err());
        assert!(parse_layout("[]").is_err());
        assert!(parse_layout(&" ".repeat(MAX_IMPORT_BYTES + 1)).is_err());
    }

    #[test]
    fn export_import_round_trip() {
        let mut l = HomeLayout {
            custom_rows: vec![row("r1")],
            preset: Preset::Custom,
            ..Default::default()
        };
        l.labels.insert("mix".into(), "Mes mix".into());
        let json = serde_json::to_string_pretty(&l).unwrap();
        assert_eq!(parse_layout(&json).unwrap(), l);
    }

    #[test]
    fn presets_keep_pins() {
        let current = HomeLayout {
            custom_rows: vec![row("r1")],
            ..Default::default()
        };
        let d = HomeLayout::preset(Preset::Default, &current);
        assert!(!d.is_visible("custom:r1") && d.is_visible("anything"));
        let m = HomeLayout::preset(Preset::Minimal, &current);
        assert!(m.tags.hide_bar && !m.is_visible("podcasts") && m.is_visible("ecouter a nouveau"));
        let c = HomeLayout::preset(Preset::Complete, &current);
        assert_eq!(c.section_order, s(&["custom:r1"]));
        for l in [d, m, c] {
            assert_eq!(l.custom_rows.len(), 1);
            assert!(l.validate().is_ok());
        }
    }

    #[test]
    fn any_edit_switches_to_custom() {
        let cur = HomeLayout {
            preset: Preset::Minimal,
            ..Default::default()
        };
        assert_eq!(cur.clone().edited_from(&cur).preset, Preset::Minimal);
        let mut new = cur.clone();
        new.tags.hide_bar = true;
        assert_eq!(new.edited_from(&cur).preset, Preset::Custom);
    }

    #[test]
    fn registry_records_and_saves_only_changes() {
        let seen = |k: &str| Seen {
            key: k.into(),
            title: k.to_uppercase(),
            last_seen: 0,
        };
        let mut r = Registry::default();
        assert!(r.record(vec![seen("a")], vec![seen("t")], 100));
        assert!(!r.record(vec![seen("a")], vec![], 200));
        assert!(r.record(vec![seen("a")], vec![], 100 + 2 * DAY));
        assert!(!r.record(vec![seen("")], vec![], 100));
        let (order, titles) = view(&HomeLayout::default(), &r);
        assert_eq!(order, s(&["a"]));
        assert_eq!(titles["a"], "A");
    }
}
