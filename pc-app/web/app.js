(() => {
  "use strict";

  const $ = (id) => document.getElementById(id);

  const state = {
    tab: "home",
    prevTab: "home",
    chip: "",
    isSearch: false,
    searchQuery: "",
    continuation: "",
    items: [],
    libTab: "saved",
    savedIds: new Set(),
    subIds: new Set(),
    userQueue: [],
    settings: {
      dark_theme: true,
      default_quality: "auto",
      autoplay_next: true,
      close_to_tray: true,
      custom_mirror_url: "",
      download_dir: "",
      group_by_playlist: true,
      language: "vi",
    },
    account: { signed_in: false, label: "Khách", has_cookie: false, oauth_client_id: "", name: "", handle: "", email: "", avatar_url: "" },
    isLoadingMore: false,
    currentVideo: null,
    currentDetails: null,
    currentStreamIdx: 0,
    dualMode: false,
    audioOnly: false,
    miniMode: false,
    failedStreamIdx: new Set(),
    suggestTimer: null,
    suggestItems: [],
    suggestActive: -1,
    isComposing: false,
    ctxVideo: null,
    dlVideo: null,
    dlDetails: null,
    pairPollTimer: null,
    oauthDevice: null,
    idleTimer: null,
    seeking: false,
    toastTimer: null,
    lastTapSide: "",
    lastTapTime: 0,
    reqToken: 0,
    lastSyncAt: 0,
    syncTimer: null,
    avSyncTimer: null,
    userPaused: false,
    clearingMedia: false,
    clearToken: 0,
    playAttemptId: 0,
    lastHandledErrorAttempt: 0,
    autoMirrorRetried: false,
    pendingResumeSec: 0,
    bgNotified: false,
    multiSelectMode: false,
    batchSelection: new Map(),
    dlDraftItems: [],
    dlPollTimer: null,
    dlDrawerCollapsed: false,
    activePlaylist: null,
    offlineFilterType: "all",
    offlineFilterPlaylist: "",
    isBgWindow: new URLSearchParams(window.location.search).get("bg") === "1",
  };

  // --- SVG helpers ---
  const ICON_PLAY = '<path d="M8 5v14l11-7z"/>';
  const ICON_PAUSE = '<path d="M6 19h4V5H6v14zm8-14v14h4V5h-4z"/>';
  const ICON_VOL_ON = '<path d="M3 9v6h4l5 5V4L7 9H3zm13.5 3A4.5 4.5 0 0 0 14 7.97v8.05c1.48-.73 2.5-2.25 2.5-4.02zM14 3.23v2.06c2.89.86 5 3.54 5 6.71s-2.11 5.85-5 6.71v2.06c4.01-.91 7-4.49 7-8.77s-2.99-7.86-7-8.77z"/>';
  const ICON_VOL_OFF = '<path d="M16.5 12A4.5 4.5 0 0 0 14 7.97v2.21l2.45 2.45c.03-.2.05-.41.05-.63zm2.5 0c0 .94-.2 1.82-.54 2.64l1.51 1.51A8.8 8.8 0 0 0 21 12c0-4.28-2.99-7.86-7-8.77v2.06c2.89.86 5 3.54 5 6.71zM4.27 3L3 4.27 7.73 9H3v6h4l5 5v-6.73l4.25 4.25c-.67.52-1.42.93-2.25 1.18v2.06a9 9 0 0 0 3.69-1.81L19.73 21 21 19.73l-9-9L4.27 3zM12 4L9.91 6.09 12 8.18V4z"/>';
  const ICON_MOON = '<path d="M12 3a9 9 0 1 0 9 9c0-.46-.04-.92-.1-1.36a5.39 5.39 0 0 1-4.4 2.26 5.4 5.4 0 0 1-3.14-9.8c-.44-.06-.9-.1-1.36-.1z"/>';
  const ICON_SUN = '<path d="M12 7a5 5 0 1 0 0 10 5 5 0 0 0 0-10zm0-5a1 1 0 0 1 1 1v2a1 1 0 1 1-2 0V3a1 1 0 0 1 1-1zm0 16a1 1 0 0 1 1 1v2a1 1 0 1 1-2 0v-2a1 1 0 0 1 1-1zM4.22 5.64a1 1 0 0 1 1.42-1.42l1.41 1.41a1 1 0 1 1-1.41 1.42L4.22 5.64zm12.73 12.73a1 1 0 0 1 1.41-1.42l1.42 1.42a1 1 0 1 1-1.42 1.41l-1.41-1.41zM2 12a1 1 0 0 1 1-1h2a1 1 0 1 1 0 2H3a1 1 0 0 1-1-1zm16 0a1 1 0 0 1 1-1h2a1 1 0 1 1 0 2h-2a1 1 0 0 1-1-1zM5.64 19.78a1 1 0 0 1-1.42-1.42l1.41-1.41a1 1 0 0 1 1.42 1.41l-1.41 1.42zm12.73-12.73a1 1 0 0 1-1.42-1.41l1.42-1.42a1 1 0 0 1 1.41 1.42l-1.41 1.41z"/>';
  const ICON_SEARCH = '<svg viewBox="0 0 24 24"><path d="M15.5 14h-.79l-.28-.27A6.47 6.47 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79L19 20.49 20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/></svg>';
  const ICON_HIST = '<svg viewBox="0 0 24 24"><path d="M13 3a9 9 0 0 0-9 9H1l3.89 3.89.07.14L9 12H6a7 7 0 1 1 7 7 6.95 6.95 0 0 1-4.95-2.05l-1.41 1.41A8.95 8.95 0 0 0 13 21a9 9 0 0 0 0-18zm-1 5v5l4.28 2.54.72-1.21-3.5-2.08V8H12z"/></svg>';

  const videoEl = $("video-el");
  const audioEl = $("audio-el");
  const playerShell = $("player-shell");

  // Master clock helper (audioEl in dual-HD mode, else videoEl)
  function masterEl() {
    return state.dualMode && !state.audioOnly ? audioEl : (state.dualMode ? audioEl : videoEl);
  }
  function isAdaptiveStream(s) {
    return !!(s && !s.is_audio_only && (s.audio_proxy_url || s.audio_url));
  }
  function fmtStreamLabel(s) {
    if (!s) return "Auto";
    if (s.is_audio_only) {
      const kbps = s.bitrate > 0 ? Math.max(32, Math.round(s.bitrate / 1000)) : 128;
      const isOpus = (s.mime_type || "").toLowerCase().includes("opus") || (s.mime_type || "").toLowerCase().includes("webm");
      return `Audio ${isOpus ? "Opus" : "M4A"} (${kbps} kbps)`;
    }
    if (s.is_hls) return `${s.quality_label || "HLS Auto"} (HLS)`;
    if (isAdaptiveStream(s)) return `${s.height >= 720 ? `${s.height}p HD` : `${s.height || ""}p (HD)`}`;
    return `${s.quality_label || (s.height ? `${s.height}p` : "360p")} (MP4)`;
  }

  function dedupeStreams(streams) {
    const map = new Map();
    for (let i = 0; i < (streams || []).length; i++) {
      const s = streams[i];
      let key;
      if (s.is_audio_only) {
        const isOpus = (s.mime_type || "").toLowerCase().includes("opus") || (s.mime_type || "").toLowerCase().includes("webm");
        const kb = s.bitrate > 0 ? Math.round(s.bitrate / 5000) * 5 : 128;
        key = `A:${isOpus ? "opus" : "m4a"}:${kb}`;
      } else if (s.is_hls) {
        key = `H:${s.height || 0}`;
      } else {
        key = `V:${s.height || 0}:${isAdaptiveStream(s) ? "adp" : "prog"}`;
      }
      const prev = map.get(key);
      if (!prev) {
        map.set(key, { s, idx: i });
      } else if ((s.source || "").includes("-Proxy") && !(prev.s.source || "").includes("-Proxy")) {
        map.set(key, { s, idx: i });
      }
    }
    const list = Array.from(map.values());
    list.sort((a, b) => {
      if (a.s.is_audio_only !== b.s.is_audio_only) return a.s.is_audio_only ? 1 : -1;
      if (!a.s.is_audio_only) {
        if (a.s.is_hls !== b.s.is_hls) return a.s.is_hls ? 1 : -1;
        if (a.s.height !== b.s.height) return (b.s.height || 0) - (a.s.height || 0);
        return (b.s.bitrate || 0) - (a.s.bitrate || 0);
      }
      return (b.s.bitrate || 0) - (a.s.bitrate || 0);
    });
    return list;
  }

  function fmtTime(sec) {
    if (!Number.isFinite(sec) || sec < 0) return "0:00";
    const t = Math.floor(sec);
    const h = Math.floor(t / 3600);
    const m = Math.floor((t % 3600) / 60);
    const s = t % 60;
    const ss = String(s).padStart(2, "0");
    if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${ss}`;
    return `${m}:${ss}`;
  }

  function esc(str) {
    return String(str || "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function showToast(msg) {
    const el = $("toast");
    el.textContent = msg;
    el.classList.remove("hidden");
    clearTimeout(state.toastTimer);
    state.toastTimer = setTimeout(() => el.classList.add("hidden"), 2600);
  }

  async function api(path, opts) {
    const resp = await fetch(path, opts);
    let data = null;
    try {
      data = await resp.json();
    } catch (_) {
      data = null;
    }
    if (!resp.ok) {
      const msg = (data && (data.error || data.message)) || `HTTP ${resp.status}`;
      throw new Error(msg);
    }
    return data;
  }

  // --- Playback state sync to backend (for seamless close-to-tray background resume) ---
  function buildSnapshot() {
    const m = masterEl();
    const cur = state.pendingResumeSec > 0 ? state.pendingResumeSec : (Number.isFinite(m.currentTime) ? m.currentTime : 0);
    return {
      video: state.currentVideo || null,
      position_sec: cur,
      playing: !!state.currentVideo && !state.userPaused && !m.ended,
      audio_only: !!state.audioOnly,
      quality: state.settings.default_quality || "auto",
      queue: state.userQueue || [],
    };
  }

  function pushPlaybackSnapshot(force = false) {
    const now = Date.now();
    if (!force && now - state.lastSyncAt < 1800) return;
    state.lastSyncAt = now;
    const payload = JSON.stringify(buildSnapshot());
    fetch("/api/playback/state", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: payload,
      keepalive: true,
    }).catch(() => {});
  }

  window.addEventListener("pagehide", () => {
    try {
      const blob = new Blob([JSON.stringify(buildSnapshot())], { type: "application/json" });
      navigator.sendBeacon("/api/playback/state", blob);
    } catch (_) {}
  });
  window.addEventListener("beforeunload", () => {
    try {
      const blob = new Blob([JSON.stringify(buildSnapshot())], { type: "application/json" });
      navigator.sendBeacon("/api/playback/state", blob);
    } catch (_) {}
  });

  const t = (k, fb) => (window.ebutT ? window.ebutT(k, fb) : (fb !== undefined ? fb : k));

  function applyLanguage(lang) {
    const code = lang === "en" ? "en" : "vi";
    if (window.applyI18n) window.applyI18n(code);
    updateAccountUI();
  }

  function applyTheme(dark) {
    document.documentElement.setAttribute("data-theme", dark ? "dark" : "light");
    $("icon-theme").innerHTML = dark ? ICON_MOON : ICON_SUN;
    if ($("quick-dark")) $("quick-dark").checked = dark;
    if ($("set-dark")) $("set-dark").checked = dark;
  }

  function updateAccountUI(acc) {
    if (acc) state.account = acc;
    const signed = !!state.account.signed_in;
    const displayName = (state.account.name || "").trim() || state.account.label || (signed ? t("acc_signed_prefix", "Đã đăng nhập") : t("guest_name", "Khách"));
    const shortLabel = signed ? displayName : t("account_pill_guest", "Cá nhân");
    $("account-label").textContent = shortLabel.length > 16 ? shortLabel.slice(0, 15) + "…" : shortLabel;
    $("account-dot").classList.toggle("online", signed);

    const miniAv = $("account-avatar");
    if (miniAv) {
      if (signed && state.account.avatar_url) {
        miniAv.src = state.account.avatar_url;
        miniAv.classList.remove("hidden");
      } else {
        miniAv.removeAttribute("src");
        miniAv.classList.add("hidden");
      }
    }

    $("profile-name").textContent = signed ? displayName : t("guest_name", "Khách (Chưa đăng nhập)");
    const profAv = $("profile-avatar");
    if (signed && state.account.avatar_url) {
      profAv.innerHTML = `<img src="${esc(state.account.avatar_url)}" alt="" referrerpolicy="no-referrer" onerror="this.parentElement.textContent='${esc(displayName.charAt(0).toUpperCase())}'">`;
    } else {
      profAv.textContent = signed ? displayName.charAt(0).toUpperCase() : "E";
    }

    const metaParts = [];
    if (state.account.handle) metaParts.push(state.account.handle);
    if (state.account.email) metaParts.push(state.account.email);
    if (signed && state.account.has_cookie) metaParts.push("Cookie (SAPISID)");
    const metaEl = $("profile-meta");
    if (metaEl) {
      metaEl.textContent = metaParts.join(" • ");
      metaEl.classList.toggle("hidden", !signed || metaParts.length === 0);
    }

    $("btn-profile-logout").classList.toggle("hidden", !signed);
    $("modal-acc-status").textContent = signed
      ? `${t("acc_signed_prefix", "Đã đăng nhập")}: ${displayName}${metaParts.length ? " (" + metaParts.join(" • ") + ")" : ""}`
      : t("acc_guest_status", "Đang ở chế độ Khách (Chưa đăng nhập)");
    $("btn-modal-logout").classList.toggle("hidden", !signed);
  }

  async function refreshLibrarySets() {
    try {
      const [saved, subs, hist] = await Promise.all([
        api("/api/saved"),
        api("/api/subscriptions"),
        api("/api/history"),
      ]);
      state.savedIds = new Set(saved.map((v) => v.id));
      state.subIds = new Set(subs.map((s) => s.channel_id));
      $("stat-saved").textContent = String(saved.length);
      $("stat-subs").textContent = String(subs.length);
      $("stat-history").textContent = String(hist.length);
      return { saved, subs, hist };
    } catch (_) {
      return { saved: [], subs: [], hist: [] };
    }
  }

  // --- Queue management ---
  function addToQueue(v, playNext = false) {
    if (!v || !v.id) return;
    state.userQueue = state.userQueue.filter((x) => x.id !== v.id);
    if (playNext) state.userQueue.unshift(v);
    else state.userQueue.push(v);
    renderUserQueue();
    pushPlaybackSnapshot(true);
    showToast(playNext ? "Sẽ phát tiếp theo" : "Đã thêm vào danh sách đang phát");
  }

  function renderUserQueue() {
    const n = state.userQueue.length;
    const qText = n > 0 ? `Hàng đợi (${n})` : "Hàng đợi";
    $("btn-watch-queue").textContent = qText;
    $("btn-watch-queue").classList.toggle("active", n > 0);
    $("btn-pinned-queue").textContent = qText;
    $("btn-pinned-queue").classList.toggle("active", n > 0);
    const box = $("user-queue-box");
    const list = $("user-queue-list");
    $("user-queue-title").textContent = `Danh sách đang phát (${n})`;
    box.classList.toggle("hidden", n === 0);
    list.innerHTML = "";
    state.userQueue.forEach((v, idx) => {
      const row = document.createElement("div");
      row.className = "rel-card";
      const thumb = v.thumbnail_url || `https://i.ytimg.com/vi/${encodeURIComponent(v.id)}/mqdefault.jpg`;
      row.innerHTML = `
        <div class="rel-thumb" style="width:110px;">
          <img src="${esc(thumb)}" alt="" loading="lazy" referrerpolicy="no-referrer" onerror="if(!this.dataset.fb){this.dataset.fb='1';this.src='/api/thumb/${encodeURIComponent(v.id)}';}">
          ${v.duration_text ? `<span class="duration-badge">${esc(v.duration_text)}</span>` : ""}
        </div>
        <div class="rel-info">
          <div class="rel-title">${esc(v.title)}</div>
          <div class="card-sub">${esc(v.channel || "")}</div>
        </div>
        <button class="queue-remove" title="Xóa khỏi hàng đợi">&times;</button>
      `;
      row.addEventListener("click", (e) => {
        if (e.target.closest(".queue-remove")) return;
        const chosen = state.userQueue.splice(idx, 1)[0];
        renderUserQueue();
        openVideo(chosen, state.audioOnly);
      });
      row.querySelector(".queue-remove").addEventListener("click", (e) => {
        e.stopPropagation();
        state.userQueue.splice(idx, 1);
        renderUserQueue();
        pushPlaybackSnapshot(true);
      });
      list.appendChild(row);
    });
  }

  // --- Navigation / Views ---
  function setActiveNav(tab) {
    document.querySelectorAll(".sidebar .nav-item[data-tab]").forEach((btn) => {
      btn.classList.toggle("active", btn.dataset.tab === tab);
    });
  }

  function showView(name) {
    ["view-grid", "view-saved", "view-offline", "view-profile", "view-watch"].forEach((id) => {
      $(id).classList.toggle("hidden", id !== name);
    });
    $("chips-bar").classList.toggle("hidden", !(name === "view-grid" && state.tab === "home" && !state.isSearch));
    if (name !== "view-watch") $("watch-pinned-bar").classList.add("hidden");
  }

  function dockPlayerToMain() {
    if ($("player-slot").contains(playerShell)) return;
    $("player-slot").appendChild(playerShell);
    $("mini-player").classList.add("hidden");
    state.miniMode = false;
    syncDrawerOffset();
  }

  function dockPlayerToMini() {
    if (!state.currentVideo) return;
    $("mini-player-slot").appendChild(playerShell);
    $("mini-title").textContent = state.currentVideo.title || "";
    $("mini-channel").textContent = state.currentVideo.channel || "";
    $("mini-player").classList.remove("hidden");
    state.miniMode = true;
    syncDrawerOffset();
  }

  function syncDrawerOffset() {
    const dr = $("dl-drawer");
    if (!dr) return;
    dr.classList.toggle("above-mini", !$("mini-player").classList.contains("hidden"));
  }

  function navigateTab(tab, opts = {}) {
    if (state.tab === "watch" && state.currentVideo && !opts.closePlayer) {
      dockPlayerToMini();
    }
    state.tab = tab;
    state.isSearch = false;
    state.activePlaylist = null;
    setActiveNav(tab);
    $("grid-header").classList.add("hidden");
    $("btn-search-back").classList.add("hidden");
    $("btn-playlist-play-all").classList.add("hidden");
    $("btn-playlist-dl-all").classList.add("hidden");

    if (tab === "home") {
      showView("view-grid");
      loadFeed("home", state.chip, "");
    } else if (tab === "explore") {
      showView("view-grid");
      $("grid-header").classList.remove("hidden");
      $("grid-title").textContent = "Khám phá & Thịnh hành";
      loadFeed("explore", "", "");
    } else if (tab === "saved") {
      showView("view-saved");
      renderLibraryTab(state.libTab);
    } else if (tab === "offline") {
      showView("view-offline");
      renderOfflineView();
    } else if (tab === "profile") {
      showView("view-profile");
      renderProfileView();
    }
    if (!opts.skipScroll) $("main-content").scrollTop = 0;
  }

  // --- Sticky pinned title bar on Watch scroll + infinite scroll on Feed/Search ---
  $("main-content").addEventListener("scroll", () => {
    const mc = $("main-content");
    if (state.tab === "watch" && state.currentVideo) {
      const titleEl = $("watch-title");
      const rect = titleEl.getBoundingClientRect();
      $("watch-pinned-bar").classList.toggle("hidden", !(rect.bottom < 72));
      return;
    }
    $("watch-pinned-bar").classList.add("hidden");
    const gridVisible = !$("view-grid").classList.contains("hidden");
    if (
      gridVisible &&
      state.continuation &&
      !state.isLoadingMore &&
      !state.activePlaylist &&
      mc.scrollTop + mc.clientHeight >= mc.scrollHeight - 420
    ) {
      if (state.isSearch) runSearch(state.searchQuery, state.continuation);
      else loadFeed(state.tab === "explore" ? "explore" : "home", state.chip, state.continuation);
    }
  });
  $("pinned-scroll-top").addEventListener("click", () => {
    $("main-content").scrollTo({ top: 0, behavior: "smooth" });
  });
  $("btn-pinned-queue").addEventListener("click", () => {
    $("user-queue-box").scrollIntoView({ behavior: "smooth", block: "nearest" });
  });

  // --- Video Card Renderer ---
  function avatarHtml(name, url) {
    const init = esc(((name || "?").trim().charAt(0) || "?").toUpperCase());
    if (url) {
      return `<div class="ch-avatar"><img src="${esc(url)}" alt="" referrerpolicy="no-referrer" onerror="this.remove()"></div>`;
    }
    return `<div class="ch-avatar">${init}</div>`;
  }

  function setMultiSelectMode(on) {
    state.multiSelectMode = !!on;
    document.body.classList.toggle("multi-select-on", state.multiSelectMode);
    const btn = $("btn-multi-select");
    if (btn) btn.classList.toggle("active", state.multiSelectMode);
    updateBatchBar();
  }

  function toggleBatchSelect(v, cardEl) {
    if (!v || !v.id) return;
    if (state.batchSelection.has(v.id)) state.batchSelection.delete(v.id);
    else state.batchSelection.set(v.id, v);
    if (cardEl) {
      const sel = state.batchSelection.has(v.id);
      cardEl.classList.toggle("selected", sel);
      const chk = cardEl.querySelector(".card-select-check");
      if (chk) chk.innerHTML = sel ? "&#10003;" : "";
    }
    updateBatchBar();
  }

  function updateBatchBar() {
    const n = state.batchSelection.size;
    $("batch-count").textContent = `Đã chọn ${n} video`;
    $("batch-bar").classList.toggle("hidden", n === 0 && !state.multiSelectMode);
    $("btn-batch-open").disabled = n === 0;
  }

  function createVideoCard(v) {
    const card = document.createElement("article");
    const isSel = state.batchSelection.has(v.id);
    card.className = `video-card${isSel ? " selected" : ""}`;
    card.dataset.vid = v.id;
    const subParts = [];
    if (v.views_text) subParts.push(v.views_text);
    if (v.published_text) subParts.push(v.published_text);
    const badge = v.is_live
      ? `<span class="duration-badge live">TRỰC TIẾP</span>`
      : v.duration_text
        ? `<span class="duration-badge">${esc(v.duration_text)}</span>`
        : "";
    const thumb = v.thumbnail_url || `https://i.ytimg.com/vi/${encodeURIComponent(v.id)}/hqdefault.jpg`;

    card.innerHTML = `
      <button type="button" class="card-select-check" title="Chọn tải về" aria-label="Chọn tải">${isSel ? "&#10003;" : ""}</button>
      <div class="thumb-wrap">
        <img src="${esc(thumb)}" alt="" loading="lazy" referrerpolicy="no-referrer" onerror="if(!this.dataset.fb){this.dataset.fb='1';this.src='/api/thumb/${encodeURIComponent(v.id)}';}">
        ${badge}
      </div>
      <div class="card-meta">
        ${avatarHtml(v.channel, v.channel_avatar_url)}
        <div class="card-text">
          <h3 class="card-title">${esc(v.title)}</h3>
          <div class="card-sub">${esc(v.channel || "")}</div>
          <div class="card-sub">${esc(subParts.join(" • "))}</div>
        </div>
        <button class="card-more" title="Tuỳ chọn" aria-label="Tuỳ chọn">&#8942;</button>
      </div>
    `;
    card.querySelector(".card-select-check").addEventListener("click", (e) => {
      e.stopPropagation();
      toggleBatchSelect(v, card);
    });
    card.addEventListener("click", (e) => {
      if (e.target.closest(".card-more") || e.target.closest(".card-select-check")) return;
      if (state.multiSelectMode) {
        toggleBatchSelect(v, card);
        return;
      }
      openVideo(v, false);
    });
    card.querySelector(".card-more").addEventListener("click", (e) => {
      e.stopPropagation();
      openCtxMenu(e.currentTarget, v);
    });
    return card;
  }

  function createRelatedCard(v) {
    const el = document.createElement("div");
    el.className = "rel-card";
    const thumb = v.thumbnail_url || `https://i.ytimg.com/vi/${encodeURIComponent(v.id)}/mqdefault.jpg`;
    const badge = v.is_live
      ? `<span class="duration-badge live">TRỰC TIẾP</span>`
      : v.duration_text
        ? `<span class="duration-badge">${esc(v.duration_text)}</span>`
        : "";
    el.innerHTML = `
      <div class="rel-thumb">
        <img src="${esc(thumb)}" alt="" loading="lazy" referrerpolicy="no-referrer" onerror="if(!this.dataset.fb){this.dataset.fb='1';this.src='/api/thumb/${encodeURIComponent(v.id)}';}">
        ${badge}
      </div>
      <div class="rel-info">
        <div class="rel-title">${esc(v.title)}</div>
        <div class="card-sub">${esc(v.channel || "")}</div>
        <div class="card-sub">${esc([v.views_text, v.published_text].filter(Boolean).join(" • "))}</div>
      </div>
      <button class="rel-more" title="Tuỳ chọn">&#8942;</button>
    `;
    el.addEventListener("click", (e) => {
      if (e.target.closest(".rel-more")) return;
      openVideo(v, state.audioOnly);
    });
    el.querySelector(".rel-more").addEventListener("click", (e) => {
      e.stopPropagation();
      openCtxMenu(e.currentTarget, v);
    });
    return el;
  }

  // --- Feed & Search ---
  async function loadFeed(tab, chip, cont) {
    if (cont && state.isLoadingMore) return;
    const myToken = ++state.reqToken;
    state.isLoadingMore = !!cont;
    const grid = $("video-grid");
    const status = $("grid-status");
    const moreBtn = $("btn-load-more");
    if (!cont) {
      grid.innerHTML = "";
      status.textContent = t("loading", "Đang tải video...");
      status.classList.remove("hidden");
      moreBtn.classList.add("hidden");
      $("grid-meta").textContent = "";
    } else {
      moreBtn.disabled = true;
      moreBtn.textContent = t("loading_more", "Đang tải thêm video...");
    }
    const t0 = performance.now();
    try {
      const params = new URLSearchParams({ tab, chip: chip || "", cont: cont || "" });
      const data = await api(`/api/feed?${params.toString()}`);
      if (myToken !== state.reqToken) return;
      const ms = Math.round(performance.now() - t0);
      const rawItems = Array.isArray(data.items) ? data.items : [];
      const existingIds = new Set(cont ? state.items.map((x) => x.id) : []);
      const freshItems = rawItems.filter((v) => v && v.id && !existingIds.has(v.id) && existingIds.add(v.id));
      state.continuation = data.continuation || "";
      state.items = cont ? state.items.concat(freshItems) : freshItems;

      status.classList.add("hidden");
      freshItems.forEach((v) => grid.appendChild(createVideoCard(v)));
      if (!state.items.length) {
        status.textContent = t("empty_feed", "Chưa có video nào từ nguồn hiện tại.");
        status.classList.remove("hidden");
      }
      $("grid-meta").textContent = `${data.source_used || "mirror"} • ${ms} ms`;
      moreBtn.classList.toggle("hidden", !state.continuation);
      if (!cont) $("main-content").scrollTop = 0;
    } catch (e) {
      if (myToken !== state.reqToken) return;
      if (!cont) {
        status.textContent = `Không tải được danh sách: ${e.message}`;
        status.classList.remove("hidden");
      }
    } finally {
      if (myToken === state.reqToken) {
        state.isLoadingMore = false;
        moreBtn.disabled = false;
        moreBtn.textContent = t("load_more", "Tải thêm video");
      }
    }
  }

  function extractPlaylistIdFromInput(q) {
    const s = (q || "").trim();
    const m = s.match(/[?&]list=([A-Za-z0-9_-]{10,})/);
    if (m) return m[1];
    if (/^(PL|OLAK|UU|RD)[A-Za-z0-9_-]{10,}$/.test(s)) return s;
    return "";
  }

  async function openPlaylistById(listId) {
    if (state.tab === "watch" && state.currentVideo) dockPlayerToMini();
    state.tab = "home";
    state.isSearch = true;
    state.searchQuery = listId;
    setActiveNav("home");
    showView("view-grid");
    $("grid-header").classList.remove("hidden");
    $("btn-search-back").classList.remove("hidden");
    $("grid-title").textContent = "Đang tải playlist...";
    $("btn-playlist-play-all").classList.add("hidden");
    $("btn-playlist-dl-all").classList.add("hidden");
    const grid = $("video-grid");
    const status = $("grid-status");
    grid.innerHTML = "";
    status.textContent = "Đang phân giải danh sách phát (playlist)...";
    status.classList.remove("hidden");
    $("btn-load-more").classList.add("hidden");
    const myToken = ++state.reqToken;
    try {
      const pl = await api(`/api/playlist/${encodeURIComponent(listId)}`);
      if (myToken !== state.reqToken) return;
      state.activePlaylist = pl;
      state.items = Array.isArray(pl.items) ? pl.items : [];
      $("grid-title").textContent = `Playlist: ${pl.title || listId}`;
      $("grid-meta").textContent = `${state.items.length} tập • ${pl.author || pl.source_used || ""}`;
      $("btn-playlist-play-all").classList.toggle("hidden", !state.items.length);
      $("btn-playlist-dl-all").classList.toggle("hidden", !state.items.length);
      status.classList.add("hidden");
      state.items.forEach((v) => grid.appendChild(createVideoCard(v)));
      if (!state.items.length) {
        status.textContent = "Playlist này không có video khả dụng.";
        status.classList.remove("hidden");
      }
    } catch (e) {
      if (myToken !== state.reqToken) return;
      status.textContent = `Lỗi tải playlist: ${e.message}`;
      status.classList.remove("hidden");
    }
  }

  async function runSearch(query, cont = "") {
    const q = (query || "").trim();
    if (!q) return;
    hideSuggestions();
    if (!cont) {
      const plId = extractPlaylistIdFromInput(q);
      if (plId) {
        await openPlaylistById(plId);
        return;
      }
      state.activePlaylist = null;
      $("btn-playlist-play-all").classList.add("hidden");
      $("btn-playlist-dl-all").classList.add("hidden");
    }
    if (state.tab === "watch" && state.currentVideo) dockPlayerToMini();
    state.tab = "home";
    state.isSearch = true;
    state.searchQuery = q;
    $("search-input").value = q;
    $("btn-search-clear").classList.remove("hidden");
    setActiveNav("home");
    showView("view-grid");
    $("grid-header").classList.remove("hidden");
    $("btn-search-back").classList.remove("hidden");
    $("grid-title").textContent = `Kết quả cho "${q}"`;
    history.pushState({ view: "search", q }, "", `#search=${encodeURIComponent(q)}`);

    if (cont && state.isLoadingMore) return;
    const myToken = ++state.reqToken;
    state.isLoadingMore = !!cont;
    const grid = $("video-grid");
    const status = $("grid-status");
    const moreBtn = $("btn-load-more");
    if (!cont) {
      grid.innerHTML = "";
      status.textContent = `Đang tìm "${q}"...`;
      status.classList.remove("hidden");
      moreBtn.classList.add("hidden");
    } else {
      moreBtn.disabled = true;
      moreBtn.textContent = "Đang tải thêm video...";
    }
    const t0 = performance.now();
    try {
      const params = new URLSearchParams({ q, cont });
      const data = await api(`/api/search?${params.toString()}`);
      if (myToken !== state.reqToken) return;
      const ms = Math.round(performance.now() - t0);
      const rawItems = Array.isArray(data.items) ? data.items : [];
      const existingIds = new Set(cont ? state.items.map((x) => x.id) : []);
      const freshItems = rawItems.filter((v) => v && v.id && !existingIds.has(v.id) && existingIds.add(v.id));
      state.continuation = data.continuation || "";
      state.items = cont ? state.items.concat(freshItems) : freshItems;

      status.classList.add("hidden");
      freshItems.forEach((v) => grid.appendChild(createVideoCard(v)));
      if (!state.items.length) {
        status.textContent = `Không tìm thấy video cho "${q}".`;
        status.classList.remove("hidden");
      }
      $("grid-meta").textContent = `${state.items.length} kết quả • ${data.source_used || "mirror"} • ${ms} ms`;
      moreBtn.classList.toggle("hidden", !state.continuation);
      if (!cont) $("main-content").scrollTop = 0;
    } catch (e) {
      if (myToken !== state.reqToken) return;
      if (!cont) {
        status.textContent = `Lỗi tìm kiếm: ${e.message}`;
        status.classList.remove("hidden");
      }
    } finally {
      if (myToken === state.reqToken) {
        state.isLoadingMore = false;
        moreBtn.disabled = false;
        moreBtn.textContent = "Tải thêm video";
      }
    }
  }

  // --- Suggestions ---
  function hideSuggestions() {
    $("suggest-dropdown").classList.add("hidden");
    state.suggestActive = -1;
  }

  function renderSuggestions(items, isHistory) {
    const box = $("suggest-dropdown");
    state.suggestItems = items;
    state.suggestActive = -1;
    if (!items.length) { box.classList.add("hidden"); return; }
    box.innerHTML = "";
    if (isHistory) {
      const head = document.createElement("div");
      head.className = "suggest-head";
      head.innerHTML = `<span>Tìm kiếm gần đây</span><button type="button" class="link-btn" id="btn-sugg-clear" style="font-size:11px;padding:0;">Xoá</button>`;
      box.appendChild(head);
      head.querySelector("#btn-sugg-clear").addEventListener("mousedown", async (e) => {
        e.preventDefault();
        await api("/api/search-history", { method: "DELETE" });
        hideSuggestions();
        showToast("Đã xoá lịch sử tìm kiếm");
      });
    }
    items.forEach((text) => {
      const row = document.createElement("div");
      row.className = "suggest-item";
      row.innerHTML = `${isHistory ? ICON_HIST : ICON_SEARCH}<span>${esc(text)}</span>`;
      row.addEventListener("mousedown", (e) => { e.preventDefault(); runSearch(text); });
      box.appendChild(row);
    });
    box.classList.remove("hidden");
  }

  async function querySuggestions(val) {
    const q = val.trim();
    try {
      if (!q) renderSuggestions((await api("/api/search-history")) || [], true);
      else renderSuggestions((await api(`/api/suggest?q=${encodeURIComponent(q)}`)) || [], false);
    } catch (_) {
      hideSuggestions();
    }
  }

  // --- Library & Profile ---
  async function renderLibraryTab(lib) {
    state.libTab = lib;
    document.querySelectorAll(".subtab").forEach((b) => b.classList.toggle("active", b.dataset.lib === lib));
    const { saved, subs, hist } = await refreshLibrarySets();
    const wrap = $("lib-content");
    const empty = $("lib-empty");
    $("lib-actions").classList.toggle("hidden", lib !== "history" || !hist.length);
    wrap.innerHTML = "";
    empty.classList.add("hidden");

    if (lib === "saved") {
      if (!saved.length) { empty.textContent = t("empty_saved", "Bạn chưa lưu video nào."); empty.classList.remove("hidden"); return; }
      saved.forEach((v) => wrap.appendChild(createVideoCard(v)));
    } else if (lib === "history") {
      if (!hist.length) { empty.textContent = t("empty_history", "Chưa có lịch sử xem."); empty.classList.remove("hidden"); return; }
      hist.forEach((v) => wrap.appendChild(createVideoCard(v)));
    } else {
      if (!subs.length) { empty.textContent = t("empty_subs", "Bạn chưa đăng ký kênh nào."); empty.classList.remove("hidden"); return; }
      subs.forEach((ch) => {
        const card = document.createElement("div");
        card.className = "sub-card";
        card.innerHTML = `${avatarHtml(ch.channel_name, ch.avatar_url)}<div class="sub-card-name">${esc(ch.channel_name)}</div><button class="pill-btn">Huỷ</button>`;
        card.querySelector(".sub-card-name").addEventListener("click", () => runSearch(ch.channel_name));
        card.querySelector("button").addEventListener("click", async () => {
          await api("/api/subscriptions", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(ch) });
          renderLibraryTab("subs");
        });
        wrap.appendChild(card);
      });
    }
  }

  async function renderProfileView() {
    const [{ hist }, freshAcc] = await Promise.all([
      refreshLibrarySets(),
      api("/api/account").catch(() => null),
    ]);
    updateAccountUI(freshAcc);
    $("quick-dark").checked = !!state.settings.dark_theme;
    $("quick-autoplay").checked = !!state.settings.autoplay_next;
    $("quick-quality").value = state.settings.default_quality || "auto";
    const grid = $("profile-recent-grid");
    grid.innerHTML = "";
    hist.slice(0, 8).forEach((v) => grid.appendChild(createVideoCard(v)));
  }

  // --- Watch & Synchronized Dual-HD Player ---
  function stopAvSync() {
    if (state.avSyncTimer) {
      clearInterval(state.avSyncTimer);
      state.avSyncTimer = null;
    }
  }
  function startAvSync() {
    stopAvSync();
    if (!state.dualMode || state.audioOnly) return;
    state.avSyncTimer = setInterval(() => {
      if (!state.dualMode || state.audioOnly || audioEl.paused) return;
      const diff = Math.abs((videoEl.currentTime || 0) - (audioEl.currentTime || 0));
      if (diff > 0.35) {
        try { videoEl.currentTime = audioEl.currentTime; } catch (_) {}
      }
    }, 500);
  }

  function setSpinner(show, msg) {
    $("player-spinner").classList.toggle("hidden", !show);
    if (msg) $("player-spinner-text").textContent = msg;
  }

  function setPlayerError(show, msg) {
    if (show) {
      const m = masterEl();
      if (!m.paused && m.readyState >= 2) return; // Zero ghost error banners while playing
    }
    $("player-error").classList.toggle("hidden", !show);
    if (msg) $("player-error-msg").textContent = msg;
  }

  function updatePinnedInfo() {
    const cv = state.currentVideo;
    if (!cv) return;
    $("pinned-title").textContent = cv.title || "";
    const det = state.currentDetails;
    const cur = det?.streams?.[state.currentStreamIdx];
    const q = cur ? (cur.is_audio_only ? "Audio" : (cur.height ? `${cur.height}p${cur.height >= 720 ? " HD" : ""}` : cur.quality_label)) : "";
    $("pinned-sub").textContent = [cv.channel, q].filter(Boolean).join(" • ");
  }

  function updateAudioOverlay(show) {
    state.audioOnly = show;
    $("audio-overlay").classList.toggle("hidden", !show);
    $("btn-audio-toggle").classList.toggle("active", show);
    $("btn-watch-audio").classList.toggle("active", show);
    if (show && state.currentVideo) {
      const thumb = state.currentVideo.thumbnail_url || `https://i.ytimg.com/vi/${encodeURIComponent(state.currentVideo.id)}/hqdefault.jpg`;
      const fbThumb = `/api/thumb/${encodeURIComponent(state.currentVideo.id)}`;
      $("audio-bg").onerror = function () { if (!this.dataset.fb) { this.dataset.fb = "1"; this.src = fbThumb; } };
      $("audio-thumb").onerror = function () { if (!this.dataset.fb) { this.dataset.fb = "1"; this.src = fbThumb; } };
      delete $("audio-bg").dataset.fb;
      delete $("audio-thumb").dataset.fb;
      $("audio-bg").src = thumb;
      $("audio-thumb").src = thumb;
    }
  }

  function updateWatchMetaButtons() {
    if (!state.currentVideo) return;
    const saved = state.savedIds.has(state.currentVideo.id);
    $("btn-watch-save").textContent = saved ? "Đã lưu" : "Lưu";
    $("btn-watch-save").classList.toggle("active", saved);
    const chId = state.currentVideo.channel_id || state.currentVideo.channel || "";
    const subbed = state.subIds.has(chId);
    $("btn-subscribe").textContent = subbed ? "Đã đăng ký" : "Đăng ký";
    $("btn-subscribe").classList.toggle("subscribed", subbed);
  }

  function renderQualityMenu(streams, activeIdx) {
    const menu = $("menu-quality");
    menu.innerHTML = "";
    const deduped = dedupeStreams(streams);
    deduped.forEach(({ s, idx }) => {
      const btn = document.createElement("button");
      const cur = streams[activeIdx];
      const isActive = cur && s.is_audio_only === cur.is_audio_only && s.height === cur.height && s.itag === cur.itag;
      btn.textContent = `${isActive ? "✓ " : ""}${fmtStreamLabel(s)}`;
      if (isActive) btn.classList.add("active");
      btn.addEventListener("click", () => {
        menu.classList.add("hidden");
        const curPos = masterEl().currentTime || 0;
        playStreamAt(idx, curPos, true);
      });
      menu.appendChild(btn);
    });
    const cur = streams[activeIdx];
    $("btn-quality").textContent = cur
      ? (cur.is_audio_only ? "Audio" : (cur.height ? `${cur.height}p${cur.height >= 720 ? " HD" : ""}` : "Auto"))
      : "Auto";
    updatePinnedInfo();
  }

  function stopMediaElements() {
    state.clearingMedia = true;
    const tok = ++state.clearToken;
    stopAvSync();
    delete videoEl.dataset.attempt;
    delete audioEl.dataset.attempt;
    videoEl.pause();
    videoEl.removeAttribute("src");
    videoEl.load();
    audioEl.pause();
    audioEl.removeAttribute("src");
    audioEl.load();
    setTimeout(() => {
      if (state.clearToken === tok) state.clearingMedia = false;
    }, 0);
  }

  function unloadVideoElementOnly() {
    state.clearingMedia = true;
    const tok = ++state.clearToken;
    delete videoEl.dataset.attempt;
    videoEl.pause();
    videoEl.removeAttribute("src");
    videoEl.load();
    setTimeout(() => {
      if (state.clearToken === tok) state.clearingMedia = false;
    }, 0);
  }

  function playStreamAt(idx, resumeSec = 0, autoPlay = true) {
    const det = state.currentDetails;
    if (!det || !det.streams || !det.streams[idx]) {
      setSpinner(false);
      setPlayerError(true, det?.playability_reason || "Không tìm thấy luồng phát khả dụng.");
      return;
    }
    stopMediaElements();
    const attemptId = ++state.playAttemptId;
    state.currentStreamIdx = idx;
    const s = det.streams[idx];
    const useDual = isAdaptiveStream(s) && !s.is_audio_only;
    state.dualMode = useDual;
    state.pendingResumeSec = resumeSec > 0.5 ? resumeSec : 0;
    if (autoPlay) state.userPaused = false;
    state.clearToken++;
    state.clearingMedia = false;
    if (useDual) audioEl.dataset.attempt = String(attemptId);
    if (!useDual || !state.audioOnly) videoEl.dataset.attempt = String(attemptId);

    const showAudioOverlay = s.is_audio_only || (state.audioOnly && !useDual) || state.audioOnly;
    updateAudioOverlay(s.is_audio_only ? true : state.audioOnly);
    renderQualityMenu(det.streams, idx);
    setPlayerError(false);
    setSpinner(true, `Đang phát ${fmtStreamLabel(s)}...`);

    const vSrc = s.proxy_url || s.url;
    const rate = parseFloat($("btn-speed").textContent) || 1;

    if (useDual) {
      const aSrc = s.audio_proxy_url || s.audio_url;
      audioEl.src = aSrc;
      audioEl.volume = parseFloat($("vol-slider").value);
      audioEl.muted = false;
      audioEl.playbackRate = rate;

      if (state.audioOnly) {
        // True zero-video-buffer Audio-Only mode: NEVER load videoEl!
        audioEl.addEventListener("loadedmetadata", () => {
          if (attemptId !== state.playAttemptId) return;
          setSpinner(false);
          setPlayerError(false);
          if (resumeSec > 0.5) {
            try { audioEl.currentTime = resumeSec; } catch (_) {}
          }
          state.pendingResumeSec = 0;
          if (autoPlay) audioEl.play().catch(() => {});
          pushPlaybackSnapshot(true);
        }, { once: true });
        audioEl.load();
      } else {
        videoEl.muted = true;
        videoEl.src = vSrc;
        videoEl.playbackRate = rate;
        let vReady = false;
        let aReady = false;
        const startBoth = () => {
          if (attemptId !== state.playAttemptId || !vReady || !aReady) return;
          setSpinner(false);
          setPlayerError(false);
          if (resumeSec > 0.5) {
            try { audioEl.currentTime = resumeSec; } catch (_) {}
            try { videoEl.currentTime = resumeSec; } catch (_) {}
          }
          state.pendingResumeSec = 0;
          if (autoPlay) {
            audioEl.play().catch(() => {});
            videoEl.play().catch(() => {});
            startAvSync();
          }
          pushPlaybackSnapshot(true);
        };
        videoEl.addEventListener("loadedmetadata", () => { if (attemptId === state.playAttemptId) { vReady = true; startBoth(); } }, { once: true });
        audioEl.addEventListener("loadedmetadata", () => { if (attemptId === state.playAttemptId) { aReady = true; startBoth(); } }, { once: true });
        videoEl.load();
        audioEl.load();
      }
    } else {
      videoEl.muted = parseFloat($("vol-slider").value) === 0;
      videoEl.volume = parseFloat($("vol-slider").value);
      videoEl.playbackRate = rate;
      videoEl.src = vSrc;
      videoEl.load();
      videoEl.addEventListener("loadedmetadata", () => {
        if (attemptId !== state.playAttemptId) return;
        setSpinner(false);
        setPlayerError(false);
        if (resumeSec > 0.5) {
          try { videoEl.currentTime = resumeSec; } catch (_) {}
        }
        state.pendingResumeSec = 0;
        if (autoPlay) videoEl.play().catch(() => {});
        pushPlaybackSnapshot(true);
      }, { once: true });
    }
    if (showAudioOverlay) updateAudioOverlay(true);
  }

  function tryFailoverStream() {
    const det = state.currentDetails;
    if (!det || !det.streams) return false;
    state.failedStreamIdx.add(state.currentStreamIdx);
    const cur = det.streams[state.currentStreamIdx];
    const resume = masterEl().currentTime || 0;
    // 1. Try proxy of same quality
    let alt = det.streams.findIndex(
      (s, i) => !state.failedStreamIdx.has(i) && cur && s.is_audio_only === cur.is_audio_only
        && s.height === cur.height && (s.source || "").includes("-Proxy")
    );
    // 2. Fall back to progressive 360p MP4
    if (alt < 0 && cur && !cur.is_audio_only) {
      alt = det.streams.findIndex(
        (s, i) => !state.failedStreamIdx.has(i) && !s.is_audio_only && !s.is_hls && !isAdaptiveStream(s)
      );
    }
    if (alt < 0) alt = det.streams.findIndex((_, i) => !state.failedStreamIdx.has(i));
    if (alt >= 0) {
      showToast("Luồng chính lỗi, tự chuyển sang luồng dự phòng...");
      playStreamAt(alt, resume, true);
      return true;
    }
    return false;
  }

  async function openVideo(video, audioMode = false, resumeSec = 0, autoPlay = true, freshMirror = false) {
    if (!video || !video.id) return;
    if (state.tab !== "watch") state.prevTab = state.tab;
    state.tab = "watch";
    state.currentVideo = video;
    state.currentDetails = null;
    state.failedStreamIdx.clear();
    if (!freshMirror) state.autoMirrorRetried = false;
    state.audioOnly = !!audioMode;
    state.userPaused = !autoPlay;
    state.pendingResumeSec = resumeSec > 0.5 ? resumeSec : 0;
    document.title = `${video.title || "Video"} — EbutYou PC`;

    dockPlayerToMain();
    showView("view-watch");
    $("main-content").scrollTop = 0;
    $("watch-pinned-bar").classList.add("hidden");

    $("watch-title").textContent = video.title || "Đang tải...";
    $("pinned-title").textContent = video.title || "";
    $("watch-ch-name").textContent = video.channel || "";
    $("watch-ch-subs").textContent = "";
    $("watch-ch-avatar").textContent = ((video.channel || "?").trim().charAt(0) || "?").toUpperCase();
    $("watch-views").textContent = video.views_text || "";
    $("watch-published").textContent = video.published_text || "";
    $("watch-source").textContent = "Đang tải...";
    $("watch-desc").textContent = "";
    $("watch-desc").classList.remove("expanded");
    $("btn-desc-toggle").classList.add("hidden");
    $("related-list").innerHTML = "";
    stopMediaElements();
    updateAudioOverlay(audioMode);
    updateWatchMetaButtons();
    updatePinnedInfo();
    setPlayerError(false);
    setSpinner(true, "Đang phân giải luồng phát...");

    const myToken = ++state.reqToken;
    try {
      const qs = new URLSearchParams({
        audio: audioMode ? "true" : "false",
        quality: state.settings.default_quality || "auto",
      });
      if (freshMirror) qs.set("fresh", "true");
      const det = await api(`/api/video/${encodeURIComponent(video.id)}?${qs.toString()}`);
      if (myToken !== state.reqToken) return;
      state.currentDetails = det;
      if (det.video && det.video.title) state.currentVideo = { ...video, ...det.video };
      const cv = state.currentVideo;
      $("watch-title").textContent = cv.title || "";
      $("pinned-title").textContent = cv.title || "";
      $("watch-ch-name").textContent = cv.channel || "";
      $("watch-ch-subs").textContent = det.subscriber_count || "";
      $("watch-views").textContent = cv.views_text || "";
      $("watch-published").textContent = cv.published_text || "";
      $("watch-source").textContent = det.source_used || "";
      $("watch-desc").textContent = det.description || "";
      $("btn-desc-toggle").classList.toggle("hidden", (det.description || "").length < 180);
      if (det.related_videos && det.related_videos.length) {
        det.related_videos.forEach((rv) => $("related-list").appendChild(createRelatedCard(rv)));
      } else {
        api(`/api/next/${encodeURIComponent(video.id)}`)
          .then((nx) => {
            if (myToken !== state.reqToken) return;
            if (nx.subscriber_count && !$("watch-ch-subs").textContent) $("watch-ch-subs").textContent = nx.subscriber_count;
            if (nx.description && !$("watch-desc").textContent) {
              $("watch-desc").textContent = nx.description;
              $("btn-desc-toggle").classList.toggle("hidden", nx.description.length < 180);
            }
            (nx.related_videos || []).forEach((rv) => $("related-list").appendChild(createRelatedCard(rv)));
          })
          .catch(() => {});
      }
      updateWatchMetaButtons();
      refreshLibrarySets();
      if (!det.streams || !det.streams.length) {
        setSpinner(false);
        setPlayerError(true, det.playability_reason || "Video này yêu cầu đăng nhập hoặc không có luồng phát.");
        return;
      }
      playStreamAt(det.selected_stream_index || 0, resumeSec, autoPlay);
    } catch (e) {
      if (myToken !== state.reqToken) return;
      setSpinner(false);
      setPlayerError(true, `Lỗi tải video: ${e.message}`);
    }
  }

  function playNextRelated() {
    if (state.userQueue.length > 0) {
      const next = state.userQueue.shift();
      renderUserQueue();
      openVideo(next, state.audioOnly);
      return;
    }
    const rel = state.currentDetails?.related_videos;
    if (rel && rel.length) openVideo(rel[0], state.audioOnly);
    else showToast("Chưa có video tiếp theo");
  }

  function closeMiniAndStop() {
    stopMediaElements();
    $("mini-player").classList.add("hidden");
    state.miniMode = false;
    state.currentVideo = null;
    state.userPaused = true;
    document.title = "EbutYou PC";
    syncDrawerOffset();
    pushPlaybackSnapshot(true);
  }

  // --- Player Events & Controls ---
  function syncPlayIcons() {
    const paused = masterEl().paused;
    playerShell.classList.toggle("paused", paused);
    const svg = paused ? ICON_PLAY : ICON_PAUSE;
    $("icon-play").innerHTML = svg;
    $("icon-mini-play").innerHTML = svg;
    $("icon-pinned-play").innerHTML = svg;
  }

  function pokeControls() {
    playerShell.classList.remove("idle");
    clearTimeout(state.idleTimer);
    if (!masterEl().paused) {
      state.idleTimer = setTimeout(() => playerShell.classList.add("idle"), 2600);
    }
  }

  function onTimeUpdate(el) {
    if (el !== masterEl() || state.seeking) return;
    const dur = el.duration || 0;
    const cur = el.currentTime || 0;
    $("time-display").textContent = `${fmtTime(cur)} / ${fmtTime(dur)}`;
    const pct = dur > 0 ? Math.min(100, (cur / dur) * 100) : 0;
    $("seek-fill").style.width = `${pct}%`;
    $("seek-thumb").style.left = `${pct}%`;
    if (el.buffered && el.buffered.length && dur > 0) {
      const bEnd = el.buffered.end(el.buffered.length - 1);
      $("seek-buffer").style.width = `${Math.min(100, (bEnd / dur) * 100)}%`;
    }
    pushPlaybackSnapshot(false);
  }

  [videoEl, audioEl].forEach((el) => {
    el.addEventListener("play", () => { if (el === masterEl()) { syncPlayIcons(); pokeControls(); pushPlaybackSnapshot(true); } });
    el.addEventListener("pause", () => { if (el === masterEl()) { syncPlayIcons(); playerShell.classList.remove("idle"); pushPlaybackSnapshot(true); } });
    el.addEventListener("waiting", () => { if (el === masterEl()) setSpinner(true, "Đang đệm..."); });
    el.addEventListener("playing", () => {
      if (el === masterEl()) {
        setSpinner(false);
        setPlayerError(false);
        if (state.isBgWindow && !state.bgNotified) {
          state.bgNotified = true;
          fetch("/api/playback/bg-started", { method: "POST" }).catch(() => {});
        }
      }
    });
    el.addEventListener("canplay", () => { if (el === masterEl()) { setSpinner(false); setPlayerError(false); } });
    el.addEventListener("timeupdate", () => onTimeUpdate(el));
    el.addEventListener("ended", () => {
      if (el !== masterEl()) return;
      stopAvSync();
      if (state.settings.autoplay_next && $("watch-autoplay").checked) playNextRelated();
    });
    el.addEventListener("error", () => {
      if (state.clearingMedia || !el.getAttribute("src") || !el.error) return;
      if (el.dataset.attempt !== String(state.playAttemptId)) return;
      if (state.lastHandledErrorAttempt === state.playAttemptId) return;
      state.lastHandledErrorAttempt = state.playAttemptId;
      const errCode = el.error.code || 0;
      if (!tryFailoverStream()) {
        if (!state.autoMirrorRetried && state.currentVideo) {
          state.autoMirrorRetried = true;
          showToast("Mirror hiện tại lỗi, đang tự chuyển sang mirror khác...");
          openVideo(state.currentVideo, state.audioOnly, masterEl().currentTime || 0, true, true);
          return;
        }
        setSpinner(false);
        const srcUsed = state.currentDetails?.source_used || "Unknown";
        const baseMsg = `Không thể phát luồng (${srcUsed} • MediaError #${errCode}). Bấm 'Thử luồng khác' để đổi mirror.`;
        setPlayerError(true, baseMsg);
        const ac = typeof AbortController !== "undefined" ? new AbortController() : null;
        const timer = ac ? setTimeout(() => ac.abort(), 2000) : null;
        fetch("/api/diag", ac ? { signal: ac.signal } : {})
          .then((r) => (r.ok ? r.json() : null))
          .then((diag) => {
            if (diag && diag.last_stream_error) {
              setPlayerError(true, `${baseMsg}\n${diag.last_stream_error}`);
            }
          })
          .catch(() => {})
          .finally(() => { if (timer) clearTimeout(timer); });
      }
    });
  });

  function seekToSec(sec) {
    const m = masterEl();
    const clamped = Math.max(0, Math.min(m.duration || 1e9, sec));
    if (state.dualMode) {
      try { audioEl.currentTime = clamped; } catch (_) {}
      try { videoEl.currentTime = clamped; } catch (_) {}
    } else {
      try { videoEl.currentTime = clamped; } catch (_) {}
    }
  }

  function togglePlay() {
    const m = masterEl();
    if (!m.getAttribute("src")) return;
    if (m.paused) {
      state.userPaused = false;
      if (state.dualMode) {
        audioEl.play().catch(() => {});
        if (!state.audioOnly) {
          try { videoEl.currentTime = audioEl.currentTime; } catch (_) {}
          videoEl.play().catch(() => {});
          startAvSync();
        }
      } else {
        videoEl.play().catch(() => {});
      }
    } else {
      state.userPaused = true;
      stopAvSync();
      audioEl.pause();
      videoEl.pause();
    }
    pushPlaybackSnapshot(true);
  }

  // Seekbar drag & hover tooltip
  const seekWrap = $("seek-wrap");
  function seekRatioFromEvent(e) {
    const r = seekWrap.getBoundingClientRect();
    return r.width <= 0 ? 0 : Math.max(0, Math.min(1, (e.clientX - r.left) / r.width));
  }
  function applySeekVisual(ratio) {
    $("seek-fill").style.width = `${ratio * 100}%`;
    $("seek-thumb").style.left = `${ratio * 100}%`;
  }
  seekWrap.addEventListener("pointerdown", (e) => {
    state.seeking = true;
    seekWrap.classList.add("dragging");
    seekWrap.setPointerCapture(e.pointerId);
    applySeekVisual(seekRatioFromEvent(e));
  });
  seekWrap.addEventListener("pointermove", (e) => {
    const ratio = seekRatioFromEvent(e);
    const tip = $("seek-tooltip");
    tip.textContent = fmtTime(ratio * (masterEl().duration || 0));
    tip.style.left = `${ratio * 100}%`;
    tip.classList.remove("hidden");
    if (state.seeking) applySeekVisual(ratio);
  });
  seekWrap.addEventListener("pointerup", (e) => {
    if (!state.seeking) return;
    state.seeking = false;
    seekWrap.classList.remove("dragging");
    const dur = masterEl().duration || 0;
    if (dur > 0) seekToSec(seekRatioFromEvent(e) * dur);
  });
  seekWrap.addEventListener("pointerleave", () => { if (!state.seeking) $("seek-tooltip").classList.add("hidden"); });

  function flashSeek(side) {
    const el = side === "left" ? $("seek-feedback-left") : $("seek-feedback-right");
    el.classList.remove("hidden");
    clearTimeout(el._t);
    el._t = setTimeout(() => el.classList.add("hidden"), 550);
  }

  $("player-hit").addEventListener("click", (e) => {
    const rect = $("player-hit").getBoundingClientRect();
    const xRatio = (e.clientX - rect.left) / Math.max(1, rect.width);
    const side = xRatio < 0.35 ? "left" : xRatio > 0.65 ? "right" : "center";
    const now = Date.now();
    if (side !== "center" && side === state.lastTapSide && now - state.lastTapTime < 340) {
      seekToSec((masterEl().currentTime || 0) + (side === "left" ? -10 : 10));
      flashSeek(side);
      state.lastTapTime = 0;
      return;
    }
    state.lastTapSide = side;
    state.lastTapTime = now;
    togglePlay();
  });

  playerShell.addEventListener("mousemove", pokeControls);
  $("btn-play").addEventListener("click", togglePlay);
  $("btn-mini-play").addEventListener("click", togglePlay);
  $("btn-pinned-play").addEventListener("click", togglePlay);
  $("btn-next").addEventListener("click", playNextRelated);
  $("btn-mute").addEventListener("click", () => {
    const nextMuted = !(state.dualMode ? audioEl.muted : videoEl.muted);
    if (state.dualMode) audioEl.muted = nextMuted;
    else videoEl.muted = nextMuted;
    $("icon-vol").innerHTML = nextMuted ? ICON_VOL_OFF : ICON_VOL_ON;
  });
  $("vol-slider").addEventListener("input", (e) => {
    const v = parseFloat(e.target.value);
    audioEl.volume = v;
    if (state.dualMode) audioEl.muted = v === 0;
    else { videoEl.volume = v; videoEl.muted = v === 0; }
    $("icon-vol").innerHTML = v === 0 ? ICON_VOL_OFF : ICON_VOL_ON;
  });

  $("btn-speed").addEventListener("click", (e) => {
    e.stopPropagation();
    $("menu-quality").classList.add("hidden");
    $("menu-speed").classList.toggle("hidden");
  });
  $("menu-speed").querySelectorAll("button").forEach((b) => {
    b.addEventListener("click", () => {
      const sp = parseFloat(b.dataset.speed);
      videoEl.playbackRate = sp;
      audioEl.playbackRate = sp;
      $("btn-speed").textContent = `${sp}x`;
      $("menu-speed").querySelectorAll("button").forEach((x) => x.classList.toggle("active", x === b));
      $("menu-speed").classList.add("hidden");
    });
  });

  $("btn-quality").addEventListener("click", (e) => {
    e.stopPropagation();
    $("menu-speed").classList.add("hidden");
    $("menu-quality").classList.toggle("hidden");
  });

  function toggleAudioMode() {
    if (!state.currentDetails) return;
    const targetAudio = !state.audioOnly;
    updateAudioOverlay(targetAudio);
    if (state.dualMode) {
      if (targetAudio) {
        // Stop buffering video completely (0 bytes) while audio keeps playing seamlessly!
        stopAvSync();
        unloadVideoElementOnly();
      } else {
        const cur = state.currentDetails.streams[state.currentStreamIdx];
        if (cur && !videoEl.getAttribute("src")) {
          const myAttempt = state.playAttemptId;
          videoEl.muted = true;
          videoEl.playbackRate = parseFloat($("btn-speed").textContent) || 1;
          videoEl.dataset.attempt = String(myAttempt);
          videoEl.src = cur.proxy_url || cur.url;
          videoEl.addEventListener("loadedmetadata", () => {
            if (myAttempt !== state.playAttemptId || state.audioOnly) return;
            try { videoEl.currentTime = audioEl.currentTime; } catch (_) {}
            if (!audioEl.paused) {
              videoEl.play().catch(() => {});
              startAvSync();
            }
          }, { once: true });
          videoEl.load();
        } else if (!audioEl.paused) {
          try { videoEl.currentTime = audioEl.currentTime; } catch (_) {}
          videoEl.play().catch(() => {});
          startAvSync();
        }
      }
      showToast(targetAudio ? "Đã bật chế độ Chỉ Audio (không tải video)" : "Đã bật lại video");
      return;
    }
    const idx = state.currentDetails.streams.findIndex((s) => (targetAudio ? s.is_audio_only : !s.is_audio_only));
    if (idx >= 0) playStreamAt(idx, masterEl().currentTime || 0, true);
    showToast(targetAudio ? "Đã bật chế độ nghe nền (Audio)" : "Đã bật lại video");
  }
  $("btn-audio-toggle").addEventListener("click", toggleAudioMode);
  $("btn-watch-audio").addEventListener("click", toggleAudioMode);

  $("btn-mini").addEventListener("click", () => navigateTab(state.prevTab || "home"));
  $("btn-watch-mini").addEventListener("click", () => navigateTab(state.prevTab || "home"));
  $("btn-mini-expand").addEventListener("click", () => {
    if (state.currentVideo) {
      state.tab = "watch";
      dockPlayerToMain();
      showView("view-watch");
    }
  });
  $("mini-expand-area").addEventListener("click", () => $("btn-mini-expand").click());
  $("btn-mini-close").addEventListener("click", closeMiniAndStop);

  async function hideToTray() {
    pushPlaybackSnapshot(true);
    try { await api("/api/app/hide-to-tray", { method: "POST" }); } catch (_) {}
  }
  $("btn-hide-tray").addEventListener("click", hideToTray);
  $("btn-watch-tray").addEventListener("click", hideToTray);

  $("btn-pip").addEventListener("click", async () => {
    try {
      if (document.pictureInPictureElement) await document.exitPictureInPicture();
      else if (document.pictureInPictureEnabled) await videoEl.requestPictureInPicture();
      else showToast("Trình duyệt không hỗ trợ Picture-in-Picture");
    } catch (e) {
      showToast(`Không bật được PiP: ${e.message}`);
    }
  });

  $("btn-fullscreen").addEventListener("click", () => {
    if (document.fullscreenElement) document.exitFullscreen().catch(() => {});
    else playerShell.requestFullscreen?.().catch(() => {});
  });

  $("btn-player-retry").addEventListener("click", () => {
    if (!tryFailoverStream() && state.currentVideo) {
      openVideo(state.currentVideo, state.audioOnly, masterEl().currentTime || 0, true, true);
    }
  });

  // Watch action pills
  $("btn-watch-save").addEventListener("click", async () => {
    if (!state.currentVideo) return;
    const res = await api("/api/saved", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(state.currentVideo) });
    if (res.saved) state.savedIds.add(state.currentVideo.id);
    else state.savedIds.delete(state.currentVideo.id);
    updateWatchMetaButtons();
    showToast(res.saved ? "Đã lưu video" : "Đã bỏ lưu video");
  });

  $("btn-watch-download").addEventListener("click", () => {
    if (state.currentVideo) openDownloadModal(state.currentVideo, state.currentDetails);
  });

  $("btn-watch-queue").addEventListener("click", () => {
    if (!state.userQueue.length && state.currentVideo) {
      addToQueue(state.currentVideo, false);
    } else {
      $("user-queue-box").scrollIntoView({ behavior: "smooth", block: "nearest" });
    }
  });
  $("btn-queue-clear").addEventListener("click", () => {
    state.userQueue = [];
    renderUserQueue();
    pushPlaybackSnapshot(true);
  });

  $("btn-subscribe").addEventListener("click", async () => {
    if (!state.currentVideo) return;
    const chId = state.currentVideo.channel_id || state.currentVideo.channel || "";
    const res = await api("/api/subscriptions", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ channel_id: chId, channel_name: state.currentVideo.channel || chId, avatar_url: state.currentVideo.channel_avatar_url || "" }),
    });
    if (res.subscribed) state.subIds.add(chId);
    else state.subIds.delete(chId);
    updateWatchMetaButtons();
    showToast(res.subscribed ? "Đã đăng ký kênh" : "Đã huỷ đăng ký");
  });

  $("btn-watch-copy").addEventListener("click", async () => {
    if (!state.currentVideo) return;
    const link = `https://www.youtube.com/watch?v=${state.currentVideo.id}`;
    try { await navigator.clipboard.writeText(link); showToast("Đã sao chép liên kết video"); } catch (_) { showToast(link); }
  });

  $("btn-watch-back").addEventListener("click", () => {
    if (state.isSearch && state.searchQuery) {
      dockPlayerToMini();
      state.tab = "home";
      showView("view-grid");
    } else {
      navigateTab(state.prevTab || "home");
    }
  });

  $("btn-desc-toggle").addEventListener("click", () => {
    const exp = $("watch-desc").classList.toggle("expanded");
    $("btn-desc-toggle").textContent = exp ? "Thu gọn" : "Xem thêm";
  });

  // --- Multi-Video Download Config Modal & Non-Blocking Download Drawer (v1.0.9) ---
  function qualityOptionsHtml(mediaType, selectedQ) {
    const opts = mediaType === "audio"
      ? [["opus", "Audio Opus (nhẹ, hay)"], ["m4a", "Audio M4A (phổ thông)"]]
      : [["1080p", "1080p HD (MP4)"], ["720p", "720p HD (MP4)"], ["480p", "480p HD (MP4)"], ["360p", "360p (MP4 nhanh)"]];
    return opts.map(([val, lbl]) => `<option value="${val}"${val === selectedQ ? " selected" : ""}>${lbl}</option>`).join("");
  }

  function defaultDraftQuality(mediaType) {
    if (mediaType === "audio") return "opus";
    const pref = (state.settings.default_quality || "720p").toLowerCase();
    return ["1080p", "720p", "480p", "360p"].includes(pref) ? pref : "720p";
  }

  function renderDownloadBatchList() {
    const wrap = $("dl-batch-list");
    wrap.innerHTML = "";
    const n = state.dlDraftItems.length;
    $("dl-modal-heading").textContent = n > 1 ? `Tải hàng loạt (${n} video)` : "Tải về (Video / Audio)";
    $("btn-dl-start").textContent = `Bắt đầu tải (${n})`;
    $("btn-dl-start").disabled = n === 0;
    $("dl-ytdlp-wrap").classList.toggle("hidden", n !== 1);
    if (!n) {
      wrap.innerHTML = '<div class="muted sm" style="padding:12px;">Chưa có video nào trong danh sách tải.</div>';
      return;
    }
    state.dlDraftItems.forEach((item, idx) => {
      const v = item.video;
      const thumb = v.thumbnail_url || `https://i.ytimg.com/vi/${encodeURIComponent(v.id)}/mqdefault.jpg`;
      const row = document.createElement("div");
      row.className = "dl-batch-item";
      row.innerHTML = `
        <img class="dl-batch-thumb" src="${esc(thumb)}" alt="" referrerpolicy="no-referrer" onerror="if(!this.dataset.fb){this.dataset.fb='1';this.src='/api/thumb/${encodeURIComponent(v.id)}';}">
        <div class="dl-batch-info">
          <div class="dl-batch-title">${esc(v.title || v.id)}</div>
          <div class="dl-batch-ch">${esc(v.channel || "")}${v.duration_text ? ` • ${esc(v.duration_text)}` : ""}</div>
        </div>
        <div class="dl-batch-controls">
          <select class="dl-select dl-row-type" aria-label="Loại hình">
            <option value="video"${item.media_type === "video" ? " selected" : ""}>Video</option>
            <option value="audio"${item.media_type === "audio" ? " selected" : ""}>Audio</option>
          </select>
          <select class="dl-select dl-row-q" aria-label="Chất lượng">${qualityOptionsHtml(item.media_type, item.quality)}</select>
          <button type="button" class="icon-btn sm dl-row-rm" title="Bỏ khỏi danh sách">&times;</button>
        </div>
      `;
      const typeSel = row.querySelector(".dl-row-type");
      const qSel = row.querySelector(".dl-row-q");
      typeSel.addEventListener("change", () => {
        item.media_type = typeSel.value;
        item.quality = defaultDraftQuality(item.media_type);
        qSel.innerHTML = qualityOptionsHtml(item.media_type, item.quality);
      });
      qSel.addEventListener("change", () => {
        item.quality = qSel.value;
      });
      row.querySelector(".dl-row-rm").addEventListener("click", () => {
        state.dlDraftItems.splice(idx, 1);
        renderDownloadBatchList();
      });
      wrap.appendChild(row);
    });
  }

  function openDownloadModal(videoOrList) {
    const arr = Array.isArray(videoOrList) ? videoOrList : (videoOrList ? [videoOrList] : []);
    const defType = state.audioOnly ? "audio" : "video";
    const defQ = defaultDraftQuality(defType);
    const seen = new Set();
    state.dlDraftItems = [];
    arr.forEach((v) => {
      if (v && v.id && !seen.has(v.id)) {
        seen.add(v.id);
        state.dlDraftItems.push({ video: v, media_type: defType, quality: defQ });
      }
    });
    state.dlVideo = state.dlDraftItems[0]?.video || null;
    $("dl-bulk-type").value = defType;
    $("dl-bulk-quality").innerHTML = qualityOptionsHtml(defType, defQ);
    $("dl-group-playlist").checked = state.settings.group_by_playlist !== false;
    $("dl-playlist-name").value = (state.activePlaylist && state.activePlaylist.title)
      ? state.activePlaylist.title
      : (arr.length > 1 && state.isSearch ? state.searchQuery : "");
    $("dl-status").textContent = "Mẹo: Bấm 'Bắt đầu tải' sẽ đẩy xuống nền góc phải, bạn tiếp tục xem video bình thường.";
    $("dl-status").style.color = "";
    renderDownloadBatchList();
    openModal("modal-download");
  }

  $("dl-bulk-type").addEventListener("change", () => {
    const t = $("dl-bulk-type").value;
    $("dl-bulk-quality").innerHTML = qualityOptionsHtml(t, defaultDraftQuality(t));
  });
  $("btn-dl-apply-all").addEventListener("click", () => {
    const t = $("dl-bulk-type").value;
    const q = $("dl-bulk-quality").value;
    state.dlDraftItems.forEach((it) => { it.media_type = t; it.quality = q; });
    renderDownloadBatchList();
    showToast(`Đã áp dụng ${t === "audio" ? "Audio" : "Video"} ${q} cho ${state.dlDraftItems.length} mục`);
  });
  $("btn-dl-add-queue").addEventListener("click", () => {
    const existing = new Set(state.dlDraftItems.map((x) => x.video.id));
    const t = $("dl-bulk-type").value;
    const q = $("dl-bulk-quality").value;
    let added = 0;
    (state.userQueue || []).forEach((v) => {
      if (v && v.id && !existing.has(v.id)) {
        existing.add(v.id);
        state.dlDraftItems.push({ video: v, media_type: t, quality: q });
        added++;
      }
    });
    renderDownloadBatchList();
    showToast(added > 0 ? `Đã thêm ${added} video từ hàng đợi phát` : "Hàng đợi phát trống hoặc đã có sẵn");
  });

  $("btn-dl-start").addEventListener("click", async () => {
    if (!state.dlDraftItems.length) return;
    const groupPl = $("dl-group-playlist").checked;
    const plName = $("dl-playlist-name").value.trim();
    const useNumbering = state.dlDraftItems.length >= 2 || !!state.activePlaylist;
    const payload = state.dlDraftItems.map((it, i) => ({
      video_id: it.video.id,
      title: it.video.title || it.video.id,
      channel: it.video.channel || "",
      media_type: it.media_type,
      quality: it.quality,
      playlist_name: plName,
      group_by_playlist: groupPl,
      episode_index: useNumbering ? i + 1 : null,
    }));
    closeModal("modal-download");
    state.batchSelection.clear();
    setMultiSelectMode(false);
    document.querySelectorAll(".video-card.selected").forEach((c) => {
      c.classList.remove("selected");
      const chk = c.querySelector(".card-select-check");
      if (chk) chk.innerHTML = "";
    });
    showDownloadDrawer(true);
    try {
      const res = await api("/api/downloads/enqueue", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ items: payload }),
      });
      showToast(`Đã thêm ${res.enqueued || payload.length} mục vào hàng tải xuống`);
      if (res.snapshot) renderDownloadsDrawer(res.snapshot);
      startDownloadsPolling();
    } catch (e) {
      showToast(`Lỗi thêm hàng tải: ${e.message}`);
    }
  });

  $("btn-dl-ytdlp-mp4").addEventListener("click", async () => {
    const v = state.dlDraftItems[0]?.video || state.dlVideo;
    if (!v) return;
    const cmd = `yt-dlp -f "bv*+ba/b" --merge-output-format mp4 https://youtu.be/${v.id}`;
    try { await navigator.clipboard.writeText(cmd); } catch (_) {}
    showToast("Đã chép lệnh yt-dlp MP4 HD");
  });
  $("btn-dl-ytdlp-mp3").addEventListener("click", async () => {
    const v = state.dlDraftItems[0]?.video || state.dlVideo;
    if (!v) return;
    const cmd = `yt-dlp -x --audio-format mp3 https://youtu.be/${v.id}`;
    try { await navigator.clipboard.writeText(cmd); } catch (_) {}
    showToast("Đã chép lệnh yt-dlp MP3");
  });

  function showDownloadDrawer(uncollapse = false) {
    const dr = $("dl-drawer");
    dr.classList.remove("hidden");
    if (uncollapse) {
      state.dlDrawerCollapsed = false;
      dr.classList.remove("collapsed");
      $("btn-dl-collapse").innerHTML = "&#9662;";
    }
    syncDrawerOffset();
  }

  function statusTextForJob(j) {
    switch (j.status) {
      case "queued": return "Đang chờ lượt...";
      case "resolving": return "Đang phân giải luồng...";
      case "downloading":
        return j.total_mb > 0 ? `Đang tải ${j.progress}% (${j.downloaded_mb}/${j.total_mb} MB)` : `Đang tải ${j.progress}%...`;
      case "muxing": return "Đang ghép HD MP4 (Rust)...";
      case "done": return `Hoàn tất (${j.total_mb || 0} MB)`;
      case "cancelled": return "Đã huỷ";
      case "error": return j.error_msg || "Tải lỗi";
      default: return j.status;
    }
  }

  function renderDownloadsDrawer(snap) {
    const active = snap?.active || 0;
    const jobs = snap?.jobs || [];
    const navBtn = $("btn-downloads-toggle");
    const navLbl = $("dl-nav-label");
    const badge = $("dl-nav-badge");
    navBtn.classList.toggle("active-dl", active > 0);
    navLbl.textContent = active > 0 ? "Đang tải" : "Tải xuống";
    badge.textContent = String(active);
    badge.classList.toggle("hidden", active === 0);

    $("dl-drawer-summary").textContent = active > 0
      ? `Đang tải (${active}) • Xong ${snap.done || 0}/${snap.total || 0}`
      : `Tải xuống (${snap.done || 0}/${snap.total || 0})`;

    const list = $("dl-drawer-list");
    list.innerHTML = "";
    if (!jobs.length) {
      list.innerHTML = '<div class="muted sm" style="padding:10px;text-align:center;">Chưa có tệp nào đang tải.</div>';
      return;
    }
    jobs.forEach((j) => {
      const el = document.createElement("div");
      el.className = "dl-job";
      const isRun = ["queued", "resolving", "downloading", "muxing"].includes(j.status);
      const tag = j.resolved_quality || (j.media_type === "audio" ? `Audio ${j.quality.toUpperCase()}` : j.quality);
      const fillCls = j.status === "done" ? "done" : (j.status === "error" || j.status === "cancelled" ? "err" : "");
      el.innerHTML = `
        <div class="dl-job-top">
          <div class="dl-job-title" title="${esc(j.title)}">${esc(j.title)}</div>
          <span class="dl-job-tag">${esc(tag)}</span>
        </div>
        <div class="dl-prog-track"><div class="dl-prog-fill ${fillCls}" style="width:${Math.max(0, Math.min(100, j.progress || 0))}%"></div></div>
        <div class="dl-job-foot">
          <span class="dl-job-status" title="${esc(statusTextForJob(j))}">${esc(statusTextForJob(j))}</span>
          <div class="dl-job-btns">
            ${isRun ? `<button class="dl-job-btn" data-act="cancel">Huỷ</button>` : ""}
            ${j.status === "done" ? `<button class="dl-job-btn" data-act="open">Mở file</button>` : ""}
            ${(j.status === "error" || j.status === "cancelled") ? `<button class="dl-job-btn" data-act="retry">Thử lại</button>` : ""}
          </div>
        </div>
      `;
      const bCancel = el.querySelector('[data-act="cancel"]');
      if (bCancel) bCancel.addEventListener("click", async () => {
        const res = await api(`/api/downloads/${encodeURIComponent(j.id)}/cancel`, { method: "POST" });
        if (res.snapshot) renderDownloadsDrawer(res.snapshot);
      });
      const bOpen = el.querySelector('[data-act="open"]');
      if (bOpen) bOpen.addEventListener("click", () => {
        api("/api/downloads/open-folder", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ path: j.output_path || "" }) }).catch(() => {});
      });
      const bRetry = el.querySelector('[data-act="retry"]');
      if (bRetry) bRetry.addEventListener("click", async () => {
        const res = await api(`/api/downloads/${encodeURIComponent(j.id)}/retry`, { method: "POST" });
        if (res.snapshot) renderDownloadsDrawer(res.snapshot);
        startDownloadsPolling();
      });
      list.appendChild(el);
    });
  }

  async function pollDownloadsOnce() {
    try {
      const snap = await api("/api/downloads");
      renderDownloadsDrawer(snap);
      if ((snap.active || 0) === 0 && state.dlPollTimer) {
        clearInterval(state.dlPollTimer);
        state.dlPollTimer = null;
      }
      return snap;
    } catch (_) {
      return null;
    }
  }

  function startDownloadsPolling() {
    if (state.dlPollTimer) return;
    pollDownloadsOnce();
    state.dlPollTimer = setInterval(pollDownloadsOnce, 1000);
  }

  $("btn-multi-select").addEventListener("click", () => setMultiSelectMode(!state.multiSelectMode));
  $("btn-batch-clear").addEventListener("click", () => {
    state.batchSelection.clear();
    document.querySelectorAll(".video-card.selected").forEach((c) => {
      c.classList.remove("selected");
      const chk = c.querySelector(".card-select-check");
      if (chk) chk.innerHTML = "";
    });
    setMultiSelectMode(false);
  });
  $("btn-batch-select-all").addEventListener("click", () => {
    (state.items || []).forEach((v) => { if (v && v.id && !v.is_live) state.batchSelection.set(v.id, v); });
    document.querySelectorAll(".video-card").forEach((c) => {
      const vid = c.dataset.vid;
      if (vid && state.batchSelection.has(vid)) {
        c.classList.add("selected");
        const chk = c.querySelector(".card-select-check");
        if (chk) chk.innerHTML = "&#10003;";
      }
    });
    updateBatchBar();
  });
  $("btn-batch-open").addEventListener("click", () => {
    const list = Array.from(state.batchSelection.values());
    if (list.length) openDownloadModal(list);
  });

  $("btn-downloads-toggle").addEventListener("click", async () => {
    const dr = $("dl-drawer");
    if (dr.classList.contains("hidden")) {
      showDownloadDrawer(true);
      await pollDownloadsOnce();
    } else if (state.dlDrawerCollapsed) {
      showDownloadDrawer(true);
    } else {
      dr.classList.add("hidden");
    }
  });
  $("btn-dl-collapse").addEventListener("click", (e) => {
    e.stopPropagation();
    state.dlDrawerCollapsed = !state.dlDrawerCollapsed;
    $("dl-drawer").classList.toggle("collapsed", state.dlDrawerCollapsed);
    $("btn-dl-collapse").innerHTML = state.dlDrawerCollapsed ? "&#9652;" : "&#9662;";
  });
  $("dl-drawer-head").addEventListener("click", (e) => {
    if (e.target.closest("button")) return;
    $("btn-dl-collapse").click();
  });
  $("btn-dl-close").addEventListener("click", (e) => {
    e.stopPropagation();
    $("dl-drawer").classList.add("hidden");
  });
  $("btn-dl-open-folder").addEventListener("click", (e) => {
    e.stopPropagation();
    api("/api/downloads/open-folder", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({}) }).catch(() => {});
  });
  $("btn-dl-clear-done").addEventListener("click", async (e) => {
    e.stopPropagation();
    const res = await api("/api/downloads/clear", { method: "POST" });
    if (res.snapshot) renderDownloadsDrawer(res.snapshot);
  });

  // --- Context menu (3-dot) ---
  function openCtxMenu(anchor, video) {
    state.ctxVideo = video;
    const menu = $("ctx-menu");
    $("ctx-save").textContent = state.savedIds.has(video.id) ? "Bỏ lưu video" : "Lưu video";
    const r = anchor.getBoundingClientRect();
    menu.classList.remove("hidden");
    menu.style.top = `${Math.min(window.innerHeight - 230, r.bottom + 4)}px`;
    menu.style.left = `${Math.max(10, Math.min(window.innerWidth - 220, r.right - 205))}px`;
  }
  $("ctx-queue").addEventListener("click", () => {
    $("ctx-menu").classList.add("hidden");
    if (state.ctxVideo) addToQueue(state.ctxVideo, false);
  });
  $("ctx-play-next").addEventListener("click", () => {
    $("ctx-menu").classList.add("hidden");
    if (state.ctxVideo) addToQueue(state.ctxVideo, true);
  });
  $("ctx-download").addEventListener("click", () => {
    $("ctx-menu").classList.add("hidden");
    if (state.ctxVideo) openDownloadModal(state.ctxVideo);
  });
  $("ctx-batch-add").addEventListener("click", () => {
    $("ctx-menu").classList.add("hidden");
    if (!state.ctxVideo) return;
    state.batchSelection.set(state.ctxVideo.id, state.ctxVideo);
    const card = document.querySelector(`.video-card[data-vid="${CSS.escape(state.ctxVideo.id)}"]`);
    if (card) {
      card.classList.add("selected");
      const chk = card.querySelector(".card-select-check");
      if (chk) chk.innerHTML = "&#10003;";
    }
    updateBatchBar();
    showToast(`Đã thêm vào hàng tải (${state.batchSelection.size} video)`);
  });
  $("ctx-audio").addEventListener("click", () => {
    $("ctx-menu").classList.add("hidden");
    if (state.ctxVideo) openVideo(state.ctxVideo, true);
  });
  $("ctx-save").addEventListener("click", async () => {
    $("ctx-menu").classList.add("hidden");
    if (!state.ctxVideo) return;
    const res = await api("/api/saved", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(state.ctxVideo) });
    if (res.saved) state.savedIds.add(state.ctxVideo.id);
    else state.savedIds.delete(state.ctxVideo.id);
    showToast(res.saved ? "Đã lưu video" : "Đã bỏ lưu video");
    if (state.tab === "saved") renderLibraryTab(state.libTab);
  });
  $("ctx-copy").addEventListener("click", async () => {
    $("ctx-menu").classList.add("hidden");
    if (!state.ctxVideo) return;
    const link = `https://www.youtube.com/watch?v=${state.ctxVideo.id}`;
    try { await navigator.clipboard.writeText(link); } catch (_) {}
    showToast("Đã sao chép liên kết");
  });

  // --- Modals ---
  function openModal(id) { $(id).classList.remove("hidden"); }
  function closeModal(id) {
    $(id).classList.add("hidden");
    if (id === "modal-account") stopPairPolling();
  }
  document.querySelectorAll(".modal-close").forEach((b) => b.addEventListener("click", () => closeModal(b.dataset.close)));
  document.querySelectorAll(".modal-backdrop").forEach((bg) => bg.addEventListener("click", (e) => { if (e.target === bg) closeModal(bg.id); }));
  document.querySelectorAll(".modal-tab").forEach((t) => {
    t.addEventListener("click", () => {
      const target = t.dataset.mtab;
      document.querySelectorAll(".modal-tab").forEach((x) => x.classList.toggle("active", x === t));
      ["pair", "cookie", "oauth"].forEach((k) => $(`mtab-${k}`).classList.toggle("hidden", k !== target));
    });
  });

  // --- Pairing ---
  function stopPairPolling() {
    if (state.pairPollTimer) { clearInterval(state.pairPollTimer); state.pairPollTimer = null; }
  }
  function renderPairingStatus(p) {
    const active = !!p?.active;
    $("pair-rx-idle").classList.toggle("hidden", active && !p.received);
    $("pair-rx-active").classList.toggle("hidden", !active && !p?.received);
    if (p) {
      $("pair-pin-display").textContent = p.pin_formatted || p.pin || "--- ---";
      const ips = (p.local_ips || []).map((ip) => `http://${ip}:${p.port}`).join(" • ");
      $("pair-ips").textContent = ips ? `Địa chỉ LAN: ${ips}` : `Cổng: ${p.port}`;
      $("pair-rx-msg").textContent = p.message || "Đang chờ điện thoại gửi cookie...";
      $("pair-rx-msg").style.color = p.received ? "var(--ok)" : "";
    }
  }
  $("btn-pair-start").addEventListener("click", async () => {
    try {
      const ps = await api("/api/pair/receive/start", { method: "POST" });
      renderPairingStatus(ps);
      stopPairPolling();
      state.pairPollTimer = setInterval(async () => {
        try {
          const data = await api("/api/pair/receive/status");
          renderPairingStatus(data.pairing);
          updateAccountUI(data.account);
          if (data.pairing?.received) { stopPairPolling(); showToast("Đã nhận đăng nhập từ điện thoại!"); }
        } catch (_) {}
      }, 1500);
    } catch (e) {
      showToast(`Lỗi tạo mã ghép nối: ${e.message}`);
    }
  });
  $("btn-pair-stop").addEventListener("click", async () => {
    stopPairPolling();
    await api("/api/pair/receive/stop", { method: "POST" }).catch(() => {});
    $("pair-rx-idle").classList.remove("hidden");
    $("pair-rx-active").classList.add("hidden");
  });
  $("btn-pair-send").addEventListener("click", async () => {
    const pin = $("pair-send-pin").value.replace(/\s+/g, "");
    const target_ip = $("pair-send-ip").value.trim();
    const msg = $("pair-send-msg");
    if (!/^\d{6}$/.test(pin)) { msg.textContent = "Vui lòng nhập đủ 6 chữ số."; return; }
    msg.textContent = "Đang gửi sang điện thoại...";
    try {
      const res = await api("/api/pair/send", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ pin, target_ip }) });
      msg.textContent = res.message || "Đã gửi thành công!";
      msg.style.color = "var(--ok)";
      showToast("Đã gửi cookie sang điện thoại!");
    } catch (e) {
      msg.textContent = e.message;
      msg.style.color = "#ff6b7d";
    }
  });

  // --- Cookie import ---
  const dropZone = $("cookie-drop");
  dropZone.addEventListener("dragover", (e) => { e.preventDefault(); dropZone.classList.add("dragover"); });
  dropZone.addEventListener("dragleave", () => dropZone.classList.remove("dragover"));
  dropZone.addEventListener("drop", async (e) => {
    e.preventDefault();
    dropZone.classList.remove("dragover");
    const f = e.dataTransfer?.files?.[0];
    if (f) $("cookie-input").value = await f.text();
  });
  $("cookie-file").addEventListener("change", async (e) => {
    const f = e.target.files?.[0];
    if (f) $("cookie-input").value = await f.text();
  });
  $("btn-cookie-save").addEventListener("click", async () => {
    const cookie = $("cookie-input").value.trim();
    const msg = $("cookie-msg");
    if (!cookie) { msg.textContent = "Vui lòng dán cookie trước."; return; }
    msg.textContent = "Đang lưu và xác thực...";
    try {
      const res = await api("/api/account/cookie", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ cookie }) });
      updateAccountUI(res.account);
      msg.textContent = res.verified ? "Đăng nhập & xác thực thành công!" : "Đã lưu cookie (chưa xác thực online).";
      msg.style.color = "var(--ok)";
      showToast("Đã cập nhật tài khoản");
    } catch (e) {
      msg.textContent = e.message;
      msg.style.color = "#ff6b7d";
    }
  });

  async function doLogout() {
    const res = await api("/api/account/cookie", { method: "DELETE" });
    updateAccountUI(res.account);
    showToast("Đã đăng xuất");
  }
  $("btn-modal-logout").addEventListener("click", doLogout);
  $("btn-profile-logout").addEventListener("click", doLogout);

  // --- OAuth Device Code ---
  $("btn-oauth-start").addEventListener("click", async () => {
    const client_id = $("oauth-cid").value.trim();
    const client_secret = $("oauth-csec").value.trim();
    const msg = $("oauth-msg");
    if (!client_id) { msg.textContent = "Vui lòng nhập Client ID."; return; }
    try {
      const dc = await api("/api/account/oauth/device", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ client_id, client_secret }) });
      state.oauthDevice = { ...dc, client_id, client_secret };
      $("oauth-url").textContent = dc.verification_url;
      $("oauth-url").href = dc.verification_url;
      $("oauth-code").textContent = dc.user_code;
      $("oauth-box").classList.remove("hidden");
      msg.textContent = "Mở liên kết trên, nhập mã rồi bấm 'Kiểm tra đăng nhập'.";
    } catch (e) {
      msg.textContent = e.message;
    }
  });
  $("btn-oauth-poll").addEventListener("click", async () => {
    if (!state.oauthDevice) return;
    const msg = $("oauth-msg");
    try {
      const res = await api("/api/account/oauth/poll", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(state.oauthDevice) });
      if (res.ok) {
        updateAccountUI(res.account);
        msg.textContent = "Đăng nhập OAuth TV thành công!";
        msg.style.color = "var(--ok)";
      } else {
        msg.textContent = `Chưa hoàn tất: ${res.error || "authorization_pending"}`;
      }
    } catch (e) {
      msg.textContent = e.message;
    }
  });

  // --- Offline Library View (v1.1.0) ---
  function fmtBytesMb(b) {
    if (!b || b <= 0) return "0 MB";
    return `${(b / (1024 * 1024)).toFixed(2)} MB`;
  }

  function openOfflineItem(item, siblings = []) {
    if (!item || !item.id) return;
    if (state.tab !== "watch") state.prevTab = state.tab;
    state.tab = "watch";
    const isAudio = item.media_type === "audio";
    const vObj = {
      id: item.video_id || item.id,
      title: item.title || item.video_id,
      channel: item.channel || (item.playlist_name ? `Playlist: ${item.playlist_name}` : "Đã tải offline"),
      channel_id: "",
      views_text: fmtBytesMb(item.size_bytes),
      published_text: item.playlist_name || "Offline",
      duration_text: "",
      thumbnail_url: item.video_id ? `https://i.ytimg.com/vi/${encodeURIComponent(item.video_id)}/hqdefault.jpg` : "",
      channel_avatar_url: "",
      is_live: false,
    };
    state.currentVideo = vObj;
    state.dualMode = false;
    state.audioOnly = isAudio;
    state.userPaused = false;
    state.failedStreamIdx.clear();
    state.currentDetails = {
      video: vObj,
      source_used: "Offline (Local)",
      streams: [{
        url: `/api/offline/${encodeURIComponent(item.id)}/media`,
        proxy_url: `/api/offline/${encodeURIComponent(item.id)}/media`,
        mime_type: isAudio ? (item.file_path.endsWith(".webm") ? "audio/webm" : "audio/mp4") : "video/mp4",
        quality_label: item.quality || "Offline",
        itag: 0,
        bitrate: 0,
        height: 0,
        is_audio_only: isAudio,
        is_hls: false,
        source: "Offline",
      }],
      related_videos: [],
    };
    dockPlayerToMain();
    showView("view-watch");
    $("main-content").scrollTop = 0;
    $("watch-title").textContent = vObj.title;
    $("pinned-title").textContent = vObj.title;
    $("watch-ch-name").textContent = vObj.channel;
    $("watch-ch-subs").textContent = item.file_path || "";
    $("watch-views").textContent = fmtBytesMb(item.size_bytes);
    $("watch-published").textContent = "Phát offline (0 internet)";
    $("watch-source").textContent = "Offline (Local)";
    $("watch-desc").textContent = `Đường dẫn: ${item.file_path || ""}`;
    $("btn-desc-toggle").classList.add("hidden");
    const relWrap = $("related-list");
    relWrap.innerHTML = "";
    siblings.filter((s) => s.id !== item.id && s.exists).forEach((sib) => {
      const el = document.createElement("div");
      el.className = "rel-card";
      el.innerHTML = `
        <div class="rel-thumb"><img src="https://i.ytimg.com/vi/${encodeURIComponent(sib.video_id)}/mqdefault.jpg" alt="" onerror="this.remove()"></div>
        <div class="rel-info">
          <div class="rel-title">${esc(sib.title)}</div>
          <div class="rel-sub">${esc(sib.quality || "")} • ${fmtBytesMb(sib.size_bytes)}</div>
        </div>
      `;
      el.addEventListener("click", () => openOfflineItem(sib, siblings));
      relWrap.appendChild(el);
    });
    playStreamAt(0, 0, true);
  }

  async function renderOfflineView() {
    const fWrap = $("offline-filters");
    const list = $("offline-list");
    const empty = $("offline-empty");
    list.innerHTML = "";
    empty.classList.add("hidden");
    let data = { items: [], playlists: [] };
    try {
      data = await api("/api/offline");
    } catch (e) {
      empty.textContent = `Không tải được danh sách đã tải: ${e.message}`;
      empty.classList.remove("hidden");
      return;
    }
    const items = Array.isArray(data.items) ? data.items : [];
    const playlists = Array.isArray(data.playlists) ? data.playlists : [];

    fWrap.innerHTML = "";
    const addPill = (label, active, onClick) => {
      const b = document.createElement("button");
      b.className = `subtab${active ? " active" : ""}`;
      b.textContent = label;
      b.addEventListener("click", onClick);
      fWrap.appendChild(b);
    };
    addPill(`Tất cả (${items.length})`, state.offlineFilterType === "all" && !state.offlineFilterPlaylist, () => {
      state.offlineFilterType = "all"; state.offlineFilterPlaylist = ""; renderOfflineView();
    });
    addPill("Video", state.offlineFilterType === "video" && !state.offlineFilterPlaylist, () => {
      state.offlineFilterType = "video"; state.offlineFilterPlaylist = ""; renderOfflineView();
    });
    addPill("Audio", state.offlineFilterType === "audio" && !state.offlineFilterPlaylist, () => {
      state.offlineFilterType = "audio"; state.offlineFilterPlaylist = ""; renderOfflineView();
    });
    playlists.forEach((pl) => {
      addPill(`📁 ${pl}`, state.offlineFilterPlaylist === pl, () => {
        state.offlineFilterType = "all"; state.offlineFilterPlaylist = pl; renderOfflineView();
      });
    });

    const filtered = items.filter((it) => {
      if (state.offlineFilterPlaylist && it.playlist_name !== state.offlineFilterPlaylist) return false;
      if (state.offlineFilterType === "video" && it.media_type !== "video") return false;
      if (state.offlineFilterType === "audio" && it.media_type !== "audio") return false;
      return true;
    });

    if (!filtered.length) {
      empty.textContent = "Chưa có video/audio nào được tải về trong mục này.";
      empty.classList.remove("hidden");
      return;
    }

    filtered.forEach((it) => {
      const card = document.createElement("div");
      card.className = `offline-card${it.exists ? "" : " missing"}`;
      card.innerHTML = `
        <div class="offline-card-title" title="${esc(it.title)}">${esc(it.title)}</div>
        <div class="offline-card-meta">
          <span class="offline-pill">${esc(it.quality || it.media_type)}</span>
          ${it.playlist_name ? `<span class="offline-pill pl">📁 ${esc(it.playlist_name)}</span>` : ""}
          <span>${fmtBytesMb(it.size_bytes)}</span>
          ${it.exists ? "" : `<span style="color:#ff6b7d;">• Tệp đã di chuyển/xoá</span>`}
        </div>
        <div class="offline-card-actions">
          <button class="primary-btn compact-pill off-play" ${it.exists ? "" : "disabled"}>Phát offline</button>
          <button class="pill-btn compact-pill off-folder">Mở thư mục</button>
          <button class="pill-btn compact-pill off-del">Xoá</button>
        </div>
      `;
      card.querySelector(".off-play").addEventListener("click", () => {
        const siblings = it.playlist_name ? items.filter((x) => x.playlist_name === it.playlist_name) : filtered;
        openOfflineItem(it, siblings);
      });
      card.querySelector(".off-folder").addEventListener("click", () => {
        api("/api/downloads/open-folder", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ path: it.file_path || "" }) }).catch(() => {});
      });
      card.querySelector(".off-del").addEventListener("click", async () => {
        const delFile = it.exists ? confirm(`Xoá luôn tệp gốc trên ổ đĩa?\n${it.file_path}\n(Cancel = chỉ xoá khỏi danh sách)`) : false;
        await api(`/api/offline/${encodeURIComponent(it.id)}?delete_file=${delFile ? "true" : "false"}`, { method: "DELETE" });
        showToast(delFile ? "Đã xoá tệp & khỏi danh sách" : "Đã xoá khỏi danh sách");
        renderOfflineView();
      });
      list.appendChild(card);
    });
  }

  $("btn-offline-open-dir").addEventListener("click", () => {
    api("/api/downloads/open-folder", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({}) }).catch(() => {});
  });
  $("btn-playlist-dl-all").addEventListener("click", () => {
    if (state.items && state.items.length) openDownloadModal(state.items);
  });
  $("btn-playlist-play-all").addEventListener("click", () => {
    if (!state.items || !state.items.length) return;
    state.userQueue = state.items.slice(1);
    renderUserQueue();
    openVideo(state.items[0], state.audioOnly);
  });

  // --- Settings ---
  function openSettingsModal() {
    $("set-lang").value = state.settings.language === "en" ? "en" : "vi";
    $("set-dark").checked = !!state.settings.dark_theme;
    $("set-autoplay").checked = !!state.settings.autoplay_next;
    $("set-tray").checked = !!state.settings.close_to_tray;
    $("set-group-playlist").checked = state.settings.group_by_playlist !== false;
    $("set-download-dir").value = state.settings.download_dir || "";
    $("set-quality").value = state.settings.default_quality || "auto";
    $("set-mirror").value = state.settings.custom_mirror_url || "";
    openModal("modal-settings");
  }
  $("btn-pick-dl-dir").addEventListener("click", async () => {
    try {
      const res = await api("/api/settings/pick-folder", { method: "POST" });
      if (res && res.ok && res.path) $("set-download-dir").value = res.path;
    } catch (e) {
      showToast(`Không mở được hộp thoại chọn thư mục: ${e.message}`);
    }
  });
  $("btn-open-dl-dir").addEventListener("click", () => {
    api("/api/downloads/open-folder", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({}) }).catch(() => {});
  });
  async function persistSettings(next) {
    state.settings = { ...state.settings, ...next };
    applyTheme(state.settings.dark_theme);
    if (next && Object.prototype.hasOwnProperty.call(next, "language")) {
      applyLanguage(state.settings.language);
    }
    $("watch-autoplay").checked = !!state.settings.autoplay_next;
    $("quick-autoplay").checked = !!state.settings.autoplay_next;
    $("quick-quality").value = state.settings.default_quality || "auto";
    await api("/api/settings", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(state.settings) });
  }
  $("btn-set-save").addEventListener("click", async () => {
    await persistSettings({
      language: $("set-lang").value === "en" ? "en" : "vi",
      dark_theme: $("set-dark").checked,
      autoplay_next: $("set-autoplay").checked,
      close_to_tray: $("set-tray").checked,
      group_by_playlist: $("set-group-playlist").checked,
      download_dir: $("set-download-dir").value.trim(),
      default_quality: $("set-quality").value,
      custom_mirror_url: $("set-mirror").value.trim(),
    });
    closeModal("modal-settings");
    showToast(t("settings_saved", "Đã lưu cài đặt"));
  });
  $("btn-set-clear-watch").addEventListener("click", async () => { await api("/api/history", { method: "DELETE" }); refreshLibrarySets(); showToast("Đã xoá lịch sử xem"); });
  $("btn-set-clear-search").addEventListener("click", async () => { await api("/api/search-history", { method: "DELETE" }); showToast("Đã xoá lịch sử tìm kiếm"); });

  async function quitApp() {
    try { await api("/api/app/shutdown", { method: "POST" }); } catch (_) {}
    document.body.innerHTML = '<div style="display:flex;align-items:center;justify-content:center;height:100vh;color:#aaa;font-family:Segoe UI,sans-serif;">EbutYou PC đã thoát an toàn. Bạn có thể đóng cửa sổ này.</div>';
    setTimeout(() => window.close(), 300);
  }
  $("btn-set-quit").addEventListener("click", quitApp);
  $("nav-quit").addEventListener("click", quitApp);

  // --- Global UI Wiring ---
  $("btn-menu").addEventListener("click", () => $("sidebar").classList.toggle("collapsed"));
  $("brand-home").addEventListener("click", (e) => {
    e.preventDefault();
    state.chip = "";
    document.querySelectorAll(".chip").forEach((c) => c.classList.toggle("active", c.dataset.chip === ""));
    navigateTab("home");
  });
  document.querySelectorAll(".sidebar .nav-item[data-tab]").forEach((btn) => btn.addEventListener("click", () => navigateTab(btn.dataset.tab)));
  $("nav-pair").addEventListener("click", () => openModal("modal-account"));
  $("nav-settings").addEventListener("click", openSettingsModal);
  $("btn-settings").addEventListener("click", openSettingsModal);
  $("btn-account").addEventListener("click", () => openModal("modal-account"));
  $("btn-profile-login").addEventListener("click", () => openModal("modal-account"));
  $("btn-theme").addEventListener("click", () => persistSettings({ dark_theme: !state.settings.dark_theme }));
  $("btn-lang").addEventListener("click", async () => {
    const next = state.settings.language === "en" ? "vi" : "en";
    await persistSettings({ language: next });
    showToast(t("lang_switched", next === "en" ? "Switched to English" : "Đã chuyển sang Tiếng Việt"));
  });
  $("quick-lang").addEventListener("change", async (e) => {
    const next = e.target.value === "en" ? "en" : "vi";
    await persistSettings({ language: next });
    showToast(t("lang_switched", next === "en" ? "Switched to English" : "Đã chuyển sang Tiếng Việt"));
  });
  $("quick-dark").addEventListener("change", (e) => persistSettings({ dark_theme: e.target.checked }));
  $("quick-autoplay").addEventListener("change", (e) => persistSettings({ autoplay_next: e.target.checked }));
  $("quick-quality").addEventListener("change", (e) => persistSettings({ default_quality: e.target.value }));
  $("watch-autoplay").addEventListener("change", (e) => persistSettings({ autoplay_next: e.target.checked }));
  $("stat-saved-card").addEventListener("click", () => { state.libTab = "saved"; navigateTab("saved"); });
  $("stat-history-card").addEventListener("click", () => { state.libTab = "history"; navigateTab("saved"); });
  $("stat-subs-card").addEventListener("click", () => { state.libTab = "subs"; navigateTab("saved"); });
  $("btn-profile-see-history").addEventListener("click", () => { state.libTab = "history"; navigateTab("saved"); });
  document.querySelectorAll(".subtab").forEach((b) => b.addEventListener("click", () => renderLibraryTab(b.dataset.lib)));
  $("btn-clear-history").addEventListener("click", async () => { await api("/api/history", { method: "DELETE" }); renderLibraryTab("history"); showToast("Đã xoá lịch sử xem"); });
  document.querySelectorAll(".chip").forEach((c) => {
    c.addEventListener("click", () => {
      document.querySelectorAll(".chip").forEach((x) => x.classList.toggle("active", x === c));
      state.chip = c.dataset.chip || "";
      state.isSearch = false;
      loadFeed("home", state.chip, "");
    });
  });
  $("btn-load-more").addEventListener("click", () => {
    if (!state.continuation) return;
    if (state.isSearch) runSearch(state.searchQuery, state.continuation);
    else loadFeed(state.tab === "explore" ? "explore" : "home", state.chip, state.continuation);
  });
  $("btn-search-back").addEventListener("click", () => {
    $("search-input").value = "";
    $("btn-search-clear").classList.add("hidden");
    navigateTab("home");
  });

  // Search IME-safe
  const searchInput = $("search-input");
  searchInput.addEventListener("compositionstart", () => { state.isComposing = true; });
  searchInput.addEventListener("compositionend", () => {
    state.isComposing = false;
    $("btn-search-clear").classList.toggle("hidden", !searchInput.value);
    clearTimeout(state.suggestTimer);
    state.suggestTimer = setTimeout(() => querySuggestions(searchInput.value), 180);
  });
  searchInput.addEventListener("input", () => {
    $("btn-search-clear").classList.toggle("hidden", !searchInput.value);
    if (state.isComposing) return;
    clearTimeout(state.suggestTimer);
    state.suggestTimer = setTimeout(() => querySuggestions(searchInput.value), 220);
  });
  searchInput.addEventListener("focus", () => querySuggestions(searchInput.value));
  searchInput.addEventListener("blur", () => setTimeout(hideSuggestions, 160));
  searchInput.addEventListener("keydown", (e) => {
    if (state.isComposing) return;
    const dd = $("suggest-dropdown");
    if (dd.classList.contains("hidden") || !state.suggestItems.length) return;
    if (e.key === "ArrowDown") { e.preventDefault(); state.suggestActive = Math.min(state.suggestItems.length - 1, state.suggestActive + 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); state.suggestActive = Math.max(-1, state.suggestActive - 1); }
    else if (e.key === "Enter" && state.suggestActive >= 0) { e.preventDefault(); runSearch(state.suggestItems[state.suggestActive]); return; }
    else if (e.key === "Escape") { hideSuggestions(); return; }
    else return;
    dd.querySelectorAll(".suggest-item").forEach((el, idx) => el.classList.toggle("active", idx === state.suggestActive));
    if (state.suggestActive >= 0) searchInput.value = state.suggestItems[state.suggestActive];
  });
  $("btn-search-clear").addEventListener("click", () => { searchInput.value = ""; $("btn-search-clear").classList.add("hidden"); searchInput.focus(); });
  $("search-form").addEventListener("submit", (e) => { e.preventDefault(); runSearch(searchInput.value); });

  document.addEventListener("click", () => {
    $("ctx-menu").classList.add("hidden");
    $("menu-speed").classList.add("hidden");
    $("menu-quality").classList.add("hidden");
  });

  document.addEventListener("keydown", (e) => {
    const tag = (e.target.tagName || "").toLowerCase();
    const inInput = tag === "input" || tag === "textarea" || tag === "select";
    if (e.key === "Escape") {
      if (!$("modal-download").classList.contains("hidden")) return closeModal("modal-download");
      if (!$("modal-account").classList.contains("hidden")) return closeModal("modal-account");
      if (!$("modal-settings").classList.contains("hidden")) return closeModal("modal-settings");
      if (state.tab === "watch") return $("btn-watch-back").click();
      if (state.isSearch) return $("btn-search-back").click();
      return;
    }
    if (inInput) return;
    if (e.key === "/") { e.preventDefault(); searchInput.focus(); return; }
    if (!state.currentVideo) return;
    switch (e.key.toLowerCase()) {
      case " ": case "k": e.preventDefault(); togglePlay(); break;
      case "j": seekToSec((masterEl().currentTime || 0) - 10); flashSeek("left"); break;
      case "l": seekToSec((masterEl().currentTime || 0) + 10); flashSeek("right"); break;
      case "arrowleft": seekToSec((masterEl().currentTime || 0) - 5); break;
      case "arrowright": seekToSec((masterEl().currentTime || 0) + 5); break;
      case "m": $("btn-mute").click(); break;
      case "f": $("btn-fullscreen").click(); break;
      case "i":
        if (state.miniMode) $("btn-mini-expand").click();
        else if (state.tab === "watch") navigateTab(state.prevTab || "home");
        break;
    }
  });

  window.addEventListener("popstate", () => {
    if (state.tab === "watch") $("btn-watch-back").click();
    else if (state.isSearch) $("btn-search-back").click();
  });

  // --- Bootstrap (with background tray auto-resume!) ---
  async function init() {
    let snap = null;
    try {
      const [settings, account, playback] = await Promise.all([
        api("/api/settings"),
        api("/api/account"),
        api("/api/playback/state"),
      ]);
      state.settings = { ...state.settings, ...settings };
      applyTheme(state.settings.dark_theme);
      applyLanguage(state.settings.language || "vi");
      $("watch-autoplay").checked = !!state.settings.autoplay_next;
      updateAccountUI(account);
      if (account.oauth_client_id) $("oauth-cid").value = account.oauth_client_id;
      snap = playback;
      if (snap && Array.isArray(snap.queue)) {
        state.userQueue = snap.queue;
        renderUserQueue();
      }
    } catch (_) {
      applyTheme(true);
    }
    refreshLibrarySets();
    pollDownloadsOnce().then((ds) => {
      if (ds && ds.active > 0) {
        showDownloadDrawer(false);
        startDownloadsPolling();
      }
    });
    if (snap && snap.video && snap.video.id) {
      await openVideo(snap.video, !!snap.audio_only, snap.position_sec || 0, !!(snap.playing || state.isBgWindow));
    } else {
      navigateTab("home", { skipScroll: true });
    }
  }

  init();
})();
