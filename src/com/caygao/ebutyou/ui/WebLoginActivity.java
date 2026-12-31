package com.caygao.ebutyou.ui;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.webkit.CookieManager;
import android.webkit.CookieSyncManager;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

import com.caygao.ebutyou.EbutYouApp;
import com.caygao.ebutyou.api.AccountAuth;

/**
 * 1-Tap Google Sign-In for Android 5.0+ (API 21+).
 * Captures the YouTube SAPISID session cookie automatically — zero manual copy/paste.
 */
public final class WebLoginActivity extends Activity {
    private static final String LOGIN_URL =
            "https://accounts.google.com/ServiceLogin?service=youtube&continue=https%3A%2F%2Fm.youtube.com%2F";

    private WebView webView;
    private TextView statusTv;
    private boolean finished = false;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private final Runnable pollCookieRunnable = new Runnable() {
        @Override
        public void run() {
            if (!finished) {
                checkAndCaptureCookie();
                handler.postDelayed(this, 1200L);
            }
        }
    };

    @SuppressLint("SetJavaScriptEnabled")
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        EbutTheme theme = EbutTheme.of(EbutYouApp.get().getPrefs().isDarkTheme());
        CompatUi.applySystemBars(this, theme.bg, !theme.dark);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(theme.bg);

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.setBackgroundColor(theme.surface);
        top.setPadding(CompatUi.dp(this, 8), CompatUi.dp(this, 6), CompatUi.dp(this, 12), CompatUi.dp(this, 6));

        EbutIcons.IconView close = new EbutIcons.IconView(this, EbutIcons.CLOSE, theme.textPrimary);
        close.setPadding(CompatUi.dp(this, 8), CompatUi.dp(this, 8), CompatUi.dp(this, 8), CompatUi.dp(this, 8));
        close.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { finish(); }
        });
        top.addView(close, new LinearLayout.LayoutParams(CompatUi.dp(this, 40), CompatUi.dp(this, 40)));

        TextView title = new TextView(this);
        title.setText("Đăng nhập Google (1 chạm)");
        title.setTextColor(theme.textPrimary);
        title.setTextSize(16f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        top.addView(title, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f));

        statusTv = new TextView(this);
        statusTv.setText("Đang mở...");
        statusTv.setTextColor(Color.parseColor("#FFD54F"));
        statusTv.setTextSize(11.5f);
        top.addView(statusTv);
        root.addView(top);

        webView = new WebView(this);
        WebSettings ws = webView.getSettings();
        ws.setJavaScriptEnabled(true);
        ws.setDomStorageEnabled(true);
        ws.setUseWideViewPort(true);
        ws.setLoadWithOverviewMode(true);

        CookieManager cm = CookieManager.getInstance();
        cm.setAcceptCookie(true);
        if (Build.VERSION.SDK_INT >= 21) {
            cm.setAcceptThirdPartyCookies(webView, true);
        }

        webView.setWebViewClient(new WebViewClient() {
            @Override
            public void onPageFinished(WebView view, String url) {
                super.onPageFinished(view, url);
                if (statusTv != null && !finished) {
                    statusTv.setText("Đăng nhập xong sẽ tự lưu");
                }
                checkAndCaptureCookie();
            }
        });
        root.addView(webView, new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));

        setContentView(root);
        CompatUi.applyRootInsets(root, top, webView);
        CompatUi.applySystemBars(this, theme.bg, !theme.dark);
        webView.loadUrl(LOGIN_URL);
        handler.postDelayed(pollCookieRunnable, 1500L);
    }

    @SuppressWarnings("deprecation")
    private void checkAndCaptureCookie() {
        if (finished) return;
        try {
            if (Build.VERSION.SDK_INT < 21) {
                CookieSyncManager.createInstance(this).sync();
            } else {
                CookieManager.getInstance().flush();
            }
            CookieManager cm = CookieManager.getInstance();
            String c1 = cm.getCookie("https://www.youtube.com");
            String c2 = cm.getCookie("https://m.youtube.com");
            String combined = ((c1 == null ? "" : c1) + "; " + (c2 == null ? "" : c2)).trim();
            if (AccountAuth.hasValidCookie(combined)) {
                finished = true;
                EbutYouApp.get().getPrefs().setAuthCookie(combined);
                EbutYouApp.get().syncRuntimePrefs();
                new Thread(new Runnable() {
                    @Override public void run() {
                        com.caygao.ebutyou.api.VideoModels.AccountProfile prof =
                                EbutYouApp.get().getRepository().fetchAccountProfile();
                        if (prof != null) {
                            EbutYouApp.get().getPrefs().setAccountProfile(prof.name, prof.handle, prof.email, prof.avatarUrl);
                        }
                    }
                }, "EbutWebLoginProfile").start();
                Toast.makeText(this, "Đăng nhập thành công!", Toast.LENGTH_SHORT).show();
                setResult(RESULT_OK);
                finish();
            }
        } catch (Throwable ignored) {
        }
    }

    @Override
    protected void onDestroy() {
        finished = true;
        handler.removeCallbacks(pollCookieRunnable);
        if (webView != null) {
            try { webView.destroy(); } catch (Throwable ignored) {}
            webView = null;
        }
        super.onDestroy();
    }
}
