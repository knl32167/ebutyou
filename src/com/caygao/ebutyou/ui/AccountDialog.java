package com.caygao.ebutyou.ui;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.DialogInterface;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Typeface;
import android.os.Build;
import android.os.Environment;
import android.text.InputType;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import com.caygao.ebutyou.EbutYouApp;
import com.caygao.ebutyou.api.AccountAuth;
import com.caygao.ebutyou.data.AppPrefs;
import com.caygao.ebutyou.net.HttpClientRouter;
import com.caygao.ebutyou.net.PairingLoginServer;

import java.io.BufferedReader;
import java.io.File;
import java.io.FileInputStream;
import java.io.InputStreamReader;
import java.util.List;

/**
 * Effortless Account Sign-In dialog across Android 2.3.3 -> Android 16:
 *  1) 1-Tap Google Sign-In (Android 5.0+ via WebLoginActivity)
 *  2) 6-Digit Code Quick Pairing (PC browser OR Phone-to-Phone over Wi-Fi LAN)
 *  3) Advanced (collapsible): manual Cookie / cookies.txt / OAuth TV Device Code
 */
public final class AccountDialog {
    private AccountDialog() {}

    public static void show(final Activity act, final EbutTheme theme, final Runnable onChanged) {
        final AppPrefs prefs = EbutYouApp.get().getPrefs();
        final PairingLoginServer[] activeServer = new PairingLoginServer[]{null};

        ScrollView scroll = new ScrollView(act);
        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(theme.surface);
        int pad = CompatUi.dp(act, 16);
        root.setPadding(pad, pad, pad, pad);

        final TextView statusTv = new TextView(act);
        statusTv.setText(prefs.isSignedIn()
                ? (I18n.tr("Đã đăng nhập: ", "Signed in: ") + (prefs.getAccountName().length() > 0 ? prefs.getAccountName() : prefs.getAccountLabel()))
                : I18n.tr("Chưa đăng nhập (đang dùng chế độ ẩn danh)", "Not signed in (Guest mode)"));
        statusTv.setTextColor(prefs.isSignedIn() ? Color.parseColor("#2ECC71") : theme.textSecondary);
        statusTv.setTextSize(13f);
        statusTv.setTypeface(Typeface.DEFAULT_BOLD);
        statusTv.setPadding(0, 0, 0, CompatUi.dp(act, 10));
        root.addView(statusTv);

        final AlertDialog dlg = new AlertDialog.Builder(act)
                .setTitle(I18n.tr("Tài khoản EbutYou", "EbutYou Account"))
                .setView(scroll)
                .setNegativeButton(I18n.tr("Đóng", "Close"), null)
                .create();

        // --- 1) 1-Tap Google Sign-In (Android 5.0+ / API 21+) ---
        if (Build.VERSION.SDK_INT >= 21) {
            Button webBtn = smallBtn(act, I18n.tr("Đăng nhập Google (1 chạm)", "Google Sign-In (1-Tap)"), theme.accentRed, Color.WHITE);
            webBtn.setTextSize(13.5f);
            webBtn.setTypeface(Typeface.DEFAULT_BOLD);
            LinearLayout.LayoutParams wLp = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT, CompatUi.dp(act, 42));
            wLp.setMargins(0, 0, 0, CompatUi.dp(act, 10));
            webBtn.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    dlg.dismiss();
                    act.startActivity(new Intent(act, WebLoginActivity.class));
                }
            });
            root.addView(webBtn, wLp);
        }

        // --- 2) Quick 6-Digit Code Pairing (Android 2.3 -> 16) ---
        TextView pairHdr = new TextView(act);
        pairHdr.setText("Ghép đôi nhanh bằng mã 6 số (Wi-Fi LAN)");
        pairHdr.setTextColor(theme.textPrimary);
        pairHdr.setTextSize(13.5f);
        pairHdr.setTypeface(Typeface.DEFAULT_BOLD);
        pairHdr.setPadding(0, CompatUi.dp(act, 4), 0, CompatUi.dp(act, 6));
        root.addView(pairHdr);

        final LinearLayout pinDisplayBox = new LinearLayout(act);
        pinDisplayBox.setOrientation(LinearLayout.VERTICAL);
        pinDisplayBox.setGravity(Gravity.CENTER_HORIZONTAL);
        CompatUi.setRoundedBg(pinDisplayBox, theme.chipBg, 10f, theme.divider, 1f);
        int pPad = CompatUi.dp(act, 12);
        pinDisplayBox.setPadding(pPad, pPad, pPad, pPad);
        pinDisplayBox.setVisibility(View.GONE);

        final TextView pinCodeTv = new TextView(act);
        pinCodeTv.setTextColor(Color.parseColor("#FFD54F"));
        pinCodeTv.setTextSize(30f);
        pinCodeTv.setTypeface(Typeface.DEFAULT_BOLD);
        pinCodeTv.setGravity(Gravity.CENTER);
        pinDisplayBox.addView(pinCodeTv);

        final TextView pinUrlTv = new TextView(act);
        pinUrlTv.setTextColor(theme.textSecondary);
        pinUrlTv.setTextSize(12f);
        pinUrlTv.setGravity(Gravity.CENTER);
        pinUrlTv.setPadding(0, CompatUi.dp(act, 4), 0, 0);
        pinDisplayBox.addView(pinUrlTv);

        LinearLayout.LayoutParams pdbLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        pdbLp.setMargins(0, 0, 0, CompatUi.dp(act, 8));
        root.addView(pinDisplayBox, pdbLp);

        Button receivePinBtn = smallBtn(act, I18n.tr("Nhận mã 6 số (từ PC hoặc ĐT khác)", "Get 6-Digit Code (from PC / Phone)"), theme.chipActiveBg, theme.chipActiveText);
        receivePinBtn.setTypeface(Typeface.DEFAULT_BOLD);
        LinearLayout.LayoutParams rpLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, CompatUi.dp(act, 40));
        rpLp.setMargins(0, 0, 0, CompatUi.dp(act, 8));
        receivePinBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                if (activeServer[0] != null) {
                    activeServer[0].close();
                    activeServer[0] = null;
                }
                PairingLoginServer srv = new PairingLoginServer(new PairingLoginServer.PairingCallback() {
                    @Override public void onCookieReceived(final String normalizedCookie) {
                        act.runOnUiThread(new Runnable() {
                            @Override public void run() {
                                prefs.setAuthCookie(normalizedCookie);
                                EbutYouApp.get().syncRuntimePrefs();
                                statusTv.setText("Đang lấy thông tin tài khoản...");
                                statusTv.setTextColor(Color.parseColor("#FFD54F"));
                                pinDisplayBox.setVisibility(View.GONE);
                                Toast.makeText(act, "Đã nhận tài khoản qua mã 6 số!", Toast.LENGTH_SHORT).show();
                                if (onChanged != null) onChanged.run();
                            }
                        });
                        new Thread(new Runnable() {
                            @Override public void run() {
                                final com.caygao.ebutyou.api.VideoModels.AccountProfile prof =
                                        EbutYouApp.get().getRepository().fetchAccountProfile();
                                if (prof != null) {
                                    prefs.setAccountProfile(prof.name, prof.handle, prof.email, prof.avatarUrl);
                                    act.runOnUiThread(new Runnable() {
                                        @Override public void run() {
                                            statusTv.setText("Đã đăng nhập: " + (prof.name.length() > 0 ? prof.name : prof.email));
                                            statusTv.setTextColor(Color.parseColor("#2ECC71"));
                                            if (onChanged != null) onChanged.run();
                                        }
                                    });
                                } else {
                                    act.runOnUiThread(new Runnable() {
                                        @Override public void run() {
                                            statusTv.setText("Đăng nhập thành công qua Mã 6 số!");
                                            statusTv.setTextColor(Color.parseColor("#2ECC71"));
                                        }
                                    });
                                }
                            }
                        }, "EbutFetchProfile").start();
                    }
                    @Override public void onError(final String message) {
                        act.runOnUiThread(new Runnable() {
                            @Override public void run() {
                                pinUrlTv.setText(message);
                            }
                        });
                    }
                });
                try {
                    srv.start();
                    activeServer[0] = srv;
                    List<String> ips = PairingLoginServer.discoverLocalIps();
                    String ipHint = ips.isEmpty() ? "<IP-Wi-Fi>" : ips.get(0);
                    pinCodeTv.setText(srv.getFormattedPin());
                    pinUrlTv.setText("Trên PC/trình duyệt mở: http://" + ipHint + ":" + srv.getPort()
                            + "\nHoặc nhập mã này trên EbutYou máy khác (hết hạn sau 5 phút).");
                    pinDisplayBox.setVisibility(View.VISIBLE);
                } catch (Throwable t) {
                    Toast.makeText(act, "Không mở được cổng ghép đôi: " + t.getMessage(), Toast.LENGTH_LONG).show();
                }
            }
        });
        root.addView(receivePinBtn, rpLp);

        if (AccountAuth.hasValidCookie(prefs.getAuthCookie())) {
            Button sendPinBtn = smallBtn(act, I18n.tr("Gửi tài khoản sang máy cổ (mã 6 số)", "Send account to another device (6-Digit PIN)"), theme.chipBg, theme.textPrimary);
            LinearLayout.LayoutParams spLp = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT, CompatUi.dp(act, 38));
            spLp.setMargins(0, 0, 0, CompatUi.dp(act, 8));
            sendPinBtn.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    showSendToOldPhoneDialog(act, theme, prefs.getAuthCookie());
                }
            });
            root.addView(sendPinBtn, spLp);
        }

        // --- 3) Advanced collapsible section (Manual Cookie / cookies.txt / OAuth TV) ---
        final LinearLayout advBox = new LinearLayout(act);
        advBox.setOrientation(LinearLayout.VERTICAL);
        advBox.setVisibility(View.GONE);
        advBox.setPadding(0, CompatUi.dp(act, 8), 0, 0);

        Button toggleAdv = smallBtn(act, "Tùy chọn nâng cao (Cookie / cookies.txt / OAuth TV) ▾", theme.chipBg, theme.textSecondary);
        toggleAdv.setTextSize(11.5f);
        toggleAdv.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                boolean show = advBox.getVisibility() != View.VISIBLE;
                advBox.setVisibility(show ? View.VISIBLE : View.GONE);
            }
        });
        LinearLayout.LayoutParams taLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, CompatUi.dp(act, 36));
        taLp.setMargins(0, CompatUi.dp(act, 4), 0, 0);
        root.addView(toggleAdv, taLp);

        TextView h1 = new TextView(act);
        h1.setText("Dán Cookie / cookies.txt (SAPISIDHASH)");
        h1.setTextColor(theme.textPrimary);
        h1.setTextSize(13f);
        h1.setTypeface(Typeface.DEFAULT_BOLD);
        advBox.addView(h1);

        final EditText cookieInput = new EditText(act);
        cookieInput.setHint("Dán chuỗi Cookie hoặc nội dung Netscape cookies.txt...");
        cookieInput.setTextColor(theme.textPrimary);
        cookieInput.setHintTextColor(theme.textSecondary);
        cookieInput.setTextSize(12f);
        cookieInput.setMinLines(2);
        cookieInput.setMaxLines(4);
        CompatUi.setRoundedBg(cookieInput, theme.chipBg, 6f, theme.divider, 1f);
        cookieInput.setPadding(CompatUi.dp(act, 10), CompatUi.dp(act, 8), CompatUi.dp(act, 10), CompatUi.dp(act, 8));
        LinearLayout.LayoutParams ciLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        ciLp.setMargins(0, CompatUi.dp(act, 6), 0, CompatUi.dp(act, 8));
        advBox.addView(cookieInput, ciLp);

        LinearLayout cBtns = new LinearLayout(act);
        cBtns.setOrientation(LinearLayout.HORIZONTAL);
        Button loadFileBtn = smallBtn(act, "Đọc cookies.txt", theme.chipBg, theme.textPrimary);
        Button saveCookieBtn = smallBtn(act, "Lưu & Kiểm tra", theme.accentRed, Color.WHITE);
        cBtns.addView(loadFileBtn, new LinearLayout.LayoutParams(0, CompatUi.dp(act, 38), 1f));
        cBtns.addView(new View(act), new LinearLayout.LayoutParams(CompatUi.dp(act, 8), 1));
        cBtns.addView(saveCookieBtn, new LinearLayout.LayoutParams(0, CompatUi.dp(act, 38), 1f));
        advBox.addView(cBtns);

        TextView h2 = new TextView(act);
        h2.setText("OAuth Thiết bị (google.com/device — BYO)");
        h2.setTextColor(theme.textPrimary);
        h2.setTextSize(13f);
        h2.setTypeface(Typeface.DEFAULT_BOLD);
        h2.setPadding(0, CompatUi.dp(act, 14), 0, CompatUi.dp(act, 4));
        advBox.addView(h2);

        final EditText clientIdInput = new EditText(act);
        clientIdInput.setHint("OAuth Client ID");
        clientIdInput.setText(prefs.getOauthClientId());
        clientIdInput.setTextColor(theme.textPrimary);
        clientIdInput.setHintTextColor(theme.textSecondary);
        clientIdInput.setTextSize(12f);
        CompatUi.setRoundedBg(clientIdInput, theme.chipBg, 6f, theme.divider, 1f);
        clientIdInput.setPadding(CompatUi.dp(act, 10), CompatUi.dp(act, 8), CompatUi.dp(act, 10), CompatUi.dp(act, 8));
        advBox.addView(clientIdInput);

        final EditText clientSecretInput = new EditText(act);
        clientSecretInput.setHint("OAuth Client Secret (nếu có)");
        clientSecretInput.setText(prefs.getOauthClientSecret());
        clientSecretInput.setTextColor(theme.textPrimary);
        clientSecretInput.setHintTextColor(theme.textSecondary);
        clientSecretInput.setTextSize(12f);
        CompatUi.setRoundedBg(clientSecretInput, theme.chipBg, 6f, theme.divider, 1f);
        clientSecretInput.setPadding(CompatUi.dp(act, 10), CompatUi.dp(act, 8), CompatUi.dp(act, 10), CompatUi.dp(act, 8));
        LinearLayout.LayoutParams csLp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
        csLp.setMargins(0, CompatUi.dp(act, 6), 0, CompatUi.dp(act, 8));
        advBox.addView(clientSecretInput, csLp);

        final TextView oauthOut = new TextView(act);
        oauthOut.setTextColor(Color.parseColor("#FFD54F"));
        oauthOut.setTextSize(12.5f);
        oauthOut.setPadding(0, CompatUi.dp(act, 2), 0, CompatUi.dp(act, 6));
        advBox.addView(oauthOut);

        Button deviceBtn = smallBtn(act, "Lấy mã OAuth thiết bị", theme.chipBg, theme.textPrimary);
        advBox.addView(deviceBtn, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, CompatUi.dp(act, 38)));

        root.addView(advBox);

        if (prefs.isSignedIn()) {
            Button signOutBtn = smallBtn(act, I18n.tr("Đăng xuất tài khoản", "Sign Out"), Color.parseColor("#3A1A1F"), Color.parseColor("#FF8095"));
            LinearLayout.LayoutParams soLp = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT, CompatUi.dp(act, 38));
            soLp.setMargins(0, CompatUi.dp(act, 14), 0, 0);
            signOutBtn.setOnClickListener(new View.OnClickListener() {
                @Override public void onClick(View v) {
                    prefs.clearAccount();
                    EbutYouApp.get().syncRuntimePrefs();
                    cookieInput.setText("");
                    statusTv.setText("Đã đăng xuất (chế độ ẩn danh)");
                    statusTv.setTextColor(theme.textSecondary);
                    if (onChanged != null) onChanged.run();
                    dlg.dismiss();
                }
            });
            root.addView(signOutBtn, soLp);
        }

        scroll.addView(root);

        loadFileBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                File f = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "ebutyou_cookies.txt");
                if (!f.exists()) f = new File(Environment.getExternalStorageDirectory(), "ebutyou_cookies.txt");
                if (!f.exists()) {
                    Toast.makeText(act, "Không thấy file Download/ebutyou_cookies.txt", Toast.LENGTH_LONG).show();
                    return;
                }
                try {
                    BufferedReader br = new BufferedReader(new InputStreamReader(new FileInputStream(f), "UTF-8"));
                    StringBuilder sb = new StringBuilder();
                    String line;
                    while ((line = br.readLine()) != null) sb.append(line).append('\n');
                    br.close();
                    cookieInput.setText(sb.toString());
                    Toast.makeText(act, "Đã đọc " + f.getName(), Toast.LENGTH_SHORT).show();
                } catch (Throwable t) {
                    Toast.makeText(act, "Lỗi đọc file: " + t.getMessage(), Toast.LENGTH_LONG).show();
                }
            }
        });

        saveCookieBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                final String raw = cookieInput.getText().toString();
                if (!AccountAuth.hasValidCookie(raw)) {
                    Toast.makeText(act, "Cookie thiếu SAPISID hoặc __Secure-3PAPISID", Toast.LENGTH_LONG).show();
                    return;
                }
                prefs.setAuthCookie(raw);
                EbutYouApp.get().syncRuntimePrefs();
                statusTv.setText("Đang kiểm tra phiên...");
                statusTv.setTextColor(Color.parseColor("#FFD54F"));
                new Thread(new Runnable() {
                    @Override public void run() {
                        com.caygao.ebutyou.api.VideoModels.AccountProfile prof = null;
                        boolean ok = false;
                        try {
                            prof = EbutYouApp.get().getRepository().fetchAccountProfile();
                            if (prof != null) {
                                prefs.setAccountProfile(prof.name, prof.handle, prof.email, prof.avatarUrl);
                                ok = true;
                            } else {
                                ok = EbutYouApp.get().getRepository().verifyAccountCookie(prefs.getAuthCookie());
                            }
                        } catch (Throwable ignored) {}
                        final com.caygao.ebutyou.api.VideoModels.AccountProfile finalProf = prof;
                        final boolean valid = ok;
                        act.runOnUiThread(new Runnable() {
                            @Override public void run() {
                                String disp = (finalProf != null && finalProf.name.length() > 0) ? finalProf.name : "Cookie (SAPISID)";
                                statusTv.setText(valid ? ("Đăng nhập thành công: " + disp) : "Đã lưu Cookie");
                                statusTv.setTextColor(valid ? Color.parseColor("#2ECC71") : Color.parseColor("#FFB74D"));
                                if (onChanged != null) onChanged.run();
                            }
                        });
                    }
                }, "EbutVerifyCookie").start();
            }
        });

        deviceBtn.setOnClickListener(new View.OnClickListener() {
            @Override public void onClick(View v) {
                final String cid = clientIdInput.getText().toString().trim();
                final String csec = clientSecretInput.getText().toString().trim();
                if (cid.length() == 0) {
                    oauthOut.setText("Vui lòng nhập OAuth Client ID trước.");
                    return;
                }
                oauthOut.setText("Đang xin mã thiết bị...");
                new Thread(new Runnable() {
                    @Override public void run() {
                        try {
                            final AccountAuth.DeviceCodeResult dc = AccountAuth.requestDeviceCode(HttpClientRouter.get(), cid);
                            act.runOnUiThread(new Runnable() {
                                @Override public void run() {
                                    oauthOut.setText("Mở " + dc.verificationUrl + "\nNhập mã: " + dc.userCode + "\nĐang chờ xác nhận...");
                                }
                            });
                            long deadline = System.currentTimeMillis() + Math.min(dc.expiresInSec, 180) * 1000L;
                            while (System.currentTimeMillis() < deadline && dlg.isShowing()) {
                                Thread.sleep(Math.max(4, dc.intervalSec) * 1000L);
                                final AccountAuth.TokenResult tr = AccountAuth.pollDeviceToken(HttpClientRouter.get(), cid, csec, dc.deviceCode);
                                if (tr.isOk()) {
                                    prefs.saveOauthTokens(cid, csec, tr.accessToken, tr.refreshToken, tr.expiresAtEpochSec);
                                    EbutYouApp.get().syncRuntimePrefs();
                                    act.runOnUiThread(new Runnable() {
                                        @Override public void run() {
                                            oauthOut.setText("Đăng nhập OAuth TV thành công!");
                                            statusTv.setText("Đã đăng nhập: OAuth TV");
                                            statusTv.setTextColor(Color.parseColor("#2ECC71"));
                                            if (onChanged != null) onChanged.run();
                                        }
                                    });
                                    return;
                                }
                                if (!"authorization_pending".equals(tr.error) && !"slow_down".equals(tr.error)) {
                                    throw new RuntimeException(tr.error);
                                }
                            }
                        } catch (final Throwable t) {
                            act.runOnUiThread(new Runnable() {
                                @Override public void run() { oauthOut.setText("Lỗi OAuth: " + t.getMessage()); }
                            });
                        }
                    }
                }, "EbutOAuthDevice").start();
            }
        });

        dlg.setOnDismissListener(new DialogInterface.OnDismissListener() {
            @Override public void onDismiss(DialogInterface dialog) {
                if (activeServer[0] != null) {
                    activeServer[0].close();
                    activeServer[0] = null;
                }
            }
        });

        dlg.show();
    }

    private static void showSendToOldPhoneDialog(final Activity act, EbutTheme theme, final String cookie) {
        LinearLayout box = new LinearLayout(act);
        box.setOrientation(LinearLayout.VERTICAL);
        int p = CompatUi.dp(act, 16);
        box.setPadding(p, p, p, p);

        final EditText pinEt = new EditText(act);
        pinEt.setHint("Nhập mã 6 số hiển thị trên máy cổ");
        pinEt.setInputType(InputType.TYPE_CLASS_NUMBER);
        pinEt.setTextSize(18f);
        pinEt.setGravity(Gravity.CENTER);
        box.addView(pinEt);

        final EditText ipEt = new EditText(act);
        ipEt.setHint("IP máy cổ (để trống để tự tìm qua Wi-Fi)");
        ipEt.setSingleLine(true);
        ipEt.setTextSize(13f);
        box.addView(ipEt);

        new AlertDialog.Builder(act)
                .setTitle("Gửi tài khoản sang máy cổ")
                .setView(box)
                .setNegativeButton("Hủy", null)
                .setPositiveButton("Gửi ngay", new DialogInterface.OnClickListener() {
                    @Override public void onClick(DialogInterface dialog, int which) {
                        final String pin = pinEt.getText().toString();
                        final String ip = ipEt.getText().toString();
                        Toast.makeText(act, ip.trim().length() == 0
                                ? "Đang tự tìm máy trong mạng LAN (UDP + quét cổng 18765)..."
                                : "Đang gửi tài khoản...", Toast.LENGTH_SHORT).show();
                        new Thread(new Runnable() {
                            @Override public void run() {
                                try {
                                    final String msg = PairingLoginServer.sendPairingOverLan(
                                            HttpClientRouter.get(), pin, cookie, ip,
                                            PairingLoginServer.DEFAULT_UDP_PORT,
                                            PairingLoginServer.DEFAULT_HTTP_PORT);
                                    act.runOnUiThread(new Runnable() {
                                        @Override public void run() { Toast.makeText(act, msg, Toast.LENGTH_LONG).show(); }
                                    });
                                } catch (final Throwable t) {
                                    act.runOnUiThread(new Runnable() {
                                        @Override public void run() { Toast.makeText(act, "Lỗi: " + t.getMessage(), Toast.LENGTH_LONG).show(); }
                                    });
                                }
                            }
                        }, "EbutPairSend").start();
                    }
                }).show();
    }

    private static Button smallBtn(Activity act, String label, int bg, int fg) {
        Button b = new Button(act);
        b.setText(label);
        b.setTextColor(fg);
        b.setTextSize(12.5f);
        b.setAllCaps(false);
        CompatUi.setRoundedBg(b, bg, 10f, 0, 0);
        return b;
    }
}
