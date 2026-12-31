(() => {
  "use strict";

  const DICT = {
    vi: {
      search_placeholder: "Tìm kiếm video, nhạc, kênh...",
      multi_select: "Chọn tải",
      downloads: "Tải xuống",
      hide_tray_title: "Thu xuống khay hệ thống (vẫn phát nền)",
      theme_title: "Đổi giao diện Sáng / Tối",
      settings_title: "Cài đặt",
      lang_toggle_title: "Chuyển ngôn ngữ Việt / Anh (VI / EN)",
      nav_home: "Trang chủ",
      nav_explore: "Khám phá",
      nav_saved: "Đã lưu",
      nav_offline: "Đã tải",
      nav_profile: "Cá nhân",
      nav_pair: "Ghép nối ĐT",
      nav_settings: "Cài đặt",
      nav_quit: "Thoát app",
      chip_all: "Tất cả",
      chip_music: "Âm nhạc",
      chip_gaming: "Trò chơi",
      chip_news: "Tin tức",
      chip_sports: "Thể thao",
      chip_podcast: "Podcast",
      chip_ent: "Giải trí",
      chip_tech: "Công nghệ",
      chip_edu: "Học tập",
      chip_food: "Ẩm thực",
      back_home: "← Trang chủ",
      play_all: "Phát tất cả",
      dl_playlist: "Tải cả playlist",
      load_more: "Tải thêm video",
      loading_more: "Đang tải thêm video...",
      loading: "Đang tải video...",
      empty_feed: "Chưa có video nào từ nguồn hiện tại.",
      offline_title: "Đã tải về (Xem offline)",
      open_dl_dir: "Mở thư mục tải",
      lib_title: "Thư viện của bạn",
      lib_saved: "Video đã lưu",
      lib_history: "Lịch sử xem",
      lib_subs: "Kênh đăng ký",
      clear_history: "Xoá lịch sử xem",
      empty_saved: "Bạn chưa lưu video nào.",
      empty_history: "Chưa có lịch sử xem.",
      empty_subs: "Bạn chưa đăng ký kênh nào.",
      guest_name: "Khách (Chưa đăng nhập)",
      profile_desc: "Xem tự do không quảng cáo. Đăng nhập bằng mã 6 số từ điện thoại hoặc cookie để đồng bộ đề xuất riêng của bạn.",
      profile_login: "Đăng nhập / Ghép nối 6 số",
      logout: "Đăng xuất",
      stat_saved: "Video đã lưu",
      stat_history: "Video đã xem",
      stat_subs: "Kênh đăng ký",
      quick_settings: "Cài đặt nhanh",
      dark_theme: "Giao diện Tối",
      autoplay_next: "Tự phát video tiếp theo",
      default_quality: "Chất lượng mặc định",
      lang_label: "Ngôn ngữ",
      recent_history: "Xem gần đây",
      see_all: "Xem tất cả",
      subscribe: "Đăng ký",
      subscribed: "Đã đăng ký",
      save: "Lưu",
      saved: "Đã lưu",
      download: "Tải về",
      queue: "Hàng đợi",
      audio_mode: "Nghe nền",
      mini_mode: "Thu nhỏ",
      tray_mode: "Chạy nền",
      copy: "Sao chép",
      back: "← Quay lại",
      up_next: "Tiếp theo",
      autoplay: "Tự phát",
      ctx_queue: "Thêm vào danh sách đang phát",
      ctx_play_next: "Phát tiếp theo",
      ctx_dl: "Tải về (Video / Audio)",
      ctx_batch: "Thêm vào hàng tải nhiều",
      ctx_audio: "Nghe nền (Audio)",
      ctx_save: "Lưu video",
      ctx_unsave: "Bỏ lưu video",
      ctx_copy: "Sao chép link",
      acc_modal_title: "Tài khoản & Ghép nối nhanh",
      acc_guest_status: "Đang ở chế độ Khách (Chưa đăng nhập)",
      acc_signed_prefix: "Đã đăng nhập",
      acc_tab_pair: "Ghép nối 6 số (Wi-Fi)",
      acc_tab_cookie: "Dán / Thả cookies.txt",
      acc_tab_oauth: "OAuth TV Code",
      pair_create: "Tạo mã 6 số",
      pair_stop: "Đóng phiên ghép nối",
      pair_send: "Gửi sang điện thoại",
      settings_modal_title: "Cài đặt EbutYou PC",
      close_to_tray_desc: "Giữ chạy nền dưới khay hệ thống (thu nhỏ / đóng cửa sổ vẫn phát nhạc)",
      group_pl_desc: "Tự gôm & tạo thư mục theo tên playlist khi tải",
      dl_dir_label: "Thư mục lưu file tải xuống (để trống = Downloads\\EbutYou)",
      pick_btn: "Chọn...",
      open_btn: "Mở",
      mirror_label: "Custom Mirror URL (Invidious / Piped — để trống dùng pool tự động)",
      clear_search_hist: "Xoá lịch sử tìm kiếm",
      quit_full: "Thoát hoàn toàn",
      save_settings: "Lưu cài đặt",
      settings_saved: "Đã lưu cài đặt",
      account_pill_guest: "Cá nhân",
      dl_modal_title: "Tải về (Video / Audio)",
      dl_drawer_clear: "Xoá xong",
      close: "Đóng",
      select_all: "Chọn tất cả",
      unselect: "Bỏ chọn",
      cfg_download: "Cấu hình & Tải về",
      lang_switched: "Đã chuyển sang Tiếng Việt",
    },
    en: {
      search_placeholder: "Search videos, music, channels...",
      multi_select: "Batch Select",
      downloads: "Downloads",
      hide_tray_title: "Minimize to system tray (keep playing)",
      theme_title: "Switch Light / Dark theme",
      settings_title: "Settings",
      lang_toggle_title: "Switch language Vietnamese / English (VI / EN)",
      nav_home: "Home",
      nav_explore: "Explore",
      nav_saved: "Saved",
      nav_offline: "Downloads",
      nav_profile: "Profile",
      nav_pair: "Pair Phone",
      nav_settings: "Settings",
      nav_quit: "Quit App",
      chip_all: "All",
      chip_music: "Music",
      chip_gaming: "Gaming",
      chip_news: "News",
      chip_sports: "Sports",
      chip_podcast: "Podcasts",
      chip_ent: "Entertainment",
      chip_tech: "Tech",
      chip_edu: "Education",
      chip_food: "Food",
      back_home: "← Home",
      play_all: "Play All",
      dl_playlist: "Download Playlist",
      load_more: "Load more videos",
      loading_more: "Loading more videos...",
      loading: "Loading videos...",
      empty_feed: "No videos available from current sources.",
      offline_title: "Downloaded (Offline Library)",
      open_dl_dir: "Open Folder",
      lib_title: "Your Library",
      lib_saved: "Saved Videos",
      lib_history: "Watch History",
      lib_subs: "Subscriptions",
      clear_history: "Clear Watch History",
      empty_saved: "You haven't saved any videos yet.",
      empty_history: "No watch history yet.",
      empty_subs: "You haven't subscribed to any channels yet.",
      guest_name: "Guest (Not signed in)",
      profile_desc: "Ad-free viewing. Sign in via 6-digit phone pairing or cookies to sync your personal feed.",
      profile_login: "Sign In / 6-Digit Pairing",
      logout: "Sign Out",
      stat_saved: "Saved Videos",
      stat_history: "Videos Watched",
      stat_subs: "Subscriptions",
      quick_settings: "Quick Settings",
      dark_theme: "Dark Theme",
      autoplay_next: "Autoplay next video",
      default_quality: "Default quality",
      lang_label: "Language",
      recent_history: "Recently Watched",
      see_all: "See All",
      subscribe: "Subscribe",
      subscribed: "Subscribed",
      save: "Save",
      saved: "Saved",
      download: "Download",
      queue: "Queue",
      audio_mode: "Audio Only",
      mini_mode: "Mini",
      tray_mode: "Tray",
      copy: "Copy",
      back: "← Back",
      up_next: "Up Next",
      autoplay: "Autoplay",
      ctx_queue: "Add to playing queue",
      ctx_play_next: "Play next",
      ctx_dl: "Download (Video / Audio)",
      ctx_batch: "Add to batch download",
      ctx_audio: "Listen in background (Audio)",
      ctx_save: "Save video",
      ctx_unsave: "Remove saved video",
      ctx_copy: "Copy link",
      acc_modal_title: "Account & Quick Pairing",
      acc_guest_status: "Guest Mode (Not signed in)",
      acc_signed_prefix: "Signed in",
      acc_tab_pair: "6-Digit Pairing (Wi-Fi)",
      acc_tab_cookie: "Paste / Drop cookies.txt",
      acc_tab_oauth: "OAuth TV Code",
      pair_create: "Generate 6-Digit PIN",
      pair_stop: "Stop Pairing Session",
      pair_send: "Send to Phone",
      settings_modal_title: "EbutYou PC Settings",
      close_to_tray_desc: "Keep running in system tray (closing window keeps audio playing)",
      group_pl_desc: "Auto-group downloads into playlist folders",
      dl_dir_label: "Download folder (blank = Downloads\\EbutYou)",
      pick_btn: "Browse...",
      open_btn: "Open",
      mirror_label: "Custom Mirror URL (Invidious / Piped — blank = auto pool)",
      clear_search_hist: "Clear Search History",
      quit_full: "Quit Completely",
      save_settings: "Save Settings",
      settings_saved: "Settings saved",
      account_pill_guest: "Profile",
      dl_modal_title: "Download (Video / Audio)",
      dl_drawer_clear: "Clear done",
      close: "Close",
      select_all: "Select all",
      unselect: "Clear",
      cfg_download: "Configure & Download",
      lang_switched: "Switched to English",
    },
  };

  window.EBUT_I18N = DICT;
  window.ebutLang = "vi";

  window.ebutT = function (key, fallback) {
    const lang = window.ebutLang === "en" ? "en" : "vi";
    const table = DICT[lang] || DICT.vi;
    if (Object.prototype.hasOwnProperty.call(table, key)) return table[key];
    return fallback !== undefined ? fallback : key;
  };

  window.applyI18n = function (lang) {
    const code = lang === "en" ? "en" : "vi";
    window.ebutLang = code;
    document.documentElement.lang = code;
    const table = DICT[code] || DICT.vi;

    document.querySelectorAll("[data-i18n]").forEach((el) => {
      const k = el.getAttribute("data-i18n");
      if (k && Object.prototype.hasOwnProperty.call(table, k)) {
        el.textContent = table[k];
      }
    });
    document.querySelectorAll("[data-i18n-placeholder]").forEach((el) => {
      const k = el.getAttribute("data-i18n-placeholder");
      if (k && Object.prototype.hasOwnProperty.call(table, k)) {
        el.setAttribute("placeholder", table[k]);
      }
    });
    document.querySelectorAll("[data-i18n-title]").forEach((el) => {
      const k = el.getAttribute("data-i18n-title");
      if (k && Object.prototype.hasOwnProperty.call(table, k)) {
        el.setAttribute("title", table[k]);
      }
    });

    const btn = document.getElementById("btn-lang");
    if (btn) {
      btn.textContent = code === "en" ? "EN" : "VI";
      btn.classList.toggle("active", code === "en");
    }
    const qSel = document.getElementById("quick-lang");
    if (qSel) qSel.value = code;
    const sSel = document.getElementById("set-lang");
    if (sSel) sSel.value = code;
  };
})();
