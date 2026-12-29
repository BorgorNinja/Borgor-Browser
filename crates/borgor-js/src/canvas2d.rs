use serde_json::Value;
use tiny_skia::{
    Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform,
};

#[derive(Debug, Clone)]
struct CanvasState {
    fill_color: Color,
    stroke_color: Color,
    line_width: f32,
    font_size: f32,
    transform: Transform,
}

pub struct CanvasSurface {
    pub width: u32,
    pub height: u32,
    pixmap: Pixmap,
    path: PathBuilder,
    state: CanvasState,
    stack: Vec<CanvasState>,
    pub dirty: bool,
}

impl std::fmt::Debug for CanvasSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CanvasSurface")
            .field("width", &self.width)
            .field("height", &self.height)
            .field("dirty", &self.dirty)
            .finish()
    }
}

impl CanvasSurface {
    pub fn new(width: u32, height: u32) -> Self {
        let w = width.clamp(1, 4096);
        let h = height.clamp(1, 4096);
        Self {
            width: w,
            height: h,
            pixmap: Pixmap::new(w, h).expect("canvas pixmap"),
            path: PathBuilder::new(),
            state: CanvasState {
                fill_color: Color::BLACK,
                stroke_color: Color::BLACK,
                line_width: 1.0,
                font_size: 12.0,
                transform: Transform::identity(),
            },
            stack: Vec::new(),
            dirty: true,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.clamp(1, 4096);
        let h = height.clamp(1, 4096);
        if w != self.width || h != self.height {
            self.width = w;
            self.height = h;
            self.pixmap = Pixmap::new(w, h).expect("canvas resize pixmap");
            self.dirty = true;
        }
    }

    pub fn to_rgba_straight(&self) -> Vec<u8> {
        let mut rgba = self.pixmap.data().to_vec();
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = px[3];
            if a > 0 && a < 255 {
                let af = a as f32 / 255.0;
                px[0] = ((px[0] as f32 / af).min(255.0)) as u8;
                px[1] = ((px[1] as f32 / af).min(255.0)) as u8;
                px[2] = ((px[2] as f32 / af).min(255.0)) as u8;
            }
        }
        rgba
    }

