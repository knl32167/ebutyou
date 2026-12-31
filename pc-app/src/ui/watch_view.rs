//! Native Watch view backed directly by `libmpv` OpenGL FBO rendering (zero Edge/WebView!).
//! Mirrors real YouTube desktop layout: Player + Meta + Description + Related Video Grid below,
//! plus optional right Up Next / Queue sidebar on wide windows with full-row clickable items
//! and automatic infinite scroll pagination.

use crate::models::VideoItem;
use crate::ui::feed_view::{render_video_card, truncate_chars};
use crate::ui::i18n::tr;
use crate::ui::icons::{self, UiIcon};
use crate::ui::EbutDesktopApp;
use eframe::egui::{self, Color32, RichText, Rounding, Sense, Stroke, Vec2};
use std::collections::HashSet;

pub fn render_watch_view(app: &mut EbutDesktopApp, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
    let en = app.settings.language == "en";
    let Some(video) = app.current_video.clone() else {
        app.active_tab = crate::ui::ActiveTab::Home;
        return;
    };

    if app.fullscreen {
        let primary_w = ui.available_width();
        let player_h = (ui.available_height() - 80.0).max(240.0);
        render_player_surface(app, ui, &video, primary_w, player_h, en);
        render_control_bar(app, ui, &video, primary_w, en);
        return;
    }

    let raw_w = ui.available_width();
    let max_watch_w = 1600.0_f32;
    let avail_w = raw_w.min(max_watch_w);
    let left_pad = ((raw_w - avail_w) * 0.5).max(0.0);
    let show_side = avail_w >= 900.0;
    let side_w = if !show_side {
        0.0
    } else if avail_w >= 1100.0 {
        360.0
    } else {
        320.0
    };
    let col_gap = 20.0_f32;
    let primary_w = if show_side {
        (avail_w - side_w - col_gap - 12.0).max(420.0)
    } else {
        (avail_w - 16.0).max(320.0)
    };
    let view_h = ui.available_height();

    let mut open_next: Option<VideoItem> = None;

    ui.horizontal_top(|ui| {
        if left_pad > 0.0 {
            ui.add_space(left_pad);
        }

        // Primary Column: Pinned Player + Control Bar + Sticky Title Header ABOVE scrollable Meta -> Desc -> Related Grid
        ui.vertical(|ui| {
            ui.set_width(primary_w);
            ui.set_max_width(primary_w);

            let inner_w = (primary_w - 8.0).max(300.0);
            let cap_h = (view_h * 0.54).clamp(240.0, 540.0);
            let player_h = (inner_w * 9.0 / 16.0).min(cap_h).max(220.0);

            render_player_surface(app, ui, &video, inner_w, player_h, en);
            render_control_bar(app, ui, &video, inner_w, en);

            // Sticky compact title header bar (matches Android pinnedTitleBar) when scrolled past main title
            if app.watch_scrolled_past_title {
                ui.add_space(4.0);
                let stick_resp = egui::Frame::none()
                    .fill(app.palette.surface)
                    .stroke(Stroke::new(1.0_f32, app.palette.border))
                    .rounding(Rounding::same(8.0))
                    .inner_margin(egui::Margin::symmetric(10.0, 6.0))
                    .show(ui, |ui| {
                        ui.set_width((inner_w - 22.0).max(200.0));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            let (av_rect, _) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::hover());
                            if let Some(tid) = app.thumbs.get_or_fetch_circle(
                                ui.ctx(),
                                &format!("ch_{}", video.channel_avatar_url),
                                &video.channel_avatar_url,
                            ) {
                                ui.painter().image(
                                    tid,
                                    av_rect,
                                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().circle_filled(
                                    av_rect.center(),
                                    13.0,
                                    crate::ui::feed_view::avatar_color(&video.channel),
                                );
                                let init = video.channel.chars().next().unwrap_or('?').to_uppercase().to_string();
                                ui.painter().text(
                                    av_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    init,
                                    egui::FontId::proportional(12.0),
                                    Color32::WHITE,
                                );
                            }
                            let title_max_chars = ((inner_w - 140.0) / 7.5).clamp(24.0, 96.0) as usize;
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.label(
                                    RichText::new(truncate_chars(&video.title, title_max_chars))
                                        .strong()
                                        .size(13.0)
                                        .color(app.palette.text),
                                );
                                ui.label(
                                    RichText::new(truncate_chars(&video.channel, 42))
                                        .size(11.0)
                                        .color(app.palette.muted),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(
                                    RichText::new(tr(en, "↑ Đầu trang", "↑ Top"))
                                        .size(11.0)
                                        .color(app.palette.muted),
                                );
                            });
                        });
                    });
                let stick_click = ui.interact(
                    stick_resp.response.rect,
                    ui.make_persistent_id("watch_sticky_title_click"),
                    Sense::click(),
                );
                if stick_click.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if stick_click.clicked() {
                    app.watch_scroll_reset = true;
                }
            }

            let mut main_scroll = egui::ScrollArea::vertical()
                .id_salt("watch_main_scroll")
                .auto_shrink([false, false]);
            if app.watch_scroll_reset {
                main_scroll = main_scroll.vertical_scroll_offset(0.0);
                app.watch_scroll_reset = false;
                app.watch_scrolled_past_title = false;
            }

            let main_out = main_scroll.show(ui, |ui| {
                // Title + Channel + Action buttons
                ui.add_space(10.0);
                ui.label(RichText::new(&video.title).strong().size(18.0).color(app.palette.text));
                ui.add_space(8.0);

                let ch_id = if video.channel_id.is_empty() {
                    video.channel.clone()
                } else {
                    video.channel_id.clone()
                };
                let is_sub = app.sub_ids.contains(&ch_id);
                let is_saved = app.saved_ids.contains(&video.id);

                ui.horizontal_wrapped(|ui| {
                    let (av_rect, _) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::hover());
                    if let Some(tid) = app.thumbs.get_or_fetch_circle(
                        ui.ctx(),
                        &format!("ch_{}", video.channel_avatar_url),
                        &video.channel_avatar_url,
                    ) {
                        ui.painter().image(
                            tid,
                            av_rect,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            Color32::WHITE,
                        );
                    } else {
                        ui.painter().circle_filled(
                            av_rect.center(),
                            18.0,
                            crate::ui::feed_view::avatar_color(&video.channel),
                        );
                        let init = video.channel.chars().next().unwrap_or('?').to_uppercase().to_string();
                        ui.painter().text(
                            av_rect.center(),
                            egui::Align2::CENTER_CENTER,
                            init,
                            egui::FontId::proportional(15.0),
                            Color32::WHITE,
                        );
                    }
                    ui.label(RichText::new(&video.channel).strong().size(14.0));
                    if !app.watch_subs_text.is_empty() {
                        ui.label(RichText::new(&app.watch_subs_text).size(12.0).color(app.palette.muted));
                    }
                    if icons::pill_button(
                        ui,
                        None,
                        if is_sub {
                            tr(en, "Đã đăng ký", "Subscribed")
                        } else {
                            tr(en, "Đăng ký", "Subscribe")
                        },
                        app.palette,
                        is_sub,
                        !is_sub,
                        None,
                    ) {
                        app.toggle_subscribe(&ch_id, &video.channel, &video.channel_avatar_url);
                    }
                    ui.add_space(6.0);
                    if icons::pill_button(
                        ui,
                        Some(if is_saved { UiIcon::BookmarkFilled } else { UiIcon::Bookmark }),
                        if is_saved {
                            tr(en, "Đã lưu", "Saved")
                        } else {
                            tr(en, "Lưu", "Save")
                        },
                        app.palette,
                        is_saved,
                        false,
                        None,
                    ) {
                        app.toggle_saved(video.clone());
                    }
                    if icons::pill_button(
                        ui,
                        Some(UiIcon::Download),
                        tr(en, "Tải về", "Download"),
                        app.palette,
                        false,
                        false,
                        None,
                    ) {
                        app.open_download_modal(vec![video.clone()], String::new());
                    }
                    if icons::icon_button(
                        ui,
                        UiIcon::MinimizeTray,
                        app.palette,
                        32.0,
                        false,
                        tr(en, "Chạy nền (khay hệ thống)", "Minimize to system tray"),
                    ) {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    }
                    if icons::icon_button(
                        ui,
                        UiIcon::CopyLink,
                        app.palette,
                        32.0,
                        false,
                        tr(en, "Sao chép link", "Copy link"),
                    ) {
                        ui.output_mut(|o| {
                            o.copied_text = format!("https://www.youtube.com/watch?v={}", video.id);
                        });
                        app.toast(tr(en, "Đã sao chép liên kết", "Link copied"));
                    }
                });

                // Description card
                ui.add_space(10.0);
                let tel_meta = app.mpv.as_ref().map(|m| m.telemetry()).unwrap_or_default();
                egui::Frame::none()
                    .fill(app.palette.surface)
                    .stroke(Stroke::new(1.0_f32, app.palette.border))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(egui::Margin::symmetric(14.0, 12.0))
                    .show(ui, |ui| {
                        ui.set_width((inner_w - 30.0).max(200.0));
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if !video.views_text.is_empty() {
                                ui.label(RichText::new(&video.views_text).strong().size(12.5));
                            }
                            if !video.published_text.is_empty() {
                                ui.label(RichText::new(&video.published_text).size(12.5).color(app.palette.muted));
                            }
                            if !app.audio_only && tel_meta.video_w > 0 && tel_meta.video_h > 0 {
                                render_micro_tag(
                                    ui,
                                    &format!("{}×{}", tel_meta.video_w, tel_meta.video_h),
                                    app.palette.chip,
                                    app.palette.border,
                                    app.palette.text,
                                );
                            }
                            if let Some(det) = &app.current_details {
                                render_micro_tag(
                                    ui,
                                    &det.source_used,
                                    app.palette.nav_active,
                                    app.palette.accent.gamma_multiply(0.55),
                                    app.palette.accent,
                                );
                            }
                        });
                        if !app.watch_description.is_empty() {
                            ui.add_space(4.0);
                            let shown = if app.desc_expanded {
                                app.watch_description.clone()
                            } else {
                                truncate_chars(&app.watch_description, 280)
                            };
                            ui.label(RichText::new(shown).size(12.5).color(app.palette.muted));
                            if app.watch_description.chars().count() > 280 {
                                if ui
                                    .link(if app.desc_expanded {
                                        tr(en, "Thu gọn", "Show less")
                                    } else {
                                        tr(en, "Xem thêm", "Show more")
                                    })
                                    .clicked()
                                {
                                    app.desc_expanded = !app.desc_expanded;
                                }
                            }
                        }
                    });

                // Narrow-screen Playing Queue
                if !show_side && !app.queue.is_empty() {
                    ui.add_space(16.0);
                    if let Some(chosen) = render_queue_section(app, ui, en) {
                        open_next = Some(chosen);
                    }
                }

                // Real YouTube style: "Video khác dành cho bạn" grid directly BELOW description
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr(en, "Video khác dành cho bạn", "More videos to watch"))
                            .strong()
                            .size(16.0)
                            .color(app.palette.text),
                    );
                });
                ui.add_space(10.0);

                let below_items = collect_below_player_videos(app, &video.id);
                if below_items.is_empty() {
                    if app.watch_related_loading || app.watch_loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(tr(en, "Đang tải video đề xuất...", "Loading recommended videos..."));
                        });
                    } else if ui.button(tr(en, "Tải video đề xuất", "Load recommended videos")).clicked() {
                        app.load_more_related();
                    }
                } else {
                    let cols = if inner_w >= 860.0 {
                        3
                    } else if inner_w >= 540.0 {
                        2
                    } else {
                        1
                    };
                    let gap = 14.0_f32;
                    let card_w = (((inner_w - gap * ((cols - 1) as f32)) / (cols as f32)) - 2.0)
                        .floor()
                        .max(180.0);
                    for row in below_items.chunks(cols) {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = gap;
                            for rv in row {
                                render_video_card(app, ui, rv, card_w, en);
                            }
                        });
                        ui.add_space(gap);
                    }

                    ui.add_space(6.0);
                    ui.vertical_centered(|ui| {
                        if app.watch_related_loading {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(tr(en, "Đang tải thêm video đề xuất...", "Loading more related videos..."));
                            });
                        } else if app.watch_related_has_more {
                            if ui
                                .add(
                                    egui::Button::new(tr(en, "Tải thêm video đề xuất", "Load more related videos"))
                                        .fill(app.palette.chip)
                                        .rounding(Rounding::same(16.0))
                                        .min_size(Vec2::new(200.0, 36.0)),
                                )
                                .clicked()
                            {
                                app.load_more_related();
                            }
                        }
                    });
                }
                ui.add_space(28.0);
            });

            // Track scroll offset for sticky title header bar & auto-load more near bottom
            app.watch_scrolled_past_title = main_out.state.offset.y > 52.0;
            if main_out.content_size.y > 0.0
                && main_out.state.offset.y + main_out.inner_rect.height() >= main_out.content_size.y - 360.0
                && !app.watch_related_loading
                && app.watch_related_has_more
            {
                app.load_more_related();
            }
        });

        // Right Column: Playing Queue + Up Next (compact, full-row clickable + infinite scroll)
        if show_side {
            ui.add_space(col_gap);
            ui.vertical(|ui| {
                ui.set_width(side_w);
                ui.set_max_width(side_w);
                let side_out = egui::ScrollArea::vertical()
                    .id_salt("watch_side_scroll")
                    .auto_shrink([false, false])
                    .show_viewport(ui, |ui, viewport| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let start_y = ui.cursor().min.y;
                        if !app.queue.is_empty() {
                            if let Some(chosen) = render_queue_section(app, ui, en) {
                                open_next = Some(chosen);
                            }
                            ui.add_space(8.0);
                            ui.separator();
                            ui.add_space(6.0);
                        }

                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr(en, "Tiếp theo", "Up Next")).strong().size(15.0));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let mut auto = app.settings.autoplay_next;
                                if ui.checkbox(&mut auto, tr(en, "Tự phát", "Autoplay")).changed() {
                                    app.settings.autoplay_next = auto;
                                    let _ = app.state.db.save_settings(&app.settings);
                                }
                            });
                        });
                        ui.add_space(8.0);

                        let total = app.watch_related.len();
                        if total == 0 {
                            if app.watch_related_loading || app.watch_loading {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(tr(en, "Đang tải...", "Loading..."));
                                });
                            } else if ui.button(tr(en, "Tải video đề xuất", "Load related videos")).clicked() {
                                app.load_more_related();
                            }
                        } else {
                            let row_w = (side_w - 14.0).max(240.0);
                            let row_stride = 92.0_f32;
                            let list_top_rel = (ui.cursor().min.y - start_y).max(0.0);
                            let vis_min = (viewport.min.y - list_top_rel).max(0.0);
                            let vis_max = (viewport.max.y - list_top_rel).max(0.0);
                            let first_idx = ((vis_min / row_stride).floor() as isize - 1).max(0) as usize;
                            let last_idx = (((vis_max / row_stride).ceil() as usize) + 1).min(total);
                            if first_idx > 0 {
                                ui.add_space(first_idx as f32 * row_stride);
                            }
                            let vis_slice: Vec<VideoItem> = app.watch_related[first_idx.min(total)..last_idx].to_vec();
                            for (offset, rv) in vis_slice.into_iter().enumerate() {
                                let idx = first_idx + offset;
                                if render_compact_related_row(app, ui, idx, &rv, row_w) {
                                    open_next = Some(rv);
                                }
                                ui.add_space(6.0);
                            }
                            if last_idx < total {
                                ui.add_space((total - last_idx) as f32 * row_stride);
                            }
                            ui.add_space(6.0);
                            ui.vertical_centered(|ui| {
                                if app.watch_related_loading {
                                    ui.horizontal(|ui| {
                                        ui.spinner();
                                        ui.label(tr(en, "Đang tải thêm...", "Loading more..."));
                                    });
                                } else if app.watch_related_has_more {
                                    if ui
                                        .add(
                                            egui::Button::new(tr(en, "Tải thêm", "Load more"))
                                                .fill(app.palette.chip)
                                                .rounding(Rounding::same(14.0))
                                                .min_size(Vec2::new(140.0, 32.0)),
                                        )
                                        .clicked()
                                    {
                                        app.load_more_related();
                                    }
                                }
                            });
                        }
                        ui.add_space(20.0);
                    });

                // Auto-load more when right sidebar scroll reaches bottom
                if side_out.content_size.y > 0.0
                    && side_out.state.offset.y + side_out.inner_rect.height() >= side_out.content_size.y - 260.0
                    && !app.watch_related_loading
                    && app.watch_related_has_more
                {
                    app.load_more_related();
                }
            });
        }
    });

    if let Some(chosen) = open_next {
        app.open_video(chosen, app.session_audio_only, 0.0);
    }
}

