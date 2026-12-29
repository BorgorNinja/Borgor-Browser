use serde_json::Value;
use tiny_skia::{
    BlendMode, Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point, Rect, SpreadMode, Stroke, Transform,
};

#[derive(Debug, Clone)]
enum FillStyle {
    Solid(Color),
    LinearGrad {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stops: Vec<(f32, Color)>,
    },
}

impl FillStyle {
    fn apply_to_paint(&self, paint: &mut Paint<'_>) {
        match self {
            FillStyle::Solid(c) => paint.set_color(*c),
            FillStyle::LinearGrad { x0, y0, x1, y1, stops } => {
                let mut sorted = stops.clone();
                sorted.sort_by(|a, b| a.0.total_cmp(&b.0));
                let gstops: Vec<GradientStop> = sorted
                    .iter()
                    .map(|(off, c)| GradientStop::new(off.clamp(0.0, 1.0), *c))
                    .collect();
                if gstops.is_empty() {
                    paint.set_color(Color::BLACK);
                } else if gstops.len() == 1 {
                    paint.set_color(sorted[0].1);
                } else if let Some(shader) = LinearGradient::new(
                    Point::from_xy(*x0, *y0),
                    Point::from_xy(*x1, *y1),
                    gstops,
                    SpreadMode::Pad,
                    Transform::identity(),
                ) {
                    paint.shader = shader;
                } else {
                    paint.set_color(sorted[0].1);
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
struct CanvasState {
    fill_style: FillStyle,
    stroke_color: Color,
    line_width: f32,
    font_size: f32,
    transform: Transform,
    blend_mode: BlendMode,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            fill_style: FillStyle::Solid(Color::BLACK),
            stroke_color: Color::BLACK,
            line_width: 1.0,
            font_size: 12.0,
            transform: Transform::identity(),
            blend_mode: BlendMode::SourceOver,
        }
    }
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
            state: CanvasState::default(),
            stack: Vec::new(),
            dirty: true,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.clamp(1, 4096);
        let h = height.clamp(1, 4096);
        self.width = w;
        self.height = h;
        self.pixmap = Pixmap::new(w, h).expect("canvas resize pixmap");
        self.path = PathBuilder::new();
        self.state = CanvasState::default();
        self.stack.clear();
        self.dirty = true;
    }

    fn make_fill_paint(&self) -> Paint<'static> {
        let mut paint = Paint::default();
        self.state.fill_style.apply_to_paint(&mut paint);
        paint.blend_mode = self.state.blend_mode;
        paint.anti_alias = true;
        paint
    }

    fn make_stroke_paint(&self) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color(self.state.stroke_color);
        paint.blend_mode = self.state.blend_mode;
        paint.anti_alias = true;
        paint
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
                    self.state.fill_style =
                        FillStyle::Solid(parse_css_color(s).unwrap_or(Color::BLACK));
                } else if let Some(grad) = v.get("grad").and_then(|x| x.as_object()) {
                    let gf = |k: &str| {
                        grad.get(k)
                            .and_then(|x| x.as_f64())
                            .map(|n| n as f32)
                            .unwrap_or(0.0)
                    };
                    let mut stops = Vec::new();
                    if let Some(arr) = grad.get("stops").and_then(|x| x.as_array()) {
                        for item in arr {
                            let off = item
                                .get("o")
                                .and_then(|x| x.as_f64())
                                .map(|n| n as f32)
                                .unwrap_or(0.0);
                            let col = item
                                .get("c")
                                .and_then(|x| x.as_str())
                                .and_then(parse_css_color)
                                .unwrap_or(Color::BLACK);
                            stops.push((off, col));
                        }
                    }
                    self.state.fill_style = FillStyle::LinearGrad {
                        x0: gf("x0"),
                        y0: gf("y0"),
                        x1: gf("x1"),
                        y1: gf("y1"),
                        stops,
                    };
                }
            }
            "strokeStyle" => {
                if let Some(s) = v.get("v").and_then(|x| x.as_str()) {
                    self.state.stroke_color = parse_css_color(s).unwrap_or(Color::BLACK);
                }
            }
            "globalCompositeOperation" => {
                if let Some(s) = v.get("v").and_then(|x| x.as_str()) {
                    self.state.blend_mode = match s {
                        "source-in" => BlendMode::SourceIn,
                        "source-out" => BlendMode::SourceOut,
                        "source-atop" => BlendMode::SourceAtop,
                        "destination-over" => BlendMode::DestinationOver,
                        "destination-in" => BlendMode::DestinationIn,
                        "destination-out" => BlendMode::DestinationOut,
                        "destination-atop" => BlendMode::DestinationAtop,
                        "copy" => BlendMode::Source,
                        "xor" => BlendMode::Xor,
                        "multiply" => BlendMode::Multiply,
                        "screen" => BlendMode::Screen,
                        "lighter" => BlendMode::Plus,
                        _ => BlendMode::SourceOver,
                    };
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
            "setTransform" => {
                self.state.transform = Transform::from_row(
                    f("a", 1.0),
                    f("b", 0.0),
                    f("c", 0.0),
                    f("d", 1.0),
                    f("e", 0.0),
                    f("f", 0.0),
                );
            }
            "resetTransform" => {
                self.state.transform = Transform::identity();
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
                    let paint = self.make_fill_paint();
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
                        let paint = self.make_stroke_paint();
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
                    paint.blend_mode = BlendMode::Source;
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
            "bezierCurveTo" => {
                self.path.cubic_to(
                    f("cp1x", 0.0),
                    f("cp1y", 0.0),
                    f("cp2x", 0.0),
                    f("cp2y", 0.0),
                    f("x", 0.0),
                    f("y", 0.0),
                );
            }
            "quadraticCurveTo" => {
                self.path.quad_to(f("cpx", 0.0), f("cpy", 0.0), f("x", 0.0), f("y", 0.0));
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
                let rule = if v.get("rule").and_then(|x| x.as_str()) == Some("evenodd") {
                    FillRule::EvenOdd
                } else {
                    FillRule::Winding
                };
                if let Some(d) = v.get("path_d").and_then(|x| x.as_str()) {
                    if let Some(path) = parse_svg_path_d(d) {
                        let paint = self.make_fill_paint();
                        self.pixmap
                            .fill_path(&path, &paint, rule, self.state.transform, None);
                        self.dirty = true;
                    }
                } else {
                    let path_builder = std::mem::replace(&mut self.path, PathBuilder::new());
                    if let Some(path) = path_builder.clone().finish() {
                        let paint = self.make_fill_paint();
                        self.pixmap
                            .fill_path(&path, &paint, rule, self.state.transform, None);
                        self.dirty = true;
                    }
                    self.path = path_builder;
                }
            }
            "stroke" => {
                let stroke = Stroke {
                    width: self.state.line_width,
                    ..Default::default()
                };
                if let Some(d) = v.get("path_d").and_then(|x| x.as_str()) {
                    if let Some(path) = parse_svg_path_d(d) {
                        let paint = self.make_stroke_paint();
                        self.pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke,
                            self.state.transform,
                            None,
                        );
                        self.dirty = true;
                    }
                } else {
                    let path_builder = std::mem::replace(&mut self.path, PathBuilder::new());
                    if let Some(path) = path_builder.clone().finish() {
                        let paint = self.make_stroke_paint();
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
        let paint = self.make_fill_paint();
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

fn parse_svg_path_d(d: &str) -> Option<Path> {
    let bytes = d.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let skip_ws_comma = |idx: &mut usize| {
        while *idx < len
            && matches!(bytes[*idx], b' ' | b'\t' | b'\n' | b'\r' | b',')
        {
            *idx += 1;
        }
    };
    let read_num = |idx: &mut usize| -> Option<f32> {
        skip_ws_comma(idx);
        if *idx >= len {
            return None;
        }
        let start = *idx;
        if matches!(bytes[*idx], b'+' | b'-') {
            *idx += 1;
        }
        let mut has_digit = false;
        while *idx < len && bytes[*idx].is_ascii_digit() {
            has_digit = true;
            *idx += 1;
        }
        if *idx < len && bytes[*idx] == b'.' {
            *idx += 1;
            while *idx < len && bytes[*idx].is_ascii_digit() {
                has_digit = true;
                *idx += 1;
            }
        }
        if !has_digit {
            *idx = start;
            return None;
        }
        if *idx < len && matches!(bytes[*idx], b'e' | b'E') {
            let exp_start = *idx;
            *idx += 1;
            if *idx < len && matches!(bytes[*idx], b'+' | b'-') {
                *idx += 1;
            }
            let mut exp_digits = false;
            while *idx < len && bytes[*idx].is_ascii_digit() {
                exp_digits = true;
                *idx += 1;
            }
            if !exp_digits {
                *idx = exp_start;
            }
        }
        std::str::from_utf8(&bytes[start..*idx]).ok()?.parse::<f32>().ok()
    };
    let read_flag = |idx: &mut usize| -> Option<bool> {
        skip_ws_comma(idx);
        if *idx >= len {
            return None;
        }
        match bytes[*idx] {
            b'0' => {
                *idx += 1;
                Some(false)
            }
            b'1' => {
                *idx += 1;
                Some(true)
            }
            _ => None,
        }
    };

    let mut pb = PathBuilder::new();
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    let mut sx = 0.0f32;
    let mut sy = 0.0f32;
    let mut last_ctrl: Option<(f32, f32)> = None;
    let mut last_cmd = b' ';
    let mut cmd = b' ';

    loop {
        skip_ws_comma(&mut i);
        if i >= len {
            break;
        }
        if bytes[i].is_ascii_alphabetic() {
            cmd = bytes[i];
            i += 1;
        } else if cmd == b' ' {
            break;
        }
        match cmd {
            b'M' | b'm' => {
                let rel = cmd == b'm';
                let Some(mut x) = read_num(&mut i) else { break };
                let Some(mut y) = read_num(&mut i) else { break };
                if rel {
                    x += cx;
                    y += cy;
                }
                pb.move_to(x, y);
                cx = x;
                cy = y;
                sx = x;
                sy = y;
                last_ctrl = None;
                last_cmd = cmd;
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' | b'l' => {
                let rel = cmd == b'l';
                let Some(mut x) = read_num(&mut i) else { break };
                let Some(mut y) = read_num(&mut i) else { break };
                if rel {
                    x += cx;
                    y += cy;
                }
                pb.line_to(x, y);
                cx = x;
                cy = y;
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'H' | b'h' => {
                let rel = cmd == b'h';
                let Some(mut x) = read_num(&mut i) else { break };
                if rel {
                    x += cx;
                }
                pb.line_to(x, cy);
                cx = x;
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'V' | b'v' => {
                let rel = cmd == b'v';
                let Some(mut y) = read_num(&mut i) else { break };
                if rel {
                    y += cy;
                }
                pb.line_to(cx, y);
                cy = y;
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'C' | b'c' => {
                let rel = cmd == b'c';
                let (Some(mut x1), Some(mut y1), Some(mut x2), Some(mut y2), Some(mut x), Some(mut y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                if rel {
                    x1 += cx;
                    y1 += cy;
                    x2 += cx;
                    y2 += cy;
                    x += cx;
                    y += cy;
                }
                pb.cubic_to(x1, y1, x2, y2, x, y);
                last_ctrl = Some((x2, y2));
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            b'S' | b's' => {
                let rel = cmd == b's';
                let (Some(mut x2), Some(mut y2), Some(mut x), Some(mut y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                if rel {
                    x2 += cx;
                    y2 += cy;
                    x += cx;
                    y += cy;
                }
                let (x1, y1) = if matches!(last_cmd, b'C' | b'c' | b'S' | b's')
                    && let Some((lx, ly)) = last_ctrl
                {
                    (2.0 * cx - lx, 2.0 * cy - ly)
                } else {
                    (cx, cy)
                };
                pb.cubic_to(x1, y1, x2, y2, x, y);
                last_ctrl = Some((x2, y2));
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            b'Q' | b'q' => {
                let rel = cmd == b'q';
                let (Some(mut x1), Some(mut y1), Some(mut x), Some(mut y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                if rel {
                    x1 += cx;
                    y1 += cy;
                    x += cx;
                    y += cy;
                }
                pb.quad_to(x1, y1, x, y);
                last_ctrl = Some((x1, y1));
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            b'T' | b't' => {
                let rel = cmd == b't';
                let (Some(mut x), Some(mut y)) = (read_num(&mut i), read_num(&mut i)) else {
                    break;
                };
                if rel {
                    x += cx;
                    y += cy;
                }
                let (x1, y1) = if matches!(last_cmd, b'Q' | b'q' | b'T' | b't')
                    && let Some((lx, ly)) = last_ctrl
                {
                    (2.0 * cx - lx, 2.0 * cy - ly)
                } else {
                    (cx, cy)
                };
                pb.quad_to(x1, y1, x, y);
                last_ctrl = Some((x1, y1));
                cx = x;
                cy = y;
                last_cmd = cmd;
            }
            b'A' | b'a' => {
                let rel = cmd == b'a';
                let (Some(rx_in), Some(ry_in), Some(rot_deg), Some(large), Some(sweep), Some(mut x), Some(mut y)) = (
                    read_num(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                    read_flag(&mut i),
                    read_flag(&mut i),
                    read_num(&mut i),
                    read_num(&mut i),
                ) else {
                    break;
                };
                if rel {
                    x += cx;
                    y += cy;
                }
                push_svg_arc(&mut pb, cx, cy, rx_in, ry_in, rot_deg, large, sweep, x, y);
                cx = x;
                cy = y;
                last_ctrl = None;
                last_cmd = cmd;
            }
            b'Z' | b'z' => {
                pb.close();
                cx = sx;
                cy = sy;
                last_ctrl = None;
                last_cmd = cmd;
                cmd = b' ';
            }
            _ => break,
        }
    }
    pb.finish()
}

#[allow(clippy::too_many_arguments)]
fn push_svg_arc(
    pb: &mut PathBuilder,
    x1: f32,
    y1: f32,
    rx_in: f32,
    ry_in: f32,
    rot_deg: f32,
    large_arc: bool,
    sweep: bool,
    x2: f32,
    y2: f32,
) {
    let mut rx = rx_in.abs();
    let mut ry = ry_in.abs();
    if rx < 1e-4 || ry < 1e-4 || ((x1 - x2).abs() < 1e-4 && (y1 - y2).abs() < 1e-4) {
        pb.line_to(x2, y2);
        return;
    }
    let phi = rot_deg.to_radians();
    let (sin_phi, cos_phi) = phi.sin_cos();
    let dx2 = (x1 - x2) * 0.5;
    let dy2 = (y1 - y2) * 0.5;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    let lambda = (x1p * x1p) / (rx * rx) + (y1p * y1p) / (ry * ry);
    if lambda > 1.0 {
        let s = lambda.sqrt();
        rx *= s;
        ry *= s;
    }

    let rx2 = rx * rx;
    let ry2 = ry * ry;
    let x1p2 = x1p * x1p;
    let y1p2 = y1p * y1p;
    let num = (rx2 * ry2 - rx2 * y1p2 - ry2 * x1p2).max(0.0);
    let den = (rx2 * y1p2 + ry2 * x1p2).max(1e-6);
    let coef = (num / den).sqrt() * if large_arc == sweep { -1.0 } else { 1.0 };
    let cxp = coef * (rx * y1p / ry);
    let cyp = coef * (-ry * x1p / rx);

    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) * 0.5;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) * 0.5;

    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-6);
        let mut a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let ux = (x1p - cxp) / rx;
    let uy = (y1p - cyp) / ry;
    let vx = (-x1p - cxp) / rx;
    let vy = (-y1p - cyp) / ry;
    let theta1 = angle(1.0, 0.0, ux, uy);
    let mut dtheta = angle(ux, uy, vx, vy);
    if !sweep && dtheta > 0.0 {
        dtheta -= std::f32::consts::TAU;
    } else if sweep && dtheta < 0.0 {
        dtheta += std::f32::consts::TAU;
    }

    let steps = ((dtheta.abs() / 0.12).ceil() as usize).clamp(4, 64);
    for s in 1..=steps {
        let t = theta1 + dtheta * (s as f32 / steps as f32);
        let (st, ct) = t.sin_cos();
        let px = cos_phi * rx * ct - sin_phi * ry * st + cx;
        let py = sin_phi * rx * ct + cos_phi * ry * st + cy;
        pb.line_to(px, py);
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