    pub fn apply_op(&mut self, payload_json: &str) -> Option<String> {
        let v: Value = serde_json::from_str(payload_json).ok()?;
        let op = v.get("op")?.as_str()?;
        let f = |k: &str, d: f32| -> f32 {
            v.get(k).and_then(|x| x.as_f64()).map(|n| n as f32).unwrap_or(d)
        };
        match op {
            "fillStyle" => {
                if let Some(s) = v.get("v").and_then(|x| x.as_str()) {
                    self.state.fill_color = parse_css_color(s).unwrap_or(Color::BLACK);
                }
            }
            "strokeStyle" => {
                if let Some(s) = v.get("v").and_then(|x| x.as_str()) {
                    self.state.stroke_color = parse_css_color(s).unwrap_or(Color::BLACK);
                }
            }
            "lineWidth" => {
                self.state.line_width = f("v", 1.0).max(0.25);
            }
            "font" => {
                if let Some(s) = v.get("v").and_then(|x| x.as_str()) {
                    for tok in s.split_whitespace() {
                        if let Some(px) = tok.strip_suffix("px")
                            && let Ok(sz) = px.parse::<f32>()
                        {
                            self.state.font_size = sz.clamp(6.0, 200.0);
                            break;
                        }
                    }
                }
            }
            "save" => {
                self.stack.push(self.state.clone());
            }
            "restore" => {
                if let Some(prev) = self.stack.pop() {
                    self.state = prev;
                }
            }
            "translate" => {
                self.state.transform = self.state.transform.pre_translate(f("x", 0.0), f("y", 0.0));
            }
            "scale" => {
                self.state.transform = self.state.transform.pre_scale(f("x", 1.0), f("y", 1.0));
            }
            "rotate" => {
                let deg = f("angle", 0.0).to_degrees();
                self.state.transform = self.state.transform.pre_rotate(deg);
            }
            "fillRect" => {
                let x = f("x", 0.0);
                let y = f("y", 0.0);
                let w = f("w", 0.0);
                let h = f("h", 0.0);
                if w > 0.0
                    && h > 0.0
                    && let Some(rect) = Rect::from_xywh(x, y, w, h)
                {
                    let mut paint = Paint::default();
                    paint.set_color(self.state.fill_color);
                    paint.anti_alias = true;
                    self.pixmap.fill_rect(rect, &paint, self.state.transform, None);
                    self.dirty = true;
                }
            }
            "strokeRect" => {
                let x = f("x", 0.0);
                let y = f("y", 0.0);
                let w = f("w", 0.0);
                let h = f("h", 0.0);
                if w > 0.0 && h > 0.0 {
                    let mut pb = PathBuilder::new();
                    if let Some(rect) = Rect::from_xywh(x, y, w, h) {
                        pb.push_rect(rect);
                    }
                    if let Some(path) = pb.finish() {
                        let mut paint = Paint::default();
                        paint.set_color(self.state.stroke_color);
                        paint.anti_alias = true;
                        let stroke = Stroke {
                            width: self.state.line_width,
                            ..Default::default()
                        };
                        self.pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke,
                            self.state.transform,
                            None,
                        );
                        self.dirty = true;
                    }
                }
            }
            "clearRect" => {
                let x = f("x", 0.0);
                let y = f("y", 0.0);
                let w = f("w", 0.0);
                let h = f("h", 0.0);
                if w > 0.0
                    && h > 0.0
                    && let Some(rect) = Rect::from_xywh(x, y, w, h)
                {
                    let mut paint = Paint::default();
                    paint.set_color(Color::TRANSPARENT);
                    paint.blend_mode = tiny_skia::BlendMode::Source;
                    self.pixmap.fill_rect(rect, &paint, self.state.transform, None);
                    self.dirty = true;
                }
            }
            "beginPath" => {
                self.path = PathBuilder::new();
            }
            "closePath" => {
                self.path.close();
            }
            "moveTo" => {
                self.path.move_to(f("x", 0.0), f("y", 0.0));
            }
            "lineTo" => {
                self.path.line_to(f("x", 0.0), f("y", 0.0));
            }
            "rect" => {
                let x = f("x", 0.0);
                let y = f("y", 0.0);
                let w = f("w", 0.0);
                let h = f("h", 0.0);
                if w > 0.0
                    && h > 0.0
                    && let Some(r) = Rect::from_xywh(x, y, w, h)
                {
                    self.path.push_rect(r);
                }
            }
            "arc" => {
                let cx = f("x", 0.0);
                let cy = f("y", 0.0);
                let r = f("r", 0.0).max(0.0);
                let start = f("start", 0.0);
                let mut end = f("end", std::f32::consts::TAU);
                let ccw = v.get("ccw").and_then(|x| x.as_bool()).unwrap_or(false);
                if ccw && end > start {
                    end -= std::f32::consts::TAU;
                } else if !ccw && end < start {
                    end += std::f32::consts::TAU;
                }
                let sweep = (end - start).clamp(-std::f32::consts::TAU, std::f32::consts::TAU);
                let steps = ((sweep.abs() / 0.15).ceil() as usize).clamp(8, 96);
                for i in 0..=steps {
                    let ang = start + sweep * (i as f32 / steps as f32);
                    let px = cx + r * ang.cos();
                    let py = cy + r * ang.sin();
                    if i == 0 && self.path.is_empty() {
                        self.path.move_to(px, py);
                    } else {
                        self.path.line_to(px, py);
                    }
                }
            }
            "fill" => {
                let path_builder = std::mem::replace(&mut self.path, PathBuilder::new());
                if let Some(path) = path_builder.clone().finish() {
                    let mut paint = Paint::default();
                    paint.set_color(self.state.fill_color);
                    paint.anti_alias = true;
                    self.pixmap.fill_path(
                        &path,
                        &paint,
                        FillRule::Winding,
                        self.state.transform,
                        None,
                    );
                    self.dirty = true;
                }
                self.path = path_builder;
            }
            "stroke" => {
                let path_builder = std::mem::replace(&mut self.path, PathBuilder::new());
                if let Some(path) = path_builder.clone().finish() {
                    let mut paint = Paint::default();
                    paint.set_color(self.state.stroke_color);
                    paint.anti_alias = true;
                    let stroke = Stroke {
                        width: self.state.line_width,
                        ..Default::default()
                    };
                    self.pixmap.stroke_path(
                        &path,
                        &paint,
                        &stroke,
                        self.state.transform,
                        None,
                    );
                    self.dirty = true;
                }
                self.path = path_builder;
            }
            "fillText" => {
                let text = v.get("text").and_then(|x| x.as_str()).unwrap_or("");
                let x = f("x", 0.0);
                let y = f("y", 0.0);
                self.draw_bitmap_text(text, x, y);
                self.dirty = true;
            }
            "getImageData" => {
                let straight = self.to_rgba_straight();
                let x = (f("x", 0.0).max(0.0) as u32).min(self.width);
                let y = (f("y", 0.0).max(0.0) as u32).min(self.height);
                let w = (f("w", self.width as f32).max(1.0) as u32).min(self.width - x);
                let h = (f("h", self.height as f32).max(1.0) as u32).min(self.height - y);
                let mut slice = Vec::with_capacity((w * h * 4) as usize);
                for row in y..(y + h) {
                    let start = ((row * self.width + x) * 4) as usize;
                    let end = start + (w * 4) as usize;
                    if end <= straight.len() {
                        slice.extend_from_slice(&straight[start..end]);
                    }
                }
                return Some(serde_json::to_string(&serde_json::json!({
                    "width": w,
                    "height": h,
                    "data": slice,
                })).unwrap_or_default());
            }
            "putImageData" => {
                let dx = f("x", 0.0).round() as i32;
                let dy = f("y", 0.0).round() as i32;
                let iw = v.get("w").and_then(|x| x.as_u64()).unwrap_or(0) as i32;
                let ih = v.get("h").and_then(|x| x.as_u64()).unwrap_or(0) as i32;
                if let Some(arr) = v.get("data").and_then(|x| x.as_array())
                    && iw > 0
                    && ih > 0
                {
                    let dst = self.pixmap.data_mut();
                    let cw = self.width as i32;
                    let ch = self.height as i32;
                    for row in 0..ih {
                        let py = dy + row;
                        if py < 0 || py >= ch {
                            continue;
                        }
                        for col in 0..iw {
                            let px = dx + col;
                            if px < 0 || px >= cw {
                                continue;
                            }
                            let src_idx = ((row * iw + col) * 4) as usize;
                            if src_idx + 3 >= arr.len() {
                                break;
                            }
                            let r = arr[src_idx].as_u64().unwrap_or(0).min(255) as u8;
                            let g = arr[src_idx + 1].as_u64().unwrap_or(0).min(255) as u8;
                            let b = arr[src_idx + 2].as_u64().unwrap_or(0).min(255) as u8;
                            let a = arr[src_idx + 3].as_u64().unwrap_or(255).min(255) as u8;
                            let af = a as f32 / 255.0;
                            let dst_idx = ((py * cw + px) * 4) as usize;
                            if dst_idx + 3 < dst.len() {
                                dst[dst_idx] = (r as f32 * af).round() as u8;
                                dst[dst_idx + 1] = (g as f32 * af).round() as u8;
                                dst[dst_idx + 2] = (b as f32 * af).round() as u8;
                                dst[dst_idx + 3] = a;
                            }
                        }
                    }
                    self.dirty = true;
                }
            }
            _ => {}
        }
        None
    }

    fn draw_bitmap_text(&mut self, text: &str, x: f32, baseline_y: f32) {
        let scale = (self.state.font_size / 8.0).max(1.0);
        let mut paint = Paint::default();
        paint.set_color(self.state.fill_color);
        paint.anti_alias = true;
        let top_y = baseline_y - 7.0 * scale;
        let mut cursor_x = x;
        for ch in text.chars() {
            let glyph = bitmap_glyph_5x7(ch);
            for (row_idx, row_bits) in glyph.iter().enumerate() {
                for col in 0..5 {
                    if (row_bits >> (4 - col)) & 1 == 1
                        && let Some(rect) = Rect::from_xywh(
                            cursor_x + col as f32 * scale,
                            top_y + row_idx as f32 * scale,
                            scale,
                            scale,
                        )
                    {
                        self.pixmap.fill_rect(rect, &paint, self.state.transform, None);
                    }
                }
            }
            cursor_x += 6.0 * scale;
        }
    }
}

