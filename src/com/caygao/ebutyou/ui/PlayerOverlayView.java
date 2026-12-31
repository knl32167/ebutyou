package com.caygao.ebutyou.ui;

import android.content.Context;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Handler;
import android.os.Looper;
import android.view.GestureDetector;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.TextView;

import com.caygao.ebutyou.api.InnerTubeParser;

/**
 * YouTube-style video player overlay: tap toggle, double-tap left/right -10s/+10s seek,
 * Play/Pause/Prev/Next, red SeekBar, Audio-Only toggle, Quality chip, Fullscreen toggle.
 */
public final class PlayerOverlayView extends FrameLayout {
    public interface ControlsListener {
        void onMinimize();
        void onToggleAudioOnly();
        void onPickQuality();
        void onToggleFullscreen();
        void onPlayPause();
        void onPrev();
        void onNext();
        void onSeekTo(int ms);
        void onSeekBy(int deltaMs);
    }

    private final ControlsListener listener;
    private final LinearLayout controlsLayer;
    private final EbutIcons.IconView playPauseIcon;
    private final EbutIcons.IconView audioIcon;
    private final TextView qualityChip;
    private final TextView timeLabel;
    private final YouTubeSeekBarView seekBar;
    private final TextView seekToast;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable hideRunnable = new Runnable() {
        @Override public void run() { hideControls(); }
    };

    private boolean controlsVisible = true;
    private boolean userSeeking = false;
    private int durationMs = 0;

