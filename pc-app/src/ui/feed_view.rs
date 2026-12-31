//! Native Feed / Explore / Search / Playlist grid view with infinite scroll & batch download select.

use crate::models::VideoItem;
use crate::ui::i18n::tr;
use crate::ui::EbutDesktopApp;
use eframe::egui::{self, Color32, RichText, Rounding, Sense, Stroke, Vec2};

const CHIPS: &[(&str, &str, &str)] = &[
    ("", "Tất cả", "All"),
    ("Âm nhạc", "Âm nhạc", "Music"),
    ("Trò chơi", "Trò chơi", "Gaming"),
    ("Tin tức", "Tin tức", "News"),
    ("Thể thao", "Thể thao", "Sports"),
    ("Podcast", "Podcast", "Podcasts"),
    ("Giải trí", "Giải trí", "Entertainment"),
    ("Công nghệ", "Công nghệ", "Tech"),
    ("Học tập", "Học tập", "Education"),
    ("Ẩm thực", "Ẩm thực", "Food"),
];

pub fn render_grid_view(app: &mut EbutDesktopApp, ui: &mut egui::Ui) {
    let en = app.settings.language == "en";
    let is_home = app.active_tab == crate::ui::ActiveTab::Home && !app.is_search;

    // Category chips (Home only)
    if is_home {
        egui::ScrollArea::horizontal()
            .id_salt("chips_scroll")
            .show(ui, |ui| {
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    for (query, vi, en_s) in CHIPS {
                        let active = app.active_chip == *query;
                        if crate::ui::icons::chip_pill(ui, tr(en, vi, en_s), active, app.palette) {
                            app.active_chip = (*query).to_string();
                            app.active_playlist = None;
                            app.load_feed(false);
                        }
                    }
                });
                ui.add_space(2.0);
            });
        ui.add_space(10.0);
    }

    // Header bar for Explore / Search / Playlist
    if app.active_tab == crate::ui::ActiveTab::Explore || app.is_search || app.active_playlist.is_some() {
        ui.horizontal(|ui| {
            if app.is_search || app.active_playlist.is_some() {
                if ui.button(tr(en, "← Trang chủ", "← Home")).clicked() {
                    app.is_search = false;
                    app.search_query.clear();
                    app.active_playlist = None;
                    app.active_tab = crate::ui::ActiveTab::Home;
                    app.load_feed(false);
                }
            }
            let heading = if let Some(pl) = &app.active_playlist {
                format!("Playlist: {} ({})", pl.title, pl.items.len())
            } else if app.is_search {
                format!("{} \"{}\"", tr(en, "Kết quả cho", "Results for"), app.search_query)
            } else {
                tr(en, "Khám phá & Thịnh hành", "Explore & Trending").to_string()
            };
            ui.label(RichText::new(heading).strong().size(18.0).color(app.palette.text));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !app.feed_source.is_empty() {
                    ui.label(RichText::new(&app.feed_source).size(11.5).color(app.palette.muted));
                }
                if app.active_playlist.is_some() && !app.feed_items.is_empty() {
                    if ui
                        .add(
                            egui::Button::new(RichText::new(tr(en, "Tải cả playlist", "Download Playlist")).color(Color32::WHITE))
                                .fill(app.palette.accent)
                                .rounding(Rounding::same(12.0)),
                        )
                        .clicked()
                    {
                        let items = app.feed_items.clone();
                        let pl_title = app.active_playlist.as_ref().map(|p| p.title.clone()).unwrap_or_default();
                        app.open_download_modal(items, pl_title);
                    }
                    if ui.button(tr(en, "Phát tất cả", "Play All")).clicked() {
                        if let Some(first) = app.feed_items.first().cloned() {
                            app.queue = app.feed_items.iter().skip(1).cloned().collect();
                            app.open_video(first, app.session_audio_only, 0.0);
                        }
                    }
                }
            });
        });
        ui.add_space(10.0);
    }

    // Batch selection bar
    if app.multi_select_mode || !app.batch_selected.is_empty() {
        egui::Frame::none()
            .fill(app.palette.surface)
            .stroke(Stroke::new(1.0_f32, app.palette.border))
            .rounding(Rounding::same(12.0))
            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} {} {}",
                            tr(en, "Đã chọn", "Selected"),
                            app.batch_selected.len(),
                            tr(en, "video", "videos")
                        ))
                        .strong(),
                    );
                    if ui.button(tr(en, "Chọn tất cả", "Select all")).clicked() {
                        for v in &app.feed_items {
                            if !v.is_live {
                                app.batch_selected.insert(v.id.clone(), v.clone());
                            }
                        }
                    }
                    if ui
                        .add_enabled(
                            !app.batch_selected.is_empty(),
                            egui::Button::new(
                                RichText::new(tr(en, "Cấu hình & Tải về", "Configure & Download")).color(Color32::WHITE),
                            )
                            .fill(app.palette.accent)
                            .rounding(Rounding::same(10.0)),
                        )
                        .clicked()
                    {
                        let list: Vec<VideoItem> = app.batch_selected.values().cloned().collect();
                        let pl_name = app.active_playlist.as_ref().map(|p| p.title.clone()).unwrap_or_default();
                        app.open_download_modal(list, pl_name);
                    }
                    if ui.button(tr(en, "Bỏ chọn", "Clear")).clicked() {
                        app.batch_selected.clear();
                        app.multi_select_mode = false;
                    }
                });
            });
        ui.add_space(10.0);
    }

    // States: Loading / Error / Empty
    if app.feed_loading && app.feed_items.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.spinner();
            ui.add_space(8.0);
            ui.label(RichText::new(tr(en, "Đang tải video...", "Loading videos...")).color(app.palette.muted));
        });
        return;
    }

    if let Some(err) = app.feed_error.clone() {
        if app.feed_items.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(70.0);
                ui.label(RichText::new(err).color(Color32::from_rgb(255, 110, 125)));
                ui.add_space(10.0);
                if ui.button(tr(en, "Thử lại", "Retry")).clicked() {
                    app.load_feed(false);
                }
            });
            return;
        }
    }

    if app.feed_items.is_empty() {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.label(
                RichText::new(tr(en, "Chưa có video nào.", "No videos found."))
                    .size(15.0)
                    .color(app.palette.muted),
            );
        });
        return;
    }

    // O(1) virtualized video card grid with exact row stride, max-width cap & scrollbar gutter
    let total_items = app.feed_items.len();
    let raw_w = ui.available_width().max(320.0);
    let max_grid_w = 1560.0_f32;
    let gutter = 18.0_f32;
    let grid_w = (raw_w - gutter).clamp(280.0, max_grid_w);
    let side_pad = ((raw_w - gutter - grid_w) * 0.5).max(0.0);
    let cols = if grid_w >= 1160.0 {
        4
    } else if grid_w >= 820.0 {
        3
    } else if grid_w >= 520.0 {
        2
    } else {
        1
    };
    let gap = 16.0_f32;
    let card_w = (((grid_w - gap * ((cols - 1) as f32)) / (cols as f32)) - 2.0).floor().max(180.0);
    let card_h = card_inner_height(card_w);
    let row_stride = card_h + 2.0 + gap;
    let total_rows = total_items.div_ceil(cols);

    let mut scroll_area = egui::ScrollArea::vertical()
        .id_salt("feed_grid_scroll")
        .auto_shrink([false, false]);
    if app.feed_scroll_reset {
        scroll_area = scroll_area.vertical_scroll_offset(0.0);
        app.feed_scroll_reset = false;
    }
    let scroll_out = scroll_area.show_viewport(ui, |ui, viewport| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let first_row = ((viewport.min.y / row_stride).floor() as isize - 1).max(0) as usize;
        let last_row = (((viewport.max.y / row_stride).ceil() as usize) + 1).min(total_rows);

        if first_row > 0 {
            ui.add_space(first_row as f32 * row_stride);
        }

        let start_idx = (first_row * cols).min(total_items);
        let end_idx = (last_row * cols).min(total_items);
        let visible_items: Vec<VideoItem> = app.feed_items[start_idx..end_idx].to_vec();

        for row in visible_items.chunks(cols) {
            ui.horizontal(|ui| {
                if side_pad > 0.0 {
                    ui.add_space(side_pad);
                }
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

        ui.add_space(8.0);
        ui.vertical_centered(|ui| {
            if app.feed_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(en, "Đang tải thêm video...", "Loading more videos..."));
                });
            } else if !app.feed_continuation.is_empty() && app.active_playlist.is_none() {
                if ui
                    .add(
                        egui::Button::new(tr(en, "Tải thêm video", "Load more videos"))
                            .fill(app.palette.chip)
                            .rounding(Rounding::same(16.0))
                            .min_size(Vec2::new(180.0, 36.0)),
                    )
                    .clicked()
                {
                    app.load_feed(true);
                }
            }
        });
        ui.add_space(28.0);
    });

    // Automatic infinite scroll near bottom (works even when 1 page barely fills tall/wide monitors)
    let content_h = scroll_out.content_size.y;
    let view_h = scroll_out.inner_rect.height();
    let offset_y = scroll_out.state.offset.y;
    if content_h > 0.0
        && offset_y + view_h >= content_h - 420.0
        && !app.feed_loading
        && !app.feed_continuation.is_empty()
        && app.active_playlist.is_none()
    {
        app.load_feed(true);
    }
}