fn collect_below_player_videos(app: &EbutDesktopApp, cur_id: &str) -> Vec<VideoItem> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    seen.insert(cur_id.to_string());
    for rv in &app.watch_related {
        if seen.insert(rv.id.clone()) {
            out.push(rv.clone());
        }
    }
    // Blend feed items if related list is still small so the grid below player always feels full like YouTube
    if out.len() < 12 {
        for fv in &app.feed_items {
            if seen.insert(fv.id.clone()) {
                out.push(fv.clone());
            }
            if out.len() >= 18 {
                break;
            }
        }
    }
    out
}

fn render_queue_section(app: &mut EbutDesktopApp, ui: &mut egui::Ui, en: bool) -> Option<VideoItem> {
    let mut open_item: Option<VideoItem> = None;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{} ({})",
                tr(en, "Danh sách đang phát", "Playing Queue"),
                app.queue.len()
            ))
            .strong(),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button(tr(en, "Xóa hết", "Clear")).clicked() {
                app.queue.clear();
            }
        });
    });
    ui.add_space(4.0);
    let q_clone = app.queue.clone();
    let mut remove_idx: Option<usize> = None;
    let mut play_idx: Option<usize> = None;
    for (i, qv) in q_clone.iter().enumerate() {
        ui.horizontal(|ui| {
            let lbl_resp = ui.add(
                egui::Label::new(
                    RichText::new(format!("{}. {}", i + 1, truncate_chars(&qv.title, 34)))
                        .size(12.5)
                        .color(app.palette.text),
                )
                .sense(Sense::click()),
            );
            if lbl_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if lbl_resp.clicked() {
                play_idx = Some(i);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("×").clicked() {
                    remove_idx = Some(i);
                }
            });
        });
    }
    if let Some(i) = play_idx {
        open_item = Some(app.queue.remove(i));
    } else if let Some(i) = remove_idx {
        app.queue.remove(i);
    }
    open_item
}

