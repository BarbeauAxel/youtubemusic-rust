// ALL DOM selectors used on music.youtube.com live here.
// YouTube changes them often: when something stops working, fix it in this file only.

export const SEL = {
  playerBar: "ytmusic-player-bar",
  title: "ytmusic-player-bar .title",
  byline: "ytmusic-player-bar .byline",
  likeRenderer: "ytmusic-player-bar ytmusic-like-button-renderer",
  likeButton: "ytmusic-player-bar ytmusic-like-button-renderer #button-shape-like button, ytmusic-player-bar ytmusic-like-button-renderer .like",
  dislikeButton: "ytmusic-player-bar ytmusic-like-button-renderer #button-shape-dislike button, ytmusic-player-bar ytmusic-like-button-renderer .dislike",
  playPause: "ytmusic-player-bar #play-pause-button",
  next: "ytmusic-player-bar .next-button",
  previous: "ytmusic-player-bar .previous-button",
  moviePlayer: "#movie_player",
  video: "video",
  adShowing: ".ad-showing, .ad-interrupting",
  skipAdButton: ".ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button",
} as const;

/** Attribute on the like renderer holding LIKE / DISLIKE / INDIFFERENT. */
export const LIKE_ATTR = "like-status";

/** Basic ad / upsell hiding (used when "block ads" is on). */
export const AD_HIDE_CSS = `
ytmusic-mealbar-promo-renderer,
ytmusic-statement-banner-renderer,
ytmusic-popup-container ytmusic-upsell-dialog-renderer,
.ytmusic-player-page-ad,
ytmusic-player-bar .advertisement,
#masthead-ad, .ytp-ad-module, .video-ads, ytd-promoted-sparkles-web-renderer,
tp-yt-paper-dialog.ytmusic-popup-container:has(ytmusic-upsell-dialog-renderer) { display: none !important; }
`;

/** Home page customization (see docs/HOME_CUSTOMIZATION.md for the observed structure). */
export const HOME = {
  app: "ytmusic-app",
  browse: "ytmusic-browse-response",
  /** `browseId` of the browse element while it shows the home page. */
  browseId: "FEmusic_home",
  /** Inside the browse element. */
  contents: "ytmusic-section-list-renderer > #contents",
  /** Inside a section. Never matches item titles. */
  sectionTitle:
    "ytmusic-carousel-shelf-basic-header-renderer .title, ytmusic-shelf-renderer > h2 .title, ytmusic-grid-renderer #header .title",
  /** Item list of a site shelf (it carries the page margin): our rows copy its position and width. */
  shelfItems: ":scope > ytmusic-carousel-shelf-renderer ytmusic-carousel #items",
  chipCloud: "ytmusic-chip-cloud-renderer",
  chipRow: "ytmusic-chip-cloud-renderer #chips",
  chip: "ytmusic-chip-cloud-chip-renderer",
  chipText: ".text",
  /** The visible pill; the chip element itself has a 40px top padding. */
  chipBox: ".gradient-box",
  pageHeader:
    "ytmusic-responsive-header-renderer, ytmusic-detail-header-renderer, ytmusic-immersive-header-renderer, ytmusic-visual-header-renderer",
  headerTitle: "h1, .title",
  headerImage: "img",
  /** Sidebar entries; when signed in they include the user's playlists. */
  guideEntry: "ytmusic-guide-entry-renderer",
} as const;
