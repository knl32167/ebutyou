package com.caygao.ebutyou.ui;

import com.caygao.ebutyou.EbutYouApp;

/**
 * Lightweight bilingual (Vietnamese / English) helper for EbutYou Android.
 * Pure Java 7; safe to call in headless JVM unit tests where EbutYouApp.get() is null.
 */
public final class I18n {
    private I18n() {}

    public static boolean isEnglish() {
        try {
            EbutYouApp app = EbutYouApp.get();
            return app != null && app.getPrefs() != null && app.getPrefs().isEnglish();
        } catch (Throwable ignored) {
            return false;
        }
    }

    public static String tr(boolean en, String vi, String enText) {
        return en ? enText : vi;
    }

    public static String tr(String vi, String enText) {
        return tr(isEnglish(), vi, enText);
    }
}
