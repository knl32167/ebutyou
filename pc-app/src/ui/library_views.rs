//! Saved / Watch History / Subscriptions / Offline Downloads / Profile views.

use crate::ui::feed_view::render_video_card;
use crate::ui::i18n::tr;
use crate::ui::EbutDesktopApp;
use eframe::egui::{self, Color32, RichText, Rounding, Sense, Stroke, Vec2};

pub fn render_saved_view(app: &mut EbutDesktopApp, ui: &mut egui::Ui) {
    let en = app.settings.language == "en";
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(en, "Thư viện của bạn", "Your Library")).strong().size(20.0));
        ui.add_space(16.0);
        ui.spacing_mut().item_spacing.x = 8.0;
        for (idx, vi, en_s) in [
            (0usize, "Video đã lưu", "Saved Videos"),
            (1, "Lịch sử xem", "Watch History"),
            (2, "Kênh đăng ký", "Subscriptions"),
        ] {
            if crate::ui::icons::chip_pill(ui, tr(en, vi, en_s), app.lib_subtab == idx, app.palette) {
                app.lib_subtab = idx;
                app.refresh_library();
            }
        }
        if app.lib_subtab == 1 && !app.watch_history.is_empty() {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr(en, "Xoá lịch sử xem", "Clear History")).clicked() {
                    let _ = app.state.db.clear_watch_history();
                    app.refresh_library();
                    app.toast(tr(en, "Đã xoá lịch sử xem", "Watch history cleared"));
                }
            });
        }
    });
    ui.add_space(12.0);

    let raw_w = ui.available_width().max(320.0);
    let max_grid_w = 1560.0_f32;
    let gutter = 18.0_f32;
    let grid_w = (raw_w - gutter).clamp(280.0, max_grid_w);
    let side_pad = ((raw_w - gutter - grid_w) * 0.5).max(0.0);
    let cols = if grid_w >= 1160.0 { 4 } else if grid_w >= 820.0 { 3 } else if grid_w >= 520.0 { 2 } else { 1 };
    let gap = 16.0_f32;
    let card_w = (((grid_w - gap * ((cols - 1) as f32)) / (cols as f32)) - 2.0).floor().max(180.0);
    let row_stride = crate::ui::feed_view::card_inner_height(card_w) + 2.0 + gap;

    egui::ScrollArea::vertical()
        .id_salt("lib_scroll")
        .auto_shrink([false, false])
        .show_viewport(ui, |ui, viewport| {
            ui.spacing_mut().item_spacing.y = 0.0;
            match app.lib_subtab {
                0 => {
                    if app.saved_videos.is_empty() {
                        ui.label(RichText::new(tr(en, "Bạn chưa lưu video nào.", "No saved videos yet.")).color(app.palette.muted));
                        return;
                    }
                    let total = app.saved_videos.len();
                    let total_rows = total.div_ceil(cols);
                    let first_row = ((viewport.min.y / row_stride).floor() as isize - 1).max(0) as usize;
                    let last_row = (((viewport.max.y / row_stride).ceil() as usize) + 1).min(total_rows);
                    if first_row > 0 {
                        ui.add_space(first_row as f32 * row_stride);
                    }
                    let slice = app.saved_videos[(first_row * cols).min(total)..(last_row * cols).min(total)].to_vec();
                    for row in slice.chunks(cols) {
                        ui.horizontal(|ui| {
                            if side_pad > 0.0 { ui.add_space(side_pad); }
                            ui.spacing_mut().item_spacing.x = gap;
                            for v in row {
                                render_video_card(app, ui, v, card_w, en);
                            }
                        });
                        ui.add_space(gap);
                    }
                    if last_row < total_rows {
                        ui.add_space((total_rows - last_row) as f32 * row_stride);
                    }
                }
                1 => {
                    if app.watch_history.is_empty() {
                        ui.label(RichText::new(tr(en, "Chưa có lịch sử xem.", "No watch history yet.")).color(app.palette.muted));
                        return;
                    }
                    let total = app.watch_history.len();
                    let total_rows = total.div_ceil(cols);
                    let first_row = ((viewport.min.y / row_stride).floor() as isize - 1).max(0) as usize;
                    let last_row = (((viewport.max.y / row_stride).ceil() as usize) + 1).min(total_rows);
                    if first_row > 0 {
                        ui.add_space(first_row as f32 * row_stride);
                    }
                    let slice = app.watch_history[(first_row * cols).min(total)..(last_row * cols).min(total)].to_vec();
                    for row in slice.chunks(cols) {
                        ui.horizontal(|ui| {
                            if side_pad > 0.0 { ui.add_space(side_pad); }
                            ui.spacing_mut().item_spacing.x = gap;
                            for v in row {
                                render_video_card(app, ui, v, card_w, en);
                            }
                        });
                        ui.add_space(gap);
                    }
                    if last_row < total_rows {
                        ui.add_space((total_rows - last_row) as f32 * row_stride);
                    }
                }
            _ => {
                if app.subscriptions.is_empty() {
                    ui.label(RichText::new(tr(en, "Bạn chưa đăng ký kênh nào.", "No subscriptions yet.")).color(app.palette.muted));
                    return;
                }
                let subs = app.subscriptions.clone();
                for ch in subs {
                    egui::Frame::none()
                        .fill(app.palette.surface)
                        .stroke(Stroke::new(1.0_f32, app.palette.border))
                        .rounding(Rounding::same(12.0))
                        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let (av_rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::hover());
                                if let Some(tid) = app.thumbs.get_or_fetch_circle(
                                    ui.ctx(),
                                    &format!("sub_{}", ch.avatar_url),
                                    &ch.avatar_url,
                                ) {
                                    ui.painter().image(
                                        tid,
                                        av_rect,
                                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                        Color32::WHITE,
                                    );
                                } else {
                                    ui.painter().circle_filled(av_rect.center(), 18.0, crate::ui::feed_view::avatar_color(&ch.channel_name));
                                    let init = ch.channel_name.chars().next().unwrap_or('?').to_uppercase().to_string();
                                    ui.painter().text(
                                        av_rect.center(),
                                        egui::Align2::CENTER_CENTER,
                                        init,
                                        egui::FontId::proportional(15.0),
                                        Color32::WHITE,
                                    );
                                }
                                if ui.link(RichText::new(&ch.channel_name).strong().size(14.0)).clicked() {
                                    app.search_query = ch.channel_name.clone();
                                    app.is_search = true;
                                    app.active_tab = crate::ui::ActiveTab::Home;
                                    app.load_feed(false);
                                }
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button(tr(en, "Huỷ", "Unsubscribe")).clicked() {
                                        app.toggle_subscribe(&ch.channel_id, &ch.channel_name, &ch.avatar_url);
                                    }
                                });
                            });
                        });
                    ui.add_space(6.0);
                }
            }
        }
    });
}

