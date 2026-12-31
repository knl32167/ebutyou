//! Account & Pairing Modal, Download Config Modal, Downloads Drawer, and Settings Modal.

use crate::download_mgr::DownloadRequestItem;
use crate::ui::feed_view::truncate_chars;
use crate::ui::i18n::tr;
use crate::ui::EbutDesktopApp;
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};

pub fn render_modals(app: &mut EbutDesktopApp, ctx: &egui::Context) {
    let en = app.settings.language == "en";

    if app.show_downloads_drawer {
        render_downloads_window(app, ctx, en);
    }
    if app.show_download_modal {
        render_download_modal(app, ctx, en);
    }
    if app.show_account_modal {
        render_account_modal(app, ctx, en);
    }
    if app.show_settings_modal {
        render_settings_modal(app, ctx, en);
    }
}

fn render_downloads_window(app: &mut EbutDesktopApp, ctx: &egui::Context, en: bool) {
    let mut open = app.show_downloads_drawer;
    egui::Window::new(tr(en, "Quản lý tải xuống", "Downloads Manager"))
        .open(&mut open)
        .default_width(420.0)
        .max_height(460.0)
        .show(ctx, |ui| {
            let snap = app.state.downloads.snapshot();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}: {} | {}: {}",
                        tr(en, "Đang tải", "Active"),
                        snap.active,
                        tr(en, "Hoàn tất", "Done"),
                        snap.done
                    ))
                    .size(12.0)
                    .color(app.palette.muted),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button(tr(en, "Xoá xong", "Clear done")).clicked() {
                        app.state.downloads.clear_finished();
                    }
                    if ui.small_button(tr(en, "Mở thư mục", "Folder")).clicked() {
                        let dir = if app.settings.download_dir.trim().is_empty() {
                            crate::download_mgr::DownloadManager::default_download_dir()
                        } else {
                            std::path::PathBuf::from(app.settings.download_dir.trim())
                        };
                        let _ = std::fs::create_dir_all(&dir);
                        crate::ui::open_in_explorer(&dir);
                    }
                });
            });
            ui.separator();
            if snap.jobs.is_empty() {
                ui.label(RichText::new(tr(en, "Chưa có tác vụ tải nào.", "No download jobs yet.")).color(app.palette.muted));
                return;
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for j in snap.jobs {
                    egui::Frame::none()
                        .fill(app.palette.surface)
                        .stroke(Stroke::new(1.0_f32, app.palette.border))
                        .rounding(Rounding::same(10.0))
                        .inner_margin(egui::Margin::same(8.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(truncate_chars(&j.title, 44)).strong().size(12.5));
                            ui.add(egui::ProgressBar::new((j.progress as f32) / 100.0).text(format!(
                                "{}% • {} ({:.1}/{:.1} MB)",
                                j.progress, j.status, j.downloaded_mb, j.total_mb
                            )));
                            if !j.error_msg.is_empty() {
                                ui.label(RichText::new(&j.error_msg).size(11.0).color(Color32::from_rgb(255, 110, 125)));
                            }
                            ui.horizontal(|ui| {
                                if matches!(j.status.as_str(), "queued" | "resolving" | "downloading" | "muxing") {
                                    if ui.small_button(tr(en, "Huỷ", "Cancel")).clicked() {
                                        app.state.downloads.cancel(&j.id);
                                    }
                                }
                                if matches!(j.status.as_str(), "error" | "cancelled") {
                                    if ui.small_button(tr(en, "Thử lại", "Retry")).clicked() {
                                        app.state.downloads.retry(&j.id);
                                    }
                                }
                                if j.status == "done" && !j.output_path.is_empty() {
                                    if ui.small_button(tr(en, "Mở tệp", "Reveal")).clicked() {
                                        let p = std::path::Path::new(&j.output_path);
                                        if let Some(par) = p.parent() {
                                            crate::ui::open_in_explorer(par);
                                        }
                                    }
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
            });
        });
    app.show_downloads_drawer = open;
}

fn render_download_modal(app: &mut EbutDesktopApp, ctx: &egui::Context, en: bool) {
    let mut open = app.show_download_modal;
    let mut start_now = false;
    egui::Window::new(tr(en, "Tải về (Video / Audio)", "Download (Video / Audio)"))
        .open(&mut open)
        .collapsible(false)
        .default_width(580.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.checkbox(&mut app.dl_group_by_playlist, tr(en, "Gôm vào thư mục playlist", "Group in playlist folder"));
                ui.add(
                    egui::TextEdit::singleline(&mut app.dl_playlist_name)
                        .hint_text(tr(en, "Tên thư mục / Playlist (tùy chọn)", "Folder / Playlist name (optional)"))
                        .desired_width(240.0),
                );
            });
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                for row in &mut app.dl_rows {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(truncate_chars(&row.title, 34)).size(12.5));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            egui::ComboBox::from_id_salt(format!("dl_q_{}", row.video_id))
                                .selected_text(&row.quality)
                                .width(80.0)
                                .show_ui(ui, |ui| {
                                    let opts: &[&str] = if row.media_type == "audio" {
                                        &["opus", "m4a"]
                                    } else {
                                        &["1080p", "720p", "480p", "360p"]
                                    };
                                    for o in opts {
                                        ui.selectable_value(&mut row.quality, (*o).to_string(), *o);
                                    }
                                });
                            egui::ComboBox::from_id_salt(format!("dl_t_{}", row.video_id))
                                .selected_text(&row.media_type)
                                .width(72.0)
                                .show_ui(ui, |ui| {
                                    if ui.selectable_value(&mut row.media_type, "video".to_string(), "video").clicked() {
                                        row.quality = "720p".to_string();
                                    }
                                    if ui.selectable_value(&mut row.media_type, "audio".to_string(), "audio").clicked() {
                                        row.quality = "opus".to_string();
                                    }
                                });
                        });
                    });
                }
            });
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(format!("{} ({})", tr(en, "Bắt đầu tải", "Start Download"), app.dl_rows.len()))
                                .color(Color32::WHITE),
                        )
                        .fill(app.palette.accent)
                        .rounding(Rounding::same(10.0))
                        .min_size(Vec2::new(150.0, 34.0)),
                    )
                    .clicked()
                {
                    start_now = true;
                }
                if ui.button(tr(en, "Đóng", "Cancel")).clicked() {
                    app.show_download_modal = false;
                }
            });
        });

    if start_now {
        let reqs: Vec<DownloadRequestItem> = app
            .dl_rows
            .iter()
            .enumerate()
            .map(|(idx, r)| DownloadRequestItem {
                video_id: r.video_id.clone(),
                title: r.title.clone(),
                channel: r.channel.clone(),
                media_type: r.media_type.clone(),
                quality: r.quality.clone(),
                playlist_name: app.dl_playlist_name.trim().to_string(),
                group_by_playlist: Some(app.dl_group_by_playlist),
                episode_index: if app.dl_rows.len() > 1 { Some(idx + 1) } else { None },
            })
            .collect();
        app.state.downloads.enqueue(reqs);
        app.show_download_modal = false;
        app.show_downloads_drawer = true;
        app.batch_selected.clear();
        app.multi_select_mode = false;
        app.toast(tr(en, "Đã thêm vào hàng tải nền!", "Added to background download queue!"));
    } else if !open {
        app.show_download_modal = false;
    }
}

