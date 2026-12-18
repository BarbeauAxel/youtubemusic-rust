# YouTube Music Rust

Client de bureau **non officiel** pour [YouTube Music](https://music.youtube.com), écrit en **Rust avec Tauri 2**, conçu pour être **léger et rapide** (pas d'Electron, pas de Chromium embarqué : la webview du système est utilisée).

Il est inspiré de [ytmdesktop](https://github.com/ytmdesktop/ytmdesktop) (Electron + Vue), dont il reprend les fonctionnalités et le style, avec une empreinte mémoire et disque bien plus faible.

> ⚠️ **Projet éducatif.** Non affilié à Google ni à YouTube. « YouTube » et « YouTube Music » sont des marques de Google LLC.

## Fonctionnalités

- Fenêtre principale qui charge `https://music.youtube.com` : connectez-vous avec votre compte Google directement sur le site (la connexion reste dans l'appli ; la session persiste entre deux lancements).
- **Connexion Google via votre navigateur** : Google refuse la connexion dans une webview embarquée ; l'appli ouvre donc Chrome (ou un autre navigateur Chromium) avec un profil temporaire, vous vous connectez une fois, puis la session est copiée dans l'appli et le profil temporaire est supprimé.
- Barre de titre personnalisée (retour / avant / accueil, mini-lecteur, réglages, réduire / agrandir / fermer), thème sombre façon ytmdesktop.
- Instance unique, position et taille de la fenêtre mémorisées, démarrage avec le système, démarrage réduit.
- Icône dans la zone de notification (lecture/pause, suivant, précédent, afficher/masquer, quitter) et option « fermer = réduire dans le tray ».
- Contrôles média de l'OS (SMTC / overlay média Windows avec titre et pochette, MPRIS sous Linux, Now Playing sous macOS) et touches média du clavier.
- Raccourcis globaux configurables (lecture/pause, suivant, précédent, volume, like).
- Blocage basique des pubs et promotions (masquage CSS + saut des pubs du lecteur), actif par défaut ; CSS personnalisé.
- **Discord Rich Presence** (désactivé par défaut, ID d'application à saisir).
- **Last.fm** : now playing + scrobble selon les règles officielles (> 30 s, 50 % ou 4 min) (désactivé par défaut, clé API et secret à saisir).
- **Serveur compagnon** HTTP + WebSocket local, protégé par un code à valider dans l'appli (désactivé par défaut) : voir [docs/COMPANION_API.md](docs/COMPANION_API.md).
- **Mini-lecteur** toujours au premier plan.
- **Accueil personnalisable** (voir ci-dessous).

## Personnaliser l'accueil

Sur la page d'accueil, cliquez sur le crayon de la barre de titre (ou Ctrl+Maj+E), ou ouvrez **Réglages → Accueil**. Vous pouvez :

- masquer la barre de tags, ou des tags un par un, et changer leur ordre ;
- afficher, masquer, réordonner (glisser-déposer ou flèches) et renommer les sections, et mettre un emoji devant leur titre ;
- épingler des playlists, albums et artistes dans vos propres rangées (tuile « + Ajouter » de la rangée, bouton « Épingler à l’accueil » flottant en bas à droite de leur page, ou par adresse dans les réglages) ;
- appliquer un préréglage (YouTube par défaut, Minimal, Complet), exporter / importer la disposition en JSON, tout réinitialiser.

Les sections sont reconnues à leur titre : si YouTube le change, elle est traitée comme une nouvelle section. Détails, limites et format JSON : [docs/HOME_CUSTOMIZATION.md](docs/HOME_CUSTOMIZATION.md).

Aucune clé n'est embarquée : l'ID Discord et la clé/secret Last.fm sont des réglages, vides par défaut.

## Installation

Pas de binaire publié pour l'instant : compilez depuis les sources (voir ci-dessous). Les artefacts de la CI (`.github/workflows/ci.yml`) servent à vérifier que le projet compile sur Windows, Linux et macOS.

## Compilation

Prérequis : [Rust](https://rustup.rs) stable, Node.js ≥ 20, et les [prérequis Tauri 2](https://tauri.app/start/prerequisites/) de votre OS (Windows : MSVC Build Tools + WebView2 ; Linux : `webkit2gtk-4.1`, `libappindicator`, etc.).

```bash
npm install
npm run tauri dev      # développement
npm run tauri build    # exécutable + installeurs dans src-tauri/target/release
```

Tests et qualité :

```bash
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Le script injecté dans music.youtube.com est écrit en TypeScript (`src/inject/`) et compilé vers `src-tauri/inject/ytmr.js` (fichier versionné pour que `cargo build` fonctionne seul) : `npm run build:inject`.

## Architecture

```
src/                       Fenêtres locales (Vite + TypeScript, sans framework)
  titlebar.*, settings.*, miniplayer.*, authorize.*
  inject/                  Script injecté dans music.youtube.com
    selectors.ts           TOUS les sélecteurs DOM (à corriger ici quand YouTube change)
    index.ts               Lecture de l'état (événements, pas de polling) + API window.__ytmr
src-tauri/src/
  windows.rs               Fenêtre principale = barre de titre locale + webview distante "ytm"
  state.rs                 État central du lecteur (RwLock + canal broadcast)
  player.rs                Commandes du lecteur (eval de window.__ytmr.*)
  settings.rs              Réglages persistants (plugin-store)
  tray.rs, media.rs, shortcuts.rs
  integrations/            discord, lastfm (+ règles de scrobble), companion (axum)
src-tauri/capabilities/    ytm-remote.json : le site distant ne peut appeler QUE player_report
```

Principes de performance : aucune boucle active côté Rust (tout est piloté par le canal d'état), les intégrations ne démarrent que si elles sont activées, le script injecté réagit aux événements du lecteur et n'envoie que ce qui a changé (position au plus 1 fois par seconde), profil release optimisé (`opt-level = 3`, LTO, `codegen-units = 1`, `strip`, `panic = "abort"`).

Voir aussi [docs/DECISIONS.md](docs/DECISIONS.md) et [docs/PROGRESS.md](docs/PROGRESS.md).

## Crédits

- [ytmdesktop](https://github.com/ytmdesktop/ytmdesktop) (GPL-3.0) : inspiration pour les fonctionnalités, l'apparence et l'API compagnon.
- [Tauri](https://tauri.app), [souvlaki](https://github.com/Sinono3/souvlaki), [discord-rich-presence](https://github.com/vionya/discord-rich-presence), [axum](https://github.com/tokio-rs/axum).

## Licence

[GPL-3.0](LICENSE), comme ytmdesktop.