pub fn render_offline_view(app: &mut EbutDesktopApp, ui: &mut egui::Ui) {
    let en = app.settings.language == "en";
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(en, "Đã tải về (Xem offline)", "Downloaded (Offline Library)")).strong().size(20.0));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.button(tr(en, "Làm mới", "Refresh")).clicked() {
                app.refresh_offline();
            }
            if ui.button(tr(en, "Mở thư mục tải", "Open Folder")).clicked() {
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
    ui.add_space(8.0);

    let playlists: Vec<String> = {
        let mut s = std::collections::BTreeSet::new();
        for d in &app.offline_items {
            if !d.playlist_name.is_empty() {
                s.insert(d.playlist_name.clone());
            }
        }
        s.into_iter().collect()
    };

    ui.horizontal_wrapped(|ui| {
        if ui.selectable_label(app.offline_filter_type == "all" && app.offline_filter_pl.is_empty(), format!("{} ({})", tr(en, "Tất cả", "All"), app.offline_items.len())).clicked() {
            app.offline_filter_type = "all".to_string();
            app.offline_filter_pl.clear();
        }
        if ui.selectable_label(app.offline_filter_type == "video" && app.offline_filter_pl.is_empty(), "Video").clicked() {
            app.offline_filter_type = "video".to_string();
            app.offline_filter_pl.clear();
        }
        if ui.selectable_label(app.offline_filter_type == "audio" && app.offline_filter_pl.is_empty(), "Audio").clicked() {
            app.offline_filter_type = "audio".to_string();
            app.offline_filter_pl.clear();
        }
        for pl in playlists {
            if ui.selectable_label(app.offline_filter_pl == pl, format!("📁 {pl}")).clicked() {
                app.offline_filter_type = "all".to_string();
                app.offline_filter_pl = pl;
            }
        }
    });
    ui.add_space(10.0);

    let filtered: Vec<_> = app
        .offline_items
        .iter()
        .filter(|it| {
            if !app.offline_filter_pl.is_empty() && it.playlist_name != app.offline_filter_pl {
                return false;
            }
            if app.offline_filter_type == "video" && it.media_type != "video" {
                return false;
            }
            if app.offline_filter_type == "audio" && it.media_type != "audio" {
                return false;
            }
            true
        })
        .cloned()
        .collect();

    if filtered.is_empty() {
        ui.label(
            RichText::new(tr(en, "Chưa có video/audio nào được tải về trong mục này.", "No downloaded media in this filter yet."))
                .color(app.palette.muted),
        );
        return;
    }

    egui::ScrollArea::vertical().id_salt("offline_scroll").show(ui, |ui| {
        for it in filtered {
            let mb = (it.size_bytes as f64) / (1024.0 * 1024.0);
            egui::Frame::none()
                .fill(app.palette.surface)
                .stroke(Stroke::new(1.0_f32, app.palette.border))
                .rounding(Rounding::same(12.0))
                .inner_margin(egui::Margin::symmetric(14.0, 10.0))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&it.title).strong().size(14.0));
                            let mut meta = format!("{} • {:.2} MB", it.quality, mb);
                            if !it.playlist_name.is_empty() {
                                meta.push_str(&format!(" • 📁 {}", it.playlist_name));
                            }
                            if !it.exists {
                                meta.push_str(tr(en, " • (Tệp bị di chuyển)", " • (File missing)"));
                            }
                            ui.label(RichText::new(meta).size(11.5).color(if it.exists { app.palette.muted } else { Color32::from_rgb(255, 110, 125) }));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(tr(en, "Xoá", "Delete")).clicked() {
                                let _ = app.state.db.delete_download(&it.id);
                                app.refresh_offline();
                            }
                            if ui.button(tr(en, "Mở thư mục", "Show folder")).clicked() {
                                let p = std::path::Path::new(&it.file_path);
                                if let Some(par) = p.parent() {
                                    crate::ui::open_in_explorer(par);
                                }
                            }
                            if ui
                                .add_enabled(
                                    it.exists,
                                    egui::Button::new(RichText::new(tr(en, "Phát offline", "Play Offline")).color(Color32::WHITE))
                                        .fill(app.palette.accent)
                                        .rounding(Rounding::same(10.0)),
                                )
                                .clicked()
                            {
                                app.open_offline_item(it);
                            }
                        });
                    });
                });
            ui.add_space(8.0);
        }
    });
}