fn render_account_modal(app: &mut EbutDesktopApp, ctx: &egui::Context, en: bool) {
    let mut open = app.show_account_modal;
    egui::Window::new(tr(en, "Tài khoản & Ghép nối nhanh", "Account & Quick Pairing"))
        .open(&mut open)
        .collapsible(false)
        .default_width(500.0)
        .show(ctx, |ui| {
            let acc = app.account.clone();
            if acc.signed_in {
                let label = if !acc.name.is_empty() { &acc.name } else { &acc.label };
                ui.label(
                    RichText::new(format!("{}: {label}", tr(en, "Đã đăng nhập", "Signed in")))
                        .color(Color32::from_rgb(46, 204, 113))
                        .strong(),
                );
            } else {
                ui.label(RichText::new(tr(en, "Đang ở chế độ Khách", "Guest Mode")).color(app.palette.muted));
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut app.acc_tab, 0, tr(en, "Ghép nối 6 số (LAN)", "6-Digit Pairing"));
                ui.selectable_value(&mut app.acc_tab, 1, "Cookie / cookies.txt");
            });
            ui.separator();

            if app.acc_tab == 0 {
                let ps = app.state.pairing.status();
                ui.label(RichText::new(tr(en, "Nhận tài khoản từ điện thoại:", "Receive from phone:")).strong());
                if ps.active {
                    ui.label(RichText::new(&ps.pin_formatted).size(30.0).strong().color(Color32::from_rgb(255, 213, 79)));
                    if !ps.local_ips.is_empty() {
                        ui.label(format!("LAN: http://{}:{}", ps.local_ips[0], ps.port));
                    }
                    ui.label(RichText::new(&ps.message).size(12.0).color(app.palette.muted));
                    if ui.button(tr(en, "Đóng phiên", "Stop session")).clicked() {
                        app.state.pairing.stop();
                    }
                } else if ui
                    .add(
                        egui::Button::new(RichText::new(tr(en, "Tạo mã 6 số", "Generate 6-Digit PIN")).color(Color32::WHITE))
                            .fill(app.palette.accent)
                            .rounding(Rounding::same(10.0)),
                    )
                    .clicked()
                {
                    app.start_pairing_receive();
                }

                ui.add_space(10.0);
                ui.separator();
                ui.label(RichText::new(tr(en, "Gửi cookie sang điện thoại:", "Send cookie to phone:")).strong());
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut app.pair_send_pin).hint_text("123456").desired_width(110.0));
                    ui.add(
                        egui::TextEdit::singleline(&mut app.pair_send_ip)
                            .hint_text(tr(en, "IP (trống = tự dò LAN)", "IP (blank = auto-detect)"))
                            .desired_width(180.0),
                    );
                    if ui.button(tr(en, "Gửi", "Send")).clicked() {
                        app.send_pairing_to_phone();
                    }
                });
                if !app.pair_send_msg.is_empty() {
                    ui.label(RichText::new(&app.pair_send_msg).size(12.0));
                }
            } else {
                ui.label(tr(
                    en,
                    "Dán chuỗi Cookie (có SAPISID) hoặc nội dung file cookies.txt:",
                    "Paste Cookie header (with SAPISID) or cookies.txt contents:",
                ));
                ui.add(egui::TextEdit::multiline(&mut app.cookie_input).desired_rows(5).desired_width(f32::INFINITY));
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tr(en, "Lưu & Xác thực", "Save & Verify")).color(Color32::WHITE))
                                .fill(app.palette.accent)
                                .rounding(Rounding::same(10.0)),
                        )
                        .clicked()
                    {
                        app.save_cookie_input();
                    }
                    if acc.signed_in && ui.button(tr(en, "Đăng xuất", "Sign Out")).clicked() {
                        let _ = app.state.db.clear_account();
                        app.state.repo.set_auth_cookie("");
                        app.account = app.state.db.get_account_status();
                    }
                });
                if !app.cookie_msg.is_empty() {
                    ui.label(RichText::new(&app.cookie_msg).size(12.0));
                }
            }
        });
    app.show_account_modal = open;
}

