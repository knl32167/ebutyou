package com.caygao.ebutyou.ui;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.RectF;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewParent;

/**
 * Custom pure-Canvas YouTube-style SeekBar (API 10 -> API 36).
 * Guarantees a razor-thin 2.5dp idle / 4dp dragging track with crisp red thumb
 * across every Android version (immune to Android 12 SeekBar drawable stretching).
 */
public final class YouTubeSeekBarView extends View {
    public interface OnScrubListener {
        void onScrubStart();
        void onScrubMove(int progress);
        void onScrubEnd(int progress);
    }

    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final RectF rect = new RectF();
    private int max = 1000;
    private int progress = 0;
    private int secondaryProgress = 0;
    private boolean dragging = false;
    private OnScrubListener listener;

    public YouTubeSeekBarView(Context ctx) {
        super(ctx);
        setFocusable(true);
    }

    public void setMax(int max) {
        this.max = Math.max(1, max);
        invalidate();
    }

    public void setProgress(int p) {
        this.progress = clamp(p);
        invalidate();
    }

    public void setSecondaryProgress(int p) {
        this.secondaryProgress = clamp(p);
        invalidate();
    }

    public int getProgress() {
        return progress;
    }

    public void setListener(OnScrubListener listener) {
        this.listener = listener;
    }

    @Override
    protected void onMeasure(int widthMeasureSpec, int heightMeasureSpec) {
        int desiredH = CompatUi.dp(getContext(), 28);
        int w = resolveSize(CompatUi.dp(getContext(), 200), widthMeasureSpec);
        int h = resolveSize(desiredH, heightMeasureSpec);
        setMeasuredDimension(w, h);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        super.onDraw(canvas);
        float w = getWidth();
        float h = getHeight();
        if (w <= 0 || h <= 0) return;

        float padH = CompatUi.dp(getContext(), 8);
        float usableW = Math.max(1f, w - padH * 2f);
        float cy = h / 2f;
        float trackH = CompatUi.dp(getContext(), dragging ? 4.0f : 2.5f);
        float top = cy - trackH / 2f;
        float bot = cy + trackH / 2f;
        float r = trackH / 2f;

        // 1. Background rail (#55FFFFFF)
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(Color.argb(90, 255, 255, 255));
        rect.set(padH, top, padH + usableW, bot);
        canvas.drawRoundRect(rect, r, r, paint);

        // 2. Buffered progress (#99FFFFFF)
        float secFrac = (float) secondaryProgress / (float) max;
        if (secFrac > 0f) {
            paint.setColor(Color.argb(150, 255, 255, 255));
            rect.set(padH, top, padH + usableW * secFrac, bot);
            canvas.drawRoundRect(rect, r, r, paint);
        }

        // 3. Active played bar (#FF0033)
        float frac = (float) progress / (float) max;
        float thumbX = padH + usableW * frac;
        if (frac > 0f) {
            paint.setColor(Color.parseColor("#FF0033"));
            rect.set(padH, top, thumbX, bot);
            canvas.drawRoundRect(rect, r, r, paint);
        }

        // 4. Crisp circular thumb (11dp idle, 15dp dragging)
        float thumbR = CompatUi.dp(getContext(), dragging ? 7.5f : 5.5f);
        paint.setColor(Color.parseColor("#FF0033"));
        canvas.drawCircle(thumbX, cy, thumbR, paint);
    }

    @Override
    public boolean onTouchEvent(MotionEvent event) {
        if (!isEnabled()) return false;
        int action = event.getAction();
        switch (action) {
            case MotionEvent.ACTION_DOWN: {
                dragging = true;
                ViewParent parent = getParent();
                if (parent != null) parent.requestDisallowInterceptTouchEvent(true);
                progress = progressForX(event.getX());
                invalidate();
                if (listener != null) listener.onScrubStart();
                if (listener != null) listener.onScrubMove(progress);
                return true;
            }
            case MotionEvent.ACTION_MOVE: {
                if (dragging) {
                    progress = progressForX(event.getX());
                    invalidate();
                    if (listener != null) listener.onScrubMove(progress);
                    return true;
                }
                break;
            }
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL: {
                if (dragging) {
                    dragging = false;
                    progress = progressForX(event.getX());
                    invalidate();
                    if (listener != null) listener.onScrubEnd(progress);
                    return true;
                }
                break;
            }
            default:
                break;
        }
        return super.onTouchEvent(event);
    }

    private int progressForX(float x) {
        float padH = CompatUi.dp(getContext(), 8);
        float usableW = Math.max(1f, getWidth() - padH * 2f);
        float frac = (x - padH) / usableW;
        if (frac < 0f) frac = 0f;
        if (frac > 1f) frac = 1f;
        return Math.round(frac * max);
    }

    private int clamp(int v) {
        if (v < 0) return 0;
        if (v > max) return max;
        return v;
    }
}
