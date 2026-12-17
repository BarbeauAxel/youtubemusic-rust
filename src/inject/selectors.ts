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
