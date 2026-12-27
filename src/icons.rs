use eframe::egui::{self, Color32, CornerRadius, Pos2, Rect, Response, Sense, Stroke, Vec2, pos2, vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Back,
    Forward,
    Reload,
    Stop,
    Home,
    Lock,
    Globe,
    Search,
    StarOutline,
    StarFilled,
    Bookmark,
    History,
    Download,
    Extension,
    Settings,
    Sun,
    Moon,
    Fullscreen,
    ExitFullscreen,
    Plus,
    Close,
    ChevronUp,
    ChevronDown,
    Trash,
}

/// Renders a crisp vector icon button with a subtle modern hover/active pill.
#[allow(clippy::too_many_arguments)]
pub fn icon_button(
    ui: &mut egui::Ui,
    size: Vec2,
    icon: Icon,
    enabled: bool,
    active: bool,
    accent: Color32,
    fg: Color32,
    muted_fg: Color32,
    hover_bg: Color32,
    tooltip: &str,
) -> Response {
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(size, sense);

    if ui.is_rect_visible(rect) {
        let bg = if active {
            Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36)
        } else if enabled && response.hovered() {
            hover_bg
        } else {
            Color32::TRANSPARENT
        };

        if bg != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(7), bg);
        }

        if active {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(7),
                Stroke::new(1.0, Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 120)),
                egui::StrokeKind::Inside,
            );
        }

        let color = if !enabled {
            Color32::from_rgba_unmultiplied(muted_fg.r(), muted_fg.g(), muted_fg.b(), 95)
        } else if active {
            accent
        } else if response.hovered() {
            fg
        } else {
            muted_fg
        };

        let icon_rect = rect.shrink(size.min_elem() * 0.24);
        paint_icon(ui.painter(), icon_rect, icon, color);
    }

    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tooltip));
    response.on_hover_text(tooltip)
}

pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let r = rect.width().min(rect.height()) * 0.5;
    let stroke = Stroke::new(1.65, color);

    match icon {
        Icon::Back => {
            let y = c.y;
            let left = c.x - r * 0.65;
            let right = c.x + r * 0.65;
            painter.line_segment([pos2(right, y), pos2(left, y)], stroke);
            painter.line_segment([pos2(left, y), pos2(left + r * 0.55, y - r * 0.55)], stroke);
            painter.line_segment([pos2(left, y), pos2(left + r * 0.55, y + r * 0.55)], stroke);
        }
        Icon::Forward => {
            let y = c.y;
            let left = c.x - r * 0.65;
            let right = c.x + r * 0.65;
            painter.line_segment([pos2(left, y), pos2(right, y)], stroke);
            painter.line_segment([pos2(right, y), pos2(right - r * 0.55, y - r * 0.55)], stroke);
            painter.line_segment([pos2(right, y), pos2(right - r * 0.55, y + r * 0.55)], stroke);
        }
        Icon::Reload => {
            let steps = 20;
            let start_angle = -0.35_f32;
            let end_angle = 4.55_f32;
            let rad = r * 0.72;
            let pts: Vec<Pos2> = (0..=steps)
                .map(|i| {
                    let t = i as f32 / steps as f32;
                    let a = start_angle + (end_angle - start_angle) * t;
                    pos2(c.x + rad * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(pts, stroke));
            let tip = pos2(c.x + rad * start_angle.cos(), c.y + rad * start_angle.sin());
            painter.line_segment([tip, tip + vec2(-r * 0.42, -r * 0.12)], stroke);
            painter.line_segment([tip, tip + vec2(-r * 0.05, -r * 0.44)], stroke);
        }
        Icon::Stop | Icon::Close => {
            let d = r * 0.58;
            painter.line_segment([pos2(c.x - d, c.y - d), pos2(c.x + d, c.y + d)], stroke);
            painter.line_segment([pos2(c.x + d, c.y - d), pos2(c.x - d, c.y + d)], stroke);
        }
        Icon::Home => {
            let top = pos2(c.x, c.y - r * 0.72);
            let left_eave = pos2(c.x - r * 0.75, c.y - r * 0.05);
            let right_eave = pos2(c.x + r * 0.75, c.y - r * 0.05);
            painter.line_segment([left_eave, top], stroke);
            painter.line_segment([top, right_eave], stroke);
            let wall_l = c.x - r * 0.54;
            let wall_r = c.x + r * 0.54;
            let wall_t = c.y - r * 0.18;
            let wall_b = c.y + r * 0.72;
            painter.line_segment([pos2(wall_l, wall_t), pos2(wall_l, wall_b)], stroke);
            painter.line_segment([pos2(wall_r, wall_t), pos2(wall_r, wall_b)], stroke);
            painter.line_segment([pos2(wall_l, wall_b), pos2(wall_r, wall_b)], stroke);
        }
        Icon::Lock => {
            let body = Rect::from_min_max(
                pos2(c.x - r * 0.55, c.y - r * 0.12),
                pos2(c.x + r * 0.55, c.y + r * 0.68),
            );
            painter.rect_stroke(body, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
            let shackle_pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let a = std::f32::consts::PI + (i as f32 / 10.0) * std::f32::consts::PI;
                    pos2(
                        c.x + r * 0.34 * a.cos(),
                        c.y - r * 0.25 + r * 0.38 * a.sin(),
                    )
                })
                .collect();
            painter.add(egui::Shape::line(shackle_pts, stroke));
        }
        Icon::Globe => {
            let rad = r * 0.78;
            painter.circle_stroke(c, rad, stroke);
            painter.line_segment([pos2(c.x - rad, c.y), pos2(c.x + rad, c.y)], stroke);
            painter.line_segment([pos2(c.x, c.y - rad), pos2(c.x, c.y + rad)], stroke);
            let meridian_l: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2
                        + (i as f32 / 12.0) * std::f32::consts::PI;
                    pos2(c.x - rad * 0.45 * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            let meridian_r: Vec<Pos2> = (0..=12)
                .map(|i| {
                    let a = -std::f32::consts::FRAC_PI_2
                        + (i as f32 / 12.0) * std::f32::consts::PI;
                    pos2(c.x + rad * 0.45 * a.cos(), c.y + rad * a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(meridian_l, Stroke::new(1.2, color)));
            painter.add(egui::Shape::line(meridian_r, Stroke::new(1.2, color)));
        }
        Icon::Search => {
            let lens_c = pos2(c.x - r * 0.18, c.y - r * 0.18);
            let lens_r = r * 0.52;
            painter.circle_stroke(lens_c, lens_r, stroke);
            let start = lens_c + vec2(lens_r * 0.71, lens_r * 0.71);
            let end = pos2(c.x + r * 0.75, c.y + r * 0.75);
            painter.line_segment([start, end], stroke);
        }
        Icon::StarOutline | Icon::StarFilled => {
            let mut pts = Vec::with_capacity(10);
            let outer = r * 0.84;
            let inner = r * 0.36;
            for i in 0..10 {
                let rad = if i % 2 == 0 { outer } else { inner };
                let angle = -std::f32::consts::FRAC_PI_2 + (i as f32) * std::f32::consts::PI / 5.0;
                pts.push(pos2(c.x + rad * angle.cos(), c.y + rad * angle.sin()));
            }
            if matches!(icon, Icon::StarFilled) {
                painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
            } else {
                pts.push(pts[0]);
                painter.add(egui::Shape::line(pts, stroke));
            }
        }
        Icon::Bookmark => {
            let pts = vec![
                pos2(c.x - r * 0.48, c.y - r * 0.72),
                pos2(c.x + r * 0.48, c.y - r * 0.72),
                pos2(c.x + r * 0.48, c.y + r * 0.72),
                pos2(c.x, c.y + r * 0.25),
                pos2(c.x - r * 0.48, c.y + r * 0.72),
                pos2(c.x - r * 0.48, c.y - r * 0.72),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::History => {
            let rad = r * 0.75;
            painter.circle_stroke(c, rad, stroke);
            painter.line_segment([c, pos2(c.x, c.y - rad * 0.52)], stroke);
            painter.line_segment([c, pos2(c.x + rad * 0.42, c.y + rad * 0.2)], stroke);
        }
        Icon::Download => {
            painter.line_segment([pos2(c.x, c.y - r * 0.72), pos2(c.x, c.y + r * 0.35)], stroke);
            painter.line_segment(
                [
                    pos2(c.x, c.y + r * 0.35),
                    pos2(c.x - r * 0.42, c.y - r * 0.08),
                ],
                stroke,
            );
            painter.line_segment(
                [
                    pos2(c.x, c.y + r * 0.35),
                    pos2(c.x + r * 0.42, c.y - r * 0.08),
                ],
                stroke,
            );
            let y_b = c.y + r * 0.72;
            painter.line_segment([pos2(c.x - r * 0.65, y_b), pos2(c.x + r * 0.65, y_b)], stroke);
        }
        Icon::Extension => {
            // Simplified crisp puzzle piece outline
            let pts = vec![
                pos2(c.x - r * 0.55, c.y - r * 0.42),
                pos2(c.x - r * 0.16, c.y - r * 0.42),
                pos2(c.x - r * 0.16, c.y - r * 0.68),
                pos2(c.x + r * 0.16, c.y - r * 0.68),
                pos2(c.x + r * 0.16, c.y - r * 0.42),
                pos2(c.x + r * 0.48, c.y - r * 0.42),
                pos2(c.x + r * 0.48, c.y - r * 0.12),
                pos2(c.x + r * 0.74, c.y - r * 0.12),
                pos2(c.x + r * 0.74, c.y + r * 0.22),
                pos2(c.x + r * 0.48, c.y + r * 0.22),
                pos2(c.x + r * 0.48, c.y + r * 0.62),
                pos2(c.x - r * 0.55, c.y + r * 0.62),
                pos2(c.x - r * 0.55, c.y - r * 0.42),
            ];
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Settings => {
            // Crisp 3-slider settings icon (distinct from Sun/Moon)
            let ys = [c.y - r * 0.52, c.y, c.y + r * 0.52];
            let knobs = [c.x - r * 0.28, c.x + r * 0.30, c.x - r * 0.10];
            for (y, kx) in ys.into_iter().zip(knobs) {
                painter.line_segment([pos2(c.x - r * 0.72, y), pos2(c.x + r * 0.72, y)], stroke);
                painter.circle_filled(pos2(kx, y), r * 0.20, color);
            }
        }
        Icon::Sun => {
            painter.circle_filled(c, r * 0.32, color);
            for i in 0..8 {
                let a = (i as f32) * std::f32::consts::FRAC_PI_4;
                let p1 = pos2(c.x + r * 0.56 * a.cos(), c.y + r * 0.56 * a.sin());
                let p2 = pos2(c.x + r * 0.84 * a.cos(), c.y + r * 0.84 * a.sin());
                painter.line_segment([p1, p2], stroke);
            }
        }
        Icon::Moon => {
            // Clean crescent built from outer arc and inner offset arc
            let outer_r = r * 0.72;
            let inner_r = r * 0.58;
            let offset = vec2(r * 0.34, -r * 0.18);
            let mut pts: Vec<Pos2> = (0..=16)
                .map(|i| {
                    let a = 0.55 + (i as f32 / 16.0) * 3.85;
                    pos2(c.x + outer_r * a.cos(), c.y + outer_r * a.sin())
                })
                .collect();
            for i in (0..=12).rev() {
                let a = 0.95 + (i as f32 / 12.0) * 3.05;
                pts.push(pos2(
                    c.x + offset.x + inner_r * a.cos(),
                    c.y + offset.y + inner_r * a.sin(),
                ));
            }
            if let Some(first) = pts.first().copied() {
                pts.push(first);
            }
            painter.add(egui::Shape::line(pts, stroke));
        }
        Icon::Fullscreen => {
            let d = r * 0.68;
            let k = r * 0.32;
            // Top-left corner
            painter.line_segment([pos2(c.x - d, c.y - k), pos2(c.x - d, c.y - d)], stroke);
            painter.line_segment([pos2(c.x - d, c.y - d), pos2(c.x - k, c.y - d)], stroke);
            // Top-right corner
            painter.line_segment([pos2(c.x + k, c.y - d), pos2(c.x + d, c.y - d)], stroke);
            painter.line_segment([pos2(c.x + d, c.y - d), pos2(c.x + d, c.y - k)], stroke);
            // Bottom-left corner
            painter.line_segment([pos2(c.x - d, c.y + k), pos2(c.x - d, c.y + d)], stroke);
            painter.line_segment([pos2(c.x - d, c.y + d), pos2(c.x - k, c.y + d)], stroke);
            // Bottom-right corner
            painter.line_segment([pos2(c.x + k, c.y + d), pos2(c.x + d, c.y + d)], stroke);
            painter.line_segment([pos2(c.x + d, c.y + d), pos2(c.x + d, c.y + k)], stroke);
        }
        Icon::ExitFullscreen => {
            let d = r * 0.68;
            let m = r * 0.22;
            painter.line_segment([pos2(c.x - d, c.y - m), pos2(c.x - m, c.y - m)], stroke);
            painter.line_segment([pos2(c.x - m, c.y - m), pos2(c.x - m, c.y - d)], stroke);
            painter.line_segment([pos2(c.x + d, c.y - m), pos2(c.x + m, c.y - m)], stroke);
            painter.line_segment([pos2(c.x + m, c.y - m), pos2(c.x + m, c.y - d)], stroke);
            painter.line_segment([pos2(c.x - d, c.y + m), pos2(c.x - m, c.y + m)], stroke);
            painter.line_segment([pos2(c.x - m, c.y + m), pos2(c.x - m, c.y + d)], stroke);
            painter.line_segment([pos2(c.x + d, c.y + m), pos2(c.x + m, c.y + m)], stroke);
            painter.line_segment([pos2(c.x + m, c.y + m), pos2(c.x + m, c.y + d)], stroke);
        }
        Icon::Plus => {
            let d = r * 0.62;
            painter.line_segment([pos2(c.x - d, c.y), pos2(c.x + d, c.y)], stroke);
            painter.line_segment([pos2(c.x, c.y - d), pos2(c.x, c.y + d)], stroke);
        }
        Icon::ChevronUp => {
            let d = r * 0.55;
            painter.line_segment([pos2(c.x - d, c.y + d * 0.45), pos2(c.x, c.y - d * 0.45)], stroke);
            painter.line_segment([pos2(c.x, c.y - d * 0.45), pos2(c.x + d, c.y + d * 0.45)], stroke);
        }
        Icon::ChevronDown => {
            let d = r * 0.55;
            painter.line_segment([pos2(c.x - d, c.y - d * 0.45), pos2(c.x, c.y + d * 0.45)], stroke);
            painter.line_segment([pos2(c.x, c.y + d * 0.45), pos2(c.x + d, c.y - d * 0.45)], stroke);
        }
        Icon::Trash => {
            let lid_y = c.y - r * 0.48;
            painter.line_segment([pos2(c.x - r * 0.62, lid_y), pos2(c.x + r * 0.62, lid_y)], stroke);
            painter.line_segment(
                [pos2(c.x - r * 0.24, lid_y - r * 0.22), pos2(c.x + r * 0.24, lid_y - r * 0.22)],
                stroke,
            );
            let box_rect = Rect::from_min_max(
                pos2(c.x - r * 0.46, lid_y),
                pos2(c.x + r * 0.46, c.y + r * 0.68),
            );
            painter.rect_stroke(box_rect, CornerRadius::same(2), stroke, egui::StrokeKind::Middle);
        }
    }
}