pub fn render_profile_view(app: &mut EbutDesktopApp, ui: &mut egui::Ui) {
    let en = app.settings.language == "en";
    let acc = app.account.clone();
    let display_name = if !acc.name.trim().is_empty() {
        acc.name.clone()
    } else if !acc.label.trim().is_empty() {
        acc.label.clone()
    } else if acc.signed_in {
        tr(en, "Đã đăng nhập", "Signed in").to_string()
    } else {
        tr(en, "Khách (Chưa đăng nhập)", "Guest (Not signed in)").to_string()
    };

    egui::ScrollArea::vertical().id_salt("profile_scroll").show(ui, |ui| {
        // Profile Hero Card
        egui::Frame::none()
            .fill(app.palette.surface)
            .stroke(Stroke::new(1.0_f32, app.palette.border))
            .rounding(Rounding::same(16.0))
            .inner_margin(egui::Margin::same(18.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let (av_rect, _) = ui.allocate_exact_size(Vec2::new(68.0, 68.0), Sense::hover());
                    if acc.signed_in && !acc.avatar_url.is_empty() {
                        if let Some(tid) = app.thumbs.get_or_fetch_circle(ui.ctx(), &format!("av_{}", acc.avatar_url), &acc.avatar_url) {
                            ui.painter().image(
                                tid,
                                av_rect,
                                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        } else {
                            draw_initial_avatar(ui, av_rect, &display_name, app.palette.accent);
                        }
                    } else {
                        draw_initial_avatar(ui, av_rect, if acc.signed_in { &display_name } else { "E" }, app.palette.accent);
                    }
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&display_name).strong().size(20.0));
                        if acc.signed_in {
                            let mut parts = Vec::new();
                            if !acc.handle.is_empty() {
                                parts.push(acc.handle.clone());
                            }
                            if !acc.email.is_empty() {
                                parts.push(acc.email.clone());
                            }
                            if acc.has_cookie {
                                parts.push("Cookie (SAPISID)".to_string());
                            }
                            if !parts.is_empty() {
                                ui.label(RichText::new(parts.join(" • ")).size(12.5).color(Color32::from_rgb(46, 204, 113)));
                            }
                        } else {
                            ui.label(
                                RichText::new(tr(
                                    en,
                                    "Xem tự do không quảng cáo. Đăng nhập bằng mã 6 số hoặc cookie để đồng bộ đề xuất cá nhân.",
                                    "Ad-free viewing. Sign in via 6-digit pairing or cookies to sync your personal feed.",
                                ))
                                .size(12.5)
                                .color(app.palette.muted),
                            );
                        }
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(tr(en, "Đăng nhập / Ghép nối 6 số", "Sign In / 6-Digit Pairing")).color(Color32::WHITE))
                                        .fill(app.palette.accent)
                                        .rounding(Rounding::same(12.0)),
                                )
                                .clicked()
                            {
                                app.show_account_modal = true;
                            }
                            if acc.signed_in && ui.button(tr(en, "Đăng xuất", "Sign Out")).clicked() {
                                let _ = app.state.db.clear_account();
                                app.state.repo.set_auth_cookie("");
                                app.account = app.state.db.get_account_status();
                                app.toast(tr(en, "Đã đăng xuất", "Signed out"));
                            }
                        });
                    });
                });
            });

        ui.add_space(14.0);
        ui.horizontal(|ui| {
            for (lbl, cnt, subtab) in [
                (tr(en, "Video đã lưu", "Saved Videos"), app.saved_videos.len(), 0usize),
                (tr(en, "Video đã xem", "Videos Watched"), app.watch_history.len(), 1),
                (tr(en, "Kênh đăng ký", "Subscriptions"), app.subscriptions.len(), 2),
            ] {
                let resp = egui::Frame::none()
                    .fill(app.palette.surface)
                    .stroke(Stroke::new(1.0_f32, app.palette.border))
                    .rounding(Rounding::same(12.0))
                    .inner_margin(egui::Margin::symmetric(20.0, 14.0))
                    .show(ui, |ui| {
                        ui.set_min_width(140.0);
                        ui.label(RichText::new(cnt.to_string()).strong().size(24.0));
                        ui.label(RichText::new(lbl).size(12.0).color(app.palette.muted));
                    });
                if resp.response.interact(Sense::click()).clicked() {
                    app.lib_subtab = subtab;
                    app.active_tab = crate::ui::ActiveTab::Saved;
                }
            }
        });

        ui.add_space(16.0);
        ui.label(RichText::new(tr(en, "Cài đặt nhanh", "Quick Settings")).strong().size(15.0));
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            let mut dark = app.settings.dark_theme;
            if ui.checkbox(&mut dark, tr(en, "Giao diện Tối", "Dark Theme")).changed() {
                app.settings.dark_theme = dark;
                let _ = app.state.db.save_settings(&app.settings);
                app.apply_theme(ui.ctx());
            }
            let mut auto = app.settings.autoplay_next;
            if ui.checkbox(&mut auto, tr(en, "Tự phát tiếp", "Autoplay")).changed() {
                app.settings.autoplay_next = auto;
                let _ = app.state.db.save_settings(&app.settings);
            }
            ui.label(tr(en, "Ngôn ngữ:", "Language:"));
            egui::ComboBox::from_id_salt("quick_lang_cb")
                .selected_text(if en { "English (EN)" } else { "Tiếng Việt (VI)" })
                .show_ui(ui, |ui| {
                    if ui.selectable_label(!en, "Tiếng Việt (VI)").clicked() {
                        app.set_language("vi");
                    }
                    if ui.selectable_label(en, "English (EN)").clicked() {
                        app.set_language("en");
                    }
                });
        });

        if !app.watch_history.is_empty() {
            ui.add_space(18.0);
            ui.label(RichText::new(tr(en, "Xem gần đây", "Recently Watched")).strong().size(15.0));
            ui.add_space(8.0);
            let avail_w = ui.available_width().max(320.0);
            let cols = if avail_w >= 1000.0 { 4 } else if avail_w >= 700.0 { 3 } else { 2 };
            let gap = 12.0;
            let cw = ((avail_w - gap * ((cols - 1) as f32)) / (cols as f32)).floor().max(160.0);
            let recent: Vec<_> = app.watch_history.iter().take(8).cloned().collect();
            for row in recent.chunks(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for v in row {
                        render_video_card(app, ui, v, cw, en);
                    }
                });
                ui.add_space(gap);
            }
        }
    });
}

fn draw_initial_avatar(ui: &mut egui::Ui, rect: egui::Rect, name: &str, bg: Color32) {
    ui.painter().circle_filled(rect.center(), rect.width() * 0.5, bg);
    let ch = name.chars().next().unwrap_or('E').to_uppercase().to_string();
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        ch,
        egui::FontId::proportional(28.0),
        Color32::WHITE,
    );
}
