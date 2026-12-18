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