fn parse_css_color(s: &str) -> Option<Color> {
    let t = s.trim().to_ascii_lowercase();
    if let Some(hex) = t.strip_prefix('#') {
        let bytes = hex.as_bytes();
        let hex_byte = |a: u8, b: u8| -> Option<u8> {
            let pair = [a, b];
            let s = std::str::from_utf8(&pair).ok()?;
            u8::from_str_radix(s, 16).ok()
        };
        if bytes.len() == 3 {
            let r = hex_byte(bytes[0], bytes[0])?;
            let g = hex_byte(bytes[1], bytes[1])?;
            let b = hex_byte(bytes[2], bytes[2])?;
            return Some(Color::from_rgba8(r, g, b, 255));
        } else if bytes.len() == 6 {
            let r = hex_byte(bytes[0], bytes[1])?;
            let g = hex_byte(bytes[2], bytes[3])?;
            let b = hex_byte(bytes[4], bytes[5])?;
            return Some(Color::from_rgba8(r, g, b, 255));
        } else if bytes.len() == 8 {
            let r = hex_byte(bytes[0], bytes[1])?;
            let g = hex_byte(bytes[2], bytes[3])?;
            let b = hex_byte(bytes[4], bytes[5])?;
            let a = hex_byte(bytes[6], bytes[7])?;
            return Some(Color::from_rgba8(r, g, b, a));
        }
    }
    if let Some(inner) = t
        .strip_prefix("rgba(")
        .or_else(|| t.strip_prefix("rgb("))
        .and_then(|r| r.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() >= 3 {
            let r = parts[0].trim().parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let g = parts[1].trim().parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let b = parts[2].trim().parse::<f32>().ok()?.clamp(0.0, 255.0) as u8;
            let a = parts
                .get(3)
                .and_then(|p| p.trim().parse::<f32>().ok())
                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                .unwrap_or(255);
            return Some(Color::from_rgba8(r, g, b, a));
        }
    }
    match t.as_str() {
        "black" => Some(Color::BLACK),
        "white" => Some(Color::WHITE),
        "red" => Some(Color::from_rgba8(239, 68, 68, 255)),
        "green" => Some(Color::from_rgba8(34, 197, 94, 255)),
        "blue" => Some(Color::from_rgba8(59, 130, 246, 255)),
        "yellow" => Some(Color::from_rgba8(250, 204, 21, 255)),
        "cyan" | "aqua" => Some(Color::from_rgba8(34, 211, 238, 255)),
        "magenta" => Some(Color::from_rgba8(217, 70, 239, 255)),
        "orange" => Some(Color::from_rgba8(249, 115, 22, 255)),
        "purple" => Some(Color::from_rgba8(168, 85, 247, 255)),
        "gray" | "grey" => Some(Color::from_rgba8(148, 163, 184, 255)),
        "transparent" => Some(Color::TRANSPARENT),
        _ => None,
    }
}

fn bitmap_glyph_5x7(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x06, 0x08, 0x10, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x06, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x06],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x06, 0x04],
        ':' => [0x00, 0x06, 0x06, 0x00, 0x06, 0x06, 0x00],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '%' => [0x19, 0x1A, 0x02, 0x04, 0x08, 0x0B, 0x13],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        ' ' => [0x00; 7],
        _ => [0x1F, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1F],
    }
}