/// Renders a compact Up Next row where clicking anywhere (thumbnail, title, channel, or padding) triggers playback.
fn render_compact_related_row(
    app: &mut EbutDesktopApp,
    ui: &mut egui::Ui,
    idx: usize,
    rv: &VideoItem,
    row_w: f32,
) -> bool {
    let thumb_w = 128.0_f32;
    let thumb_h = 72.0_f32;
    let est_rect = egui::Rect::from_min_size(ui.cursor().min, Vec2::new(row_w, thumb_h + 12.0));
    let hovered = ui.rect_contains_pointer(est_rect);

    let frame_resp = egui::Frame::none()
        .fill(if hovered { app.palette.hover } else { app.palette.surface })
        .stroke(Stroke::new(
            1.0_f32,
            if hovered {
                app.palette.muted.gamma_multiply(0.6)
            } else {
                app.palette.border
            },
        ))
        .rounding(Rounding::same(10.0))
        .inner_margin(egui::Margin::same(6.0))
        .show(ui, |ui| {
            ui.set_width((row_w - 14.0).max(200.0));
            ui.set_min_height(thumb_h);
            ui.set_max_height(thumb_h);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                // Allocate thumbnail with Sense::hover() so it never swallows the outer row click!
                let (tr_rect, _) = ui.allocate_exact_size(Vec2::new(thumb_w, thumb_h), Sense::hover());
                ui.painter().rect_filled(tr_rect, Rounding::same(8.0), app.palette.thumb_bg);
                if let Some((tid, tsz)) =
                    app.thumbs
                        .get_or_fetch_sized(ui.ctx(), &format!("v_{}", rv.id), &rv.thumbnail_url, &rv.id)
                {
                    crate::ui::thumb_cache::paint_cover_image(ui, tr_rect, tid, tsz, Rounding::same(8.0));
                }
                if rv.is_live || !rv.duration_text.is_empty() {
                    let badge_txt = if rv.is_live { "LIVE" } else { rv.duration_text.as_str() };
                    let badge_bg = if rv.is_live {
                        Color32::from_rgb(225, 29, 72)
                    } else {
                        Color32::from_rgba_unmultiplied(0, 0, 0, 205)
                    };
                    let galley = ui.painter().layout_no_wrap(
                        badge_txt.to_string(),
                        egui::FontId::proportional(10.0),
                        Color32::WHITE,
                    );
                    let bw = galley.size().x + 8.0;
                    let bh = galley.size().y + 3.0;
                    let b_rect = egui::Rect::from_min_size(
                        egui::pos2(tr_rect.right() - bw - 4.0, tr_rect.bottom() - bh - 4.0),
                        Vec2::new(bw, bh),
                    );
                    ui.painter().rect_filled(b_rect, Rounding::same(3.0), badge_bg);
                    ui.painter()
                        .galley(egui::pos2(b_rect.left() + 4.0, b_rect.top() + 1.5), galley, Color32::WHITE);
                }

                let txt_w = (row_w - thumb_w - 38.0).max(80.0);
                ui.vertical(|ui| {
                    ui.set_width(txt_w);
                    ui.set_max_width(txt_w);
                    ui.label(
                        RichText::new(truncate_chars(&rv.title, 48))
                            .strong()
                            .size(12.2)
                            .color(app.palette.text),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(truncate_chars(&rv.channel, 28))
                            .size(11.0)
                            .color(app.palette.muted),
                    );
                    let sub = [rv.views_text.as_str(), rv.published_text.as_str()]
                        .iter()
                        .filter(|s| !s.is_empty())
                        .copied()
                        .collect::<Vec<_>>()
                        .join(" • ");
                    if !sub.is_empty() {
                        ui.label(
                            RichText::new(truncate_chars(&sub, 30))
                                .size(10.5)
                                .color(app.palette.muted),
                        );
                    }
                });
            });
        });

    let click_resp = ui.interact(
        frame_resp.response.rect,
        ui.make_persistent_id(("up_next_row", idx, &rv.id)),
        Sense::click(),
    );
    if click_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    click_resp.clicked()
}