    public PlayerOverlayView(Context ctx, ControlsListener listener) {
        super(ctx);
        this.listener = listener;

        // Touch layer for single-tap show/hide & double-tap -10s/+10s
        final GestureDetector detector = new GestureDetector(ctx, new GestureDetector.SimpleOnGestureListener() {
            @Override
            public boolean onSingleTapConfirmed(MotionEvent e) {
                toggleControls();
                return true;
            }

            @Override
            public boolean onDoubleTap(MotionEvent e) {
                int w = getWidth();
                if (w > 0 && PlayerOverlayView.this.listener != null) {
                    if (e.getX() < w * 0.4f) {
                        PlayerOverlayView.this.listener.onSeekBy(-10000);
                        flashSeekToast("<< -10 giây", Gravity.LEFT | Gravity.CENTER_VERTICAL);
                    } else if (e.getX() > w * 0.6f) {
                        PlayerOverlayView.this.listener.onSeekBy(10000);
                        flashSeekToast("+10 giây >>", Gravity.RIGHT | Gravity.CENTER_VERTICAL);
                    } else {
                        PlayerOverlayView.this.listener.onPlayPause();
                    }
                }
                return true;
            }
        });
        setOnTouchListener(new OnTouchListener() {
            @Override public boolean onTouch(View v, MotionEvent event) {
                detector.onTouchEvent(event);
                return true;
            }
        });

        controlsLayer = new LinearLayout(ctx);
        controlsLayer.setOrientation(LinearLayout.VERTICAL);
        controlsLayer.setBackgroundColor(Color.argb(120, 0, 0, 0));

        // Top bar
        LinearLayout topBar = new LinearLayout(ctx);
        topBar.setOrientation(LinearLayout.HORIZONTAL);
        topBar.setGravity(Gravity.CENTER_VERTICAL);
        topBar.setPadding(CompatUi.dp(ctx, 8), CompatUi.dp(ctx, 6), CompatUi.dp(ctx, 8), 0);

        EbutIcons.IconView minBtn = makeIconBtn(ctx, EbutIcons.CHEVRON_DOWN, Color.WHITE, 38);
        minBtn.setOnClickListener(new OnClickListener() {
            @Override public void onClick(View v) { if (PlayerOverlayView.this.listener != null) PlayerOverlayView.this.listener.onMinimize(); }
        });
        topBar.addView(minBtn);

        topBar.addView(new View(ctx), new LinearLayout.LayoutParams(0, 1, 1f));

        audioIcon = makeIconBtn(ctx, EbutIcons.HEADPHONES, Color.WHITE, 36);
        audioIcon.setOnClickListener(new OnClickListener() {
            @Override public void onClick(View v) { if (PlayerOverlayView.this.listener != null) PlayerOverlayView.this.listener.onToggleAudioOnly(); }
        });
        topBar.addView(audioIcon);

        qualityChip = new TextView(ctx);
        qualityChip.setText("360p");
        qualityChip.setTextColor(Color.WHITE);
        qualityChip.setTextSize(11.5f);
        qualityChip.setTypeface(Typeface.DEFAULT_BOLD);
        qualityChip.setPadding(CompatUi.dp(ctx, 8), CompatUi.dp(ctx, 4), CompatUi.dp(ctx, 8), CompatUi.dp(ctx, 4));
        CompatUi.setRoundedBg(qualityChip, Color.argb(150, 30, 30, 30), 12f, Color.argb(90, 255, 255, 255), 1f);
        qualityChip.setOnClickListener(new OnClickListener() {
            @Override public void onClick(View v) { if (PlayerOverlayView.this.listener != null) PlayerOverlayView.this.listener.onPickQuality(); }
        });
        LinearLayout.LayoutParams qLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        qLp.setMargins(CompatUi.dp(ctx, 6), 0, CompatUi.dp(ctx, 4), 0);
        topBar.addView(qualityChip, qLp);
        controlsLayer.addView(topBar);

        // Center playback buttons
        LinearLayout centerBar = new LinearLayout(ctx);
        centerBar.setOrientation(LinearLayout.HORIZONTAL);
        centerBar.setGravity(Gravity.CENTER);
        EbutIcons.IconView prevBtn = makeIconBtn(ctx, EbutIcons.PREV, Color.WHITE, 44);
        prevBtn.setOnClickListener(new OnClickListener() {
            @Override public void onClick(View v) { if (PlayerOverlayView.this.listener != null) PlayerOverlayView.this.listener.onPrev(); }
        });
        playPauseIcon = makeIconBtn(ctx, EbutIcons.PLAY, Color.WHITE, 56);
        CompatUi.setCircleBg(playPauseIcon, Color.argb(140, 0, 0, 0));
        playPauseIcon.setPadding(CompatUi.dp(ctx, 10), CompatUi.dp(ctx, 10), CompatUi.dp(ctx, 10), CompatUi.dp(ctx, 10));
        playPauseIcon.setOnClickListener(new OnClickListener() {
            @Override public void onClick(View v) {
                if (PlayerOverlayView.this.listener != null) PlayerOverlayView.this.listener.onPlayPause();
                scheduleAutoHide();
            }
        });
        EbutIcons.IconView nextBtn = makeIconBtn(ctx, EbutIcons.NEXT, Color.WHITE, 44);
        nextBtn.setOnClickListener(new OnClickListener() {
            @Override public void onClick(View v) { if (PlayerOverlayView.this.listener != null) PlayerOverlayView.this.listener.onNext(); }
        });
        centerBar.addView(prevBtn);
        LinearLayout.LayoutParams ppLp = new LinearLayout.LayoutParams(CompatUi.dp(ctx, 56), CompatUi.dp(ctx, 56));
        ppLp.setMargins(CompatUi.dp(ctx, 28), 0, CompatUi.dp(ctx, 28), 0);
        centerBar.addView(playPauseIcon, ppLp);
        centerBar.addView(nextBtn);
        controlsLayer.addView(centerBar, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        // Bottom time + seek + fullscreen
        LinearLayout bottomBar = new LinearLayout(ctx);
        bottomBar.setOrientation(LinearLayout.VERTICAL);
        bottomBar.setPadding(CompatUi.dp(ctx, 12), 0, CompatUi.dp(ctx, 8), CompatUi.dp(ctx, 4));

        LinearLayout metaRow = new LinearLayout(ctx);
        metaRow.setOrientation(LinearLayout.HORIZONTAL);
        metaRow.setGravity(Gravity.CENTER_VERTICAL);
        timeLabel = new TextView(ctx);
        timeLabel.setText("0:00 / 0:00");
        timeLabel.setTextColor(Color.WHITE);
        timeLabel.setTextSize(12f);
        timeLabel.setTypeface(Typeface.DEFAULT_BOLD);
        metaRow.addView(timeLabel, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        EbutIcons.IconView fsBtn = makeIconBtn(ctx, EbutIcons.FULLSCREEN, Color.WHITE, 34);
        fsBtn.setOnClickListener(new OnClickListener() {
            @Override public void onClick(View v) { if (PlayerOverlayView.this.listener != null) PlayerOverlayView.this.listener.onToggleFullscreen(); }
        });
        metaRow.addView(fsBtn);
        bottomBar.addView(metaRow);

        seekBar = new YouTubeSeekBarView(ctx);
        seekBar.setMax(1000);
        seekBar.setListener(new YouTubeSeekBarView.OnScrubListener() {
            @Override public void onScrubStart() {
                userSeeking = true;
                handler.removeCallbacks(hideRunnable);
            }
            @Override public void onScrubMove(int progress) {
                if (durationMs > 0) {
                    int pos = (int) ((long) durationMs * progress / 1000L);
                    timeLabel.setText(formatClock(pos) + " / " + formatClock(durationMs));
                }
            }
            @Override public void onScrubEnd(int progress) {
                userSeeking = false;
                if (durationMs > 0 && PlayerOverlayView.this.listener != null) {
                    int pos = (int) ((long) durationMs * progress / 1000L);
                    PlayerOverlayView.this.listener.onSeekTo(pos);
                }
                scheduleAutoHide();
            }
        });
        bottomBar.addView(seekBar, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(ctx, 28)));
        controlsLayer.addView(bottomBar);

        addView(controlsLayer, new LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));

        seekToast = new TextView(ctx);
        seekToast.setTextColor(Color.WHITE);
        seekToast.setTextSize(13f);
        seekToast.setTypeface(Typeface.DEFAULT_BOLD);
        seekToast.setPadding(CompatUi.dp(ctx, 12), CompatUi.dp(ctx, 6), CompatUi.dp(ctx, 12), CompatUi.dp(ctx, 6));
        CompatUi.setRoundedBg(seekToast, Color.argb(190, 0, 0, 0), 16f, 0, 0);
        seekToast.setVisibility(View.GONE);
        addView(seekToast, new LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT));

