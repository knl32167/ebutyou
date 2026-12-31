//! Crisp geometric vector icons & modern rounded pill/chip/button helpers for EbutYou PC.
//! Zero Unicode glyph dependencies (never renders missing `□` boxes on Windows `Segoe UI`).

use crate::ui::Palette;
use eframe::egui::{self, Color32, Pos2, Rounding, Sense, Stroke, Vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiIcon {
    Play,
    Pause,
    SkipBack10,
    SkipFwd10,
    NextTrack,
    FullscreenEnter,
    FullscreenExit,
    AspectFit,
    AspectFill,
    Headphones,
    VideoCam,
    Bookmark,
    BookmarkFilled,
    Download,
    MinimizeTray,
    CopyLink,
    Settings,
    Sun,
    Moon,
    BatchSelect,
    Close,
    Expand,
    User,
}

/// Draws a crisp `16×16`-bounded geometric vector icon centered at `c`.
pub fn draw_icon(painter: &egui::Painter, c: Pos2, icon: UiIcon, color: Color32) {
    let st = Stroke::new(1.6_f32, color);
    let st_thin = Stroke::new(1.35_f32, color);
    match icon {
        UiIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 4.5, c.y - 6.0),
                    Pos2::new(c.x + 6.0, c.y),
                    Pos2::new(c.x - 4.5, c.y + 6.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        UiIcon::Pause => {
            let l = egui::Rect::from_center_size(Pos2::new(c.x - 3.3, c.y), Vec2::new(3.2, 11.6));
            let r = egui::Rect::from_center_size(Pos2::new(c.x + 3.3, c.y), Vec2::new(3.2, 11.6));
            painter.rect_filled(l, Rounding::same(1.0), color);
            painter.rect_filled(r, Rounding::same(1.0), color);
        }
        UiIcon::SkipBack10 => {
            // Circular counter-clockwise arc + left arrowhead
            let r = 5.6_f32;
            let mut pts = Vec::with_capacity(11);
            for k in 0..=10 {
                let a = -2.35 + (k as f32) * (4.70 / 10.0);
                pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            painter.add(egui::Shape::line(pts, st_thin));
            let tip = Pos2::new(c.x + r * (-2.35_f32).cos(), c.y + r * (-2.35_f32).sin());
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(tip.x - 1.2, tip.y + 1.0),
                    Pos2::new(tip.x + 3.4, tip.y - 1.0),
                    Pos2::new(tip.x + 0.6, tip.y - 4.0),
                ],
                color,
                Stroke::NONE,
            ));
            painter.text(
                Pos2::new(c.x + 0.2, c.y + 0.4),
                egui::Align2::CENTER_CENTER,
                "10",
                egui::FontId::proportional(6.8),
                color,
            );
        }
        UiIcon::SkipFwd10 => {
            // Circular clockwise arc + right arrowhead
            let r = 5.6_f32;
            let mut pts = Vec::with_capacity(11);
            for k in 0..=10 {
                let a = -0.78 + (k as f32) * (4.70 / 10.0);
                pts.push(Pos2::new(c.x + r * a.cos(), c.y + r * a.sin()));
            }
            painter.add(egui::Shape::line(pts, st_thin));
            let tip = Pos2::new(c.x + r * (-0.78_f32).cos(), c.y + r * (-0.78_f32).sin());
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(tip.x + 1.2, tip.y + 1.0),
                    Pos2::new(tip.x - 3.4, tip.y - 1.0),
                    Pos2::new(tip.x - 0.6, tip.y - 4.0),
                ],
                color,
                Stroke::NONE,
            ));
            painter.text(
                Pos2::new(c.x - 0.2, c.y + 0.4),
                egui::Align2::CENTER_CENTER,
                "10",
                egui::FontId::proportional(6.8),
                color,
            );
        }
        UiIcon::NextTrack => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 5.5, c.y - 5.0),
                    Pos2::new(c.x + 2.0, c.y),
                    Pos2::new(c.x - 5.5, c.y + 5.0),
                ],
                color,
                Stroke::NONE,
            ));
            let bar = egui::Rect::from_center_size(Pos2::new(c.x + 4.4, c.y), Vec2::new(2.2, 10.0));
            painter.rect_filled(bar, Rounding::same(0.8), color);
        }
        UiIcon::FullscreenEnter => {
            let d = 6.0_f32;
            let l = 3.6_f32;
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = Pos2::new(c.x + sx * d, c.y + sy * d);
                painter.line_segment([corner, Pos2::new(corner.x - sx * l, corner.y)], st);
                painter.line_segment([corner, Pos2::new(corner.x, corner.y - sy * l)], st);
            }
        }
        UiIcon::FullscreenExit => {
            let d = 2.6_f32;
            let l = 3.6_f32;
            for (sx, sy) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                let corner = Pos2::new(c.x + sx * d, c.y + sy * d);
                painter.line_segment([corner, Pos2::new(corner.x + sx * l, corner.y)], st);
                painter.line_segment([corner, Pos2::new(corner.x, corner.y + sy * l)], st);
            }
        }
        UiIcon::AspectFit => {
            let outer = egui::Rect::from_center_size(c, Vec2::new(13.0, 9.6));
            painter.rect_stroke(outer, Rounding::same(2.0), st_thin);
            let inner = egui::Rect::from_center_size(c, Vec2::new(6.8, 5.2));
            painter.rect_filled(inner, Rounding::same(1.0), color.gamma_multiply(0.45));
        }
        UiIcon::AspectFill => {
            let outer = egui::Rect::from_center_size(c, Vec2::new(13.0, 9.6));
            painter.rect_stroke(outer, Rounding::same(2.0), st_thin);
            let inner = egui::Rect::from_center_size(c, Vec2::new(10.0, 6.8));
            painter.rect_filled(inner, Rounding::same(1.0), color.gamma_multiply(0.8));
        }
        UiIcon::Headphones => {
            let r = 5.4_f32;
            let mut arc = Vec::with_capacity(11);
            for k in 0..=10 {
                let a = std::f32::consts::PI + (k as f32) * (std::f32::consts::PI / 10.0);
                arc.push(Pos2::new(c.x + r * a.cos(), c.y - 0.5 + r * a.sin()));
            }
            painter.add(egui::Shape::line(arc, st));
            let left_cup = egui::Rect::from_center_size(Pos2::new(c.x - 5.2, c.y + 2.6), Vec2::new(3.0, 5.6));
            let right_cup = egui::Rect::from_center_size(Pos2::new(c.x + 5.2, c.y + 2.6), Vec2::new(3.0, 5.6));
            painter.rect_filled(left_cup, Rounding::same(1.4), color);
            painter.rect_filled(right_cup, Rounding::same(1.4), color);
        }
        UiIcon::VideoCam => {
            let body = egui::Rect::from_center_size(Pos2::new(c.x - 2.0, c.y), Vec2::new(9.2, 7.6));
            painter.rect_stroke(body, Rounding::same(1.8), st_thin);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x + 2.8, c.y - 1.6),
                    Pos2::new(c.x + 6.6, c.y - 3.8),
                    Pos2::new(c.x + 6.6, c.y + 3.8),
                    Pos2::new(c.x + 2.8, c.y + 1.6),
                ],
                color,
                Stroke::NONE,
            ));
        }
        UiIcon::Bookmark => {
            let pts = vec![
                Pos2::new(c.x - 4.2, c.y - 6.0),
                Pos2::new(c.x + 4.2, c.y - 6.0),
                Pos2::new(c.x + 4.2, c.y + 6.0),
                Pos2::new(c.x, c.y + 2.4),
                Pos2::new(c.x - 4.2, c.y + 6.0),
                Pos2::new(c.x - 4.2, c.y - 6.0),
            ];
            painter.add(egui::Shape::line(pts, st_thin));
        }
        UiIcon::BookmarkFilled => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 4.2, c.y - 6.0),
                    Pos2::new(c.x + 4.2, c.y - 6.0),
                    Pos2::new(c.x + 4.2, c.y + 2.4),
                    Pos2::new(c.x, c.y + 2.4),
                    Pos2::new(c.x - 4.2, c.y + 2.4),
                ],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 4.2, c.y + 2.2),
                    Pos2::new(c.x, c.y + 2.2),
                    Pos2::new(c.x - 4.2, c.y + 6.0),
                ],
                color,
                Stroke::NONE,
            ));
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x, c.y + 2.2),
                    Pos2::new(c.x + 4.2, c.y + 2.2),
                    Pos2::new(c.x + 4.2, c.y + 6.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        UiIcon::Download => {
            painter.line_segment([Pos2::new(c.x, c.y - 6.0), Pos2::new(c.x, c.y + 2.2)], st);
            painter.line_segment([Pos2::new(c.x - 3.6, c.y - 1.2), Pos2::new(c.x, c.y + 2.5)], st);
            painter.line_segment([Pos2::new(c.x + 3.6, c.y - 1.2), Pos2::new(c.x, c.y + 2.5)], st);
            painter.line_segment([Pos2::new(c.x - 5.5, c.y + 5.6), Pos2::new(c.x + 5.5, c.y + 5.6)], st);
        }
        UiIcon::MinimizeTray => {
            let tray = egui::Rect::from_center_size(c, Vec2::new(12.4, 10.6));
            painter.rect_stroke(tray, Rounding::same(2.0), st_thin);
            painter.line_segment([Pos2::new(c.x, c.y - 2.6), Pos2::new(c.x, c.y + 2.6)], st_thin);
            painter.line_segment([Pos2::new(c.x - 2.6, c.y + 0.2), Pos2::new(c.x, c.y + 2.8)], st_thin);
            painter.line_segment([Pos2::new(c.x + 2.6, c.y + 0.2), Pos2::new(c.x, c.y + 2.8)], st_thin);
        }
        UiIcon::CopyLink => {
            let back = egui::Rect::from_min_size(Pos2::new(c.x - 5.2, c.y - 5.6), Vec2::new(7.4, 8.6));
            let front = egui::Rect::from_min_size(Pos2::new(c.x - 2.0, c.y - 2.6), Vec2::new(7.4, 8.6));
            painter.rect_stroke(back, Rounding::same(1.6), st_thin);
            painter.rect_filled(front, Rounding::same(1.6), color.gamma_multiply(0.14));
            painter.rect_stroke(front, Rounding::same(1.6), st_thin);
        }
        UiIcon::Settings => {
            painter.circle_stroke(c, 3.6, st_thin);
            for k in 0..8 {
                let a = (k as f32) * (std::f32::consts::TAU / 8.0);
                painter.line_segment(
                    [
                        Pos2::new(c.x + a.cos() * 4.4, c.y + a.sin() * 4.4),
                        Pos2::new(c.x + a.cos() * 6.6, c.y + a.sin() * 6.6),
                    ],
                    st_thin,
                );
            }
        }
        UiIcon::Sun => {
            painter.circle_filled(c, 3.2, color);
            for k in 0..8 {
                let a = (k as f32) * (std::f32::consts::TAU / 8.0);
                painter.line_segment(
                    [
                        Pos2::new(c.x + a.cos() * 4.8, c.y + a.sin() * 4.8),
                        Pos2::new(c.x + a.cos() * 6.8, c.y + a.sin() * 6.8),
                    ],
                    st_thin,
                );
            }
        }
        UiIcon::Moon => {
            painter.circle_stroke(c, 5.2, st_thin);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    Pos2::new(c.x - 1.5, c.y - 4.8),
                    Pos2::new(c.x - 4.8, c.y - 1.2),
                    Pos2::new(c.x - 4.6, c.y + 2.4),
                    Pos2::new(c.x - 1.2, c.y + 4.8),
                    Pos2::new(c.x + 2.8, c.y + 4.2),
                    Pos2::new(c.x - 0.6, c.y + 1.8),
                    Pos2::new(c.x - 0.6, c.y - 1.8),
                ],
                color,
                Stroke::NONE,
            ));
        }
        UiIcon::BatchSelect => {
            let sq = egui::Rect::from_center_size(c, Vec2::new(11.4, 11.4));
            painter.rect_stroke(sq, Rounding::same(2.6), st_thin);
            painter.line_segment([Pos2::new(c.x - 3.0, c.y + 0.2), Pos2::new(c.x - 0.8, c.y + 2.6)], st);
            painter.line_segment([Pos2::new(c.x - 0.8, c.y + 2.6), Pos2::new(c.x + 3.4, c.y - 2.4)], st);
        }
        UiIcon::Close => {
            painter.line_segment([Pos2::new(c.x - 4.6, c.y - 4.6), Pos2::new(c.x + 4.6, c.y + 4.6)], st);
            painter.line_segment([Pos2::new(c.x + 4.6, c.y - 4.6), Pos2::new(c.x - 4.6, c.y + 4.6)], st);
        }
        UiIcon::Expand => {
            painter.line_segment([Pos2::new(c.x - 4.8, c.y + 4.8), Pos2::new(c.x + 4.8, c.y - 4.8)], st);
            painter.line_segment([Pos2::new(c.x + 0.6, c.y - 4.8), Pos2::new(c.x + 4.8, c.y - 4.8)], st);
            painter.line_segment([Pos2::new(c.x + 4.8, c.y - 4.8), Pos2::new(c.x + 4.8, c.y - 0.6)], st);
            painter.line_segment([Pos2::new(c.x - 0.6, c.y + 4.8), Pos2::new(c.x - 4.8, c.y + 4.8)], st);
            painter.line_segment([Pos2::new(c.x - 4.8, c.y + 4.8), Pos2::new(c.x - 4.8, c.y + 0.6)], st);
        }
        UiIcon::User => {
            painter.circle_stroke(Pos2::new(c.x, c.y - 2.8), 2.8, st_thin);
            let mut arc = Vec::with_capacity(9);
            for k in 0..=8 {
                let a = std::f32::consts::PI + (k as f32) * (std::f32::consts::PI / 8.0);
                arc.push(Pos2::new(c.x + 5.2 * a.cos(), c.y + 5.6 + 4.2 * a.sin()));
            }
            painter.add(egui::Shape::line(arc, st_thin));
        }
    }
}

