package com.caygao.ebutyou.ui;

import android.app.Activity;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Build;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.CompoundButton;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import com.caygao.ebutyou.EbutYouApp;
import com.caygao.ebutyou.api.StreamSelector;
import com.caygao.ebutyou.data.AppPrefs;
import com.caygao.ebutyou.net.HttpClientRouter;

/**
 * Clean Settings screen (Dark/Light, Default Quality, Autoplay, Force Legacy TLS 1.2 bctls,
 * custom Piped/Invidious mirror URL, cache/history clear, and version info).
 */
public final class SettingsActivity extends Activity {
    private EbutTheme theme;
    private AppPrefs prefs;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        prefs = EbutYouApp.get().getPrefs();
        theme = EbutTheme.of(prefs.isDarkTheme());
        CompatUi.applySystemBars(this, theme.bg, !theme.dark);
        buildUi();
    }

    private void buildUi() {
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(theme.bg);

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        top.setGravity(Gravity.CENTER_VERTICAL);
        top.setBackgroundColor(theme.bg);
        EbutIcons.IconView back = new EbutIcons.IconView(this, EbutIcons.BACK, theme.textPrimary);
        back.setPadding(CompatUi.dp(this, 10), CompatUi.dp(this, 10), CompatUi.dp(this, 10), CompatUi.dp(this, 10));
        back.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) { finish(); }
        });
        top.addView(back, new LinearLayout.LayoutParams(CompatUi.dp(this, 44), CompatUi.dp(this, 44)));

        TextView title = new TextView(this);
        title.setText(I18n.tr("Cài đặt EbutYou", "EbutYou Settings"));
        title.setTextColor(theme.textPrimary);
        title.setTextSize(17.5f);
        title.setTypeface(Typeface.DEFAULT_BOLD);
        top.addView(title);
        root.addView(top);

        ScrollView scroll = new ScrollView(this);
        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        int p = CompatUi.dp(this, 16);
        body.setPadding(p, p, p, p);

        // Language toggle (EN / VI)
        CheckBox langCb = makeCheckbox(I18n.tr("Giao diện tiếng Anh (English UI)", "English UI (uncheck for Vietnamese)"), prefs.isEnglish());
        langCb.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override public void onCheckedChanged(CompoundButton b, boolean checked) {
                prefs.setLanguage(checked ? "en" : "vi");
                buildUi();
                Toast.makeText(SettingsActivity.this,
                        I18n.tr("Đã chuyển sang Tiếng Việt", "Switched to English"),
                        Toast.LENGTH_SHORT).show();
            }
        });
        body.addView(langCb);

        // Theme toggle
        CheckBox darkCb = makeCheckbox(I18n.tr("Giao diện Tối (Dark AMOLED)", "Dark Theme (AMOLED)"), prefs.isDarkTheme());
        darkCb.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override public void onCheckedChanged(CompoundButton b, boolean checked) {
                prefs.setDarkTheme(checked);
                theme = EbutTheme.of(checked);
                CompatUi.applySystemBars(SettingsActivity.this, theme.bg, !theme.dark);
                buildUi();
            }
        });
        body.addView(darkCb);

        // Autoplay next
        CheckBox autoCb = makeCheckbox(I18n.tr("Tự động phát video tiếp theo", "Autoplay next video"), prefs.isAutoplayNext());
        autoCb.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override public void onCheckedChanged(CompoundButton b, boolean checked) {
                prefs.setAutoplayNext(checked);
            }
        });
        body.addView(autoCb);

        // Force legacy TLS 1.2 (bctls)
        CheckBox tlsCb = makeCheckbox("Ép dùng TLS 1.2 thuần Java (bctls — chế độ Android 2.3)", prefs.isForceLegacyTls());
        tlsCb.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override public void onCheckedChanged(CompoundButton b, boolean checked) {
                prefs.setForceLegacyTls(checked);
                EbutYouApp.get().syncRuntimePrefs();
                Toast.makeText(SettingsActivity.this,
                        checked ? "Đang dùng BouncyCastle TLS 1.2 thuần Java" : "Dùng TLS mặc định của hệ thống",
                        Toast.LENGTH_SHORT).show();
            }
        });
        body.addView(tlsCb);

        // Default quality selector
        TextView qLbl = sectionLabel(I18n.tr("Chất lượng mặc định", "Default quality"));
        body.addView(qLbl);
        LinearLayout qRow = new LinearLayout(this);
        qRow.setOrientation(LinearLayout.HORIZONTAL);
        final String[] qVals = new String[]{
                StreamSelector.PREF_AUTO, StreamSelector.PREF_1080P, StreamSelector.PREF_720P,
                StreamSelector.PREF_360P, StreamSelector.PREF_AUDIO
        };
        final String[] qNames = new String[]{"Tự động", "1080p", "720p", "360p", "Audio"};
        for (int i = 0; i < qVals.length; i++) {
            final int idx = i;
            boolean sel = qVals[i].equalsIgnoreCase(prefs.getDefaultQuality());
            Button qb = new Button(this);
            qb.setText(qNames[i]);
            qb.setAllCaps(false);
            qb.setSingleLine(true);
            qb.setTextSize(11.5f);
            qb.setPadding(CompatUi.dp(this, 4), 0, CompatUi.dp(this, 4), 0);
            qb.setTextColor(sel ? Color.WHITE : theme.textPrimary);
            CompatUi.setRoundedBg(qb, sel ? theme.accentRed : theme.chipBg, 8f, 0, 0);
            qb.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    prefs.setDefaultQuality(qVals[idx]);
                    buildUi();
                }
            });
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, CompatUi.dp(this, 38), 1f);
            if (i > 0) lp.setMargins(CompatUi.dp(this, 5), 0, 0, 0);
            qRow.addView(qb, lp);
        }
        body.addView(qRow);

        // Custom Piped / Invidious mirror
        body.addView(sectionLabel("Máy chủ mirror dự phòng (Invidious / Piped URL)"));
        final EditText mirrorEt = new EditText(this);
        mirrorEt.setHint("Mặc định: tự động chọn Invidious/Piped pool");
        mirrorEt.setText(prefs.getCustomMirrorUrl());
        mirrorEt.setTextColor(theme.textPrimary);
        mirrorEt.setHintTextColor(theme.textSecondary);
        mirrorEt.setTextSize(13f);
        mirrorEt.setSingleLine(true);
        CompatUi.setRoundedBg(mirrorEt, theme.chipBg, 8f, theme.divider, 1f);
        mirrorEt.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 10), CompatUi.dp(this, 12), CompatUi.dp(this, 10));
        body.addView(mirrorEt);

        Button saveMirror = new Button(this);
        saveMirror.setText("Lưu máy chủ mirror");
        saveMirror.setAllCaps(false);
        saveMirror.setTextColor(Color.WHITE);
        CompatUi.setRoundedBg(saveMirror, theme.accentRed, 8f, 0, 0);
        LinearLayout.LayoutParams smLp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 40));
        smLp.setMargins(0, CompatUi.dp(this, 8), 0, CompatUi.dp(this, 14));
        saveMirror.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                prefs.setCustomMirrorUrl(mirrorEt.getText().toString());
                EbutYouApp.get().syncRuntimePrefs();
                Toast.makeText(SettingsActivity.this, "Đã lưu cấu hình mirror", Toast.LENGTH_SHORT).show();
            }
        });
        body.addView(saveMirror, smLp);

        // Download folder & playlist auto-grouping (v1.1.0)
        CheckBox grpPlCb = makeCheckbox("Tự gôm & tạo thư mục theo tên playlist khi tải", prefs.isGroupByPlaylist());
        grpPlCb.setOnCheckedChangeListener(new CompoundButton.OnCheckedChangeListener() {
            @Override public void onCheckedChanged(CompoundButton b, boolean checked) {
                prefs.setGroupByPlaylist(checked);
            }
        });
        body.addView(grpPlCb);

        body.addView(sectionLabel("Thư mục lưu file tải xuống (VD: Download/EbutYou, Movies/EbutYou)"));
        final EditText dlDirEt = new EditText(this);
        dlDirEt.setHint("Download/EbutYou");
        dlDirEt.setText(prefs.getDownloadDir());
        dlDirEt.setTextColor(theme.textPrimary);
        dlDirEt.setHintTextColor(theme.textSecondary);
        dlDirEt.setTextSize(13f);
        dlDirEt.setSingleLine(true);
        CompatUi.setRoundedBg(dlDirEt, theme.chipBg, 8f, theme.divider, 1f);
        dlDirEt.setPadding(CompatUi.dp(this, 12), CompatUi.dp(this, 10), CompatUi.dp(this, 12), CompatUi.dp(this, 10));
        body.addView(dlDirEt);

        LinearLayout dlPresetRow = new LinearLayout(this);
        dlPresetRow.setOrientation(LinearLayout.HORIZONTAL);
        LinearLayout.LayoutParams dprLp = new LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        dprLp.setMargins(0, CompatUi.dp(this, 6), 0, CompatUi.dp(this, 6));
        final String[] presets = new String[]{"Download/EbutYou", "Movies/EbutYou", "Music/EbutYou"};
        final String[] presetLbls = new String[]{"Download", "Movies", "Music"};
        for (int i = 0; i < presets.length; i++) {
            final String pv = presets[i];
            Button pb = new Button(this);
            pb.setText(presetLbls[i]);
            pb.setAllCaps(false);
            pb.setTextSize(11.5f);
            pb.setTextColor(theme.textPrimary);
            CompatUi.setRoundedBg(pb, theme.chipBg, 8f, 0, 0);
            pb.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    dlDirEt.setText(pv);
                    prefs.setDownloadDir(pv);
                    Toast.makeText(SettingsActivity.this, "Đã chọn: " + pv, Toast.LENGTH_SHORT).show();
                }
            });
            LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(0, CompatUi.dp(this, 36), 1f);
            if (i > 0) plp.setMargins(CompatUi.dp(this, 6), 0, 0, 0);
            dlPresetRow.addView(pb, plp);
        }
        body.addView(dlPresetRow, dprLp);

        Button saveDlDir = new Button(this);
        saveDlDir.setText("Lưu thư mục tải xuống");
        saveDlDir.setAllCaps(false);
        saveDlDir.setTextColor(Color.WHITE);
        CompatUi.setRoundedBg(saveDlDir, theme.accentRed, 8f, 0, 0);
        LinearLayout.LayoutParams sddLp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 38));
        sddLp.setMargins(0, 0, 0, CompatUi.dp(this, 12));
        saveDlDir.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                prefs.setDownloadDir(dlDirEt.getText().toString());
                Toast.makeText(SettingsActivity.this, "Đã lưu thư mục: " + prefs.getDownloadDir(), Toast.LENGTH_SHORT).show();
            }
        });
        body.addView(saveDlDir, sddLp);

        // Clear cache / history
        Button clearCache = new Button(this);
        clearCache.setText("Xóa bộ nhớ đệm ảnh thumbnail");
        clearCache.setAllCaps(false);
        clearCache.setTextColor(theme.textPrimary);
        CompatUi.setRoundedBg(clearCache, theme.chipBg, 8f, 0, 0);
        clearCache.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                EbutYouApp.get().getImageLoader().clear();
                Toast.makeText(SettingsActivity.this, "Đã xóa cache ảnh", Toast.LENGTH_SHORT).show();
            }
        });
        body.addView(clearCache, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 40)));

        Button clearHist = new Button(this);
        clearHist.setText("Xóa lịch sử xem cục bộ");
        clearHist.setAllCaps(false);
        clearHist.setTextColor(theme.textPrimary);
        CompatUi.setRoundedBg(clearHist, theme.chipBg, 8f, 0, 0);
        LinearLayout.LayoutParams chLp = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, CompatUi.dp(this, 40));
        chLp.setMargins(0, CompatUi.dp(this, 8), 0, CompatUi.dp(this, 16));
        clearHist.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                EbutYouApp.get().getDb().clearWatchHistory();
                Toast.makeText(SettingsActivity.this, "Đã xóa lịch sử xem", Toast.LENGTH_SHORT).show();
            }
        });
        body.addView(clearHist, chLp);

        TextView about = new TextView(this);
        about.setText("EbutYou v1.2.1 (com.caygao.ebutyou)\n"
                + "Tương thích: Android 2.3.3 (API 10) → Android 16 (API 36)\n"
                + "Thiết bị hiện tại: Android " + Build.VERSION.RELEASE + " (API " + Build.VERSION.SDK_INT + ")\n"
                + "TLS đang dùng: " + (HttpClientRouter.isUsingLegacyTls() ? "BouncyCastle TLS 1.2 (thuần Java)" : "TLS hệ thống") + "\n"
                + I18n.tr("Liên hệ: ", "Contact: ") + "myselfemail2003@gmail.com");
        about.setTextColor(theme.textSecondary);
        about.setTextSize(12f);
        about.setPadding(0, CompatUi.dp(this, 8), 0, 0);
        body.addView(about);

        scroll.addView(body);
        root.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f));
        setContentView(root);
        CompatUi.applyRootInsets(root, top, scroll);
        CompatUi.applySystemBars(this, theme.bg, !theme.dark);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (theme != null) {
            CompatUi.applySystemBars(this, theme.bg, !theme.dark);
        }
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus && theme != null) {
            CompatUi.applySystemBars(this, theme.bg, !theme.dark);
        }
    }

    private CheckBox makeCheckbox(String label, boolean checked) {
        CheckBox cb = new CheckBox(this);
        cb.setText(label);
        cb.setChecked(checked);
        cb.setTextColor(theme.textPrimary);
        cb.setTextSize(14f);
        cb.setPadding(CompatUi.dp(this, 6), CompatUi.dp(this, 10), CompatUi.dp(this, 6), CompatUi.dp(this, 10));
        return cb;
    }

    private TextView sectionLabel(String text) {
        TextView tv = new TextView(this);
        tv.setText(text);
        tv.setTextColor(theme.textSecondary);
        tv.setTextSize(12.5f);
        tv.setTypeface(Typeface.DEFAULT_BOLD);
        tv.setPadding(0, CompatUi.dp(this, 14), 0, CompatUi.dp(this, 6));
        return tv;
    }
}
