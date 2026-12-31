package com.caygao.ebutyou.data;

import android.content.Context;
import android.content.SharedPreferences;

import com.caygao.ebutyou.api.AccountAuth;
import com.caygao.ebutyou.api.StreamSelector;

/**
 * SharedPreferences wrapper compatible with Android 2.3.3 (API 10) -> Android 16 (API 36).
 */
public final class AppPrefs {
    private static final String NAME = "ebutyou_prefs";

    private static final String K_DARK_THEME = "dark_theme";
    private static final String K_QUALITY = "default_quality";
    private static final String K_AUTOPLAY = "autoplay_next";
    private static final String K_FORCE_LEGACY_TLS = "force_legacy_tls";
    private static final String K_MIRROR_URL = "custom_mirror_url";
    private static final String K_DOWNLOAD_DIR = "download_dir";
    private static final String K_GROUP_PLAYLIST = "group_by_playlist";
    private static final String K_AUTH_COOKIE = "auth_cookie";
    private static final String K_OAUTH_CLIENT_ID = "oauth_client_id";
    private static final String K_OAUTH_CLIENT_SECRET = "oauth_client_secret";
    private static final String K_OAUTH_ACCESS = "oauth_access_token";
    private static final String K_OAUTH_REFRESH = "oauth_refresh_token";
    private static final String K_OAUTH_EXP = "oauth_expires_at";
    private static final String K_ACCOUNT_LABEL = "account_label";
    private static final String K_ACCOUNT_NAME = "account_name";
    private static final String K_ACCOUNT_HANDLE = "account_handle";
    private static final String K_ACCOUNT_EMAIL = "account_email";
    private static final String K_ACCOUNT_AVATAR = "account_avatar";
    private static final String K_LANGUAGE = "language";

    private final SharedPreferences sp;

    public AppPrefs(Context ctx) {
        this.sp = ctx.getSharedPreferences(NAME, Context.MODE_PRIVATE);
    }

    public boolean isDarkTheme() {
        return sp.getBoolean(K_DARK_THEME, true);
    }

    public void setDarkTheme(boolean dark) {
        sp.edit().putBoolean(K_DARK_THEME, dark).commit();
    }

    public String getLanguage() {
        String lang = sp.getString(K_LANGUAGE, "vi");
        return "en".equalsIgnoreCase(lang) ? "en" : "vi";
    }

    public boolean isEnglish() {
        return "en".equals(getLanguage());
    }

    public void setLanguage(String lang) {
        String code = "en".equalsIgnoreCase(lang) ? "en" : "vi";
        sp.edit().putString(K_LANGUAGE, code).commit();
    }

    public String getDefaultQuality() {
        return sp.getString(K_QUALITY, StreamSelector.PREF_AUTO);
    }

    public void setDefaultQuality(String q) {
        sp.edit().putString(K_QUALITY, q == null ? StreamSelector.PREF_AUTO : q).commit();
    }

    public boolean isAutoplayNext() {
        return sp.getBoolean(K_AUTOPLAY, true);
    }

    public void setAutoplayNext(boolean autoplay) {
        sp.edit().putBoolean(K_AUTOPLAY, autoplay).commit();
    }

    public boolean isForceLegacyTls() {
        return sp.getBoolean(K_FORCE_LEGACY_TLS, false);
    }

    public void setForceLegacyTls(boolean force) {
        sp.edit().putBoolean(K_FORCE_LEGACY_TLS, force).commit();
    }

    public String getCustomMirrorUrl() {
        return sp.getString(K_MIRROR_URL, "");
    }

    public void setCustomMirrorUrl(String url) {
        sp.edit().putString(K_MIRROR_URL, url == null ? "" : url.trim()).commit();
    }

    public String getDownloadDir() {
        return sp.getString(K_DOWNLOAD_DIR, "Download/EbutYou");
    }

