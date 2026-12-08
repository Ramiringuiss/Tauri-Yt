(() => {
  "use strict";

  // Solo actuar en dominios de YouTube para no interferir con accounts.google.com.
  if (!window.location.hostname.includes("youtube.com")) return;

  if (window.__ytmDiscordRpcInitialized) {
    return;
  }
  window.__ytmDiscordRpcInitialized = true;

  const POLL_INTERVAL_MS = 2500;
  const SEEK_THRESHOLD_SECS = 3.5;

  let lastSent = null;

  function getInvoke() {
    if (
      window.__TAURI__ &&
      window.__TAURI__.core &&
      typeof window.__TAURI__.core.invoke === "function"
    ) {
      return window.__TAURI__.core.invoke;
    }
    return null;
  }

  function getBestArtworkUrl(artwork) {
    if (!Array.isArray(artwork) || artwork.length === 0) {
      return "";
    }

    let bestUrl = "";
    let bestPixels = -1;

    for (let i = 0; i < artwork.length; i++) {
      const item = artwork[i];
      if (!item || typeof item.src !== "string" || !item.src) {
        continue;
      }

      let pixels = 0;
      if (typeof item.sizes === "string") {
        const match = item.sizes.match(/(\d+)\s*x\s*(\d+)/i);
        if (match) {
          pixels = Number(match[1]) * Number(match[2]);
        }
      }

      if (pixels >= bestPixels) {
        bestPixels = pixels;
        bestUrl = item.src;
      }
    }

    return bestUrl;
  }

  function readPlaybackState() {
    const metadata = navigator.mediaSession && navigator.mediaSession.metadata;
    if (!metadata || !metadata.title) {
      return null;
    }

    const player = document.querySelector(".html5-video-player");
    if (player && player.classList && player.classList.contains("ad-showing")) {
      return null;
    }

    const video =
      document.querySelector("video.html5-main-video") ||
      document.querySelector("video");

    const title = String(metadata.title).trim();
    if (!title) {
      return null;
    }

    const artist = metadata.artist ? String(metadata.artist).trim() : "";
    const coverUrl = getBestArtworkUrl(metadata.artwork);
    const isPlaying = Boolean(video && !video.paused && !video.ended);
    const durationSecs =
      video && Number.isFinite(video.duration) && video.duration > 0
        ? Math.round(video.duration)
        : null;
    const elapsedSecs =
      video && Number.isFinite(video.currentTime) && video.currentTime >= 0
        ? Math.floor(video.currentTime)
        : null;

    return {
      title,
      artist,
      coverUrl,
      durationSecs,
      elapsedSecs,
      isPlaying,
    };
  }

  function hasPlaybackChanged(current, previous, nowMs) {
    if (!previous) {
      return true;
    }

    if (
      current.title !== previous.title ||
      current.artist !== previous.artist ||
      current.coverUrl !== previous.coverUrl ||
      current.isPlaying !== previous.isPlaying ||
      current.durationSecs !== previous.durationSecs
    ) {
      return true;
    }

    if (
      current.isPlaying &&
      previous.isPlaying &&
      current.elapsedSecs !== null &&
      previous.elapsedSecs !== null
    ) {
      const elapsedSinceLastSend = (nowMs - previous.timestampMs) / 1000;
      const expectedElapsed = previous.elapsedSecs + elapsedSinceLastSend;
      if (Math.abs(current.elapsedSecs - expectedElapsed) > SEEK_THRESHOLD_SECS) {
        return true;
      }
    }

    return false;
  }

  function syncPresence() {
    const invoke = getInvoke();
    if (!invoke) {
      return;
    }

    const current = readPlaybackState();
    if (!current) {
      if (lastSent !== null) {
        lastSent = null;
        invoke("clear_presence").catch(() => {});
      }
      return;
    }

    const nowMs = Date.now();
    if (!hasPlaybackChanged(current, lastSent, nowMs)) {
      return;
    }

    lastSent = {
      title: current.title,
      artist: current.artist,
      coverUrl: current.coverUrl,
      durationSecs: current.durationSecs,
      isPlaying: current.isPlaying,
      elapsedSecs: current.elapsedSecs,
      timestampMs: nowMs,
    };

    invoke("update_presence", current).catch(() => {});
  }

  setInterval(syncPresence, POLL_INTERVAL_MS);

  window.addEventListener("beforeunload", () => {
    const invoke = getInvoke();
    if (invoke && lastSent !== null) {
      invoke("clear_presence").catch(() => {});
    }
  });
})();