fn render_settings_modal(app: &mut EbutDesktopApp, ctx: &egui::Context, en: bool) {
    let mut open = app.show_settings_modal;
    let mut save_clicked = false;
    let mut quit_clicked = false;

    egui::Window::new(tr(en, "Cài đặt EbutYou PC", "EbutYou PC Settings"))
        .open(&mut open)
        .collapsible(false)
        .default_width(480.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr(en, "Ngôn ngữ giao diện:", "UI Language:"));
                egui::ComboBox::from_id_salt("set_lang_cb")
                    .selected_text(if app.settings.language == "en" { "English (EN)" } else { "Tiếng Việt (VI)" })
                    .show_ui(ui, |ui| {
                        if ui.selectable_label(app.settings.language != "en", "Tiếng Việt (VI)").clicked() {
                            app.set_language("vi");
                        }
                        if ui.selectable_label(app.settings.language == "en", "English (EN)").clicked() {
                            app.set_language("en");
                        }
                    });
            });

            if ui.checkbox(&mut app.settings.dark_theme, tr(en, "Giao diện Tối", "Dark Theme")).changed() {
                app.apply_theme(ctx);
            }
            ui.checkbox(&mut app.settings.autoplay_next, tr(en, "Tự phát video tiếp theo", "Autoplay next video"));
            ui.checkbox(
                &mut app.settings.close_to_tray,
                tr(en, "Thu xuống khay hệ thống khi đóng (vẫn phát nền)", "Close to tray (keep playing in background)"),
            );
            ui.checkbox(
                &mut app.settings.group_by_playlist,
                tr(en, "Tự gôm & tạo thư mục theo tên playlist", "Auto-group downloads by playlist folder"),
            );

            ui.add_space(6.0);
            ui.label(tr(en, "Thư mục lưu file tải xuống:", "Download folder:"));
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.settings.download_dir)
                        .hint_text("Downloads\\EbutYou")
                        .desired_width(300.0),
                );
                if ui.button(tr(en, "Chọn...", "Browse...")).clicked() {
                    if let Some(p) = crate::download_mgr::pick_folder_dialog() {
                        app.settings.download_dir = p;
                    }
                }
            });

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(tr(en, "Chất lượng mặc định:", "Default quality:"));
                egui::ComboBox::from_id_salt("set_qual_cb")
                    .selected_text(&app.settings.default_quality)
                    .show_ui(ui, |ui| {
                        for q in ["auto", "1080p", "720p", "480p", "360p", "audio"] {
                            ui.selectable_value(&mut app.settings.default_quality, q.to_string(), q);
                        }
                    });
            });

            ui.add_space(6.0);
            ui.label("Custom Mirror URL:");
            ui.add(egui::TextEdit::singleline(&mut app.settings.custom_mirror_url).desired_width(f32::INFINITY));

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button(tr(en, "Xoá lịch sử xem", "Clear Watch History")).clicked() {
                    let _ = app.state.db.clear_watch_history();
                    app.refresh_library();
                    app.toast(tr(en, "Đã xoá lịch sử xem", "Cleared"));
                }
                if ui.button(tr(en, "Xoá lịch sử tìm kiếm", "Clear Search History")).clicked() {
                    let _ = app.state.db.clear_search_history();
                    app.toast(tr(en, "Đã xoá lịch sử tìm kiếm", "Cleared"));
                }
            });

            ui.add_space(8.0);
            let mpv_status = if app.mpv.is_some() { "libmpv OK" } else { "libmpv missing" };
            ui.label(
                RichText::new(format!("EbutYou PC v2.0.5 Native Desktop • Rust + egui + {mpv_status} • 0 Edge/WebView"))
                    .size(11.5)
                    .color(app.palette.muted),
            );
            ui.label(
                RichText::new(format!("{}: myselfemail2003@gmail.com", tr(en, "Liên hệ", "Contact")))
                    .size(11.0)
                    .color(app.palette.muted),
            );
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new(tr(en, "Lưu cài đặt", "Save Settings")).color(Color32::WHITE))
                            .fill(app.palette.accent)
                            .rounding(Rounding::same(10.0)),
                    )
                    .clicked()
                {
                    save_clicked = true;
                }
                if ui.button(tr(en, "Thoát hoàn toàn", "Quit App")).clicked() {
                    quit_clicked = true;
                }
            });
        });

    if save_clicked {
        let _ = app.state.db.save_settings(&app.settings);
        app.state.repo.set_custom_mirror(&app.settings.custom_mirror_url);
        app.show_settings_modal = false;
        app.toast(tr(en, "Đã lưu cài đặt", "Settings saved"));
    } else if quit_clicked {
        app.quitting = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    } else if !open {
        app.show_settings_modal = false;
    }
}