/// Circular vector icon button with crisp hover & active accent ring.
pub fn icon_button(
    ui: &mut egui::Ui,
    icon: UiIcon,
    pal: Palette,
    size: f32,
    active: bool,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let radius = size * 0.5;
    if active {
        ui.painter().circle_filled(rect.center(), radius, pal.nav_active);
        ui.painter().circle_stroke(rect.center(), radius - 0.5, Stroke::new(1.0_f32, pal.accent));
    } else if hovered {
        ui.painter().circle_filled(rect.center(), radius, pal.hover);
    }
    let fg = if active { pal.accent } else if hovered { pal.text } else { pal.text.gamma_multiply(0.88) };
    draw_icon(ui.painter(), rect.center(), icon, fg);
    if tooltip.is_empty() {
        resp.clicked()
    } else {
        resp.on_hover_text(tooltip).clicked()
    }
}

/// Circular vector icon button with an optional top-right red count pill badge.
pub fn icon_badge_button(
    ui: &mut egui::Ui,
    icon: UiIcon,
    pal: Palette,
    size: f32,
    active: bool,
    badge: usize,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let radius = size * 0.5;
    if active || badge > 0 {
        ui.painter().circle_filled(rect.center(), radius, pal.nav_active);
        ui.painter().circle_stroke(rect.center(), radius - 0.5, Stroke::new(1.0_f32, pal.accent));
    } else if hovered {
        ui.painter().circle_filled(rect.center(), radius, pal.hover);
    }
    let fg = if active || badge > 0 {
        pal.accent
    } else if hovered {
        pal.text
    } else {
        pal.text.gamma_multiply(0.88)
    };
    draw_icon(ui.painter(), rect.center(), icon, fg);
    if badge > 0 {
        let label = if badge > 99 { "99+".to_string() } else { badge.to_string() };
        let galley = ui.painter().layout_no_wrap(label, egui::FontId::proportional(9.5), Color32::WHITE);
        let bw = (galley.size().x + 6.0).max(14.0);
        let bh = 14.0_f32;
        let b_rect = egui::Rect::from_center_size(
            Pos2::new(rect.right() - 4.0, rect.top() + 5.0),
            Vec2::new(bw, bh),
        );
        ui.painter().rect_filled(b_rect, Rounding::same(bh * 0.5), pal.accent);
        ui.painter().galley(
            Pos2::new(b_rect.center().x - galley.size().x * 0.5, b_rect.center().y - galley.size().y * 0.5),
            galley,
            Color32::WHITE,
        );
    }
    if tooltip.is_empty() {
        resp.clicked()
    } else {
        resp.on_hover_text(tooltip).clicked()
    }
}

