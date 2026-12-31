package com.caygao.ebutyou.ui;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.ClipboardManager;
import android.text.Editable;
import android.text.InputType;
import android.text.TextUtils;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.AdapterView;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ProgressBar;
import android.widget.TextView;
import android.widget.Toast;

import com.caygao.ebutyou.EbutYouApp;
import com.caygao.ebutyou.api.VideoModels;
import com.caygao.ebutyou.data.EbutDbHelper;
import com.caygao.ebutyou.player.PlaybackEngine;

import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Main YouTube-style feed screen with Top Bar, Inline Search, Category Chips,
 * responsive Phone (1-col) / Tablet (2-3 col) Grid, Mini-Player, and Bottom Nav.
 */
public final class MainActivity extends Activity implements PlaybackEngine.Listener {
    private static final int TAB_HOME = 0;
    private static final int TAB_EXPLORE = 1;
    private static final int TAB_SAVED = 2;
    private static final int TAB_PROFILE = 3;

    private static String[] getChipLabels() {
        return new String[]{
                I18n.tr("Tất cả", "All"),
                I18n.tr("Âm nhạc", "Music"),
                "Lofi",
                "Podcast",
                I18n.tr("Trò chơi", "Gaming"),
                I18n.tr("Tin tức", "News"),
                I18n.tr("Công nghệ", "Tech"),
                I18n.tr("Hoạt hình", "Animation")
        };
    }
    private static final String[] CHIP_QUERIES = new String[]{
            "", "nhạc việt mới nhất", "lofi chill", "podcast việt nam", "gaming việt nam", "tin tức mới", "review công nghệ", "hoạt hình vui"
    };

    private EbutTheme theme;
    private LinearLayout root;
    private LinearLayout topBar;
    private LinearLayout normalHeader;
    private LinearLayout searchHeader;
    private EditText searchInput;
    private ListView searchSuggestList;
    private ArrayAdapter<String> suggestAdapter;
    private final Handler uiHandler = new Handler(Looper.getMainLooper());
    private final AtomicInteger suggestSeq = new AtomicInteger(0);
    private Runnable pendingSuggestRunnable;
    private EbutIcons.IconView accountBtn;
    private HorizontalScrollView chipScroll;
    private LinearLayout chipRow;
    private ListView feedList;
    private VideoListAdapter adapter;
    private LinearLayout statusBox;
    private ProgressBar loadingSpinner;
    private TextView statusText;
    private Button retryBtn;
    private Button loadMoreBtn;
    private LinearLayout miniPlayer;
    private ImageView miniThumb;
    private TextView miniTitle;
    private TextView miniChannel;
    private EbutIcons.IconView miniPlayBtn;
    private LinearLayout bottomNav;
    private EbutIcons.IconView[] navIcons = new EbutIcons.IconView[4];
    private TextView[] navLabels = new TextView[4];
    private LinearLayout profileHeaderBox;
    private TextView profileTitleTv;
    private TextView profileSubTv;
    private TextView profileStatsTv;
    private TextView profileAvatarTv;
    private ImageView profileAvatarImg;
    private TextView langToggleBtn;