fn render_player_surface(
    app: &mut EbutDesktopApp,
    ui: &mut egui::Ui,
    video: &VideoItem,
    primary_w: f32,
    player_h: f32,
    en: bool,
) {
    let (p_rect, p_resp) = ui.allocate_exact_size(Vec2::new(primary_w, player_h), Sense::click());
    let p_round = Rounding::same(if app.fullscreen { 0.0 } else { 12.0 });
    ui.painter().rect_filled(p_rect, p_round, Color32::BLACK);

    if app.audio_only {
        if let Some((tid, tsz)) =
            app.thumbs
                .get_or_fetch_sized(ui.ctx(), &format!("v_{}", video.id), &video.thumbnail_url, &video.id)
        {
            let art_sz = (player_h * 0.62).clamp(110.0, 260.0);
            let aw = (art_sz * 16.0 / 9.0).min(primary_w - 40.0);
            let art_rect = egui::Rect::from_center_size(
                egui::pos2(p_rect.center().x, p_rect.center().y - 16.0),
                Vec2::new(aw, art_sz),
            );
            crate::ui::thumb_cache::paint_cover_image(ui, art_rect, tid, tsz, Rounding::same(10.0));
        }
        ui.painter().text(
            egui::pos2(p_rect.center().x, p_rect.bottom() - 28.0),
            egui::Align2::CENTER_CENTER,
            tr(en, "Chế độ chỉ nghe nhạc (Audio Only — tiết kiệm băng thông)", "Audio Only Mode (0 video bytes)"),
            egui::FontId::proportional(13.0),
            Color32::from_rgb(200, 205, 215),
        );
    } else if let Some(mpv_gl_arc) = app.mpv_gl.as_ref() {
        let gl_c = mpv_gl_arc.clone();
        let cb = egui::PaintCallback {
            rect: p_rect,
            callback: std::sync::Arc::new(eframe::egui_glow::CallbackFn::new(move |info, painter| {
                let vp = info.viewport_in_pixels();
                let cl = info.clip_rect_in_pixels();
                if let Ok(mut renderer) = gl_c.lock() {
                    renderer.render_to_viewport(
                        painter,
                        [vp.left_px, vp.from_bottom_px, vp.width_px, vp.height_px],
                        [cl.left_px, cl.from_bottom_px, cl.width_px, cl.height_px],
                    );
                }
            })),
        };
        ui.painter().add(cb);
    } else {
        ui.painter().text(
            p_rect.center(),
            egui::Align2::CENTER_CENTER,
            app.mpv_init_error.as_deref().unwrap_or("libmpv-2.dll unavailable"),
            egui::FontId::proportional(14.0),
            Color32::from_rgb(255, 130, 140),
        );
    }

    if p_resp.double_clicked() {
        app.toggle_fullscreen(ui.ctx());
    } else if p_resp.clicked() {
        if let Some(mpv) = &app.mpv {
            mpv.toggle_pause();
        }
    }

    let tel = app.mpv.as_ref().map(|m| m.telemetry()).unwrap_or_default();
    if app.watch_loading || tel.buffering {
        let txt = if app.watch_loading {
            tr(en, "Đang giải mã luồng phát...", "Resolving stream...")
        } else {
            tr(en, "Đang đệm dữ liệu...", "Buffering...")
        };
        let pill_rect = egui::Rect::from_center_size(p_rect.center(), Vec2::new(220.0, 34.0));
        ui.painter().rect_filled(
            pill_rect,
            Rounding::same(16.0),
            Color32::from_rgba_unmultiplied(11, 15, 20, 210),
        );
        ui.painter().text(
            pill_rect.center(),
            egui::Align2::CENTER_CENTER,
            txt,
            egui::FontId::proportional(13.0),
            Color32::WHITE,
        );
    }

    let err_banner = if !app.watch_error.is_empty() {
        Some(app.watch_error.clone())
    } else if !tel.error_msg.is_empty() {
        Some(tel.error_msg.clone())
    } else {
        None
    };
    if let Some(err) = err_banner {
        ui.add_space(4.0);
        egui::Frame::none()
            .fill(Color32::from_rgb(58, 22, 28))
            .rounding(Rounding::same(8.0))
            .inner_margin(egui::Margin::symmetric(10.0, 6.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(err).color(Color32::from_rgb(255, 165, 175)).size(12.5));
                    if ui.button(tr(en, "Thử nguồn khác", "Retry mirror")).clicked() {
                        app.open_video_fresh(video.clone(), app.audio_only, tel.position_sec);
                    }
                });
            });
    }
}