        scheduleAutoHide();
    }

    public void updateState(boolean playing, boolean audioOnly, String qualityLabel, int posMs, int durMs, int bufferPct) {
        playPauseIcon.setIcon(playing ? EbutIcons.PAUSE : EbutIcons.PLAY, Color.WHITE);
        audioIcon.setColor(audioOnly ? Color.parseColor("#FF0033") : Color.WHITE);
        if (qualityLabel != null && qualityLabel.length() > 0) {
            qualityChip.setText(qualityLabel);
        }
        this.durationMs = Math.max(0, durMs);
        if (!userSeeking) {
            if (durMs > 0) {
                int p = (int) ((long) posMs * 1000L / durMs);
                seekBar.setProgress(Math.max(0, Math.min(1000, p)));
                seekBar.setSecondaryProgress(Math.max(0, Math.min(1000, bufferPct * 10)));
            } else {
                seekBar.setProgress(0);
            }
            timeLabel.setText(formatClock(posMs) + " / " + formatClock(durMs));
        }
    }

    private static String formatClock(int ms) {
        if (ms <= 0) return "0:00";
        String s = InnerTubeParser.formatDuration(ms / 1000);
        return s.length() > 0 ? s : "0:00";
    }

    public void showControls() {
        controlsVisible = true;
        controlsLayer.setVisibility(View.VISIBLE);
        scheduleAutoHide();
    }

    public void hideControls() {
        controlsVisible = false;
        controlsLayer.setVisibility(View.GONE);
    }

    private void toggleControls() {
        if (controlsVisible) hideControls();
        else showControls();
    }

    private void scheduleAutoHide() {
        handler.removeCallbacks(hideRunnable);
        handler.postDelayed(hideRunnable, 3500L);
    }

    private void flashSeekToast(String msg, int gravity) {
        LayoutParams lp = new LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, gravity);
        lp.setMargins(CompatUi.dp(getContext(), 20), 0, CompatUi.dp(getContext(), 20), 0);
        seekToast.setLayoutParams(lp);
        seekToast.setText(msg);
        seekToast.setVisibility(View.VISIBLE);
        handler.postDelayed(new Runnable() {
            @Override public void run() { seekToast.setVisibility(View.GONE); }
        }, 750L);
    }

    private static EbutIcons.IconView makeIconBtn(Context ctx, int type, int color, int sizeDp) {
        EbutIcons.IconView iv = new EbutIcons.IconView(ctx, type, color);
        int sz = CompatUi.dp(ctx, sizeDp);
        iv.setLayoutParams(new LinearLayout.LayoutParams(sz, sz));
        int p = CompatUi.dp(ctx, 6);
        iv.setPadding(p, p, p, p);
        return iv;
    }
}