    private int activeTab = TAB_HOME;
    private int activeChip = 0;
    private String currentSearchQuery = "";
    private String currentContinuation = "";
    private volatile boolean isLoadingFeed = false;
    private int consecutiveEmptyAppends = 0;
    private boolean savedSubOffline = false;
    private String offlinePlaylistFilter = "";
    private List<EbutDbHelper.DownloadedItem> currentOfflineItems = new java.util.ArrayList<EbutDbHelper.DownloadedItem>();
    private VideoModels.PlaylistPage activePlaylistPage = null;
    private LinearLayout savedSubBar;
    private LinearLayout playlistBanner;
    private TextView playlistBannerTitle;
    private boolean darkModeSnapshot = true;
    private boolean langSnapshot = false;
    private long lastBackPressMs = 0L;
    private final AtomicInteger feedReqSeq = new AtomicInteger(0);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        darkModeSnapshot = EbutYouApp.get().getPrefs().isDarkTheme();
        langSnapshot = EbutYouApp.get().getPrefs().isEnglish();
        theme = EbutTheme.of(darkModeSnapshot);
        CompatUi.applySystemBars(this, theme.bg, !theme.dark);
        if (Build.VERSION.SDK_INT >= 33) {
            try {
                requestPermissions(new String[]{"android.permission.POST_NOTIFICATIONS"}, 100);
            } catch (Throwable ignored) {
            }
        }
        buildUi();
        loadCurrentTab(false);
    }

    @Override
    protected void onResume() {
        super.onResume();
        boolean curDark = EbutYouApp.get().getPrefs().isDarkTheme();
        boolean curEn = EbutYouApp.get().getPrefs().isEnglish();
        if (curDark != darkModeSnapshot || curEn != langSnapshot) {
            darkModeSnapshot = curDark;
            langSnapshot = curEn;
            theme = EbutTheme.of(curDark);
            CompatUi.applySystemBars(this, theme.bg, !theme.dark);
            List<VideoModels.VideoItem> prev = adapter != null
                    ? new java.util.ArrayList<VideoModels.VideoItem>(adapter.getItems())
                    : null;
            buildUi();
            if (prev != null && !prev.isEmpty()) {
                adapter.setItems(prev);
                loadMoreBtn.setVisibility(currentContinuation.length() > 0 ? View.VISIBLE : View.GONE);
            } else {
                loadCurrentTab(false);
            }
        }
        boolean signedIn = EbutYouApp.get().getPrefs().isSignedIn();
        CompatUi.applySystemBars(this, theme.bg, !theme.dark);
        accountBtn.setStatusDot(signedIn, Color.parseColor("#2ECC71"));
        if (navIcons[3] != null) navIcons[3].setStatusDot(signedIn, Color.parseColor("#2ECC71"));
        updateProfileHeader();
        refreshAccountProfileIfNeeded();
        EbutYouApp.get().getPlaybackEngine().addListener(this);
        updateMiniPlayer();
        if (activeTab == TAB_SAVED || activeTab == TAB_PROFILE) {
            loadCurrentTab(false);
        }
    }

    @Override
    protected void onPause() {
        EbutYouApp.get().getPlaybackEngine().removeListener(this);
        super.onPause();
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        updateGridColumns();
    }

    @Override
    public void onBackPressed() {
        if (searchHeader != null && (searchHeader.getVisibility() == View.VISIBLE || currentSearchQuery.length() > 0)) {
            closeSearchMode();
            return;
        }
        if (activeTab != TAB_HOME) {
            switchTab(TAB_HOME);
            return;
        }
        if (activeChip != 0) {
            activeChip = 0;
            rebuildChips();
            loadCurrentTab(false);
            return;
        }
        long now = System.currentTimeMillis();
        if (now - lastBackPressMs < 2000L) {
            super.onBackPressed();
        } else {
            lastBackPressMs = now;
            Toast.makeText(this, "Bấm Back lần nữa để thoát", Toast.LENGTH_SHORT).show();
        }
    }

    private void buildUi() {
        root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(theme.bg);

        // --- Top Bar ---
        topBar = new LinearLayout(this);
        topBar.setOrientation(LinearLayout.VERTICAL);
        topBar.setBackgroundColor(theme.bg);

        normalHeader = new LinearLayout(this);
        normalHeader.setOrientation(LinearLayout.HORIZONTAL);
        normalHeader.setGravity(Gravity.CENTER_VERTICAL);
        int hPad = CompatUi.dp(this, 12);
        normalHeader.setPadding(hPad, 0, hPad / 2, 0);

        EbutIcons.IconView logoBadge = new EbutIcons.IconView(this, EbutIcons.LOGO_BADGE, theme.accentRed);
        normalHeader.addView(logoBadge, new LinearLayout.LayoutParams(CompatUi.dp(this, 30), CompatUi.dp(this, 24)));

        TextView brand = new TextView(this);
        brand.setText("EbutYou");
        brand.setTextColor(theme.textPrimary);
        brand.setTextSize(19f);
        brand.setTypeface(Typeface.DEFAULT_BOLD);
        brand.setPadding(CompatUi.dp(this, 7), 0, 0, 0);
        normalHeader.addView(brand, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        EbutIcons.IconView searchBtn = makeTopIcon(EbutIcons.SEARCH);
        searchBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { openSearchMode(); }
        });
        normalHeader.addView(searchBtn);

        langToggleBtn = new TextView(this);
        langToggleBtn.setText(I18n.isEnglish() ? "EN" : "VI");
        langToggleBtn.setTextColor(I18n.isEnglish() ? theme.chipActiveText : theme.textPrimary);
        langToggleBtn.setTextSize(11.5f);
        langToggleBtn.setTypeface(Typeface.DEFAULT_BOLD);
        langToggleBtn.setGravity(Gravity.CENTER);
        CompatUi.setRoundedBg(langToggleBtn, I18n.isEnglish() ? theme.chipActiveBg : theme.chipBg, 10f, 0, 0);
        LinearLayout.LayoutParams ltLp = new LinearLayout.LayoutParams(CompatUi.dp(this, 36), CompatUi.dp(this, 28));
        ltLp.setMargins(CompatUi.dp(this, 2), 0, CompatUi.dp(this, 2), 0);
        langToggleBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { toggleLanguageQuick(); }
        });
        normalHeader.addView(langToggleBtn, ltLp);

        accountBtn = makeTopIcon(EbutIcons.ACCOUNT);
        accountBtn.setStatusDot(EbutYouApp.get().getPrefs().isSignedIn(), Color.parseColor("#2ECC71"));
        accountBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                AccountDialog.show(MainActivity.this, theme, new Runnable() {
                    @Override public void run() {
                        boolean si = EbutYouApp.get().getPrefs().isSignedIn();
                        accountBtn.setStatusDot(si, Color.parseColor("#2ECC71"));
                        if (navIcons[3] != null) navIcons[3].setStatusDot(si, Color.parseColor("#2ECC71"));
                        updateProfileHeader();
                    }
                });
            }
        });
        normalHeader.addView(accountBtn);

        EbutIcons.IconView settingsBtn = makeTopIcon(EbutIcons.SETTINGS);
        settingsBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(MainActivity.this, SettingsActivity.class));
            }
        });
        normalHeader.addView(settingsBtn);

        topBar.addView(normalHeader, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 50)));

        // --- Inline Search Header ---
        searchHeader = new LinearLayout(this);
        searchHeader.setOrientation(LinearLayout.HORIZONTAL);
        searchHeader.setGravity(Gravity.CENTER_VERTICAL);
        searchHeader.setPadding(CompatUi.dp(this, 6), CompatUi.dp(this, 4), CompatUi.dp(this, 8), CompatUi.dp(this, 4));
        searchHeader.setVisibility(View.GONE);

        EbutIcons.IconView backSearch = makeTopIcon(EbutIcons.BACK);
        backSearch.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { closeSearchMode(); }
        });
        searchHeader.addView(backSearch);

        searchInput = new EditText(this);
        searchInput.setHint(I18n.tr("Tìm trên EbutYou...", "Search on EbutYou..."));
        searchInput.setTextColor(theme.textPrimary);
        searchInput.setHintTextColor(theme.textSecondary);
        searchInput.setTextSize(15f);
        // Set inputType compatible with Vietnamese Telex/VNI composing spans BEFORE setSingleLine
        searchInput.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
        searchInput.setSingleLine(true);
        searchInput.setImeOptions(EditorInfo.IME_ACTION_SEARCH | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        searchInput.setGravity(Gravity.CENTER_VERTICAL);
        CompatUi.setRoundedBg(searchInput, theme.chipBg, 20f, 0, 0);
        searchInput.setPadding(CompatUi.dp(this, 14), CompatUi.dp(this, 4), CompatUi.dp(this, 14), CompatUi.dp(this, 4));
        searchInput.setOnEditorActionListener(new TextView.OnEditorActionListener() {
            @Override public boolean onEditorAction(TextView v, int actionId, KeyEvent event) {
                if (actionId == EditorInfo.IME_ACTION_SEARCH
                        || (event != null && event.getKeyCode() == KeyEvent.KEYCODE_ENTER && event.getAction() == KeyEvent.ACTION_DOWN)) {
                    submitSearch(searchInput.getText().toString());
                    return true;
                }
                return false;
            }
        });
        searchInput.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                // Never mutate Editable here so Vietnamese Telex/VNI composing spans stay intact!
                if (searchHeader != null && searchHeader.getVisibility() == View.VISIBLE) {
                    scheduleSuggestions(s == null ? "" : s.toString());
                }
            }
        });
        searchHeader.addView(searchInput, new LinearLayout.LayoutParams(0, CompatUi.dp(this, 42), 1f));

        EbutIcons.IconView clearSearch = makeTopIcon(EbutIcons.CLOSE);
        clearSearch.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                searchInput.setText("");
                searchInput.requestFocus();
                showRecentSearches();
            }
        });
        searchHeader.addView(clearSearch);

        EbutIcons.IconView goSearch = makeTopIcon(EbutIcons.SEARCH);
        goSearch.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { submitSearch(searchInput.getText().toString()); }
        });
        searchHeader.addView(goSearch);
        topBar.addView(searchHeader, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 54)));

        // --- Category Chips ---
        chipScroll = new HorizontalScrollView(this);
        chipScroll.setHorizontalScrollBarEnabled(false);
        chipRow = new LinearLayout(this);
        chipRow.setOrientation(LinearLayout.HORIZONTAL);
        chipRow.setGravity(Gravity.CENTER_VERTICAL);
        chipRow.setPadding(CompatUi.dp(this, 10), CompatUi.dp(this, 4), CompatUi.dp(this, 10), CompatUi.dp(this, 8));
        rebuildChips();
        chipScroll.addView(chipRow);
        chipScroll.setVisibility(activeTab == TAB_HOME ? View.VISIBLE : View.GONE);
        topBar.addView(chipScroll);

        View topDiv = new View(this);
        topDiv.setBackgroundColor(theme.divider);
        topBar.addView(topDiv, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1));
        root.addView(topBar);

        // --- Status Banner / Loading ---
        statusBox = new LinearLayout(this);
        statusBox.setOrientation(LinearLayout.HORIZONTAL);
        statusBox.setGravity(Gravity.CENTER);
        statusBox.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 10), CompatUi.dp(this, 12), CompatUi.dp(this, 10));
        loadingSpinner = new ProgressBar(this);
        statusBox.addView(loadingSpinner, new LinearLayout.LayoutParams(CompatUi.dp(this, 22), CompatUi.dp(this, 22)));
        statusText = new TextView(this);
        statusText.setTextColor(theme.textSecondary);
        statusText.setTextSize(13f);
        statusText.setPadding(CompatUi.dp(this, 10), 0, CompatUi.dp(this, 10), 0);
        statusBox.addView(statusText);
        retryBtn = new Button(this);
        retryBtn.setText(I18n.tr("Thử lại", "Retry"));
        retryBtn.setTextColor(Color.WHITE);
        retryBtn.setTextSize(12f);
        retryBtn.setAllCaps(false);
        CompatUi.setRoundedBg(retryBtn, theme.accentRed, 14f, 0, 0);
        retryBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { loadCurrentTab(false); }
        });
        statusBox.addView(retryBtn);
        statusBox.setVisibility(View.GONE);
        root.addView(statusBox);

        // --- Saved / Offline Subtab Bar (shown on TAB_SAVED) ---
        savedSubBar = new LinearLayout(this);
        savedSubBar.setOrientation(LinearLayout.HORIZONTAL);
        savedSubBar.setPadding(CompatUi.dp(this, 10), CompatUi.dp(this, 6), CompatUi.dp(this, 10), CompatUi.dp(this, 6));
        savedSubBar.setVisibility(View.GONE);
        root.addView(savedSubBar);

        // --- Playlist Action Banner (shown when viewing a playlist) ---
        playlistBanner = new LinearLayout(this);
        playlistBanner.setOrientation(LinearLayout.HORIZONTAL);
        playlistBanner.setGravity(Gravity.CENTER_VERTICAL);
        playlistBanner.setBackgroundColor(theme.surface);
        playlistBanner.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 8), CompatUi.dp(this, 12), CompatUi.dp(this, 8));
        playlistBanner.setVisibility(View.GONE);
        playlistBannerTitle = new TextView(this);
        playlistBannerTitle.setTextColor(theme.textPrimary);
        playlistBannerTitle.setTextSize(13.5f);
        playlistBannerTitle.setTypeface(Typeface.DEFAULT_BOLD);
        playlistBannerTitle.setSingleLine(true);
        playlistBannerTitle.setEllipsize(android.text.TextUtils.TruncateAt.END);
        playlistBanner.addView(playlistBannerTitle, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        Button dlAllBtn = new Button(this);
        dlAllBtn.setText("Tải cả playlist");
        dlAllBtn.setAllCaps(false);
        dlAllBtn.setTextSize(12f);
        dlAllBtn.setTextColor(Color.WHITE);
        CompatUi.setRoundedBg(dlAllBtn, theme.accentRed, 14f, 0, 0);
        dlAllBtn.setPadding(CompatUi.dp(this, 10), CompatUi.dp(this, 4), CompatUi.dp(this, 10), CompatUi.dp(this, 4));
        dlAllBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (activePlaylistPage != null && !activePlaylistPage.items.isEmpty()) {
                    com.caygao.ebutyou.download.MediaDownloadManager.showPlaylistDownloadDialog(
                            MainActivity.this, activePlaylistPage.title, activePlaylistPage.items);
                }
            }
        });
        playlistBanner.addView(dlAllBtn, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, CompatUi.dp(this, 34)));
        root.addView(playlistBanner);

        // --- Profile Header (shown only on "Cá nhân" tab) ---
        profileHeaderBox = buildProfileHeader();
        profileHeaderBox.setVisibility(activeTab == TAB_PROFILE ? View.VISIBLE : View.GONE);
        root.addView(profileHeaderBox);

        // --- Search Suggestions & Recent History Dropdown ---
        searchSuggestList = new ListView(this);
        searchSuggestList.setBackgroundColor(theme.bg);
        searchSuggestList.setCacheColorHint(theme.bg);
        searchSuggestList.setDividerHeight(1);
        searchSuggestList.setVisibility(View.GONE);
        suggestAdapter = new ArrayAdapter<String>(this, android.R.layout.simple_list_item_1) {
            @Override
            public View getView(int position, View convertView, ViewGroup parent) {
                TextView tv = (TextView) super.getView(position, convertView, parent);
                tv.setTextColor(theme.textPrimary);
                tv.setTextSize(14.5f);
                tv.setPadding(CompatUi.dp(MainActivity.this, 18), CompatUi.dp(MainActivity.this, 12),
                        CompatUi.dp(MainActivity.this, 18), CompatUi.dp(MainActivity.this, 12));
                tv.setBackgroundColor(theme.bg);
                return tv;
            }
        };
        searchSuggestList.setAdapter(suggestAdapter);
        searchSuggestList.setOnItemClickListener(new AdapterView.OnItemClickListener() {
            @Override public void onItemClick(AdapterView<?> parent, View view, int pos, long id) {
                String chosen = suggestAdapter.getItem(pos);
                if (chosen != null && chosen.length() > 0) {
                    searchInput.setText(chosen);
                    searchInput.setSelection(chosen.length());
                    submitSearch(chosen);
                }
            }
        });
        root.addView(searchSuggestList, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- Feed ListView ---
        feedList = new ListView(this);
        feedList.setDivider(null);
        feedList.setDividerHeight(0);
        feedList.setBackgroundColor(theme.bg);
        feedList.setCacheColorHint(theme.bg);
        feedList.setFastScrollEnabled(false);

        loadMoreBtn = new Button(this);
        loadMoreBtn.setText(I18n.tr("Tải thêm video", "Load more videos"));
        loadMoreBtn.setTextColor(theme.textPrimary);
        loadMoreBtn.setTextSize(13f);
        loadMoreBtn.setAllCaps(false);
        CompatUi.setRoundedBg(loadMoreBtn, theme.chipBg, 18f, 0, 0);
        LinearLayout footerWrap = new LinearLayout(this);
        footerWrap.setPadding(CompatUi.dp(this, 16), CompatUi.dp(this, 8), CompatUi.dp(this, 16), CompatUi.dp(this, 16));
        footerWrap.addView(loadMoreBtn, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 40)));
        loadMoreBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { loadCurrentTab(true); }
        });
        loadMoreBtn.setVisibility(View.GONE);
        feedList.addFooterView(footerWrap, null, false);

        adapter = new VideoListAdapter(this, EbutYouApp.get().getImageLoader(), theme, new VideoListAdapter.OnVideoActionListener() {
            @Override public void onVideoClick(VideoModels.VideoItem video) {
                openWatch(video);
            }
            @Override public void onVideoMenuClick(VideoModels.VideoItem video) {
                showVideoMenu(video);
            }
        });
        updateGridColumns();
        feedList.setAdapter(adapter);
        feedList.setOnScrollListener(new android.widget.AbsListView.OnScrollListener() {
            @Override public void onScrollStateChanged(android.widget.AbsListView view, int scrollState) {}
            @Override public void onScroll(android.widget.AbsListView view, int firstVisibleItem, int visibleItemCount, int totalItemCount) {
                if ((activeTab == TAB_HOME || activeTab == TAB_EXPLORE || currentSearchQuery.length() > 0)
                        && !isLoadingFeed
                        && currentContinuation.length() > 0
                        && activePlaylistPage == null
                        && totalItemCount > 0
                        && (firstVisibleItem + visibleItemCount >= totalItemCount - 2)) {
                    loadCurrentTab(true);
                }
            }
        });
        root.addView(feedList, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // --- Mini-Player ---
        miniPlayer = new LinearLayout(this);
        miniPlayer.setOrientation(LinearLayout.HORIZONTAL);
        miniPlayer.setGravity(Gravity.CENTER_VERTICAL);
        miniPlayer.setBackgroundColor(theme.surface);
        miniPlayer.setVisibility(View.GONE);
        miniPlayer.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(MainActivity.this, WatchActivity.class));
            }
        });
        miniThumb = new ImageView(this);
        miniThumb.setScaleType(ImageView.ScaleType.CENTER_CROP);
        miniThumb.setBackgroundColor(theme.thumbPlaceholder);
        miniPlayer.addView(miniThumb, new LinearLayout.LayoutParams(CompatUi.dp(this, 96), CompatUi.dp(this, 54)));

        LinearLayout mText = new LinearLayout(this);
        mText.setOrientation(LinearLayout.VERTICAL);
        mText.setPadding(CompatUi.dp(this, 10), 0, CompatUi.dp(this, 6), 0);
        miniTitle = new TextView(this);
        miniTitle.setTextColor(theme.textPrimary);
        miniTitle.setTextSize(13f);
        miniTitle.setTypeface(Typeface.DEFAULT_BOLD);
        miniTitle.setSingleLine(true);
        miniTitle.setEllipsize(TextUtils.TruncateAt.END);
        mText.addView(miniTitle);
        miniChannel = new TextView(this);
        miniChannel.setTextColor(theme.textSecondary);
        miniChannel.setTextSize(11.5f);
        miniChannel.setSingleLine(true);
        miniChannel.setEllipsize(TextUtils.TruncateAt.END);
        mText.addView(miniChannel);
        miniPlayer.addView(mText, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        miniPlayBtn = new EbutIcons.IconView(this, EbutIcons.PLAY, theme.textPrimary);
        miniPlayBtn.setPadding(CompatUi.dp(this, 8), CompatUi.dp(this, 8), CompatUi.dp(this, 8), CompatUi.dp(this, 8));
        miniPlayBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { EbutYouApp.get().getPlaybackEngine().togglePlayPause(); }
        });
        miniPlayer.addView(miniPlayBtn, new LinearLayout.LayoutParams(CompatUi.dp(this, 40), CompatUi.dp(this, 40)));

        EbutIcons.IconView miniClose = new EbutIcons.IconView(this, EbutIcons.CLOSE, theme.textSecondary);
        miniClose.setPadding(CompatUi.dp(this, 8), CompatUi.dp(this, 8), CompatUi.dp(this, 8), CompatUi.dp(this, 8));
        miniClose.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { EbutYouApp.get().getPlaybackEngine().stopAll(); }
        });
        miniPlayer.addView(miniClose, new LinearLayout.LayoutParams(CompatUi.dp(this, 40), CompatUi.dp(this, 40)));
        root.addView(miniPlayer);

        // --- Bottom Navigation ---
        View botDiv = new View(this);
        botDiv.setBackgroundColor(theme.divider);
        root.addView(botDiv, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1));

        bottomNav = new LinearLayout(this);
        bottomNav.setOrientation(LinearLayout.VERTICAL);
        bottomNav.setBackgroundColor(theme.bg);
        LinearLayout navRow = new LinearLayout(this);
        navRow.setOrientation(LinearLayout.HORIZONTAL);
        navRow.setGravity(Gravity.CENTER);
        String[] navTitles = new String[]{
                I18n.tr("Trang chủ", "Home"),
                I18n.tr("Khám phá", "Explore"),
                I18n.tr("Đã lưu", "Saved"),
                I18n.tr("Cá nhân", "Profile")
        };
        int[] navIconTypes = new int[]{EbutIcons.HOME, EbutIcons.EXPLORE, EbutIcons.SAVED, EbutIcons.ACCOUNT};
        for (int i = 0; i < 4; i++) {
            final int tabIdx = i;
            LinearLayout item = new LinearLayout(this);
            item.setOrientation(LinearLayout.VERTICAL);
            item.setGravity(Gravity.CENTER);
            item.setPadding(0, CompatUi.dp(this, 6), 0, CompatUi.dp(this, 6));
            EbutIcons.IconView ic = new EbutIcons.IconView(this, navIconTypes[i], i == activeTab ? theme.textPrimary : theme.textSecondary);
            if (i == TAB_PROFILE) {
                ic.setStatusDot(EbutYouApp.get().getPrefs().isSignedIn(), Color.parseColor("#2ECC71"));
            }
            navIcons[i] = ic;
            item.addView(ic, new LinearLayout.LayoutParams(CompatUi.dp(this, 24), CompatUi.dp(this, 24)));
            TextView lbl = new TextView(this);
            lbl.setText(navTitles[i]);
            lbl.setTextSize(10.5f);
            lbl.setGravity(Gravity.CENTER);
            lbl.setSingleLine(true);
            lbl.setTextColor(i == activeTab ? theme.textPrimary : theme.textSecondary);
            lbl.setTypeface(i == activeTab ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
            navLabels[i] = lbl;
            item.addView(lbl, new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));
            item.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) { switchTab(tabIdx); }
            });
            navRow.addView(item, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        }
        bottomNav.addView(navRow);
        root.addView(bottomNav);

        setContentView(root);
        CompatUi.applyRootInsets(root, topBar, bottomNav);
        CompatUi.applySystemBars(this, theme.bg, !theme.dark);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus && theme != null) {
            CompatUi.applySystemBars(this, theme.bg, !theme.dark);
        }
    }

    private void rebuildChips() {
        chipRow.removeAllViews();
        String[] labels = getChipLabels();
        for (int i = 0; i < labels.length; i++) {
            final int idx = i;
            TextView chip = new TextView(this);
            chip.setText(labels[i]);
            chip.setTextSize(13f);
            chip.setTypeface(idx == activeChip ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
            boolean sel = (idx == activeChip);
            chip.setTextColor(sel ? theme.chipActiveText : theme.textPrimary);
            CompatUi.setRoundedBg(chip, sel ? theme.chipActiveBg : theme.chipBg, 8f, 0, 0);
            chip.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 6), CompatUi.dp(this, 12), CompatUi.dp(this, 6));
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            lp.setMargins(0, 0, CompatUi.dp(this, 8), 0);
            chip.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    activeChip = idx;
                    currentSearchQuery = "";
                    rebuildChips();
                    loadCurrentTab(false);
                }
            });
            chipRow.addView(chip, lp);
        }
    }

    private void updateGridColumns() {
        int widthDp = CompatUi.getScreenWidthDp(this);
        int widthPx = CompatUi.getScreenWidthPx(this);
        int cols = widthDp >= 900 ? 3 : (widthDp >= 600 ? 2 : 1);
        if (adapter != null) adapter.setLayoutParams(cols, widthPx);
    }

    private void openSearchMode() {
        normalHeader.setVisibility(View.GONE);
        chipScroll.setVisibility(View.GONE);
        if (profileHeaderBox != null) profileHeaderBox.setVisibility(View.GONE);
        searchHeader.setVisibility(View.VISIBLE);
        searchInput.requestFocus();
        if (searchInput.getText() == null || searchInput.getText().length() == 0) {
            showRecentSearches();
        } else {
            scheduleSuggestions(searchInput.getText().toString());
        }
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm != null) imm.showSoftInput(searchInput, InputMethodManager.SHOW_IMPLICIT);
    }

    private void closeSearchMode() {
        boolean hadQuery = currentSearchQuery.length() > 0;
        hideSuggestions();
        searchHeader.setVisibility(View.GONE);
        normalHeader.setVisibility(View.VISIBLE);
        if (searchInput != null) searchInput.setText("");
        chipScroll.setVisibility(activeTab == TAB_HOME ? View.VISIBLE : View.GONE);
        if (profileHeaderBox != null) {
            profileHeaderBox.setVisibility(activeTab == TAB_PROFILE ? View.VISIBLE : View.GONE);
        }
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm != null && searchInput != null) imm.hideSoftInputFromWindow(searchInput.getWindowToken(), 0);
        if (hadQuery) {
            currentSearchQuery = "";
            loadCurrentTab(false);
        }
    }

    private void showRecentSearches() {
        List<String> recent = EbutYouApp.get().getDb().getRecentSearches(12);
        suggestAdapter.clear();
        for (int i = 0; i < recent.size(); i++) {
            suggestAdapter.add(recent.get(i));
        }
        suggestAdapter.notifyDataSetChanged();
        if (recent.isEmpty()) {
            hideSuggestions();
        } else {
            searchSuggestList.setVisibility(View.VISIBLE);
            feedList.setVisibility(View.GONE);
            statusBox.setVisibility(View.GONE);
        }
    }

    private void hideSuggestions() {
        if (pendingSuggestRunnable != null) {
            uiHandler.removeCallbacks(pendingSuggestRunnable);
            pendingSuggestRunnable = null;
        }
        if (searchSuggestList != null) searchSuggestList.setVisibility(View.GONE);
        if (feedList != null) feedList.setVisibility(View.VISIBLE);
    }

    private void scheduleSuggestions(final String raw) {
        if (pendingSuggestRunnable != null) {
            uiHandler.removeCallbacks(pendingSuggestRunnable);
        }
        final String q = raw == null ? "" : raw.trim();
        if (q.length() == 0) {
            showRecentSearches();
            return;
        }
        final int seq = suggestSeq.incrementAndGet();
        pendingSuggestRunnable = new Runnable() {
            @Override public void run() {
                new Thread(new Runnable() {
                    @Override public void run() {
                        final List<String> list = EbutYouApp.get().getRepository().fetchSuggestions(q);
                        runOnUiThread(new Runnable() {
                            @Override public void run() {
                                if (seq != suggestSeq.get() || searchHeader.getVisibility() != View.VISIBLE) return;
                                if (list.isEmpty()) return;
                                suggestAdapter.clear();
                                for (int i = 0; i < list.size(); i++) {
                                    suggestAdapter.add(list.get(i));
                                }
                                suggestAdapter.notifyDataSetChanged();
                                searchSuggestList.setVisibility(View.VISIBLE);
                                feedList.setVisibility(View.GONE);
                                statusBox.setVisibility(View.GONE);
                            }
                        });
                    }
                }, "EbutSuggest").start();
            }
        };
        uiHandler.postDelayed(pendingSuggestRunnable, 220L);
    }

    private void submitSearch(String raw) {
        String q = raw == null ? "" : raw.trim();
        if (q.length() == 0) return;
        hideSuggestions();
        currentSearchQuery = q;
        EbutYouApp.get().getDb().recordSearch(q);
        InputMethodManager imm = (InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (imm != null) imm.hideSoftInputFromWindow(searchInput.getWindowToken(), 0);
        loadCurrentTab(false);
    }

    private void switchTab(int tab) {
        activeTab = tab;
        currentSearchQuery = "";
        searchHeader.setVisibility(View.GONE);
        normalHeader.setVisibility(View.VISIBLE);
        chipScroll.setVisibility(tab == TAB_HOME ? View.VISIBLE : View.GONE);
        if (profileHeaderBox != null) {
            profileHeaderBox.setVisibility(tab == TAB_PROFILE ? View.VISIBLE : View.GONE);
            if (tab == TAB_PROFILE) {
                updateProfileHeader();
                refreshAccountProfileIfNeeded();
            }
        }
        for (int i = 0; i < 4; i++) {
            boolean sel = (i == tab);
            navIcons[i].setColor(sel ? theme.textPrimary : theme.textSecondary);
            navLabels[i].setTextColor(sel ? theme.textPrimary : theme.textSecondary);
            navLabels[i].setTypeface(sel ? Typeface.DEFAULT_BOLD : Typeface.DEFAULT);
        }
        loadCurrentTab(false);
    }

    private LinearLayout buildProfileHeader() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setBackgroundColor(theme.bg);
        int pad = CompatUi.dp(this, 14);
        box.setPadding(pad, pad, pad, CompatUi.dp(this, 8));

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);

        android.widget.FrameLayout avWrap = new android.widget.FrameLayout(this);
        int avSz = CompatUi.dp(this, 52);
        profileAvatarTv = new TextView(this);
        profileAvatarTv.setText("E");
        profileAvatarTv.setTextColor(Color.WHITE);
        profileAvatarTv.setTextSize(22f);
        profileAvatarTv.setTypeface(Typeface.DEFAULT_BOLD);
        profileAvatarTv.setGravity(Gravity.CENTER);
        CompatUi.setCircleBg(profileAvatarTv, theme.accentRed);
        avWrap.addView(profileAvatarTv, new android.widget.FrameLayout.LayoutParams(avSz, avSz));

        profileAvatarImg = new ImageView(this);
        profileAvatarImg.setScaleType(ImageView.ScaleType.CENTER_CROP);
        profileAvatarImg.setVisibility(View.GONE);
        avWrap.addView(profileAvatarImg, new android.widget.FrameLayout.LayoutParams(avSz, avSz));
        top.addView(avWrap, new LinearLayout.LayoutParams(avSz, avSz));

        LinearLayout textCol = new LinearLayout(this);
        textCol.setOrientation(LinearLayout.VERTICAL);
        textCol.setPadding(CompatUi.dp(this, 12), 0, 0, 0);
        profileTitleTv = new TextView(this);
        profileTitleTv.setTextColor(theme.textPrimary);
        profileTitleTv.setTextSize(17f);
        profileTitleTv.setTypeface(Typeface.DEFAULT_BOLD);
        textCol.addView(profileTitleTv);

        profileSubTv = new TextView(this);
        profileSubTv.setTextColor(theme.textSecondary);
        profileSubTv.setTextSize(12f);
        profileSubTv.setSingleLine(true);
        profileSubTv.setEllipsize(TextUtils.TruncateAt.END);
        profileSubTv.setVisibility(View.GONE);
        textCol.addView(profileSubTv);

        profileStatsTv = new TextView(this);
        profileStatsTv.setTextColor(theme.textSecondary);
        profileStatsTv.setTextSize(12.5f);
        profileStatsTv.setPadding(0, CompatUi.dp(this, 2), 0, 0);
        textCol.addView(profileStatsTv);
        top.addView(textCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));
        box.addView(top);

        HorizontalScrollView pillScroll = new HorizontalScrollView(this);
        pillScroll.setHorizontalScrollBarEnabled(false);
        LinearLayout pills = new LinearLayout(this);
        pills.setOrientation(LinearLayout.HORIZONTAL);
        pills.setPadding(0, CompatUi.dp(this, 12), 0, CompatUi.dp(this, 10));

        TextView loginPill = makeProfilePill(I18n.tr("Đăng nhập / Tài khoản", "Sign In / Account"), theme.chipActiveBg, theme.chipActiveText);
        loginPill.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                AccountDialog.show(MainActivity.this, theme, new Runnable() {
                    @Override public void run() {
                        boolean si = EbutYouApp.get().getPrefs().isSignedIn();
                        accountBtn.setStatusDot(si, Color.parseColor("#2ECC71"));
                        if (navIcons[3] != null) navIcons[3].setStatusDot(si, Color.parseColor("#2ECC71"));
                        updateProfileHeader();
                    }
                });
            }
        });
        TextView langPill = makeProfilePill(I18n.isEnglish() ? "EN / VI" : "VI / EN", theme.chipBg, theme.textPrimary);
        langPill.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { toggleLanguageQuick(); }
        });
        TextView settingsPill = makeProfilePill(I18n.tr("Cài đặt", "Settings"), theme.chipBg, theme.textPrimary);
        settingsPill.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                startActivity(new Intent(MainActivity.this, SettingsActivity.class));
            }
        });
        TextView clearHistPill = makeProfilePill(I18n.tr("Xóa lịch sử", "Clear History"), theme.chipBg, theme.textPrimary);
        clearHistPill.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                EbutYouApp.get().getDb().clearWatchHistory();
                updateProfileHeader();
                loadCurrentTab(false);
                Toast.makeText(MainActivity.this, I18n.tr("Đã xóa lịch sử xem", "Watch history cleared"), Toast.LENGTH_SHORT).show();
            }
        });

        addPillWithGap(pills, loginPill);
        addPillWithGap(pills, langPill);
        addPillWithGap(pills, settingsPill);
        pills.addView(clearHistPill);
        pillScroll.addView(pills);
        box.addView(pillScroll);

        View div = new View(this);
        div.setBackgroundColor(theme.divider);
        box.addView(div, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1));

        TextView histTitle = new TextView(this);
        histTitle.setText(I18n.tr("Lịch sử xem gần đây", "Recently Watched"));
        histTitle.setTextColor(theme.textPrimary);
        histTitle.setTextSize(14.5f);
        histTitle.setTypeface(Typeface.DEFAULT_BOLD);
        histTitle.setPadding(0, CompatUi.dp(this, 10), 0, CompatUi.dp(this, 2));
        box.addView(histTitle);

        updateProfileHeader();
        return box;
    }

    private void toggleLanguageQuick() {
        com.caygao.ebutyou.data.AppPrefs prefs = EbutYouApp.get().getPrefs();
        String next = prefs.isEnglish() ? "vi" : "en";
        prefs.setLanguage(next);
        langSnapshot = "en".equals(next);
        List<VideoModels.VideoItem> prev = adapter != null
                ? new java.util.ArrayList<VideoModels.VideoItem>(adapter.getItems())
                : null;
        buildUi();
        if (prev != null && !prev.isEmpty()) {
            adapter.setItems(prev);
            loadMoreBtn.setVisibility(currentContinuation.length() > 0 ? View.VISIBLE : View.GONE);
        } else {
            loadCurrentTab(false);
        }
        updateProfileHeader();
        updateMiniPlayer();
        Toast.makeText(this, I18n.tr("Đã chuyển sang Tiếng Việt", "Switched to English"), Toast.LENGTH_SHORT).show();
    }

    private void refreshAccountProfileIfNeeded() {
        final com.caygao.ebutyou.data.AppPrefs prefs = EbutYouApp.get().getPrefs();
        if (!prefs.isSignedIn() || prefs.getAccountName().length() > 0) return;
        new Thread(new Runnable() {
            @Override public void run() {
                final VideoModels.AccountProfile prof = EbutYouApp.get().getRepository().fetchAccountProfile();
                if (prof != null) {
                    prefs.setAccountProfile(prof.name, prof.handle, prof.email, prof.avatarUrl);
                    runOnUiThread(new Runnable() {
                        @Override public void run() { updateProfileHeader(); }
                    });
                }
            }
        }, "EbutRefreshProfile").start();
    }

    private void updateProfileHeader() {
        if (profileTitleTv == null || profileStatsTv == null || profileAvatarTv == null) return;
        com.caygao.ebutyou.data.AppPrefs prefs = EbutYouApp.get().getPrefs();
        boolean signedIn = prefs.isSignedIn();
        String name = prefs.getAccountName();
        String label = name.length() > 0 ? name : prefs.getAccountLabel();
        profileTitleTv.setText(signedIn
                ? (label.length() > 0 ? label : I18n.tr("Đã đăng nhập", "Signed in"))
                : I18n.tr("Tài khoản EbutYou", "EbutYou Account"));
        if (profileSubTv != null) {
            StringBuilder sub = new StringBuilder();
            if (prefs.getAccountHandle().length() > 0) sub.append(prefs.getAccountHandle());
            if (prefs.getAccountEmail().length() > 0) {
                if (sub.length() > 0) sub.append(" • ");
                sub.append(prefs.getAccountEmail());
            }
            if (signedIn && sub.length() == 0 && prefs.getAccountLabel().length() > 0) {
                sub.append(prefs.getAccountLabel());
            }
            profileSubTv.setText(sub.toString());
            profileSubTv.setVisibility(signedIn && sub.length() > 0 ? View.VISIBLE : View.GONE);
        }
        String avatarUrl = prefs.getAccountAvatar();
        if (signedIn && avatarUrl.length() > 0 && profileAvatarImg != null) {
            profileAvatarImg.setVisibility(View.VISIBLE);
            EbutYouApp.get().getImageLoader().loadCircle(avatarUrl, profileAvatarImg, 128);
        } else {
            if (profileAvatarImg != null) profileAvatarImg.setVisibility(View.GONE);
            CompatUi.setCircleBg(profileAvatarTv, signedIn ? Color.parseColor("#2ECC71") : theme.accentRed);
            String ch = (signedIn && label.length() > 0) ? label.substring(0, 1).toUpperCase(java.util.Locale.US) : "E";
            profileAvatarTv.setText(signedIn ? ch : "E");
        }
        EbutDbHelper db = EbutYouApp.get().getDb();
        int histCount = db.getWatchHistory(200).size();
        int savedCount = db.getSavedVideos().size();
        int subCount = db.getSubscribedCount();
        profileStatsTv.setText(I18n.tr(
                histCount + " lịch sử • " + savedCount + " đã lưu • " + subCount + " kênh theo dõi",
                histCount + " history • " + savedCount + " saved • " + subCount + " subs"));
    }

    private TextView makeProfilePill(String text, int bg, int fg) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextColor(fg);
        tv.setTextSize(12.5f);
        tv.setSingleLine(true);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 7), CompatUi.dp(this, 12), CompatUi.dp(this, 7));
        CompatUi.setRoundedBg(tv, bg, 16f, 0, 0);
        return tv;
    }

    private void addPillWithGap(LinearLayout row, View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, 0, CompatUi.dp(this, 8), 0);
        row.addView(v, lp);
    }

    private void scrollFeedToTop() {
        if (feedList == null) return;
        try {
            feedList.smoothScrollBy(0, 0);
            feedList.setSelection(0);
            feedList.post(new Runnable() {
                @Override public void run() {
                    if (feedList != null) {
                        feedList.setSelectionAfterHeaderView();
                        feedList.setSelection(0);
                    }
                }
            });
        } catch (Throwable ignored) {
        }
    }

    private void loadCurrentTab(final boolean append) {
        final String cont = append ? currentContinuation : "";
        final EbutDbHelper db = EbutYouApp.get().getDb();

        if (activeTab == TAB_SAVED && currentSearchQuery.length() == 0) {
            if (playlistBanner != null) playlistBanner.setVisibility(View.GONE);
            refreshSavedSubBar(db);
            if (savedSubOffline) {
                currentOfflineItems = db.getDownloadedItems("all", offlinePlaylistFilter);
                List<VideoModels.VideoItem> list = new java.util.ArrayList<VideoModels.VideoItem>();
                for (int i = 0; i < currentOfflineItems.size(); i++) {
                    EbutDbHelper.DownloadedItem di = currentOfflineItems.get(i);
                    String sz = (di.sizeBytes / (1024 * 1024)) + " MB";
                    String meta = (di.playlistName.length() > 0 ? ("📁 " + di.playlistName + " • ") : "") + sz;
                    list.add(new VideoModels.VideoItem(
                            di.videoId, di.title, di.channel, "", meta,
                            "Offline", di.quality,
                            "https://i.ytimg.com/vi/" + di.videoId + "/hqdefault.jpg", "", false));
                }
                adapter.setItems(list);
                scrollFeedToTop();
                loadMoreBtn.setVisibility(View.GONE);
                showStatus(false, list.isEmpty() ? "Chưa có video/audio nào được tải về." : "", false);
                return;
            }
            List<VideoModels.VideoItem> saved = db.getSavedVideos();
            adapter.setItems(saved);
            scrollFeedToTop();
            loadMoreBtn.setVisibility(View.GONE);
            showStatus(false, saved.isEmpty() ? "Chưa có video nào được lưu." : "", false);
            return;
        }
        if (savedSubBar != null) savedSubBar.setVisibility(View.GONE);
        if (activeTab == TAB_PROFILE && currentSearchQuery.length() == 0) {
            if (playlistBanner != null) playlistBanner.setVisibility(View.GONE);
            updateProfileHeader();
            List<VideoModels.VideoItem> hist = db.getWatchHistory(100);
            adapter.setItems(hist);
            scrollFeedToTop();
            loadMoreBtn.setVisibility(View.GONE);
            showStatus(false, hist.isEmpty() ? "Chưa có lịch sử xem." : "", false);
            return;
        }

        // Playlist URL/ID shortcut in search bar
        final String maybePlaylistId = (currentSearchQuery.length() > 0 && cont.length() == 0)
                ? com.caygao.ebutyou.api.InvidiousParser.extractPlaylistId(currentSearchQuery) : null;
        if (maybePlaylistId != null) {
            showStatus(true, "Đang tải playlist...", false);
            loadMoreBtn.setVisibility(View.GONE);
            final int plReqId = feedReqSeq.incrementAndGet();
            new Thread(new Runnable() {
                @Override public void run() {
                    try {
                        final VideoModels.PlaylistPage pl = EbutYouApp.get().getRepository().fetchPlaylist(maybePlaylistId);
                        runOnUiThread(new Runnable() {
                            @Override public void run() {
                                if (plReqId != feedReqSeq.get()) return;
                                activePlaylistPage = pl;
                                if (playlistBanner != null) {
                                    playlistBannerTitle.setText("Playlist: " + pl.title + " (" + pl.items.size() + " tập)");
                                    playlistBanner.setVisibility(View.VISIBLE);
                                }
                                adapter.setItems(pl.items);
                                scrollFeedToTop();
                                currentContinuation = "";
                                loadMoreBtn.setVisibility(View.GONE);
                                showStatus(false, pl.items.isEmpty() ? "Playlist trống." : "", false);
                            }
                        });
                    } catch (final Throwable t) {
                        runOnUiThread(new Runnable() {
                            @Override public void run() {
                                if (plReqId != feedReqSeq.get()) return;
                                showStatus(false, "Lỗi tải playlist: " + t.getMessage(), true);
                            }
                        });
                    }
                }
            }, "EbutPlLoader").start();
            return;
        }
        activePlaylistPage = null;
        if (playlistBanner != null) playlistBanner.setVisibility(View.GONE);

        if (append && isLoadingFeed) return;
        isLoadingFeed = true;
        if (append) {
            loadMoreBtn.setVisibility(View.VISIBLE);
            loadMoreBtn.setEnabled(false);
            loadMoreBtn.setText(I18n.tr("Đang tải thêm video...", "Loading more videos..."));
        } else {
            adapter.setItems(null);
            scrollFeedToTop();
            showStatus(true, I18n.tr("Đang tải...", "Loading..."), false);
            loadMoreBtn.setVisibility(View.GONE);
        }
        final String query = currentSearchQuery;
        final int tabSnap = activeTab;
        final int chipSnap = activeChip;
        final int reqId = feedReqSeq.incrementAndGet();
        final long t0 = System.currentTimeMillis();
        final List<String> habitSeeds = (tabSnap == TAB_HOME && query.length() == 0) ? db.getHabitSeeds() : null;

        new Thread(new Runnable() {
            @Override public void run() {
                try {
                    final VideoModels.FeedPage page;
                    if (query.length() > 0) {
                        page = EbutYouApp.get().getRepository().searchVideos(query, cont);
                    } else if (tabSnap == TAB_EXPLORE) {
                        page = EbutYouApp.get().getRepository().fetchExploreFeed(cont);
                    } else {
                        page = EbutYouApp.get().getRepository().fetchHomeFeed(CHIP_QUERIES[chipSnap], cont, habitSeeds);
                    }
                    final long dt = System.currentTimeMillis() - t0;
                    android.util.Log.i("EbutPerf", "feed/search loaded in " + dt + "ms (" + page.items.size() + " items, src=" + page.sourceUsed + ")");
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            if (reqId != feedReqSeq.get()) return;
                            isLoadingFeed = false;
                            loadMoreBtn.setEnabled(true);
                            loadMoreBtn.setText(I18n.tr("Tải thêm video", "Load more videos"));
                            if (append) {
                                int added = adapter.appendItems(page.items);
                                currentContinuation = page.continuation;
                                if (added == 0 && page.continuation.length() > 0 && consecutiveEmptyAppends < 2) {
                                    consecutiveEmptyAppends++;
                                    loadMoreBtn.setVisibility(View.VISIBLE);
                                    loadCurrentTab(true);
                                    return;
                                }
                                consecutiveEmptyAppends = 0;
                            } else {
                                consecutiveEmptyAppends = 0;
                                adapter.setItems(page.items);
                                scrollFeedToTop();
                                currentContinuation = page.continuation;
                            }
                            loadMoreBtn.setVisibility(currentContinuation.length() > 0 ? View.VISIBLE : View.GONE);
                            if (!append) {
                                showStatus(false, page.items.isEmpty() ? I18n.tr("Không tìm thấy video nào.", "No videos found.") : "", page.items.isEmpty());
                            }
                        }
                    });
                } catch (final Throwable t) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            if (reqId != feedReqSeq.get()) return;
                            isLoadingFeed = false;
                            loadMoreBtn.setEnabled(true);
                            loadMoreBtn.setText(I18n.tr("Tải thêm video", "Load more videos"));
                            if (!append) {
                                showStatus(false, I18n.tr("Lỗi mạng: ", "Network error: ") + t.getMessage(), true);
                            } else {
                                // Keep currentContinuation so user can retry loading next page
                                loadMoreBtn.setVisibility(currentContinuation.length() > 0 ? View.VISIBLE : View.GONE);
                            }
                        }
                    });
                }
            }
        }, "EbutFeedLoader").start();
    }

    private void showStatus(boolean loading, String msg, boolean showRetry) {
        if (!loading && (msg == null || msg.length() == 0)) {
            statusBox.setVisibility(View.GONE);
            return;
        }
        statusBox.setVisibility(View.VISIBLE);
        loadingSpinner.setVisibility(loading ? View.VISIBLE : View.GONE);
        statusText.setText(msg == null ? "" : msg);
        retryBtn.setVisibility(showRetry ? View.VISIBLE : View.GONE);
    }

    private void refreshSavedSubBar(final EbutDbHelper db) {
        if (savedSubBar == null) return;
        savedSubBar.setVisibility(View.VISIBLE);
        savedSubBar.removeAllViews();
        HorizontalScrollView hs = new HorizontalScrollView(this);
        hs.setHorizontalScrollBarEnabled(false);
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        addSubPill(row, I18n.tr("Đã lưu", "Saved"), !savedSubOffline, new View.OnClickListener() {
            @Override public void onClick(View v) {
                savedSubOffline = false; offlinePlaylistFilter = ""; loadCurrentTab(false);
            }
        });
        addSubPill(row, I18n.tr("Đã tải (Offline)", "Downloads (Offline)"), savedSubOffline && offlinePlaylistFilter.length() == 0, new View.OnClickListener() {
            @Override public void onClick(View v) {
                savedSubOffline = true; offlinePlaylistFilter = ""; loadCurrentTab(false);
            }
        });
        if (savedSubOffline) {
            List<String> pls = db.getDownloadedPlaylists();
            for (int i = 0; i < pls.size(); i++) {
                final String pl = pls.get(i);
                addSubPill(row, "📁 " + pl, pl.equals(offlinePlaylistFilter), new View.OnClickListener() {
                    @Override public void onClick(View v) {
                        savedSubOffline = true; offlinePlaylistFilter = pl; loadCurrentTab(false);
                    }
                });
            }
        }
        hs.addView(row);
        savedSubBar.addView(hs, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
    }

    private void addSubPill(LinearLayout row, String label, boolean active, View.OnClickListener click) {
        TextView tv = new TextView(this);
        tv.setText(label);
        tv.setTextSize(12.5f);
        tv.setSingleLine(true);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setTextColor(active ? theme.bg : theme.textPrimary);
        CompatUi.setRoundedBg(tv, active ? theme.textPrimary : theme.chipBg, 16f, 0, 0);
        tv.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 7), CompatUi.dp(this, 12), CompatUi.dp(this, 7));
        tv.setOnClickListener(click);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, 0, CompatUi.dp(this, 8), 0);
        row.addView(tv, lp);
    }

    private void openWatch(VideoModels.VideoItem video) {
        if (activeTab == TAB_SAVED && currentSearchQuery.length() == 0 && savedSubOffline) {
            for (int i = 0; i < currentOfflineItems.size(); i++) {
                EbutDbHelper.DownloadedItem di = currentOfflineItems.get(i);
                if (di.videoId.equals(video.id)) {
                    Intent oi = new Intent(this, WatchActivity.class);
                    oi.putExtra(WatchActivity.EXTRA_ID, di.videoId);
                    oi.putExtra(WatchActivity.EXTRA_TITLE, di.title);
                    oi.putExtra(WatchActivity.EXTRA_CHANNEL, di.channel);
                    oi.putExtra(WatchActivity.EXTRA_THUMB, "https://i.ytimg.com/vi/" + di.videoId + "/hqdefault.jpg");
                    oi.putExtra(WatchActivity.EXTRA_AUDIO_ONLY, "audio".equals(di.mediaType));
                    oi.putExtra(WatchActivity.EXTRA_OFFLINE_URI, di.fileUri);
                    oi.putExtra(WatchActivity.EXTRA_PLAYLIST_NAME, di.playlistName);
                    oi.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
                    startActivity(oi);
                    return;
                }
            }
        }
        Intent i = new Intent(this, WatchActivity.class);
        i.putExtra(WatchActivity.EXTRA_ID, video.id);
        i.putExtra(WatchActivity.EXTRA_TITLE, video.title);
        i.putExtra(WatchActivity.EXTRA_CHANNEL, video.channel);
        i.putExtra(WatchActivity.EXTRA_CHANNEL_ID, video.channelId);
        i.putExtra(WatchActivity.EXTRA_VIEWS, video.viewsText);
        i.putExtra(WatchActivity.EXTRA_PUBLISHED, video.publishedText);
        i.putExtra(WatchActivity.EXTRA_DURATION, video.durationText);
        i.putExtra(WatchActivity.EXTRA_THUMB, video.thumbnailUrl);
        i.putExtra(WatchActivity.EXTRA_AVATAR, video.channelAvatarUrl);
        i.putExtra(WatchActivity.EXTRA_LIVE, video.isLive);
        i.putExtra(WatchActivity.EXTRA_AUDIO_ONLY, EbutYouApp.get().getPlaybackEngine().isAudioOnly());
        i.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
        startActivity(i);
    }

    private void showVideoMenu(final VideoModels.VideoItem video) {
        final EbutDbHelper db = EbutYouApp.get().getDb();
        if (activeTab == TAB_SAVED && currentSearchQuery.length() == 0 && savedSubOffline) {
            EbutDbHelper.DownloadedItem found = null;
            for (int i = 0; i < currentOfflineItems.size(); i++) {
                if (currentOfflineItems.get(i).videoId.equals(video.id)) {
                    found = currentOfflineItems.get(i);
                    break;
                }
            }
            if (found != null) {
                final EbutDbHelper.DownloadedItem di = found;
                String[] offOpts = new String[]{
                        "Phát offline trong EbutYou",
                        "Mở bằng VLC / app ngoài",
                        "Xoá khỏi danh sách đã tải"
                };
                new AlertDialog.Builder(this)
                        .setTitle(di.title)
                        .setItems(offOpts, new DialogInterface.OnClickListener() {
                            @Override public void onClick(DialogInterface d, int w) {
                                if (w == 0) {
                                    openWatch(video);
                                } else if (w == 1) {
                                    try {
                                        Intent vi = new Intent(Intent.ACTION_VIEW);
                                        android.net.Uri u = (di.fileUri.startsWith("content://") || di.fileUri.startsWith("file://"))
                                                ? android.net.Uri.parse(di.fileUri)
                                                : android.net.Uri.fromFile(new java.io.File(di.fileUri));
                                        vi.setDataAndType(u, "audio".equals(di.mediaType) ? "audio/*" : "video/*");
                                        vi.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                                        startActivity(Intent.createChooser(vi, "Mở bằng VLC / trình phát"));
                                    } catch (Throwable t) {
                                        Toast.makeText(MainActivity.this, "Không mở được app ngoài", Toast.LENGTH_SHORT).show();
                                    }
                                } else if (w == 2) {
                                    db.deleteDownloadedItem(di.id);
                                    loadCurrentTab(false);
                                }
                            }
                        }).show();
                return;
            }
        }
        final PlaybackEngine engine = EbutYouApp.get().getPlaybackEngine();
        final boolean saved = db.isSaved(video.id);
        String[] opts = new String[]{
                I18n.tr("Thêm vào danh sách đang phát", "Add to playing queue"),
                I18n.tr("Phát tiếp theo", "Play next"),
                I18n.tr("Tải về (Video / Audio)", "Download (Video / Audio)"),
                saved ? I18n.tr("Bỏ khỏi Đã lưu", "Remove from Saved") : I18n.tr("Lưu vào Yêu thích", "Save to Favorites"),
                I18n.tr("Phát dạng Nghe nền (Audio)", "Play in Background (Audio)"),
                I18n.tr("Sao chép liên kết video", "Copy video link")
        };
        new AlertDialog.Builder(this)
                .setTitle(video.title)
                .setItems(opts, new DialogInterface.OnClickListener() {
                    @Override
                    @SuppressWarnings("deprecation")
                    public void onClick(DialogInterface dialog, int which) {
                        if (which == 0) {
                            engine.addToQueue(video);
                            Toast.makeText(MainActivity.this, "Đã thêm vào danh sách đang phát", Toast.LENGTH_SHORT).show();
                        } else if (which == 1) {
                            engine.addPlayNext(video);
                            Toast.makeText(MainActivity.this, "Sẽ phát tiếp theo", Toast.LENGTH_SHORT).show();
                        } else if (which == 2) {
                            String plTitle = activePlaylistPage != null ? activePlaylistPage.title : "";
                            com.caygao.ebutyou.download.MediaDownloadManager.showDownloadDialog(
                                    MainActivity.this, video, null, plTitle);
                        } else if (which == 3) {
                            boolean nowSaved = db.toggleSaved(video);
                            Toast.makeText(MainActivity.this, nowSaved ? "Đã lưu video" : "Đã bỏ lưu", Toast.LENGTH_SHORT).show();
                            if (activeTab == TAB_SAVED) loadCurrentTab(false);
                        } else if (which == 4) {
                            Intent i = new Intent(MainActivity.this, WatchActivity.class);
                            i.putExtra(WatchActivity.EXTRA_ID, video.id);
                            i.putExtra(WatchActivity.EXTRA_TITLE, video.title);
                            i.putExtra(WatchActivity.EXTRA_CHANNEL, video.channel);
                            i.putExtra(WatchActivity.EXTRA_THUMB, video.thumbnailUrl);
                            i.putExtra(WatchActivity.EXTRA_AUDIO_ONLY, true);
                            i.addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
                            startActivity(i);
                        } else if (which == 5) {
                            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
                            if (cm != null) cm.setText("https://youtu.be/" + video.id);
                            Toast.makeText(MainActivity.this, "Đã sao chép link", Toast.LENGTH_SHORT).show();
                        }
                    }
                }).show();
    }

    @Override
    public void onStateChanged() {
        updateMiniPlayer();
    }

    private void updateMiniPlayer() {
        PlaybackEngine engine = EbutYouApp.get().getPlaybackEngine();
        VideoModels.VideoItem v = engine.getCurrentVideo();
        if (v == null) {
            miniPlayer.setVisibility(View.GONE);
            return;
        }
        miniPlayer.setVisibility(View.VISIBLE);
        miniTitle.setText(v.title);
        miniChannel.setText(v.channel + (engine.isAudioOnly() ? " • Nghe nền" : ""));
        miniPlayBtn.setIcon(engine.isPlaying() ? EbutIcons.PAUSE : EbutIcons.PLAY, theme.textPrimary);
        EbutYouApp.get().getImageLoader().load(v.thumbnailUrl, miniThumb, 240);
    }

    private EbutIcons.IconView makeTopIcon(int type) {
        EbutIcons.IconView iv = new EbutIcons.IconView(this, type, theme.textPrimary);
        int sz = CompatUi.dp(this, 40);
        int p = CompatUi.dp(this, 9);
        iv.setPadding(p, p, p, p);
        iv.setLayoutParams(new LinearLayout.LayoutParams(sz, sz));
        return iv;
    }
}
