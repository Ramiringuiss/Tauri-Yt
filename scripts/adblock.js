(() => {
  "use strict";

  // Solo actuar en dominios de YouTube para no interferir con accounts.google.com.
  if (!window.location.hostname.includes("youtube.com")) return;

  if (window.__ytmAdblockInitialized) {
    return;
  }
  window.__ytmAdblockInitialized = true;

  const AD_KEYS = [
    "adPlacements",
    "playerAds",
    "adSlots",
    "adBreakHeartbeatParams",
  ];

  const SKIP_SELECTORS = [
    ".ytp-ad-skip-button",
    ".ytp-ad-skip-button-modern",
    ".ytp-skip-ad-button",
    ".videoAdUiSkipButton",
  ].join(", ");

  const PROMO_CSS = `
    ytmusic-mealbar-promo-renderer,
    ytmusic-statement-banner-renderer,
    ytmusic-upsell-dialog-renderer,
    ytmusic-fullpage-promo-renderer,
    #player-ads,
    .ytp-ad-overlay-container {
      display: none !important;
    }

    tp-yt-paper-dialog:has(ytmusic-upsell-dialog-renderer),
    tp-yt-paper-dialog:has(ytmusic-mealbar-promo-renderer) {
      display: none !important;
    }
  `;

  function hasAdKeyText(text) {
    for (let i = 0; i < AD_KEYS.length; i++) {
      if (text.includes(AD_KEYS[i])) {
        return true;
      }
    }
    return false;
  }

  function stripAdProperties(value, seen) {
    if (!value || typeof value !== "object") {
      return value;
    }

    if (!seen) {
      seen = new WeakSet();
    }
    if (seen.has(value)) {
      return value;
    }
    seen.add(value);

    if (Array.isArray(value)) {
      for (let i = 0; i < value.length; i++) {
        stripAdProperties(value[i], seen);
      }
      return value;
    }

    for (let i = 0; i < AD_KEYS.length; i++) {
      const key = AD_KEYS[i];
      if (Object.prototype.hasOwnProperty.call(value, key)) {
        delete value[key];
      }
    }

    const keys = Object.keys(value);
    for (let i = 0; i < keys.length; i++) {
      const child = value[keys[i]];
      if (child && typeof child === "object") {
        stripAdProperties(child, seen);
      }
    }

    return value;
  }

  // =========================================================================
  // Capa 1 (JSON / API): Interceptar JSON.parse y Response.prototype.json
  // =========================================================================
  const originalJsonParse = JSON.parse;
  JSON.parse = function patchedJsonParse(text, reviver) {
    const parsed =
      arguments.length <= 1
        ? originalJsonParse.call(this, text)
        : originalJsonParse.call(this, text, reviver);

    if (
      parsed &&
      typeof parsed === "object" &&
      typeof text === "string" &&
      hasAdKeyText(text)
    ) {
      stripAdProperties(parsed);
    }

    return parsed;
  };

  if (typeof Response !== "undefined" && Response.prototype) {
    const originalResponseJson = Response.prototype.json;
    Response.prototype.json = function patchedResponseJson() {
      const url = typeof this.url === "string" ? this.url : "";
      const isTargetEndpoint =
        url.includes("/youtubei/v1/player") ||
        url.includes("/youtubei/v1/next");

      const promise = originalResponseJson.call(this);
      if (!isTargetEndpoint) {
        return promise;
      }

      return promise.then((data) => stripAdProperties(data));
    };
  }

  // =========================================================================
  // Capa 3 (Limpieza visual): Ocultar banners y popups de YouTube Music Premium
  // =========================================================================
  function injectPromoCss() {
    if (document.getElementById("ytm-adblock-style")) {
      return;
    }

    const target = document.head || document.documentElement;
    if (!target) {
      return;
    }

    const style = document.createElement("style");
    style.id = "ytm-adblock-style";
    style.textContent = PROMO_CSS;
    target.appendChild(style);
  }

  injectPromoCss();

  // =========================================================================
  // Capa 2 (Respaldo en DOM): MutationObserver ligero sobre el reproductor
  // =========================================================================
  let mutedByAdblock = false;
  let previousMutedState = false;
  let playerObserver = null;
  let observedPlayer = null;
  let observedVideo = null;

  function handleAdPlayback(player) {
    if (!player) {
      return;
    }

    const video = player.querySelector("video");
    const isAdShowing = player.classList.contains("ad-showing");

    if (!isAdShowing) {
      if (mutedByAdblock && video) {
        video.muted = previousMutedState;
        mutedByAdblock = false;
      }
      return;
    }

    if (video) {
      if (!mutedByAdblock) {
        previousMutedState = video.muted;
        mutedByAdblock = true;
      }
      video.muted = true;

      if (
        Number.isFinite(video.duration) &&
        video.duration > 0 &&
        video.currentTime < video.duration
      ) {
        video.currentTime = video.duration;
      }
    }

    const skipButton = player.querySelector(SKIP_SELECTORS);
    if (skipButton && typeof skipButton.click === "function") {
      skipButton.click();
    }
  }

  function attachVideoListener(player) {
    const video = player.querySelector("video");
    if (!video || video === observedVideo) {
      return;
    }
    observedVideo = video;
    video.addEventListener("durationchange", () => {
      if (player.classList.contains("ad-showing")) {
        handleAdPlayback(player);
      }
    });
  }

  function observePlayer(player) {
    if (!player || player === observedPlayer) {
      return;
    }

    if (playerObserver) {
      playerObserver.disconnect();
    }

    observedPlayer = player;
    attachVideoListener(player);
    handleAdPlayback(player);

    playerObserver = new MutationObserver(() => {
      attachVideoListener(player);
      handleAdPlayback(player);
    });

    playerObserver.observe(player, {
      attributes: true,
      attributeFilter: ["class"],
      childList: true,
      subtree: true,
    });
  }

  function setupDomObserver() {
    injectPromoCss();

    const existingPlayer = document.querySelector(".html5-video-player");
    if (existingPlayer) {
      observePlayer(existingPlayer);
      return;
    }

    const root = document.documentElement;
    if (!root) {
      return;
    }

    const bootstrapObserver = new MutationObserver(() => {
      injectPromoCss();
      const player = document.querySelector(".html5-video-player");
      if (player) {
        observePlayer(player);
        bootstrapObserver.disconnect();
      }
    });

    bootstrapObserver.observe(root, {
      childList: true,
      subtree: true,
    });
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", setupDomObserver, {
      once: true,
    });
  } else {
    setupDomObserver();
  }
})();
