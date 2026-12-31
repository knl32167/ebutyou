package com.caygao.ebutyou.ui;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.text.ClipboardManager;
import android.text.TextUtils;
import android.util.Log;
import android.view.Gravity;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.widget.AbsListView;
import android.widget.Button;
import android.widget.FrameLayout;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ProgressBar;
import android.widget.TextView;
import android.widget.Toast;

import com.caygao.ebutyou.EbutYouApp;
import com.caygao.ebutyou.api.StreamSelector;
import com.caygao.ebutyou.api.VideoModels;
import com.caygao.ebutyou.data.EbutDbHelper;
import com.caygao.ebutyou.download.MediaDownloadManager;
import com.caygao.ebutyou.player.PlaybackEngine;

import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * YouTube-style Watch Screen with 16:9 SurfaceView + PlayerOverlayView,
 * sticky pinned title bar on scroll, play queue manager, built-in HD/Audio downloader,
 * dual-MediaPlayer adaptive HD playback, Audio-Only mode, and zero ghost errors.
 */
public final class WatchActivity extends Activity implements
        SurfaceHolder.Callback,
        PlaybackEngine.Listener,
        PlayerOverlayView.ControlsListener {

    public static final String EXTRA_ID = "vid_id";
    public static final String EXTRA_TITLE = "vid_title";
    public static final String EXTRA_CHANNEL = "vid_channel";
    public static final String EXTRA_CHANNEL_ID = "vid_channel_id";
    public static final String EXTRA_VIEWS = "vid_views";
    public static final String EXTRA_PUBLISHED = "vid_pub";
    public static final String EXTRA_DURATION = "vid_dur";
    public static final String EXTRA_THUMB = "vid_thumb";
    public static final String EXTRA_AVATAR = "vid_avatar";
    public static final String EXTRA_LIVE = "vid_live";
    public static final String EXTRA_AUDIO_ONLY = "vid_audio_only";
    public static final String EXTRA_OFFLINE_URI = "vid_offline_uri";
    public static final String EXTRA_PLAYLIST_NAME = "vid_playlist_name";

    private EbutTheme theme;
    private PlaybackEngine engine;
    private FrameLayout playerBox;
    private SurfaceView surfaceView;
    private ImageView audioBackdrop;
    private ProgressBar bufferSpinner;
    private TextView playerErrorTv;
    private PlayerOverlayView overlay;
    private LinearLayout belowPlayer;
    private ListView relatedList;
    private VideoListAdapter relatedAdapter;
    private View detailsHeader;

    // Sticky pinned title bar shown when user scrolls down past titleTv
    private LinearLayout pinnedTitleBar;
    private TextView pinnedTitleTv;
    private TextView pinnedSubTv;
    private TextView pinnedQueueBadge;

    private TextView titleTv;
    private TextView metaTv;
    private TextView descTv;
    private TextView channelNameTv;
    private FrameLayout channelAvatarWrap;
    private TextView channelAvatarInitial;
    private ImageView channelAvatarImg;
    private TextView subCountTv;
    private TextView subBtn;
    private TextView saveBtn;
    private TextView audioBtn;
    private TextView downloadBtn;
    private TextView queueBtn;
    private TextView qualityBtn;

    private boolean fullscreen = false;
    private int lastSurfaceW = -1;
    private int lastSurfaceH = -1;
    private boolean descExpanded = false;
    private String activePlaylistName = "";
    private boolean isOfflineMode = false;
    private VideoModels.VideoItem activeVideo;
    private String boundVideoId = "";
    private String boundDetailsId = "";
    private final AtomicInteger loadSeq = new AtomicInteger(0);
    private volatile boolean relatedLoading = false;
    private int relatedPage = 1;
    private boolean relatedHasMore = true;
    private long lastRelatedLoadMs = 0L;
    private Button relatedLoadMoreBtn;

    private final Handler tickHandler = new Handler(Looper.getMainLooper());
    private final Runnable tickRunnable = new Runnable() {
        @Override public void run() {
            syncOverlay();
            tickHandler.postDelayed(this, 500L);
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        theme = EbutTheme.of(EbutYouApp.get().getPrefs().isDarkTheme());
        engine = EbutYouApp.get().getPlaybackEngine();
        CompatUi.applySystemBars(this, Color.BLACK, false);
        buildUi();
        handleLaunchIntent(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleLaunchIntent(intent);
    }

    @Override
    protected void onResume() {
        super.onResume();
        CompatUi.applySystemBars(this, Color.BLACK, false);
        engine.addListener(this);
        tickHandler.post(tickRunnable);
        onStateChanged();
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            CompatUi.applySystemBars(this, Color.BLACK, false);
        }
    }

    @Override
    protected void onPause() {
        tickHandler.removeCallbacks(tickRunnable);
        engine.removeListener(this);
        super.onPause();
    }

    @Override
    public void onConfigurationChanged(Configuration newConfig) {
        super.onConfigurationChanged(newConfig);
        updatePlayerHeight();
        applyVideoAspectRatio();
    }

    @Override
    public void onBackPressed() {
        if (fullscreen) {
            setFullscreenMode(false);
            return;
        }
        super.onBackPressed();
    }

    private void buildUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(theme.bg);

        playerBox = new FrameLayout(this);
        playerBox.setBackgroundColor(Color.BLACK);
        playerBox.getViewTreeObserver().addOnGlobalLayoutListener(new android.view.ViewTreeObserver.OnGlobalLayoutListener() {
            @Override public void onGlobalLayout() {
                applyVideoAspectRatio();
            }
        });

        surfaceView = new SurfaceView(this);
        surfaceView.getHolder().addCallback(this);
        playerBox.addView(surfaceView, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT, Gravity.CENTER));

        audioBackdrop = new ImageView(this);
        audioBackdrop.setScaleType(ImageView.ScaleType.CENTER_CROP);
        audioBackdrop.setVisibility(View.GONE);
        playerBox.addView(audioBackdrop, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        bufferSpinner = new ProgressBar(this);
        playerBox.addView(bufferSpinner, new FrameLayout.LayoutParams(
                CompatUi.dp(this, 42), CompatUi.dp(this, 42), Gravity.CENTER));

        overlay = new PlayerOverlayView(this, this);
        playerBox.addView(overlay, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        playerErrorTv = new TextView(this);
        playerErrorTv.setTextColor(Color.parseColor("#FF8095"));
        playerErrorTv.setTextSize(12.5f);
        playerErrorTv.setGravity(Gravity.CENTER);
        playerErrorTv.setPadding(CompatUi.dp(this, 16), CompatUi.dp(this, 10), CompatUi.dp(this, 16), CompatUi.dp(this, 10));
        playerErrorTv.setBackgroundColor(Color.argb(215, 0, 0, 0));
        playerErrorTv.setVisibility(View.GONE);
        playerBox.addView(playerErrorTv, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER));

        root.addView(playerBox, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, calc16x9Height()));

        // Below player: sticky pinned title bar + ListView
        belowPlayer = new LinearLayout(this);
        belowPlayer.setOrientation(LinearLayout.VERTICAL);

        pinnedTitleBar = buildPinnedTitleBar();
        pinnedTitleBar.setVisibility(View.GONE);
        belowPlayer.addView(pinnedTitleBar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        relatedList = new ListView(this);
        relatedList.setDivider(null);
        relatedList.setDividerHeight(0);
        relatedList.setBackgroundColor(theme.bg);
        relatedList.setCacheColorHint(theme.bg);
        detailsHeader = buildDetailsHeader();
        relatedList.addHeaderView(detailsHeader, null, false);

        relatedAdapter = new VideoListAdapter(this, EbutYouApp.get().getImageLoader(), theme, new VideoListAdapter.OnVideoActionListener() {
            @Override public void onVideoClick(VideoModels.VideoItem video) {
                loadAndPlay(video, engine.isAudioOnly());
            }
            @Override public void onVideoMenuClick(VideoModels.VideoItem video) {
                showRelatedMenu(video);
            }
        });
        relatedAdapter.setCompactMode(true);

        LinearLayout relFooter = new LinearLayout(this);
        relFooter.setOrientation(LinearLayout.VERTICAL);
        relFooter.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 8), CompatUi.dp(this, 12), CompatUi.dp(this, 18));
        relatedLoadMoreBtn = new Button(this);
        relatedLoadMoreBtn.setText(I18n.tr("Tải thêm video đề xuất", "Load more related videos"));
        relatedLoadMoreBtn.setTextColor(theme.textPrimary);
        relatedLoadMoreBtn.setTextSize(13f);
        relatedLoadMoreBtn.setAllCaps(false);
        CompatUi.setRoundedBg(relatedLoadMoreBtn, theme.chipBg, 18f, 0, 0);
        relatedLoadMoreBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { loadMoreRelatedVideos(); }
        });
        relatedLoadMoreBtn.setVisibility(View.GONE);
        relFooter.addView(relatedLoadMoreBtn, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 40)));
        relatedList.addFooterView(relFooter, null, false);

        relatedList.setAdapter(relatedAdapter);

        relatedList.setOnScrollListener(new AbsListView.OnScrollListener() {
            @Override public void onScrollStateChanged(AbsListView view, int scrollState) {}
            @Override public void onScroll(AbsListView view, int firstVisibleItem, int visibleItemCount, int totalItemCount) {
                if (detailsHeader == null || titleTv == null) return;
                boolean scrolledPast;
                if (firstVisibleItem > 0) {
                    scrolledPast = true;
                } else {
                    int threshold = Math.max(1, titleTv.getBottom() - CompatUi.dp(WatchActivity.this, 8));
                    scrolledPast = detailsHeader.getTop() < -threshold;
                }
                int want = scrolledPast ? View.VISIBLE : View.GONE;
                if (pinnedTitleBar.getVisibility() != want) {
                    pinnedTitleBar.setVisibility(want);
                }
                if (!isOfflineMode
                        && !relatedLoading
                        && relatedHasMore
                        && totalItemCount > 2
                        && (firstVisibleItem + visibleItemCount >= totalItemCount - 3)) {
                    loadMoreRelatedVideos();
                }
            }
        });

        belowPlayer.addView(relatedList, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        root.addView(belowPlayer, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        setContentView(root);
        CompatUi.applyRootInsets(root, playerBox, belowPlayer);
    }

    private LinearLayout buildPinnedTitleBar() {
        LinearLayout wrap = new LinearLayout(this);
        wrap.setOrientation(LinearLayout.VERTICAL);
        wrap.setBackgroundColor(theme.surface);

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        row.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 7), CompatUi.dp(this, 10), CompatUi.dp(this, 7));

        LinearLayout textCol = new LinearLayout(this);
        textCol.setOrientation(LinearLayout.VERTICAL);
        pinnedTitleTv = new TextView(this);
        pinnedTitleTv.setTextColor(theme.textPrimary);
        pinnedTitleTv.setTextSize(13.5f);
        pinnedTitleTv.setTypeface(Typeface.DEFAULT_BOLD);
        pinnedTitleTv.setSingleLine(true);
        pinnedTitleTv.setEllipsize(TextUtils.TruncateAt.END);
        textCol.addView(pinnedTitleTv);

        pinnedSubTv = new TextView(this);
        pinnedSubTv.setTextColor(theme.textSecondary);
        pinnedSubTv.setTextSize(11f);
        pinnedSubTv.setSingleLine(true);
        pinnedSubTv.setEllipsize(TextUtils.TruncateAt.END);
        textCol.addView(pinnedSubTv);

        row.addView(textCol, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        pinnedQueueBadge = makePill("Hàng đợi", theme.chipBg, theme.textPrimary);
        pinnedQueueBadge.setTextSize(11.5f);
        pinnedQueueBadge.setPadding(CompatUi.dp(this, 10), CompatUi.dp(this, 5), CompatUi.dp(this, 10), CompatUi.dp(this, 5));
        pinnedQueueBadge.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showQueueDialog(); }
        });
        LinearLayout.LayoutParams qp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        qp.setMargins(CompatUi.dp(this, 8), 0, 0, 0);
        row.addView(pinnedQueueBadge, qp);

        row.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                relatedList.smoothScrollToPosition(0);
            }
        });
        wrap.addView(row, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        View div = new View(this);
        div.setBackgroundColor(theme.divider);
        wrap.addView(div, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1));
        return wrap;
    }

    private View buildDetailsHeader() {
        LinearLayout h = new LinearLayout(this);
        h.setOrientation(LinearLayout.VERTICAL);
        h.setBackgroundColor(theme.bg);
        int pad = CompatUi.dp(this, 12);
        h.setPadding(pad, pad, pad, CompatUi.dp(this, 6));

        titleTv = new TextView(this);
        titleTv.setTextColor(theme.textPrimary);
        titleTv.setTextSize(17f);
        titleTv.setTypeface(Typeface.DEFAULT_BOLD);
        h.addView(titleTv);

        metaTv = new TextView(this);
        metaTv.setTextColor(theme.textSecondary);
        metaTv.setTextSize(12.5f);
        metaTv.setPadding(0, CompatUi.dp(this, 4), 0, CompatUi.dp(this, 4));
        metaTv.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                descExpanded = !descExpanded;
                descTv.setVisibility(descExpanded && descTv.getText().length() > 0 ? View.VISIBLE : View.GONE);
            }
        });
        h.addView(metaTv);

        descTv = new TextView(this);
        descTv.setTextColor(theme.textSecondary);
        descTv.setTextSize(12f);
        descTv.setPadding(CompatUi.dp(this, 10), CompatUi.dp(this, 8), CompatUi.dp(this, 10), CompatUi.dp(this, 8));
        CompatUi.setRoundedBg(descTv, theme.chipBg, 8f, 0, 0);
        descTv.setVisibility(View.GONE);
        h.addView(descTv);

        // Channel row
        LinearLayout chRow = new LinearLayout(this);
        chRow.setOrientation(LinearLayout.HORIZONTAL);
        chRow.setGravity(Gravity.CENTER_VERTICAL);
        chRow.setPadding(0, CompatUi.dp(this, 10), 0, CompatUi.dp(this, 8));

        channelAvatarWrap = new FrameLayout(this);
        int avSz = CompatUi.dp(this, 38);
        channelAvatarInitial = new TextView(this);
        channelAvatarInitial.setTextColor(Color.WHITE);
        channelAvatarInitial.setTextSize(15f);
        channelAvatarInitial.setTypeface(Typeface.DEFAULT_BOLD);
        channelAvatarInitial.setGravity(Gravity.CENTER);
        channelAvatarWrap.addView(channelAvatarInitial, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        channelAvatarImg = new ImageView(this);
        channelAvatarImg.setScaleType(ImageView.ScaleType.CENTER_CROP);
        channelAvatarWrap.addView(channelAvatarImg, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        LinearLayout.LayoutParams avLp = new LinearLayout.LayoutParams(avSz, avSz);
        avLp.setMargins(0, 0, CompatUi.dp(this, 10), 0);
        chRow.addView(channelAvatarWrap, avLp);

        LinearLayout chText = new LinearLayout(this);
        chText.setOrientation(LinearLayout.VERTICAL);
        channelNameTv = new TextView(this);
        channelNameTv.setTextColor(theme.textPrimary);
        channelNameTv.setTextSize(14f);
        channelNameTv.setTypeface(Typeface.DEFAULT_BOLD);
        channelNameTv.setSingleLine(true);
        channelNameTv.setEllipsize(TextUtils.TruncateAt.END);
        chText.addView(channelNameTv);

        subCountTv = new TextView(this);
        subCountTv.setTextColor(theme.textSecondary);
        subCountTv.setTextSize(11.5f);
        chText.addView(subCountTv);
        chRow.addView(chText, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        subBtn = makePill("Theo dõi", theme.chipActiveBg, theme.chipActiveText);
        subBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (activeVideo == null) return;
                boolean subbed = EbutYouApp.get().getDb().toggleSubscribed(activeVideo.channelId, activeVideo.channel, activeVideo.channelAvatarUrl);
                updateActionPills();
                Toast.makeText(WatchActivity.this, subbed ? "Đã theo dõi kênh" : "Đã bỏ theo dõi", Toast.LENGTH_SHORT).show();
            }
        });
        chRow.addView(subBtn);
        h.addView(chRow);

        // Action pills row (horizontally scrollable so pills never wrap)
        HorizontalScrollView actionScroll = new HorizontalScrollView(this);
        actionScroll.setHorizontalScrollBarEnabled(false);
        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        actions.setPadding(0, CompatUi.dp(this, 4), 0, CompatUi.dp(this, 10));

        audioBtn = makePill("Nghe nền", theme.chipBg, theme.textPrimary);
        audioBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { onToggleAudioOnly(); }
        });
        saveBtn = makePill("Lưu", theme.chipBg, theme.textPrimary);
        saveBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (activeVideo == null) return;
                EbutYouApp.get().getDb().toggleSaved(activeVideo);
                updateActionPills();
            }
        });
        downloadBtn = makePill("Tải về", theme.chipBg, theme.textPrimary);
        downloadBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (activeVideo == null) return;
                MediaDownloadManager.showDownloadDialog(
                        WatchActivity.this, activeVideo, engine.getCurrentDetails(), activePlaylistName);
            }
        });
        queueBtn = makePill("Hàng đợi", theme.chipBg, theme.textPrimary);
        queueBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { showQueueDialog(); }
        });
        qualityBtn = makePill("Chất lượng", theme.chipBg, theme.textPrimary);
        qualityBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { onPickQuality(); }
        });
        TextView shareBtn = makePill("Sao chép", theme.chipBg, theme.textPrimary);
        shareBtn.setOnClickListener(new View.OnClickListener() {
            @Override
            @SuppressWarnings("deprecation")
            public void onClick(View v) {
                if (activeVideo == null) return;
                ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
                if (cm != null) cm.setText("https://youtu.be/" + activeVideo.id);
                Toast.makeText(WatchActivity.this, "Đã sao chép liên kết", Toast.LENGTH_SHORT).show();
            }
        });

        addWithGap(actions, audioBtn);
        addWithGap(actions, saveBtn);
        addWithGap(actions, downloadBtn);
        addWithGap(actions, queueBtn);
        addWithGap(actions, qualityBtn);
        actions.addView(shareBtn);
        actionScroll.addView(actions);
        h.addView(actionScroll);

        View div = new View(this);
        div.setBackgroundColor(theme.divider);
        h.addView(div, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1));

        TextView upNext = new TextView(this);
        upNext.setText("Tiếp theo");
        upNext.setTextColor(theme.textPrimary);
        upNext.setTextSize(14f);
        upNext.setTypeface(Typeface.DEFAULT_BOLD);
        upNext.setPadding(0, CompatUi.dp(this, 10), 0, CompatUi.dp(this, 2));
        h.addView(upNext);
        return h;
    }

    private void showRelatedMenu(final VideoModels.VideoItem video) {
        final EbutDbHelper db = EbutYouApp.get().getDb();
        final boolean saved = db.isSaved(video.id);
        String[] opts = new String[]{
                "Thêm vào danh sách đang phát",
                "Phát tiếp theo",
                saved ? "Bỏ khỏi Đã lưu" : "Lưu video",
                "Tải về (Video / Audio)",
                "Sao chép liên kết"
        };
        new AlertDialog.Builder(this)
                .setTitle(video.title)
                .setItems(opts, new DialogInterface.OnClickListener() {
                    @Override
                    @SuppressWarnings("deprecation")
                    public void onClick(DialogInterface dialog, int which) {
                        if (which == 0) {
                            engine.addToQueue(video);
                            Toast.makeText(WatchActivity.this, "Đã thêm vào danh sách đang phát", Toast.LENGTH_SHORT).show();
                        } else if (which == 1) {
                            engine.addPlayNext(video);
                            Toast.makeText(WatchActivity.this, "Sẽ phát tiếp theo", Toast.LENGTH_SHORT).show();
                        } else if (which == 2) {
                            boolean nowSaved = db.toggleSaved(video);
                            Toast.makeText(WatchActivity.this, nowSaved ? "Đã lưu video" : "Đã bỏ lưu", Toast.LENGTH_SHORT).show();
                        } else if (which == 3) {
                            MediaDownloadManager.showDownloadDialog(WatchActivity.this, video, null, activePlaylistName);
                        } else if (which == 4) {
                            ClipboardManager cm = (ClipboardManager) getSystemService(CLIPBOARD_SERVICE);
                            if (cm != null) cm.setText("https://youtu.be/" + video.id);
                            Toast.makeText(WatchActivity.this, "Đã sao chép liên kết", Toast.LENGTH_SHORT).show();
                        }
                    }
                }).show();
    }

    private void showQueueDialog() {
        final List<VideoModels.VideoItem> uq = engine.getUserQueue();
        int extra = 1; // "Thêm video hiện tại"
        if (!uq.isEmpty()) extra = 2; // + "Xóa hàng đợi"
        String[] labels = new String[uq.size() + extra];
        for (int i = 0; i < uq.size(); i++) {
            VideoModels.VideoItem v = uq.get(i);
            labels[i] = (i + 1) + ". " + v.title + (v.channel.length() > 0 ? (" — " + v.channel) : "");
        }
        final int idxAddCurrent = uq.size();
        labels[idxAddCurrent] = "+ Thêm video đang phát vào hàng đợi";
        final int idxClear = uq.size() + 1;
        if (!uq.isEmpty()) {
            labels[idxClear] = "Xóa toàn bộ hàng đợi";
        }
        new AlertDialog.Builder(this)
                .setTitle("Danh sách đang phát (" + uq.size() + ")")
                .setItems(labels, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        if (which < uq.size()) {
                            VideoModels.VideoItem chosen = uq.get(which);
                            engine.removeFromUserQueue(which);
                            loadAndPlay(chosen, engine.isAudioOnly());
                        } else if (which == idxAddCurrent) {
                            if (activeVideo != null) {
                                engine.addToQueue(activeVideo);
                                Toast.makeText(WatchActivity.this, "Đã thêm vào hàng đợi", Toast.LENGTH_SHORT).show();
                            }
                        } else if (!uq.isEmpty() && which == idxClear) {
                            engine.clearUserQueue();
                            Toast.makeText(WatchActivity.this, "Đã xóa hàng đợi", Toast.LENGTH_SHORT).show();
                        }
                    }
                })
                .setNegativeButton("Đóng", null)
                .show();
    }

    private void addWithGap(LinearLayout row, View child) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        lp.setMargins(0, 0, CompatUi.dp(this, 8), 0);
        row.addView(child, lp);
    }

    private TextView makePill(String text, int bg, int fg) {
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

    private void handleLaunchIntent(Intent intent) {
        if (intent == null) return;
        String id = intent.getStringExtra(EXTRA_ID);
        boolean reqAudioOnly = intent.getBooleanExtra(EXTRA_AUDIO_ONLY, false);
        String offlineUri = intent.getStringExtra(EXTRA_OFFLINE_URI);
        String plName = intent.getStringExtra(EXTRA_PLAYLIST_NAME);
        this.activePlaylistName = plName == null ? "" : plName;

        if (id == null || id.length() == 0) {
            // Re-attaching from Mini-Player or Notification
            VideoModels.VideoItem cur = engine.getCurrentVideo();
            if (cur != null) {
                activeVideo = cur;
                boundVideoId = cur.id;
                applyVideoHeader(cur);
            }
            bindDetails(engine.getCurrentDetails());
            return;
        }

        VideoModels.VideoItem item = new VideoModels.VideoItem(
                id,
                intent.getStringExtra(EXTRA_TITLE),
                intent.getStringExtra(EXTRA_CHANNEL),
                intent.getStringExtra(EXTRA_CHANNEL_ID),
                intent.getStringExtra(EXTRA_VIEWS),
                intent.getStringExtra(EXTRA_PUBLISHED),
                intent.getStringExtra(EXTRA_DURATION),
                intent.getStringExtra(EXTRA_THUMB),
                intent.getStringExtra(EXTRA_AVATAR),
                intent.getBooleanExtra(EXTRA_LIVE, false)
        );
        if (offlineUri != null && offlineUri.length() > 0) {
            this.isOfflineMode = true;
            this.relatedHasMore = false;
            this.relatedLoading = false;
            if (relatedLoadMoreBtn != null) relatedLoadMoreBtn.setVisibility(View.GONE);
            this.activeVideo = item;
            this.boundVideoId = item.id;
            applyVideoHeader(item);
            metaTv.setText("Phát offline" + (activePlaylistName.length() > 0 ? (" • " + activePlaylistName) : ""));
            EbutYouApp.get().getImageLoader().load(item.thumbnailUrl, audioBackdrop, 640);
            engine.startOfflineMedia(item, offlineUri, reqAudioOnly);
            final List<EbutDbHelper.DownloadedItem> siblings =
                    EbutYouApp.get().getDb().getDownloadedItems("all", activePlaylistName);
            List<VideoModels.VideoItem> relItems = new java.util.ArrayList<VideoModels.VideoItem>();
            for (int i = 0; i < siblings.size(); i++) {
                EbutDbHelper.DownloadedItem di = siblings.get(i);
                if (!di.videoId.equals(item.id)) {
                    relItems.add(new VideoModels.VideoItem(
                            di.videoId, di.title, di.channel, "",
                            (di.sizeBytes / (1024 * 1024)) + " MB", di.playlistName, di.quality,
                            "https://i.ytimg.com/vi/" + di.videoId + "/hqdefault.jpg", "", false));
                }
            }
            relatedAdapter.setItems(relItems);
            return;
        }
        this.isOfflineMode = false;
        this.relatedLoading = false;
        this.relatedPage = 1;
        this.relatedHasMore = true;
        this.lastRelatedLoadMs = 0L;
        if (engine.getCurrentVideo() != null && id.equals(engine.getCurrentVideo().id) && engine.isPrepared()) {
            activeVideo = engine.getCurrentVideo();
            boundVideoId = activeVideo.id;
            applyVideoHeader(activeVideo);
            bindDetails(engine.getCurrentDetails());
            if (reqAudioOnly) engine.setAudioOnly(true);
            return;
        }
        loadAndPlay(item, reqAudioOnly);
    }

    private void applyVideoHeader(VideoModels.VideoItem item) {
        if (item == null) return;
        titleTv.setText(item.title);
        pinnedTitleTv.setText(item.title);
        channelNameTv.setText(item.channel);
        bindChannelAvatar(item.channel, item.channelAvatarUrl);
        metaTv.setText(item.metaLine() + " • xem mô tả");
        updatePinnedSub();
    }

    private void bindChannelAvatar(String channelName, String avatarUrl) {
        if (channelAvatarWrap == null || channelAvatarInitial == null || channelAvatarImg == null) return;
        String ch = channelName == null ? "" : channelName;
        CompatUi.setCircleBg(channelAvatarWrap, CompatUi.avatarColorForName(ch));
        channelAvatarInitial.setText(ch.length() > 0 ? ch.substring(0, 1).toUpperCase(java.util.Locale.US) : "?");
        if (avatarUrl != null && avatarUrl.length() > 0) {
            channelAvatarImg.setVisibility(View.VISIBLE);
            EbutYouApp.get().getImageLoader().loadCircle(avatarUrl, channelAvatarImg, 96);
        } else {
            channelAvatarImg.setTag(null);
            channelAvatarImg.setImageBitmap(null);
            channelAvatarImg.setVisibility(View.GONE);
        }
    }

    private void updatePinnedSub() {
        String ch = activeVideo != null ? activeVideo.channel : "";
        VideoModels.StreamOption s = engine.getCurrentStream();
        String q = s != null ? (s.isAudioOnly ? "Audio" : (s.height > 0 ? (s.height + "p" + (s.height >= 720 ? " HD" : "")) : s.qualityLabel)) : "";
        String sub = ch;
        if (q.length() > 0) sub = sub.length() > 0 ? (sub + " • " + q) : q;
        pinnedSubTv.setText(sub);
    }

    private void loadAndPlay(final VideoModels.VideoItem item, final boolean audioOnlyMode) {
        final int seq = loadSeq.incrementAndGet();
        this.activeVideo = item;
        this.boundVideoId = item.id;
        this.boundDetailsId = "";
        this.descExpanded = false;
        this.relatedLoading = false;
        this.relatedPage = 1;
        this.relatedHasMore = true;
        this.lastRelatedLoadMs = 0L;
        if (relatedLoadMoreBtn != null) {
            relatedLoadMoreBtn.setVisibility(View.GONE);
        }
        descTv.setVisibility(View.GONE);
        applyVideoHeader(item);
        relatedList.setSelection(0);
        pinnedTitleBar.setVisibility(View.GONE);
        playerErrorTv.setVisibility(View.GONE);
        bufferSpinner.setVisibility(View.VISIBLE);
        EbutYouApp.get().getImageLoader().load(item.thumbnailUrl, audioBackdrop, 640);
        updateActionPills();
        engine.setPendingVideo(item);

        new Thread(new Runnable() {
            @Override public void run() {
                try {
                    final long tResolve = System.currentTimeMillis();
                    final VideoModels.VideoDetails details = EbutYouApp.get().getRepository().resolveVideoDetails(item);
                    Log.i("EbutPerf", "resolve " + item.id + " took " + (System.currentTimeMillis() - tResolve)
                            + "ms (src=" + details.sourceUsed + ", streams=" + details.streams.size() + ", rel=" + details.relatedVideos.size() + ")");
                    if (seq != loadSeq.get()) return;
                    EbutYouApp.get().getDb().recordWatch(details.video);
                    final VideoModels.StreamOption best = StreamSelector.selectBest(
                            details.streams, Build.VERSION.SDK_INT,
                            EbutYouApp.get().getPrefs().getDefaultQuality(),
                            audioOnlyMode);
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            if (seq != loadSeq.get()) return;
                            activeVideo = details.video;
                            boundVideoId = details.video.id;
                            engine.setDetails(details);
                            bindDetails(details);
                            if (best != null) {
                                engine.startStream(details.video, best, audioOnlyMode, 0);
                            } else {
                                bufferSpinner.setVisibility(View.GONE);
                                overlay.hideControls();
                                String reason = details.playabilityReason.length() > 0 ? details.playabilityReason : "Không tìm thấy luồng phát.";
                                playerErrorTv.setText(reason);
                                playerErrorTv.setVisibility(View.VISIBLE);
                            }
                        }
                    });
                    if (details.relatedVideos.isEmpty()) {
                        new Thread(new Runnable() {
                            @Override public void run() {
                                final com.caygao.ebutyou.api.InnerTubeParser.NextDetails nd =
                                        EbutYouApp.get().getRepository().fetchNextDetails(item.id);
                                if (seq != loadSeq.get()) return;
                                if (nd != null && !nd.relatedVideos.isEmpty()) {
                                    runOnUiThread(new Runnable() {
                                        @Override public void run() {
                                            if (seq != loadSeq.get()) return;
                                            if (activeVideo != null && item.id.equals(activeVideo.id)) {
                                                VideoModels.VideoDetails enriched = new VideoModels.VideoDetails(
                                                        details.video,
                                                        nd.description.length() > details.description.length() ? nd.description : details.description,
                                                        details.subscriberCount.length() > 0 ? details.subscriberCount : nd.subscriberCount,
                                                        details.streams, nd.relatedVideos, details.playabilityStatus,
                                                        details.playabilityReason, details.sourceUsed);
                                                engine.setDetails(enriched);
                                                bindDetails(enriched);
                                            }
                                        }
                                    });
                                } else {
                                    runOnUiThread(new Runnable() {
                                        @Override public void run() {
                                            if (seq == loadSeq.get() && relatedAdapter.getItems().size() < 5) {
                                                loadMoreRelatedVideos();
                                            }
                                        }
                                    });
                                }
                            }
                        }, "EbutNextAsync").start();
                    }
                } catch (final Throwable t) {
                    if (seq != loadSeq.get()) return;
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            if (seq != loadSeq.get()) return;
                            bufferSpinner.setVisibility(View.GONE);
                            playerErrorTv.setText("Lỗi tải video: " + t.getMessage());
                            playerErrorTv.setVisibility(View.VISIBLE);
                        }
                    });
                }
            }
        }, "EbutResolveVideo").start();
    }

    private void bindDetails(VideoModels.VideoDetails d) {
        if (d == null) return;
        boundDetailsId = d.video.id;
        boundVideoId = d.video.id;
        titleTv.setText(d.video.title);
        pinnedTitleTv.setText(d.video.title);
        channelNameTv.setText(d.video.channel);
        String mergedAvatar = (d.video.channelAvatarUrl != null && d.video.channelAvatarUrl.length() > 0)
                ? d.video.channelAvatarUrl
                : (activeVideo != null ? activeVideo.channelAvatarUrl : "");
        bindChannelAvatar(d.video.channel, mergedAvatar);
        subCountTv.setText(d.subscriberCount.length() > 0 ? d.subscriberCount : ("Nguồn: " + d.sourceUsed));
        metaTv.setText(d.video.metaLine() + (d.description.length() > 0 ? "  •  xem thêm" : ""));
        descTv.setText(d.description);
        relatedAdapter.setItems(d.relatedVideos);
        if (relatedLoadMoreBtn != null) {
            relatedLoadMoreBtn.setVisibility(!isOfflineMode && relatedHasMore ? View.VISIBLE : View.GONE);
            relatedLoadMoreBtn.setEnabled(true);
            relatedLoadMoreBtn.setText(I18n.tr("Tải thêm video đề xuất", "Load more related videos"));
        }
        EbutYouApp.get().getImageLoader().load(d.video.thumbnailUrl, audioBackdrop, 640);
        updateActionPills();
    }

    private void loadMoreRelatedVideos() {
        if (isOfflineMode || relatedLoading || !relatedHasMore || activeVideo == null) return;
        long now = System.currentTimeMillis();
        if (now - lastRelatedLoadMs < 1200L) return;
        final int nextPage = relatedPage + 1;
        if (nextPage > 15) {
            relatedHasMore = false;
            if (relatedLoadMoreBtn != null) relatedLoadMoreBtn.setVisibility(View.GONE);
            return;
        }
        lastRelatedLoadMs = now;
        relatedLoading = true;
        final int seq = loadSeq.get();
        final String curId = activeVideo.id;
        final String query = buildRelatedSeedQuery(activeVideo);
        if (relatedLoadMoreBtn != null) {
            relatedLoadMoreBtn.setVisibility(View.VISIBLE);
            relatedLoadMoreBtn.setEnabled(false);
            relatedLoadMoreBtn.setText(I18n.tr("Đang tải thêm...", "Loading more..."));
        }
        new Thread(new Runnable() {
            @Override public void run() {
                try {
                    VideoModels.FeedPage page = EbutYouApp.get().getRepository()
                            .searchVideos(query, "inv_p:" + nextPage);
                    final List<VideoModels.VideoItem> filtered = new java.util.ArrayList<VideoModels.VideoItem>();
                    for (int i = 0; i < page.items.size(); i++) {
                        VideoModels.VideoItem v = page.items.get(i);
                        if (v != null && !v.id.equals(curId)) {
                            filtered.add(v);
                        }
                    }
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            if (seq != loadSeq.get()) return;
                            relatedLoading = false;
                            int added = relatedAdapter.appendItems(filtered);
                            relatedPage = nextPage;
                            relatedHasMore = !filtered.isEmpty() && nextPage < 15 && (added > 0 || nextPage < 4);
                            if (relatedLoadMoreBtn != null) {
                                relatedLoadMoreBtn.setEnabled(true);
                                relatedLoadMoreBtn.setText(I18n.tr("Tải thêm video đề xuất", "Load more related videos"));
                                relatedLoadMoreBtn.setVisibility(relatedHasMore ? View.VISIBLE : View.GONE);
                            }
                        }
                    });
                } catch (Throwable ignored) {
                    runOnUiThread(new Runnable() {
                        @Override public void run() {
                            if (seq != loadSeq.get()) return;
                            relatedLoading = false;
                            if (relatedLoadMoreBtn != null) {
                                relatedLoadMoreBtn.setEnabled(true);
                                relatedLoadMoreBtn.setText(I18n.tr("Tải thêm video đề xuất", "Load more related videos"));
                            }
                        }
                    });
                }
            }
        }, "EbutRelatedMore").start();
    }

    private static String buildRelatedSeedQuery(VideoModels.VideoItem v) {
        String ch = v.channel == null ? "" : v.channel.trim();
        String[] words = v.title == null ? new String[0] : v.title.trim().split("\\s+");
        StringBuilder ts = new StringBuilder();
        int count = 0;
        for (int i = 0; i < words.length && count < 4; i++) {
            if (words[i].length() >= 2) {
                if (ts.length() > 0) ts.append(' ');
                ts.append(words[i]);
                count++;
            }
        }
        if (ch.length() > 0 && ts.length() > 0) return ch + " " + ts.toString();
        if (ch.length() > 0) return ch;
        if (ts.length() > 0) return ts.toString();
        return "nhạc acoustic chill việt nam";
    }

    private void updateActionPills() {
        if (activeVideo == null) return;
        EbutDbHelper db = EbutYouApp.get().getDb();
        boolean saved = db.isSaved(activeVideo.id);
        saveBtn.setText(saved ? "Đã lưu" : "Lưu");
        CompatUi.setRoundedBg(saveBtn, saved ? theme.accentRed : theme.chipBg, 16f, 0, 0);
        saveBtn.setTextColor(saved ? Color.WHITE : theme.textPrimary);

        String chKey = activeVideo.channelId.length() > 0 ? activeVideo.channelId : activeVideo.channel;
        boolean subbed = db.isSubscribed(chKey);
        subBtn.setText(subbed ? "Đã theo dõi" : "Theo dõi");
        CompatUi.setRoundedBg(subBtn, subbed ? theme.chipBg : theme.chipActiveBg, 16f, 0, 0);
        subBtn.setTextColor(subbed ? theme.textPrimary : theme.chipActiveText);

        boolean aOnly = engine.isAudioOnly();
        audioBtn.setText(aOnly ? "Đang nghe nền" : "Nghe nền");
        CompatUi.setRoundedBg(audioBtn, aOnly ? theme.accentRed : theme.chipBg, 16f, 0, 0);
        audioBtn.setTextColor(aOnly ? Color.WHITE : theme.textPrimary);

        int qSize = engine.getUserQueueSize();
        String qText = qSize > 0 ? ("Hàng đợi (" + qSize + ")") : "Hàng đợi";
        queueBtn.setText(qText);
        CompatUi.setRoundedBg(queueBtn, qSize > 0 ? theme.accentRed : theme.chipBg, 16f, 0, 0);
        queueBtn.setTextColor(qSize > 0 ? Color.WHITE : theme.textPrimary);
        if (pinnedQueueBadge != null) {
            pinnedQueueBadge.setText(qText);
            CompatUi.setRoundedBg(pinnedQueueBadge, qSize > 0 ? theme.accentRed : theme.chipBg, 16f, 0, 0);
            pinnedQueueBadge.setTextColor(qSize > 0 ? Color.WHITE : theme.textPrimary);
        }

        VideoModels.StreamOption s = engine.getCurrentStream();
        if (s != null) {
            if (s.isAudioOnly) {
                qualityBtn.setText(s.displayLabel().replace("Audio ", ""));
            } else if (s.height > 0) {
                qualityBtn.setText(s.height + "p" + (s.height >= 720 ? " HD" : ""));
            } else {
                qualityBtn.setText(s.qualityLabel.length() > 0 ? s.qualityLabel : "MP4");
            }
        } else {
            qualityBtn.setText("Chất lượng");
        }
        updatePinnedSub();
    }

    private int calc16x9Height() {
        int w = CompatUi.getScreenWidthPx(this);
        int h = Math.round(w * 9f / 16f);
        int maxH = Math.round(CompatUi.getScreenHeightPx(this) * 0.42f);
        return Math.min(h, maxH);
    }

    private void updatePlayerHeight() {
        LinearLayout.LayoutParams lp = (LinearLayout.LayoutParams) playerBox.getLayoutParams();
        if (fullscreen) {
            lp.width = ViewGroup.LayoutParams.MATCH_PARENT;
            lp.height = ViewGroup.LayoutParams.MATCH_PARENT;
            belowPlayer.setVisibility(View.GONE);
        } else {
            lp.width = ViewGroup.LayoutParams.MATCH_PARENT;
            lp.height = calc16x9Height();
            belowPlayer.setVisibility(View.VISIBLE);
        }
        playerBox.setLayoutParams(lp);
        applyVideoAspectRatio();
    }

    private void applyVideoAspectRatio() {
        if (playerBox == null || surfaceView == null) return;
        int boxW = playerBox.getWidth();
        int boxH = playerBox.getHeight();
        if (boxW <= 0 || boxH <= 0) return;
        int[] fit = VideoModels.fitAspectRatio(boxW, boxH, engine.getVideoWidth(), engine.getVideoHeight());
        if (fit[0] == lastSurfaceW && fit[1] == lastSurfaceH) return;
        lastSurfaceW = fit[0];
        lastSurfaceH = fit[1];
        FrameLayout.LayoutParams slp = (FrameLayout.LayoutParams) surfaceView.getLayoutParams();
        if (slp == null) {
            slp = new FrameLayout.LayoutParams(fit[0], fit[1], Gravity.CENTER);
        } else {
            slp.width = fit[0];
            slp.height = fit[1];
            slp.gravity = Gravity.CENTER;
        }
        surfaceView.setLayoutParams(slp);
    }

    private void setFullscreenMode(boolean fs) {
        this.fullscreen = fs;
        if (fs) {
            getWindow().addFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
            setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
        } else {
            getWindow().clearFlags(WindowManager.LayoutParams.FLAG_FULLSCREEN);
            setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED);
        }
        updatePlayerHeight();
    }

    @Override
    public void onStateChanged() {
        VideoModels.VideoItem cur = engine.getCurrentVideo();
        if (cur != null && !cur.id.equals(boundVideoId)) {
            activeVideo = cur;
            boundVideoId = cur.id;
            boundDetailsId = "";
            applyVideoHeader(cur);
            relatedList.setSelection(0);
            pinnedTitleBar.setVisibility(View.GONE);
            EbutYouApp.get().getImageLoader().load(cur.thumbnailUrl, audioBackdrop, 640);
        }
        VideoModels.VideoDetails det = engine.getCurrentDetails();
        if (det != null && activeVideo != null && det.video.id.equals(activeVideo.id)
                && !det.video.id.equals(boundDetailsId)) {
            bindDetails(det);
        }

        bufferSpinner.setVisibility(engine.isPreparing() ? View.VISIBLE : View.GONE);
        audioBackdrop.setVisibility(engine.isAudioOnly() ? View.VISIBLE : View.GONE);
        surfaceView.setVisibility(engine.isAudioOnly() ? View.INVISIBLE : View.VISIBLE);
        applyVideoAspectRatio();

        // Zero ghost error banners: ONLY show error when nothing is playing, prepared, or preparing!
        String err = engine.getLastError();
        if (!engine.isPlaying() && !engine.isPrepared() && !engine.isPreparing() && err.length() > 0) {
            overlay.hideControls();
            playerErrorTv.setText(err);
            playerErrorTv.setVisibility(View.VISIBLE);
        } else {
            playerErrorTv.setVisibility(View.GONE);
        }
        updateActionPills();
        syncOverlay();
    }

    private void syncOverlay() {
        VideoModels.StreamOption s = engine.getCurrentStream();
        String q = s != null ? (s.isAudioOnly ? "Audio" : (s.height > 0 ? (s.height + "p") : s.qualityLabel)) : "360p";
        overlay.updateState(
                engine.isPlaying(),
                engine.isAudioOnly(),
                q,
                engine.getCurrentPositionMs(),
                engine.getDurationMs(),
                engine.getBufferPercent()
        );
    }

    @Override public void surfaceCreated(SurfaceHolder holder) {
        Log.i("EbutPerf", "surfaceCreated pos=" + engine.getCurrentPositionMs() + "ms");
        engine.setSurfaceHolder(holder);
    }
    @Override public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        // Avoid redundant re-attach that causes NuPlayer rewind on re-open
    }
    @Override public void surfaceDestroyed(SurfaceHolder holder) {
        Log.i("EbutPerf", "surfaceDestroyed pos=" + engine.getCurrentPositionMs() + "ms");
        engine.detachSurfaceHolder(holder);
    }

    @Override public void onMinimize() { finish(); }
    @Override public void onToggleAudioOnly() {
        boolean next = !engine.isAudioOnly();
        engine.setAudioOnly(next);
        Toast.makeText(this, next ? "Đã bật chế độ Nghe nền tiết kiệm pin" : "Đã bật lại hình ảnh", Toast.LENGTH_SHORT).show();
    }
    @Override public void onToggleFullscreen() { setFullscreenMode(!fullscreen); }
    @Override public void onPlayPause() { engine.togglePlayPause(); }
    @Override public void onPrev() { engine.seekTo(0); }
    @Override public void onNext() {
        VideoModels.VideoItem next = engine.consumeNextVideo();
        if (next != null) loadAndPlay(next, engine.isAudioOnly());
    }
    @Override public void onSeekTo(int ms) { engine.seekTo(ms); }
    @Override public void onSeekBy(int deltaMs) { engine.seekBy(deltaMs); }

    @Override
    public void onPickQuality() {
        VideoModels.VideoDetails d = engine.getCurrentDetails();
        if (d == null || d.streams.isEmpty()) {
            Toast.makeText(this, "Chưa có danh sách chất lượng", Toast.LENGTH_SHORT).show();
            return;
        }
        final List<VideoModels.StreamOption> list =
                StreamSelector.dedupeForPicker(d.streams, Build.VERSION.SDK_INT, engine.prefersProxyStreams());
        VideoModels.StreamOption cur = engine.getCurrentStream();
        String[] labels = new String[list.size()];
        for (int i = 0; i < list.size(); i++) {
            VideoModels.StreamOption s = list.get(i);
            boolean active = cur != null && s.isAudioOnly == cur.isAudioOnly
                    && s.height == cur.height && s.itag == cur.itag;
            labels[i] = (active ? "✓ " : "") + s.displayLabel();
        }
        new AlertDialog.Builder(this)
                .setTitle("Chọn chất lượng phát")
                .setItems(labels, new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        VideoModels.StreamOption chosen = list.get(which);
                        int curPos = engine.getCurrentPositionMs();
                        engine.startStream(activeVideo, chosen, chosen.isAudioOnly, curPos);
                    }
                }).show();
    }
}
