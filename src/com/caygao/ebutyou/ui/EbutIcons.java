package com.caygao.ebutyou.ui;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.RectF;
import android.view.View;

/**
 * Pure Canvas vector icons — zero missing glyphs/tofu on Android 2.3.3 Gingerbread & KitKat.
 */
public final class EbutIcons {
    public static final int LOGO_BADGE = 1;
    public static final int SEARCH = 2;
    public static final int SETTINGS = 3;
    public static final int ACCOUNT = 4;
    public static final int HOME = 5;
    public static final int EXPLORE = 6;
    public static final int SAVED = 7;
    public static final int LIBRARY = 8;
    public static final int PLAY = 9;
    public static final int PAUSE = 10;
    public static final int NEXT = 11;
    public static final int PREV = 12;
    public static final int FULLSCREEN = 13;
    public static final int CLOSE = 14;
    public static final int BACK = 15;
    public static final int HEADPHONES = 16;
    public static final int HEART = 17;
    public static final int HEART_FILLED = 18;
    public static final int CHEVRON_DOWN = 19;
    public static final int SHARE = 20;
    public static final int DOTS = 21;
    public static final int REFRESH = 22;

    private EbutIcons() {}

    public static final class IconView extends View {
        private int type;
        private int color;
        private boolean showDot = false;
        private int dotColor = Color.parseColor("#2ECC71");
        private final Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final Path path = new Path();
        private final RectF rect = new RectF();

        public IconView(Context ctx, int type, int color) {
            super(ctx);
            this.type = type;
            this.color = color;
        }

        public void setIcon(int type, int color) {
            this.type = type;
            this.color = color;
            invalidate();
        }

        public void setColor(int color) {
            this.color = color;
            invalidate();
        }

        public void setStatusDot(boolean show, int dotColor) {
            this.showDot = show;
            this.dotColor = dotColor;
            invalidate();
        }