    public void setDownloadDir(String dir) {
        String val = (dir == null || dir.trim().length() == 0) ? "Download/EbutYou" : dir.trim();
        sp.edit().putString(K_DOWNLOAD_DIR, val).commit();
    }

    public boolean isGroupByPlaylist() {
        return sp.getBoolean(K_GROUP_PLAYLIST, true);
    }

    public void setGroupByPlaylist(boolean group) {
        sp.edit().putBoolean(K_GROUP_PLAYLIST, group).commit();
    }

    public String getAuthCookie() {
        return sp.getString(K_AUTH_COOKIE, "");
    }

    public void setAuthCookie(String cookie) {
        String normalized = AccountAuth.parseCookieInput(cookie);
        sp.edit()
                .putString(K_AUTH_COOKIE, normalized)
                .putString(K_ACCOUNT_LABEL, AccountAuth.hasValidCookie(normalized) ? "Cookie (SAPISID)" : "")
                .commit();
    }

    public String getOauthClientId() {
        return sp.getString(K_OAUTH_CLIENT_ID, "");
    }

    public String getOauthClientSecret() {
        return sp.getString(K_OAUTH_CLIENT_SECRET, "");
    }

    public String getOauthRefreshToken() {
        return sp.getString(K_OAUTH_REFRESH, "");
    }

    public void saveOauthTokens(String clientId, String clientSecret, String accessToken, String refreshToken, long expiresAt) {
        sp.edit()
                .putString(K_OAUTH_CLIENT_ID, clientId == null ? "" : clientId.trim())
                .putString(K_OAUTH_CLIENT_SECRET, clientSecret == null ? "" : clientSecret.trim())
                .putString(K_OAUTH_ACCESS, accessToken == null ? "" : accessToken)
                .putString(K_OAUTH_REFRESH, refreshToken == null ? "" : refreshToken)
                .putLong(K_OAUTH_EXP, expiresAt)
                .putString(K_ACCOUNT_LABEL, (accessToken != null && accessToken.length() > 0) ? "OAuth TV" : "")
                .commit();
    }

    public String getAccountLabel() {
        return sp.getString(K_ACCOUNT_LABEL, "");
    }

    public String getAccountName() {
        return sp.getString(K_ACCOUNT_NAME, "");
    }

    public String getAccountHandle() {
        return sp.getString(K_ACCOUNT_HANDLE, "");
    }

    public String getAccountEmail() {
        return sp.getString(K_ACCOUNT_EMAIL, "");
    }

    public String getAccountAvatar() {
        return sp.getString(K_ACCOUNT_AVATAR, "");
    }

    public void setAccountProfile(String name, String handle, String email, String avatarUrl) {
        String n = name == null ? "" : name.trim();
        SharedPreferences.Editor ed = sp.edit()
                .putString(K_ACCOUNT_NAME, n)
                .putString(K_ACCOUNT_HANDLE, handle == null ? "" : handle.trim())
                .putString(K_ACCOUNT_EMAIL, email == null ? "" : email.trim())
                .putString(K_ACCOUNT_AVATAR, avatarUrl == null ? "" : avatarUrl.trim());
        if (n.length() > 0) {
            ed.putString(K_ACCOUNT_LABEL, n);
        }
        ed.commit();
    }

    public boolean isSignedIn() {
        return AccountAuth.hasValidCookie(getAuthCookie())
                || sp.getString(K_OAUTH_ACCESS, "").length() > 0;
    }

    public void clearAccount() {
        sp.edit()
                .remove(K_AUTH_COOKIE)
                .remove(K_OAUTH_ACCESS)
                .remove(K_OAUTH_REFRESH)
                .remove(K_OAUTH_EXP)
                .remove(K_ACCOUNT_LABEL)
                .remove(K_ACCOUNT_NAME)
                .remove(K_ACCOUNT_HANDLE)
                .remove(K_ACCOUNT_EMAIL)
                .remove(K_ACCOUNT_AVATAR)
                .commit();
    }
}
