package com.caygao.ebutyou.ui;

import android.graphics.Color;

/**
 * Authentic YouTube Dark AMOLED & Light color palettes.
 */
public final class EbutTheme {
    public final boolean dark;
    public final int bg;
    public final int surface;
    public final int chipBg;
    public final int chipActiveBg;
    public final int chipActiveText;
    public final int textPrimary;
    public final int textSecondary;
    public final int divider;
    public final int accentRed;
    public final int thumbPlaceholder;

    private EbutTheme(boolean dark) {
        this.dark = dark;
        this.accentRed = Color.parseColor("#FF0033");
        if (dark) {
            this.bg = Color.parseColor("#0F0F0F");
            this.surface = Color.parseColor("#181818");
            this.chipBg = Color.parseColor("#272727");
            this.chipActiveBg = Color.parseColor("#F1F1F1");
            this.chipActiveText = Color.parseColor("#0F0F0F");
            this.textPrimary = Color.parseColor("#F1F1F1");
            this.textSecondary = Color.parseColor("#AAAAAA");
            this.divider = Color.parseColor("#272727");
            this.thumbPlaceholder = Color.parseColor("#1F1F1F");
        } else {
            this.bg = Color.parseColor("#FFFFFF");
            this.surface = Color.parseColor("#F8F8F8");
            this.chipBg = Color.parseColor("#F2F2F2");
            this.chipActiveBg = Color.parseColor("#0F0F0F");
            this.chipActiveText = Color.parseColor("#FFFFFF");
            this.textPrimary = Color.parseColor("#0F0F0F");
            this.textSecondary = Color.parseColor("#606060");
            this.divider = Color.parseColor("#E5E5E5");
            this.thumbPlaceholder = Color.parseColor("#EAEAEA");
        }
    }

    public static EbutTheme of(boolean dark) {
        return new EbutTheme(dark);
    }
}