pub const CARD_META_HEIGHT: f32 = 94.0;

pub fn card_inner_height(card_w: f32) -> f32 {
    (card_w * 9.0 / 16.0).floor() + CARD_META_HEIGHT
}

pub fn render_video_card(app: &mut EbutDesktopApp, ui: &mut egui::Ui, v: &VideoItem, card_w: f32, en: bool) {
    let thumb_h = (card_w * 9.0 / 16.0).floor();
    let card_h = thumb_h + CARD_META_HEIGHT;
    let is_selected = app.batch_selected.contains_key(&v.id);
    let is_saved = app.saved_ids.contains(&v.id);

    let is_hovered = ui.rect_contains_pointer(egui::Rect::from_min_size(ui.cursor().min, Vec2::new(card_w, card_h)));
    let border_col = if is_selected {
        app.palette.accent
    } else if is_hovered {
        app.palette.muted.gamma_multiply(0.55)
    } else {
        app.palette.border
    };

    let card_resp = egui::Frame::none()
        .fill(app.palette.surface)
        .stroke(Stroke::new(if is_selected { 2.0_f32 } else { 1.0_f32 }, border_col))
        .rounding(Rounding::same(12.0))
        .show(ui, |ui| {
            ui.set_width(card_w);
            ui.set_max_width(card_w);
            ui.set_min_height(card_h);
            ui.set_max_height(card_h);
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.vertical(|ui| {
                // Thumbnail box (aspect-ratio-preserving cover crop + clipped rounded top corners)
                let (thumb_rect, t_resp) = ui.allocate_exact_size(Vec2::new(card_w, thumb_h), Sense::click());
                if t_resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                let thumb_rounding = Rounding { nw: 12.0, ne: 12.0, sw: 0.0, se: 0.0 };
                ui.painter().rect_filled(thumb_rect, thumb_rounding, app.palette.thumb_bg);

                if let Some((tid, tsz)) = app.thumbs.get_or_fetch_sized(ui.ctx(), &format!("v_{}", v.id), &v.thumbnail_url, &v.id) {
                    crate::ui::thumb_cache::paint_cover_image(ui, thumb_rect, tid, tsz, thumb_rounding);
                }
                let painter = ui.painter();

                // Duration badge
                if v.is_live || !v.duration_text.is_empty() {
                    let badge_txt = if v.is_live { "LIVE" } else { v.duration_text.as_str() };
                    let badge_bg = if v.is_live {
                        Color32::from_rgb(225, 29, 72)
                    } else {
                        Color32::from_rgba_unmultiplied(0, 0, 0, 205)
                    };
                    let galley = painter.layout_no_wrap(
                        badge_txt.to_string(),
                        egui::FontId::proportional(11.0),
                        Color32::WHITE,
                    );
                    let bw = galley.size().x + 10.0;
                    let bh = galley.size().y + 4.0;
                    let b_rect = egui::Rect::from_min_size(
                        egui::pos2(thumb_rect.right() - bw - 8.0, thumb_rect.bottom() - bh - 8.0),
                        Vec2::new(bw, bh),
                    );
                    painter.rect_filled(b_rect, Rounding::same(4.0), badge_bg);
                    painter.galley(egui::pos2(b_rect.left() + 5.0, b_rect.top() + 2.0), galley, Color32::WHITE);
                }

                if t_resp.clicked() {
                    if app.multi_select_mode {
                        app.toggle_batch(v);
                    } else {
                        app.open_video(v.clone(), app.session_audio_only, 0.0);
                    }
                }

                // Metadata with circular channel avatar + crisp vector 3-dot menu
                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_min_height(74.0);
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            let (av_rect, av_resp) = ui.allocate_exact_size(Vec2::new(36.0, 36.0), Sense::click());
                            if av_resp.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if av_resp.clicked() {
                                if app.multi_select_mode {
                                    app.toggle_batch(v);
                                } else {
                                    app.open_video(v.clone(), app.session_audio_only, 0.0);
                                }
                            }
                            if let Some(tid) = app.thumbs.get_or_fetch_circle(
                                ui.ctx(),
                                &format!("ch_{}", v.channel_avatar_url),
                                &v.channel_avatar_url,
                            ) {
                                ui.painter().image(
                                    tid,
                                    av_rect,
                                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            } else {
                                ui.painter().circle_filled(av_rect.center(), 18.0, avatar_color(&v.channel));
                                let init = v.channel.chars().next().unwrap_or('?').to_uppercase().to_string();
                                ui.painter().text(
                                    av_rect.center(),
                                    egui::Align2::CENTER_CENTER,
                                    init,
                                    egui::FontId::proportional(14.5),
                                    Color32::WHITE,
                                );
                            }
                            let text_w = (card_w - 20.0 - 36.0 - 10.0 - 26.0 - 10.0).max(80.0);
                            let meta_col = ui.vertical(|ui| {
                                ui.set_width(text_w);
                                ui.set_max_width(text_w);
                                let title_btn = ui.add(
                                    egui::Label::new(
                                        RichText::new(truncate_chars(&v.title, 56))
                                            .strong()
                                            .size(13.0)
                                            .color(app.palette.text),
                                    )
                                    .wrap()
                                    .sense(Sense::click()),
                                );
                                if title_btn.hovered() {
                                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                                }
                                if title_btn.clicked() {
                                    if app.multi_select_mode {
                                        app.toggle_batch(v);
                                    } else {
                                        app.open_video(v.clone(), app.session_audio_only, 0.0);
                                    }
                                }
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(truncate_chars(&v.channel, 28))
                                        .size(11.5)
                                        .color(app.palette.muted),
                                );
                                let sub = [v.views_text.as_str(), v.published_text.as_str()]
                                    .iter()
                                    .filter(|s| !s.is_empty())
                                    .copied()
                                    .collect::<Vec<_>>()
                                    .join(" • ");
                                if !sub.is_empty() {
                                    ui.label(RichText::new(truncate_chars(&sub, 34)).size(11.0).color(app.palette.muted));
                                }
                            });
                            let meta_click = ui.interact(
                                meta_col.response.rect,
                                ui.make_persistent_id(("card_meta_click", &v.id)),
                                Sense::click(),
                            );
                            if meta_click.hovered() {
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            if meta_click.clicked() {
                                if app.multi_select_mode {
                                    app.toggle_batch(v);
                                } else {
                                    app.open_video(v.clone(), app.session_audio_only, 0.0);
                                }
                            }

                            let (dots_rect, dots_resp) = ui.allocate_exact_size(Vec2::new(26.0, 26.0), Sense::click());
                            if dots_resp.hovered() {
                                ui.painter().circle_filled(dots_rect.center(), 13.0, app.palette.hover);
                                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                            }
                            let dc = dots_rect.center();
                            let dot_col = if dots_resp.hovered() { app.palette.text } else { app.palette.muted };
                            for dy in [-4.5_f32, 0.0_f32, 4.5_f32] {
                                ui.painter().circle_filled(egui::pos2(dc.x, dc.y + dy), 1.6, dot_col);
                            }
                            let popup_id = ui.make_persistent_id(("card_menu", &v.id));
                            if dots_resp.clicked() {
                                ui.memory_mut(|mem| mem.toggle_popup(popup_id));
                            }
                            egui::popup_below_widget(
                                ui,
                                popup_id,
                                &dots_resp,
                                egui::PopupCloseBehavior::CloseOnClick,
                                |ui| {
                                    ui.set_min_width(180.0);
                                    if ui.button(tr(en, "Thêm vào hàng đợi", "Add to queue")).clicked() {
                                        app.add_to_queue(v.clone(), false);
                                    }
                                    if ui.button(tr(en, "Phát tiếp theo", "Play next")).clicked() {
                                        app.add_to_queue(v.clone(), true);
                                    }
                                    if ui.button(tr(en, "Tải về (Video / Audio)", "Download (Video / Audio)")).clicked() {
                                        app.open_download_modal(vec![v.clone()], String::new());
                                    }
                                    if ui
                                        .button(if is_selected {
                                            tr(en, "Bỏ khỏi chọn tải", "Remove from batch")
                                        } else {
                                            tr(en, "Thêm vào hàng tải nhiều", "Add to batch select")
                                        })
                                        .clicked()
                                    {
                                        app.toggle_batch(v);
                                    }
                                    if ui.button(tr(en, "Nghe nền (Audio)", "Play Audio Only")).clicked() {
                                        app.session_audio_only = true;
                                        app.open_video(v.clone(), true, 0.0);
                                    }
                                    if ui
                                        .button(if is_saved {
                                            tr(en, "Bỏ lưu video", "Remove from Saved")
                                        } else {
                                            tr(en, "Lưu video", "Save video")
                                        })
                                        .clicked()
                                    {
                                        app.toggle_saved(v.clone());
                                    }
                                    if ui.button(tr(en, "Sao chép link", "Copy link")).clicked() {
                                        ui.output_mut(|o| {
                                            o.copied_text = format!("https://www.youtube.com/watch?v={}", v.id);
                                        });
                                        app.toast(tr(en, "Đã sao chép liên kết", "Link copied"));
                                    }
                                },
                            );
                        });
                    });
            });
        });

    let _ = card_resp;
}

pub fn avatar_color(name: &str) -> Color32 {
    let palette = [
        Color32::from_rgb(229, 57, 53),
        Color32::from_rgb(216, 27, 96),
        Color32::from_rgb(142, 36, 170),
        Color32::from_rgb(57, 73, 171),
        Color32::from_rgb(30, 136, 229),
        Color32::from_rgb(0, 137, 123),
        Color32::from_rgb(67, 160, 71),
        Color32::from_rgb(251, 140, 0),
    ];
    let hash: usize = name.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    palette[hash % palette.len()]
}

pub fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}