fn render_micro_tag(ui: &mut egui::Ui, text: &str, bg: Color32, border: Color32, fg: Color32) {
    let galley = ui.painter().layout_no_wrap(text.to_string(), egui::FontId::monospace(10.5), fg);
    let pad_x = 7.0_f32;
    let pad_y = 2.5_f32;
    let sz = Vec2::new(galley.size().x + pad_x * 2.0, galley.size().y + pad_y * 2.0);
    let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(8.0), bg);
    ui.painter().rect_stroke(rect, Rounding::same(8.0), Stroke::new(1.0_f32, border));
    ui.painter().galley(egui::pos2(rect.left() + pad_x, rect.top() + pad_y), galley, fg);
}

fn render_control_bar(
    app: &mut EbutDesktopApp,
    ui: &mut egui::Ui,
    _video: &VideoItem,
    bar_w: f32,
    en: bool,
) {
    let tel = app.mpv.as_ref().map(|m| m.telemetry()).unwrap_or_default();
    ui.add_space(6.0);
    let inner_content_w = (bar_w - 28.0).max(260.0);
    egui::Frame::none()
        .fill(app.palette.surface)
        .stroke(Stroke::new(1.0_f32, app.palette.border))
        .rounding(Rounding::same(14.0))
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.set_width(inner_content_w);
            let dur = tel.duration_sec.max(0.0);
            let shown_pos = if app.seeking_active {
                app.seek_preview_sec
            } else {
                tel.position_sec
            };

            // Row 1: Timestamp at start + cleanly indented seekbar + total duration at end (ZERO overlap!)
            let time_w = if dur >= 3600.0 || shown_pos >= 3600.0 { 58.0_f32 } else { 44.0_f32 };
            let seek_gap = 10.0_f32;
            let seek_w = (inner_content_w - time_w * 2.0 - seek_gap * 2.0).max(80.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = seek_gap;
                ui.add_sized(
                    Vec2::new(time_w, 18.0),
                    egui::Label::new(
                        RichText::new(fmt_time(shown_pos))
                            .size(11.5)
                            .monospace()
                            .color(app.palette.text),
                    ),
                );
                render_youtube_seekbar(app, ui, shown_pos, dur, seek_w);
                ui.add_sized(
                    Vec2::new(time_w, 18.0),
                    egui::Label::new(
                        RichText::new(fmt_time(dur))
                            .size(11.5)
                            .monospace()
                            .color(app.palette.muted),
                    ),
                );
            });

            ui.add_space(6.0);

            // Row 2: Icon-first Transport + LTR Volume on left | Mode/Quality/Speed/Fit/Fullscreen on right
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if icons::icon_button(
                    ui,
                    if tel.paused { UiIcon::Play } else { UiIcon::Pause },
                    app.palette,
                    32.0,
                    false,
                    if tel.paused { tr(en, "Phát (Space)", "Play (Space)") } else { tr(en, "Tạm dừng (Space)", "Pause (Space)") },
                ) {
                    if let Some(mpv) = &app.mpv {
                        mpv.toggle_pause();
                    }
                }
                if icons::icon_button(
                    ui,
                    UiIcon::SkipBack10,
                    app.palette,
                    30.0,
                    false,
                    tr(en, "Lùi 10s (J)", "Back 10s (J)"),
                ) {
                    if let Some(mpv) = &app.mpv {
                        mpv.seek_rel(-10.0);
                    }
                }
                if icons::icon_button(
                    ui,
                    UiIcon::SkipFwd10,
                    app.palette,
                    30.0,
                    false,
                    tr(en, "Tới 10s (L)", "Forward 10s (L)"),
                ) {
                    if let Some(mpv) = &app.mpv {
                        mpv.seek_rel(10.0);
                    }
                }
                if icons::icon_button(
                    ui,
                    UiIcon::NextTrack,
                    app.palette,
                    30.0,
                    false,
                    tr(en, "Video tiếp theo", "Next video"),
                ) {
                    app.play_next_in_queue_or_related();
                }

                // Subtle vertical divider between transport and volume
                let (div_r, _) = ui.allocate_exact_size(Vec2::new(6.0, 16.0), Sense::hover());
                ui.painter().line_segment(
                    [egui::pos2(div_r.center().x, div_r.top()), egui::pos2(div_r.center().x, div_r.bottom())],
                    Stroke::new(1.0_f32, app.palette.border),
                );

                // Left-to-right volume icon + thin bar (completely isolated from seekbar & right controls)
                render_youtube_volume(app, ui, tel.volume, tel.muted);

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if icons::icon_button(
                        ui,
                        if app.fullscreen { UiIcon::FullscreenExit } else { UiIcon::FullscreenEnter },
                        app.palette,
                        30.0,
                        app.fullscreen,
                        if app.fullscreen { tr(en, "Thoát toàn màn (F)", "Exit fullscreen (F)") } else { tr(en, "Toàn màn hình (F)", "Fullscreen (F)") },
                    ) {
                        app.toggle_fullscreen(ui.ctx());
                    }
                    if !app.audio_only {
                        if icons::icon_button(
                            ui,
                            if app.video_fill_mode { UiIcon::AspectFill } else { UiIcon::AspectFit },
                            app.palette,
                            30.0,
                            app.video_fill_mode,
                            if app.video_fill_mode {
                                tr(en, "Lấp đầy khung (bấm để về tỷ lệ gốc)", "Fill frame (click for Fit)")
                            } else {
                                tr(en, "Giữ tỷ lệ gốc (bấm để lấp đầy)", "Native aspect Fit (click for Fill)")
                            },
                        ) {
                            app.video_fill_mode = !app.video_fill_mode;
                            if let Some(mpv) = &app.mpv {
                                mpv.set_panscan(app.video_fill_mode);
                            }
                        }
                    }
                    let toggle_clicked = if app.audio_only {
                        icons::pill_button(
                            ui,
                            Some(UiIcon::VideoCam),
                            "Video",
                            app.palette,
                            true,
                            true,
                            Some(tr(
                                en,
                                "Chuyển sang phát Video (lưu cho tới khi thoát hẳn app)",
                                "Switch to Video (persists until full app exit)",
                            )),
                        )
                    } else {
                        icons::icon_button(
                            ui,
                            UiIcon::Headphones,
                            app.palette,
                            30.0,
                            false,
                            tr(
                                en,
                                "Chế độ Chỉ âm thanh (lưu cho tới khi thoát hẳn app)",
                                "Audio Only mode (persists until full app exit)",
                            ),
                        )
                    };
                    if toggle_clicked {
                        let next_audio = !app.audio_only;
                        app.switch_audio_only(next_audio, tel.position_sec);
                    }
                    if let Some(det) = app.current_details.clone() {
                        let cur_lbl = det
                            .streams
                            .get(app.current_stream_idx)
                            .map(|s| {
                                if s.is_audio_only {
                                    "Audio".to_string()
                                } else if s.height > 0 {
                                    format!("{}p", s.height)
                                } else {
                                    s.quality_label.clone()
                                }
                            })
                            .unwrap_or_else(|| "Auto".to_string());
                        egui::ComboBox::from_id_salt("watch_quality_cb")
                            .selected_text(cur_lbl)
                            .width(64.0)
                            .show_ui(ui, |ui| {
                                for (idx, s) in det.streams.iter().enumerate() {
                                    let tag = if s.is_audio_only {
                                        format!("Audio ({}k)", (s.bitrate / 1000).max(64))
                                    } else {
                                        let pfx = if s.source.contains("-Proxy") { " [P]" } else { "" };
                                        format!("{}{pfx}", s.quality_label)
                                    };
                                    if ui.selectable_label(idx == app.current_stream_idx, tag).clicked() {
                                        app.play_stream_index(idx, tel.position_sec);
                                    }
                                }
                            });
                    }
                    egui::ComboBox::from_id_salt("watch_speed_cb")
                        .selected_text(format!("{}x", app.playback_speed))
                        .width(48.0)
                        .show_ui(ui, |ui| {
                            for sp in [0.5f64, 0.75, 1.0, 1.25, 1.5, 2.0] {
                                if ui
                                    .selectable_label((app.playback_speed - sp).abs() < 0.01, format!("{sp}x"))
                                    .clicked()
                                {
                                    app.playback_speed = sp;
                                    if let Some(mpv) = &app.mpv {
                                        mpv.set_speed(sp);
                                    }
                                }
                            }
                        });
                });
            });
        });
}