/// Modern rounded pill button with generous border offset padding and optional leading vector icon.
pub fn pill_button(
    ui: &mut egui::Ui,
    icon: Option<UiIcon>,
    label: &str,
    pal: Palette,
    active: bool,
    accent_fill: bool,
    tooltip: Option<&str>,
) -> bool {
    let font = egui::FontId::proportional(12.5);
    let text_col = if accent_fill { Color32::WHITE } else { pal.text };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, text_col);
    let icon_space = if icon.is_some() { 20.0_f32 } else { 0.0_f32 };
    let pad_x = 12.0_f32;
    let h = 32.0_f32;
    let w = pad_x + icon_space + galley.size().x + pad_x;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let bg = if accent_fill {
        if hovered { pal.accent.gamma_multiply(0.88) } else { pal.accent }
    } else if active {
        pal.nav_active
    } else if hovered {
        pal.hover
    } else {
        pal.chip
    };
    let stroke = if accent_fill {
        Stroke::NONE
    } else if active {
        Stroke::new(1.0_f32, pal.accent)
    } else {
        Stroke::new(1.0_f32, pal.border)
    };
    ui.painter().rect_filled(rect, Rounding::same(h * 0.5), bg);
    ui.painter().rect_stroke(rect, Rounding::same(h * 0.5), stroke);

    let mut x = rect.left() + pad_x;
    if let Some(ic) = icon {
        draw_icon(ui.painter(), Pos2::new(x + 7.0, rect.center().y), ic, text_col);
        x += icon_space;
    }
    ui.painter().galley(
        Pos2::new(x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_col,
    );

    if let Some(tip) = tooltip {
        resp.on_hover_text(tip).clicked()
    } else {
        resp.clicked()
    }
}

/// Modern rounded category/subtab chip with clean horizontal offset from border.
pub fn chip_pill(ui: &mut egui::Ui, label: &str, active: bool, pal: Palette) -> bool {
    let font = egui::FontId::proportional(12.5);
    let fg = if active { pal.bg } else { pal.text };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let pad_x = 14.0_f32;
    let h = 32.0_f32;
    let w = pad_x + galley.size().x + pad_x;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    let hovered = resp.hovered();
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    let bg = if active {
        pal.accent_text_inv_bg()
    } else if hovered {
        pal.hover
    } else {
        pal.chip
    };
    let stroke = if active {
        Stroke::NONE
    } else {
        Stroke::new(1.0_f32, pal.border)
    };
    ui.painter().rect_filled(rect, Rounding::same(h * 0.5), bg);
    ui.painter().rect_stroke(rect, Rounding::same(h * 0.5), stroke);
    ui.painter().galley(
        Pos2::new(rect.left() + pad_x, rect.center().y - galley.size().y * 0.5),
        galley,
        fg,
    );
    resp.clicked()
}
