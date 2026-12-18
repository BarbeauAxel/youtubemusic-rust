# Home page customization

## DOM of the home page (observed 2026-12, signed out, desktop)

Observed on the live site with a headless Chrome and a throw-away profile (no account). The signed-in home has more and different sections but uses the same renderers.

```
ytmusic-browse-response#browse-page          .browseId === "FEmusic_home" on the home page
└─ ytmusic-section-list-renderer
   ├─ div#header
   │  └─ ytmusic-chip-cloud-renderer
   │     └─ iron-selector#chips              tags row
   │        └─ ytmusic-chip-cloud-chip-renderer …   (label: yt-formatted-string.text)
   ├─ div#contents                           sections
   │  ├─ ytmusic-carousel-shelf-renderer
   │  │  ├─ … ytmusic-carousel-shelf-basic-header-renderer  (title: .title ; small line: .strapline)
   │  │  └─ ytmusic-carousel#ytmusic-carousel
   │  └─ ytmusic-tastebuilder-shelf-renderer  (no title)
   └─ div#continuations                      more sections are appended to #contents on scroll
```

Facts the implementation relies on:

- The site is a single-page app. `history.pushState` happens ~100 ms **before** the content is replaced, while `browse.browseId` changes **with** the content. "Are we on the home?" therefore checks both.
- The same `ytmusic-browse-response` element is reused by Explore, playlists, etc.
- `yt-navigate-finish` is **not** dispatched; navigation is detected by wrapping `history.pushState` / `replaceState` and listening to `popstate`.
- Internal navigation without reload: dispatch `yt-navigate` with `{ detail: { endpoint } }` on `ytmusic-app`.
- Playlist / album header: `ytmusic-responsive-header-renderer` (`h1`, thumbnail `img`). Artist header: `ytmusic-immersive-header-renderer`; the artist URL may be `/@Handle`.

All selectors live in `src/inject/selectors.ts`.

## How it works

- **Source of truth**: `HomeLayout`, owned by `src-tauri/src/home.rs`, stored in the settings store (`homeLayout`; seen sections and tags in `homeRegistry`).
- **Page**: the layout is part of the initialization script, so CSS exists before the first section is painted. The script marks each section and tag with `data-ytmr-key` and generates one stylesheet: `display:none` to hide, flex column + CSS `order` to reorder, `::after` to rename. **No site node is moved or removed.**
- **Updates**: a `MutationObserver` exists only while the home page is shown (infinite scroll, late content). No polling.
- **Editing**: two editors write the same layout: the settings tab "Accueil", and the in-page edit mode ("Personnaliser" button of the title bar, or Ctrl+Shift+E; Escape or "Terminé" to leave). In both, a block is dragged by grabbing it anywhere (arrow keys when it is focused) and its actions appear on hover. A change in one reaches the other.
- **IPC**: the remote page may only call `home_layout_get`, `home_layout_set` and `home_registry_report`.

## Keys

The key of a section or tag is its title, lower-cased, without accents, punctuation or emoji (`Écouter à nouveau` -> `ecouter a nouveau`). A section without a title is `type:<renderer tag>`; duplicates get ` #2`, ` #3`; custom rows are `custom:<id>`.

## Limits

- YouTube gives sections no stable identifier. A title that changes (other interface language, "Mix pour <prénom>", daily themes) is a **new section**: its previous order, visibility and name do not apply to it.
- The "Minimal" preset recognizes a few French and English titles. If it matches nothing and there is no custom row, everything is shown again after 4 s instead of leaving the home empty.
- Sections are known only after they were displayed once (more appear while scrolling).
- Covers of pinned items and live playlist rows come from the site's internal `browse` call (through the app's own client). It may change without notice: an item then keeps its music-note icon, and a live row shows its shortcuts.
- Sidebar and player bar are not customizable.
- Maximum: 300 keys per list, 80 characters per label, 20 custom rows, 50 items per row, 256 KB per imported file.

## Export format

"Exporter (JSON)" writes `ytmr-home-layout.json` to the Downloads folder:

```json
{
  "version": 1,
  "preset": "custom",
  "sectionOrder": ["custom:r1", "ecouter a nouveau"],
  "hiddenSections": ["clips video"],
  "shownSections": [],
  "labels": { "ecouter a nouveau": "Mes favoris" },
  "emojis": { "ecouter a nouveau": "🔥" },
  "tags": { "hideBar": false, "hidden": ["sport"], "order": ["detente", "energie"] },
  "newSections": "show",
  "customRows": [
    {
      "id": "r1",
      "name": "Épinglés",
      "items": [{ "url": "https://music.youtube.com/playlist?list=PL123", "title": "Ma playlist", "cover": "" }],
      "playlistId": null
    }
  ],
  "liveRows": false
}
```

Import refuses unknown fields, newer versions, oversized content, pinned addresses other than `https://music.youtube.com/` and covers outside Google image hosts; the current layout is then left unchanged.