        @Override
        protected void onDraw(Canvas c) {
            super.onDraw(c);
            float w = getWidth();
            float h = getHeight();
            if (w <= 0 || h <= 0) return;
            float s = Math.min(w, h);
            float cx = w / 2f;
            float cy = h / 2f;
            float stroke = Math.max(1.8f, s * 0.085f);

            p.reset();
            p.setAntiAlias(true);
            p.setColor(color);
            p.setStrokeCap(Paint.Cap.ROUND);
            p.setStrokeJoin(Paint.Join.ROUND);

            switch (type) {
                case LOGO_BADGE: {
                    p.setStyle(Paint.Style.FILL);
                    p.setColor(Color.parseColor("#FF0033"));
                    float bw = w * 0.92f;
                    float bh = h * 0.86f;
                    rect.set(cx - bw / 2f, cy - bh / 2f, cx + bw / 2f, cy + bh / 2f);
                    c.drawRoundRect(rect, bh * 0.28f, bh * 0.28f, p);
                    p.setColor(Color.WHITE);
                    path.reset();
                    float tw = bh * 0.34f;
                    path.moveTo(cx - tw * 0.42f, cy - tw * 0.58f);
                    path.lineTo(cx - tw * 0.42f, cy + tw * 0.58f);
                    path.lineTo(cx + tw * 0.65f, cy);
                    path.close();
                    c.drawPath(path, p);
                    break;
                }
                case SEARCH: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    float r = s * 0.24f;
                    c.drawCircle(cx - s * 0.06f, cy - s * 0.06f, r, p);
                    c.drawLine(cx + r * 0.52f, cy + r * 0.52f, cx + s * 0.32f, cy + s * 0.32f, p);
                    break;
                }
                case SETTINGS: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke * 0.95f);
                    c.drawCircle(cx, cy, s * 0.14f, p);
                    c.drawCircle(cx, cy, s * 0.27f, p);
                    for (int i = 0; i < 8; i++) {
                        double a = i * Math.PI / 4.0;
                        float x1 = cx + (float) (Math.cos(a) * s * 0.27f);
                        float y1 = cy + (float) (Math.sin(a) * s * 0.27f);
                        float x2 = cx + (float) (Math.cos(a) * s * 0.36f);
                        float y2 = cy + (float) (Math.sin(a) * s * 0.36f);
                        c.drawLine(x1, y1, x2, y2, p);
                    }
                    break;
                }
                case ACCOUNT: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    c.drawCircle(cx, cy, s * 0.34f, p);
                    c.drawCircle(cx, cy - s * 0.08f, s * 0.11f, p);
                    rect.set(cx - s * 0.20f, cy + s * 0.09f, cx + s * 0.20f, cy + s * 0.38f);
                    c.drawArc(rect, 195f, 150f, false, p);
                    break;
                }
                case HOME: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    path.reset();
                    path.moveTo(cx, cy - s * 0.32f);
                    path.lineTo(cx + s * 0.32f, cy - s * 0.04f);
                    path.lineTo(cx + s * 0.24f, cy - s * 0.04f);
                    path.lineTo(cx + s * 0.24f, cy + s * 0.30f);
                    path.lineTo(cx + s * 0.08f, cy + s * 0.30f);
                    path.lineTo(cx + s * 0.08f, cy + s * 0.10f);
                    path.lineTo(cx - s * 0.08f, cy + s * 0.10f);
                    path.lineTo(cx - s * 0.08f, cy + s * 0.30f);
                    path.lineTo(cx - s * 0.24f, cy + s * 0.30f);
                    path.lineTo(cx - s * 0.24f, cy - s * 0.04f);
                    path.lineTo(cx - s * 0.32f, cy - s * 0.04f);
                    path.close();
                    c.drawPath(path, p);
                    break;
                }
                case EXPLORE: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    c.drawCircle(cx, cy, s * 0.33f, p);
                    path.reset();
                    path.moveTo(cx + s * 0.16f, cy - s * 0.16f);
                    path.lineTo(cx + s * 0.05f, cy + s * 0.05f);
                    path.lineTo(cx - s * 0.16f, cy + s * 0.16f);
                    path.lineTo(cx - s * 0.05f, cy - s * 0.05f);
                    path.close();
                    p.setStyle(Paint.Style.FILL);
                    c.drawPath(path, p);
                    break;
                }
                case SAVED: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    path.reset();
                    path.moveTo(cx - s * 0.22f, cy - s * 0.30f);
                    path.lineTo(cx + s * 0.22f, cy - s * 0.30f);
                    path.lineTo(cx + s * 0.22f, cy + s * 0.32f);
                    path.lineTo(cx, cy + s * 0.14f);
                    path.lineTo(cx - s * 0.22f, cy + s * 0.32f);
                    path.close();
                    c.drawPath(path, p);
                    break;
                }
                case LIBRARY: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    c.drawRect(cx - s * 0.24f, cy - s * 0.30f, cx + s * 0.30f, cy + s * 0.18f, p);
                    c.drawLine(cx - s * 0.32f, cy - s * 0.18f, cx - s * 0.32f, cy + s * 0.30f, p);
                    c.drawLine(cx - s * 0.32f, cy + s * 0.30f, cx + s * 0.18f, cy + s * 0.30f, p);
                    p.setStyle(Paint.Style.FILL);
                    path.reset();
                    path.moveTo(cx - s * 0.04f, cy - s * 0.16f);
                    path.lineTo(cx - s * 0.04f, cy + s * 0.06f);
                    path.lineTo(cx + s * 0.14f, cy - s * 0.05f);
                    path.close();
                    c.drawPath(path, p);
                    break;
                }
                case PLAY: {
                    p.setStyle(Paint.Style.FILL);
                    path.reset();
                    path.moveTo(cx - s * 0.18f, cy - s * 0.28f);
                    path.lineTo(cx - s * 0.18f, cy + s * 0.28f);
                    path.lineTo(cx + s * 0.28f, cy);
                    path.close();
                    c.drawPath(path, p);
                    break;
                }
                case PAUSE: {
                    p.setStyle(Paint.Style.FILL);
                    float bw = s * 0.15f;
                    float bh = s * 0.54f;
                    c.drawRect(cx - s * 0.21f, cy - bh / 2f, cx - s * 0.21f + bw, cy + bh / 2f, p);
                    c.drawRect(cx + s * 0.06f, cy - bh / 2f, cx + s * 0.06f + bw, cy + bh / 2f, p);
                    break;
                }
                case NEXT: {
                    p.setStyle(Paint.Style.FILL);
                    path.reset();
                    path.moveTo(cx - s * 0.22f, cy - s * 0.22f);
                    path.lineTo(cx - s * 0.22f, cy + s * 0.22f);
                    path.lineTo(cx + s * 0.12f, cy);
                    path.close();
                    c.drawPath(path, p);
                    c.drawRect(cx + s * 0.14f, cy - s * 0.22f, cx + s * 0.23f, cy + s * 0.22f, p);
                    break;
                }
                case PREV: {
                    p.setStyle(Paint.Style.FILL);
                    path.reset();
                    path.moveTo(cx + s * 0.22f, cy - s * 0.22f);
                    path.lineTo(cx + s * 0.22f, cy + s * 0.22f);
                    path.lineTo(cx - s * 0.12f, cy);
                    path.close();
                    c.drawPath(path, p);
                    c.drawRect(cx - s * 0.23f, cy - s * 0.22f, cx - s * 0.14f, cy + s * 0.22f, p);
                    break;
                }
                case FULLSCREEN: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    float d = s * 0.28f;
                    float l = s * 0.14f;
                    c.drawLine(cx - d, cy - d, cx - d + l, cy - d, p);
                    c.drawLine(cx - d, cy - d, cx - d, cy - d + l, p);
                    c.drawLine(cx + d, cy - d, cx + d - l, cy - d, p);
                    c.drawLine(cx + d, cy - d, cx + d, cy - d + l, p);
                    c.drawLine(cx - d, cy + d, cx - d + l, cy + d, p);
                    c.drawLine(cx - d, cy + d, cx - d, cy + d - l, p);
                    c.drawLine(cx + d, cy + d, cx + d - l, cy + d, p);
                    c.drawLine(cx + d, cy + d, cx + d, cy + d - l, p);
                    break;
                }
                case CLOSE: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    float d = s * 0.22f;
                    c.drawLine(cx - d, cy - d, cx + d, cy + d, p);
                    c.drawLine(cx + d, cy - d, cx - d, cy + d, p);
                    break;
                }
                case BACK: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    c.drawLine(cx + s * 0.24f, cy, cx - s * 0.22f, cy, p);
                    c.drawLine(cx - s * 0.22f, cy, cx - s * 0.02f, cy - s * 0.22f, p);
                    c.drawLine(cx - s * 0.22f, cy, cx - s * 0.02f, cy + s * 0.22f, p);
                    break;
                }
                case CHEVRON_DOWN: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    c.drawLine(cx - s * 0.22f, cy - s * 0.08f, cx, cy + s * 0.14f, p);
                    c.drawLine(cx, cy + s * 0.14f, cx + s * 0.22f, cy - s * 0.08f, p);
                    break;
                }
                case HEADPHONES: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    rect.set(cx - s * 0.26f, cy - s * 0.24f, cx + s * 0.26f, cy + s * 0.26f);
                    c.drawArc(rect, 180f, 180f, false, p);
                    p.setStyle(Paint.Style.FILL);
                    c.drawRect(cx - s * 0.30f, cy + s * 0.02f, cx - s * 0.16f, cy + s * 0.28f, p);
                    c.drawRect(cx + s * 0.16f, cy + s * 0.02f, cx + s * 0.30f, cy + s * 0.28f, p);
                    break;
                }
                case HEART:
                case HEART_FILLED: {
                    p.setStyle(type == HEART_FILLED ? Paint.Style.FILL : Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    path.reset();
                    path.moveTo(cx, cy + s * 0.28f);
                    path.cubicTo(cx - s * 0.38f, cy + s * 0.04f, cx - s * 0.34f, cy - s * 0.32f, cx, cy - s * 0.10f);
                    path.cubicTo(cx + s * 0.34f, cy - s * 0.32f, cx + s * 0.38f, cy + s * 0.04f, cx, cy + s * 0.28f);
                    path.close();
                    c.drawPath(path, p);
                    break;
                }
                case SHARE: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    c.drawLine(cx - s * 0.16f, cy, cx + s * 0.16f, cy - s * 0.20f, p);
                    c.drawLine(cx - s * 0.16f, cy, cx + s * 0.16f, cy + s * 0.20f, p);
                    p.setStyle(Paint.Style.FILL);
                    c.drawCircle(cx - s * 0.18f, cy, s * 0.08f, p);
                    c.drawCircle(cx + s * 0.18f, cy - s * 0.21f, s * 0.08f, p);
                    c.drawCircle(cx + s * 0.18f, cy + s * 0.21f, s * 0.08f, p);
                    break;
                }
                case DOTS: {
                    p.setStyle(Paint.Style.FILL);
                    float r = s * 0.075f;
                    c.drawCircle(cx, cy - s * 0.22f, r, p);
                    c.drawCircle(cx, cy, r, p);
                    c.drawCircle(cx, cy + s * 0.22f, r, p);
                    break;
                }
                case REFRESH: {
                    p.setStyle(Paint.Style.STROKE);
                    p.setStrokeWidth(stroke);
                    rect.set(cx - s * 0.26f, cy - s * 0.26f, cx + s * 0.26f, cy + s * 0.26f);
                    c.drawArc(rect, -60f, 290f, false, p);
                    c.drawLine(cx + s * 0.13f, cy - s * 0.22f, cx + s * 0.26f, cy - s * 0.22f, p);
                    c.drawLine(cx + s * 0.13f, cy - s * 0.22f, cx + s * 0.13f, cy - s * 0.35f, p);
                    break;
                }
                default:
                    break;
            }

            if (showDot) {
                p.setStyle(Paint.Style.FILL);
                p.setColor(dotColor);
                c.drawCircle(cx + s * 0.28f, cy - s * 0.28f, s * 0.11f, p);
            }
        }
    }
}
