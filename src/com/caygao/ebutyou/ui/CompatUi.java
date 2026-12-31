package com.caygao.ebutyou.ui;

import android.app.Activity;
import android.content.Context;
import android.graphics.Color;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.util.DisplayMetrics;
import android.view.DisplayCutout;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

/**
 * API 10 (Gingerbread) -> API 36 (Android 16) safe UI compatibility helpers.
 */
public final class CompatUi {
    private CompatUi() {}

    public static int dp(Context ctx, float dp) {
        float scale = ctx.getResources().getDisplayMetrics().density;
        return Math.round(dp * scale);
    }

    public static int getScreenWidthDp(Activity act) {
        DisplayMetrics dm = new DisplayMetrics();
        act.getWindowManager().getDefaultDisplay().getMetrics(dm);
        float density = dm.density > 0 ? dm.density : 1f;
        return Math.round(dm.widthPixels / density);
    }

    public static int getScreenWidthPx(Activity act) {
        DisplayMetrics dm = new DisplayMetrics();
        act.getWindowManager().getDefaultDisplay().getMetrics(dm);
        return dm.widthPixels;
    }

    public static int getScreenHeightPx(Activity act) {
        DisplayMetrics dm = new DisplayMetrics();
        act.getWindowManager().getDefaultDisplay().getMetrics(dm);
        return dm.heightPixels;
    }

    @SuppressWarnings("deprecation")
    public static void setBg(View view, Drawable d) {
        if (Build.VERSION.SDK_INT >= 16) {
            view.setBackground(d);
        } else {
            view.setBackgroundDrawable(d);
        }
    }

    public static void setRoundedBg(View view, int fillColor, float radiusDp, int strokeColor, float strokeDp) {
        GradientDrawable gd = new GradientDrawable();
        gd.setShape(GradientDrawable.RECTANGLE);
        gd.setColor(fillColor);
        gd.setCornerRadius(dp(view.getContext(), radiusDp));
        if (strokeDp > 0f && strokeColor != 0) {
            gd.setStroke(Math.max(1, dp(view.getContext(), strokeDp)), strokeColor);
        }
        setBg(view, gd);
    }

    public static void setCircleBg(View view, int fillColor) {
        GradientDrawable gd = new GradientDrawable();
        gd.setShape(GradientDrawable.OVAL);
        gd.setColor(fillColor);
        setBg(view, gd);
    }

    @SuppressWarnings("deprecation")
    public static void applySystemBars(final Activity act, final int barColor, final boolean darkIconsOnLightBg) {
        if (Build.VERSION.SDK_INT >= 21 && act != null) {
            final Window w = act.getWindow();
            if (w == null) return;
            w.clearFlags(WindowManager.LayoutParams.FLAG_TRANSLUCENT_STATUS
                    | WindowManager.LayoutParams.FLAG_TRANSLUCENT_NAVIGATION);
            w.addFlags(WindowManager.LayoutParams.FLAG_DRAWS_SYSTEM_BAR_BACKGROUNDS);
            w.setStatusBarColor(barColor);
            w.setNavigationBarColor(barColor);
            if (Build.VERSION.SDK_INT >= 28) {
                try {
                    WindowManager.LayoutParams lp = w.getAttributes();
                    lp.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
                    w.setAttributes(lp);
                } catch (Throwable ignored) {
                }
            }
            final View decor = w.getDecorView();
            if (decor != null) {
                decor.setBackgroundColor(barColor);
                applyBarIconContrast(w, darkIconsOnLightBg);
                decor.post(new Runnable() {
                    @Override public void run() {
                        try {
                            w.setStatusBarColor(barColor);
                            w.setNavigationBarColor(barColor);
                            decor.setBackgroundColor(barColor);
                            applyBarIconContrast(w, darkIconsOnLightBg);
                        } catch (Throwable ignored) {
                        }
                    }
                });
            }
        }
    }

    @SuppressWarnings("deprecation")
    private static void applyBarIconContrast(Window w, boolean darkIconsOnLightBg) {
        if (w == null) return;
        if (Build.VERSION.SDK_INT >= 30) {
            try {
                WindowInsetsController ctrl = w.getInsetsController();
                if (ctrl != null) {
                    int mask = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS
                            | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
                    ctrl.setSystemBarsAppearance(darkIconsOnLightBg ? mask : 0, mask);
                }
            } catch (Throwable ignored) {
            }
        }
        if (Build.VERSION.SDK_INT >= 23) {
            View decor = w.getDecorView();
            if (decor != null) {
                int flags = decor.getSystemUiVisibility();
                if (darkIconsOnLightBg) {
                    flags |= View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
                    if (Build.VERSION.SDK_INT >= 26) {
                        flags |= View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                    }
                } else {
                    flags &= ~View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
                    if (Build.VERSION.SDK_INT >= 26) {
                        flags &= ~View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
                    }
                }
                decor.setSystemUiVisibility(flags);
            }
        }
    }

    @SuppressWarnings("deprecation")
    public static void applyRootInsets(final View root, final View topView, final View bottomView) {
        if (Build.VERSION.SDK_INT >= 20 && root != null) {
            root.setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
                @Override
                public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                    int top;
                    int bottom;
                    int left;
                    int right;
                    if (Build.VERSION.SDK_INT >= 30) {
                        android.graphics.Insets ins = insets.getInsets(
                                WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
                        top = ins.top;
                        bottom = ins.bottom;
                        left = ins.left;
                        right = ins.right;
                    } else {
                        top = insets.getSystemWindowInsetTop();
                        bottom = insets.getSystemWindowInsetBottom();
                        left = insets.getSystemWindowInsetLeft();
                        right = insets.getSystemWindowInsetRight();
                        if (Build.VERSION.SDK_INT >= 28) {
                            DisplayCutout cutout = insets.getDisplayCutout();
                            if (cutout != null) {
                                if (cutout.getSafeInsetTop() > top) top = cutout.getSafeInsetTop();
                                if (cutout.getSafeInsetLeft() > left) left = cutout.getSafeInsetLeft();
                                if (cutout.getSafeInsetRight() > right) right = cutout.getSafeInsetRight();
                            }
                        }
                    }
                    if (topView != null) {
                        topView.setPadding(left, top, right, 0);
                    }
                    if (bottomView != null) {
                        bottomView.setPadding(left, 0, right, bottom);
                    }
                    return insets;
                }
            });
            root.requestApplyInsets();
            root.post(new Runnable() {
                @Override public void run() {
                    try {
                        root.requestApplyInsets();
                    } catch (Throwable ignored) {
                    }
                }
            });
        }
    }

    public static int avatarColorForName(String name) {
        int[] palette = new int[]{
                Color.parseColor("#E53935"),
                Color.parseColor("#D81B60"),
                Color.parseColor("#8E24AA"),
                Color.parseColor("#3949AB"),
                Color.parseColor("#1E88E5"),
                Color.parseColor("#00897B"),
                Color.parseColor("#43A047"),
                Color.parseColor("#FB8C00"),
                Color.parseColor("#6D4C41")
        };
        int h = (name == null ? 0 : name.hashCode());
        if (h == Integer.MIN_VALUE) h = 0;
        return palette[Math.abs(h) % palette.length];
    }
}