/// YouTube-style custom thin red seekbar with horizontal thumb inset, hover expansion,
/// ghost preview, circular thumb, and floating dark timestamp pill.
fn render_youtube_seekbar(
    app: &mut EbutDesktopApp,
    ui: &mut egui::Ui,
    pos_sec: f64,
    dur_sec: f64,
    alloc_w: f32,
) {
    let w = alloc_w.max(80.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 18.0), Sense::click_and_drag());
    let hovered = resp.hovered();
    let dragging = resp.dragged();
    let active = hovered || dragging;

    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    // Inset track 6px on both sides so the expanded circular red thumb never clips or hugs labels
    let inset_x = 6.0_f32;
    let track_left = rect.left() + inset_x;
    let track_right = (rect.right() - inset_x).max(track_left + 10.0);
    let track_w = track_right - track_left;

    let safe_dur = dur_sec.max(1.0);
    let ratio = (pos_sec / safe_dur).clamp(0.0, 1.0) as f32;
    let track_h = if active { 5.5_f32 } else { 3.5_f32 };
    let cy = rect.center().y;
    let track_rect = egui::Rect::from_min_max(
        egui::pos2(track_left, cy - track_h * 0.5),
        egui::pos2(track_right, cy + track_h * 0.5),
    );
    let base_col = if app.palette.dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 52)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 42)
    };
    let yt_red = Color32::from_rgb(255, 0, 51);
    let r_round = Rounding::same(track_h * 0.5);

    let painter = ui.painter();
    painter.rect_filled(track_rect, r_round, base_col);

    let hover_ratio = resp.hover_pos().map(|p| ((p.x - track_left) / track_w).clamp(0.0, 1.0));
    if let Some(hr) = hover_ratio {
        if active && hr > ratio {
            let ghost_rect = egui::Rect::from_min_max(
                track_rect.min,
                egui::pos2(track_left + track_w * hr, track_rect.bottom()),
            );
            let ghost_col = if app.palette.dark {
                Color32::from_rgba_unmultiplied(255, 255, 255, 95)
            } else {
                Color32::from_rgba_unmultiplied(15, 23, 42, 85)
            };
            painter.rect_filled(ghost_rect, r_round, ghost_col);
        }
    }

    let play_x = track_left + track_w * ratio;
    if ratio > 0.0 {
        let played_rect = egui::Rect::from_min_max(
            track_rect.min,
            egui::pos2(play_x, track_rect.bottom()),
        );
        painter.rect_filled(played_rect, r_round, yt_red);
    }

    // Red circular thumb (expands on hover/drag)
    let thumb_r = if dragging {
        7.0_f32
    } else if hovered {
        6.2_f32
    } else {
        4.0_f32
    };
    let thumb_center = egui::pos2(play_x, cy);
    if active {
        painter.circle_filled(
            thumb_center,
            thumb_r + 3.5,
            Color32::from_rgba_unmultiplied(255, 0, 51, 56),
        );
    }
    painter.circle_filled(thumb_center, thumb_r, yt_red);

    // Interaction: click or drag to scrub
    if dur_sec > 0.0 {
        let ptr_ratio = resp
            .interact_pointer_pos()
            .or_else(|| resp.hover_pos())
            .map(|p| ((p.x - track_left) / track_w).clamp(0.0, 1.0));
        if dragging {
            if let Some(pr) = ptr_ratio {
                app.seeking_active = true;
                app.seek_preview_sec = (pr as f64) * dur_sec;
            }
        }
        if resp.drag_stopped() {
            let target = app.seek_preview_sec;
            app.seeking_active = false;
            if let Some(mpv) = &app.mpv {
                mpv.seek_abs(target);
            }
        } else if resp.clicked() {
            if let Some(pr) = ptr_ratio {
                let target = (pr as f64) * dur_sec;
                app.seeking_active = false;
                if let Some(mpv) = &app.mpv {
                    mpv.seek_abs(target);
                }
            }
        }

        // Floating hover timestamp pill
        if active {
            if let Some(hr) = hover_ratio {
                let tip_sec = if dragging {
                    app.seek_preview_sec
                } else {
                    (hr as f64) * dur_sec
                };
                let tip_txt = fmt_time(tip_sec);
                let tip_x = (track_left + track_w * hr).clamp(track_left + 26.0, track_right - 26.0);
                let fg_painter = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Tooltip,
                    egui::Id::new("yt_seek_tip"),
                ));
                let galley = fg_painter.layout_no_wrap(
                    tip_txt,
                    egui::FontId::monospace(11.0),
                    Color32::WHITE,
                );
                let pill_w = galley.size().x + 12.0;
                let pill_h = galley.size().y + 6.0;
                let pill_rect = egui::Rect::from_center_size(
                    egui::pos2(tip_x, rect.top() - pill_h * 0.5 - 3.0),
                    Vec2::new(pill_w, pill_h),
                );
                fg_painter.rect_filled(
                    pill_rect,
                    Rounding::same(6.0),
                    Color32::from_rgba_unmultiplied(11, 15, 20, 238),
                );
                fg_painter.rect_stroke(
                    pill_rect,
                    Rounding::same(6.0),
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
                );
                fg_painter.galley(
                    egui::pos2(pill_rect.left() + 6.0, pill_rect.top() + 3.0),
                    galley,
                    Color32::WHITE,
                );
            }
        }
    }
}

/// YouTube-style vector speaker icon + thin volume bar (left-to-right layout, zero overlap).
fn render_youtube_volume(app: &mut EbutDesktopApp, ui: &mut egui::Ui, volume: f64, muted: bool) {
    let vol_eff = if muted { 0.0 } else { volume.clamp(0.0, 150.0) };

    // Crisp vector-painted speaker icon on the left
    let (sp_rect, sp_resp) = ui.allocate_exact_size(Vec2::new(28.0, 28.0), Sense::click());
    if sp_resp.hovered() {
        ui.painter().circle_filled(sp_rect.center(), 14.0, app.palette.hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let sc = sp_rect.center();
    let sp_col = if muted || vol_eff <= 0.1 {
        Color32::from_rgb(255, 70, 90)
    } else {
        app.palette.text
    };
    let cone = vec![
        egui::pos2(sc.x - 7.0, sc.y - 2.6),
        egui::pos2(sc.x - 3.6, sc.y - 2.6),
        egui::pos2(sc.x + 0.4, sc.y - 6.0),
        egui::pos2(sc.x + 0.4, sc.y + 6.0),
        egui::pos2(sc.x - 3.6, sc.y + 2.6),
        egui::pos2(sc.x - 7.0, sc.y + 2.6),
    ];
    ui.painter().add(egui::Shape::convex_polygon(cone, sp_col, Stroke::NONE));

    if muted || vol_eff <= 0.1 {
        let sl_stroke = Stroke::new(1.8_f32, sp_col);
        ui.painter().line_segment(
            [egui::pos2(sc.x + 2.8, sc.y - 3.2), egui::pos2(sc.x + 7.6, sc.y + 3.2)],
            sl_stroke,
        );
        ui.painter().line_segment(
            [egui::pos2(sc.x + 7.6, sc.y - 3.2), egui::pos2(sc.x + 2.8, sc.y + 3.2)],
            sl_stroke,
        );
    } else {
        let w_stroke = Stroke::new(1.4_f32, sp_col);
        let draw_arc = |painter: &egui::Painter, cx: f32, cy: f32, r: f32| {
            let mut pts = Vec::with_capacity(9);
            for k in 0..=8 {
                let a = -0.82_f32 + (k as f32) * (1.64_f32 / 8.0_f32);
                pts.push(egui::pos2(cx + r * a.cos(), cy + r * a.sin()));
            }
            painter.add(egui::Shape::line(pts, w_stroke));
        };
        draw_arc(ui.painter(), sc.x + 0.6, sc.y, 4.0);
        if vol_eff >= 55.0 {
            draw_arc(ui.painter(), sc.x + 0.6, sc.y, 7.2);
        }
    }
    if sp_resp.on_hover_text("M").clicked() {
        if let Some(mpv) = &app.mpv {
            mpv.set_mute(!muted);
        }
    }

    // Thin volume bar immediately to the right of the speaker icon
    let bar_w = 68.0_f32;
    let (v_rect, v_resp) = ui.allocate_exact_size(Vec2::new(bar_w, 20.0), Sense::click_and_drag());
    let active = v_resp.hovered() || v_resp.dragged();
    if active {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let track_h = if active { 4.2_f32 } else { 3.0_f32 };
    let cy = v_rect.center().y;
    let track_rect = egui::Rect::from_min_max(
        egui::pos2(v_rect.left(), cy - track_h * 0.5),
        egui::pos2(v_rect.right(), cy + track_h * 0.5),
    );
    let base_col = if app.palette.dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 58)
    } else {
        Color32::from_rgba_unmultiplied(15, 23, 42, 48)
    };
    let fill_col = if app.palette.dark {
        Color32::WHITE
    } else {
        app.palette.text
    };
    let boost_col = Color32::from_rgb(255, 0, 51);
    let painter = ui.painter();
    painter.rect_filled(track_rect, Rounding::same(track_h * 0.5), base_col);

    let frac = (vol_eff / 150.0).clamp(0.0, 1.0) as f32;
    let frac_100 = (vol_eff / 100.0).clamp(0.0, 1.0) as f32;
    let x_100 = v_rect.left() + bar_w * (100.0 / 150.0);
    let x_cur = v_rect.left() + bar_w * frac;
    if frac > 0.0 {
        let normal_end = x_cur.min(x_100);
        painter.rect_filled(
            egui::Rect::from_min_max(track_rect.min, egui::pos2(normal_end, track_rect.bottom())),
            Rounding::same(track_h * 0.5),
            fill_col,
        );
        if vol_eff > 100.0 && frac_100 >= 1.0 {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(x_100, track_rect.top()),
                    egui::pos2(x_cur, track_rect.bottom()),
                ),
                Rounding::same(track_h * 0.5),
                boost_col,
            );
        }
    }
    let thumb_r = if active { 5.2_f32 } else { 3.8_f32 };
    painter.circle_filled(
        egui::pos2(x_cur, cy),
        thumb_r,
        if vol_eff > 100.0 { boost_col } else { fill_col },
    );

    if v_resp.clicked() || v_resp.dragged() {
        if let Some(p) = v_resp.interact_pointer_pos() {
            let new_vol = (((p.x - v_rect.left()) / bar_w).clamp(0.0, 1.0) as f64) * 150.0;
            if let Some(mpv) = &app.mpv {
                mpv.set_volume(new_vol);
                if muted && new_vol > 0.5 {
                    mpv.set_mute(false);
                }
            }
        }
    }
    if active {
        v_resp.on_hover_text(format!("{}%", vol_eff.round() as i32));
    }
}

pub fn fmt_time(sec: f64) -> String {
    if !sec.is_finite() || sec < 0.0 {
        return "0:00".to_string();
    }
    let total = sec.floor() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
