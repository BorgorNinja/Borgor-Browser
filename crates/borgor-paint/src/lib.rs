pub mod object_fit;

use std::collections::HashMap;
use std::ffi::CStr;
use std::os::raw::c_void;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::{OnceLock, atomic::{AtomicBool, Ordering}};

use borgor_dom::NodeId;
use borgor_layout::{
    ClipRegion, FindMatch, LayoutBox, LayoutBoxKind, LayoutDocument, LayoutRect, PositionedTextRun,
};
use borgor_style::{BorderStyleKind, RadialGradientSpec, RgbaColor};
use glow::HasContext;
use resvg::tiny_skia::{
    self, Color as SkiaColor, FillRule, GradientStop as SkiaGradientStop, LinearGradient, Mask,
    Paint, Path, PathBuilder, Pixmap, Point as SkiaPoint, RadialGradient, Rect, Shader, SpreadMode,
    Transform,
};
use resvg::usvg;
use skrifa::outline::DrawSettings;
use skrifa::raw::FontRef as SkrifaFontRef;
use skrifa::{GlyphId, MetadataProvider as _};
use webrender::api::units::{
    DeviceIntPoint, DeviceIntRect, DeviceIntSize, LayoutPoint as WrPoint, LayoutRect as WrRect,
    LayoutSideOffsets as WrSideOffsets, LayoutSize as WrSize, LayoutVector2D as WrVec2,
};
use webrender::api::{
    AlphaType, BorderDetails, BorderRadius, BorderSide, BorderStyle, BoxShadowClipMode,
    ClipChainId, ClipMode, ColorF, CommonItemProperties, ComplexClipRegion, DisplayListBuilder,
    DocumentId, Epoch, ExtendMode, FontInstanceKey, FontKey, FontVariation, GlyphInstance,
    GradientStop, ImageData, ImageDescriptor, ImageDescriptorFlags, ImageFormat, ImageKey,
    ImageRendering, NormalBorder, PipelineId, PrimitiveFlags, RenderNotifier, RenderReasons,
    SpaceAndClipInfo,
};
use webrender::{RenderApi, Renderer, Transaction, WebRenderOptions};

static SVG_FONT_RESOLVER: OnceLock<usvg::FontdbResolver> = OnceLock::new();

fn svg_font_resolver() -> &'static usvg::FontdbResolver {
    SVG_FONT_RESOLVER.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_system_fonts();
            let first_family = db
                .faces()
                .next()
                .and_then(|face| face.families.first().map(|(name, _)| name.clone()));
            let has_family = |db: &usvg::fontdb::Database, fam: usvg::fontdb::Family<'_>| -> bool {
                db.query(&usvg::fontdb::Query {
                    families: &[fam],
                    ..Default::default()
                })
                .is_some()
            };
            let pick_existing =
                |db: &usvg::fontdb::Database, candidates: &[&str]| -> Option<String> {
                    candidates
                        .iter()
                        .find(|&&name| has_family(db, usvg::fontdb::Family::Name(name)))
                        .map(|&name| name.to_string())
                        .or_else(|| first_family.clone())
                };
            if !has_family(&db, usvg::fontdb::Family::Serif)
                && let Some(fam) = pick_existing(
                    &db,
                    &[
                        "DejaVu Serif",
                        "Liberation Serif",
                        "Noto Serif",
                        "DejaVu Sans",
                    ],
                )
            {
                db.set_serif_family(fam);
            }
            if !has_family(&db, usvg::fontdb::Family::SansSerif)
                && let Some(fam) = pick_existing(
                    &db,
                    &["DejaVu Sans", "Liberation Sans", "Noto Sans", "FreeSans"],
                )
            {
                db.set_sans_serif_family(fam);
            }
            if !has_family(&db, usvg::fontdb::Family::Monospace)
                && let Some(fam) = pick_existing(
                    &db,
                    &[
                        "DejaVu Sans Mono",
                        "Liberation Mono",
                        "Noto Sans Mono",
                        "FreeMono",
                    ],
                )
            {
                db.set_monospace_family(fam);
            }
            db
        })
    })
}

#[derive(Debug, Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    /// Straight RGBA8 pixel buffer (width * height * 4 bytes)
    pub rgba: Vec<u8>,
}

pub fn decode_image_bytes(bytes: &[u8]) -> Option<DecodedImage> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let trimmed = text.trim_start();
        if trimmed.starts_with("<svg") || trimmed.starts_with("<?xml") && trimmed.contains("<svg") {
            return rasterize_svg_str(text, None, None);
        }
    }
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    Some(DecodedImage {
        width,
        height,
        rgba: img.into_raw(),
    })
}

pub fn rasterize_svg_str(
    svg_source: &str,
    target_w: Option<u32>,
    target_h: Option<u32>,
) -> Option<DecodedImage> {
    let opts = usvg::Options::default();
    let resolvers = usvg::Resolvers {
        font: svg_font_resolver(),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(svg_source, &opts, &resolvers).ok()?;
    let size = tree.size();
    let nat_w = size.width().max(1.0);
    let nat_h = size.height().max(1.0);

    let out_w = target_w.unwrap_or(nat_w.round() as u32).clamp(1, 2048);
    let out_h = target_h.unwrap_or(nat_h.round() as u32).clamp(1, 2048);

    let mut pixmap = Pixmap::new(out_w, out_h)?;
    let sx = out_w as f32 / nat_w;
    let sy = out_h as f32 / nat_h;
    let transform = Transform::from_scale(sx, sy);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let mut rgba = pixmap.take();
    // tiny_skia produces premultiplied RGBA; un-premultiply into straight RGBA8
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a > 0 && a < 255 {
            let af = a as f32 / 255.0;
            px[0] = ((px[0] as f32 / af).min(255.0)) as u8;
            px[1] = ((px[1] as f32 / af).min(255.0)) as u8;
            px[2] = ((px[2] as f32 / af).min(255.0)) as u8;
        }
    }
    Some(DecodedImage {
        width: out_w,
        height: out_h,
        rgba,
    })
}

/// CPU tiny_skia rasterizer used for headless/unit tests and `--software-render` fallback.
#[allow(clippy::too_many_arguments)]
pub fn render_to_rgba(
    layout: &LayoutDocument,
    images: &HashMap<String, DecodedImage>,
    svg_cache: &HashMap<String, DecodedImage>,
    video_frames: &HashMap<NodeId, DecodedImage>,
    canvas_frames: &HashMap<NodeId, DecodedImage>,
    scroll_x: f32,
    scroll_y: f32,
    width: u32,
    height: u32,
    find_matches: &[FindMatch],
    active_match: Option<usize>,
    selection_rects: &[LayoutRect],
) -> Vec<u8> {
    let w = width.max(1);
    let h = height.max(1);
    let mut pixmap = Pixmap::new(w, h).expect("pixmap allocation");
    pixmap.fill(to_skia_color(layout.root_bg));

    let view_rect = LayoutRect::new(scroll_x, scroll_y, w as f32, h as f32);
    let viewport_box = LayoutRect::new(0.0, 0.0, w as f32, h as f32);

    // Real glyph outline rasterization via skrifa + tiny_skia
    struct SkiaGlyphPen<'a>(&'a mut PathBuilder, f32, f32);
    impl skrifa::outline::OutlinePen for SkiaGlyphPen<'_> {
        fn move_to(&mut self, x: f32, y: f32) {
            self.0.move_to(self.1 + x, self.2 - y);
        }
        fn line_to(&mut self, x: f32, y: f32) {
            self.0.line_to(self.1 + x, self.2 - y);
        }
        fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
            self.0.quad_to(self.1 + cx0, self.2 - cy0, self.1 + x, self.2 - y);
        }
        fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
            self.0.cubic_to(
                self.1 + cx0,
                self.2 - cy0,
                self.1 + cx1,
                self.2 - cy1,
                self.1 + x,
                self.2 - y,
            );
        }
        fn close(&mut self) {
            self.0.close();
        }
    }

    let mut bi = 0usize;
    let mut ti = 0usize;
    while bi < layout.boxes.len() || ti < layout.text_runs.len() {
        let take_box = ti >= layout.text_runs.len()
            || (bi < layout.boxes.len()
                && (layout.boxes[bi].z_index, layout.boxes[bi].paint_order)
                    <= (layout.text_runs[ti].z_index, layout.text_runs[ti].paint_order));

        if take_box {
            let bx = &layout.boxes[bi];
            bi += 1;
            if bx.opacity <= 0.001 {
                continue;
            }
            let eff_scroll_x = if bx.is_fixed { 0.0 } else { scroll_x };
            let eff_scroll_y = if bx.is_fixed { 0.0 } else { scroll_y };
            let check_view = if bx.is_fixed { viewport_box } else { view_rect };
            if !rects_intersect(bx.rect, check_view) {
                continue;
            }
            if let Some(cr) = bx.clip_rect
                && !rects_intersect(bx.rect, cr)
            {
                continue;
            }
            let sx = bx.rect.x - eff_scroll_x;
            let sy = bx.rect.y - eff_scroll_y;
            let sw = bx.rect.width;
            let sh = bx.rect.height;
            if sw <= 0.0 || sh <= 0.0 {
                continue;
            }
            let mask_opt = build_clip_chain_mask(
                &bx.clip_chain,
                bx.clip_rect,
                None,
                bx.rect,
                eff_scroll_x,
                eff_scroll_y,
                w,
                h,
            );
            let mask_ref = mask_opt.as_ref();

            if !bx.background.is_transparent() {
                let mut bg = bx.background;
                bg.a = ((bg.a as f32) * bx.opacity).round() as u8;
                fill_rounded_rect_masked(
                    &mut pixmap,
                    sx,
                    sy,
                    sw,
                    sh,
                    bx.border_radii[0],
                    bg,
                    mask_ref,
                );
            }
            if let Some(grad) = &bx.background_gradient {
                fill_linear_gradient_rect(
                    &mut pixmap,
                    sx,
                    sy,
                    sw,
                    sh,
                    bx.border_radii[0],
                    grad,
                    bx.opacity,
                    mask_ref,
                );
            }
            if let Some(rgrad) = &bx.background_radial_gradient {
                fill_radial_gradient_rect(
                    &mut pixmap,
                    sx,
                    sy,
                    sw,
                    sh,
                    bx.border_radii[0],
                    rgrad,
                    bx.opacity,
                    mask_ref,
                );
            }
            if let Some(url) = &bx.background_image_url
                && let Some(img) = images.get(url)
            {
                let bg_r = object_fit::compute_background_rect(
                    LayoutRect::new(sx, sy, sw, sh),
                    img.width as f32,
                    img.height as f32,
                    bx.background_size,
                    bx.background_position.0,
                    bx.background_position.1,
                );
                let bg_extent = if bx.background_repeat.repeat_x || bx.background_repeat.repeat_y {
                    // Tiled backgrounds may overdraw past right/bottom edge of bx.rect
                    LayoutRect::new(
                        (bg_r.x + eff_scroll_x).min(bx.rect.x) - 2.0,
                        (bg_r.y + eff_scroll_y).min(bx.rect.y) - 2.0,
                        bg_r.width.max(bx.rect.width) + 4.0,
                        bg_r.height.max(bx.rect.height) + 4.0,
                    )
                } else {
                    LayoutRect::new(
                        bg_r.x + eff_scroll_x,
                        bg_r.y + eff_scroll_y,
                        bg_r.width,
                        bg_r.height,
                    )
                };
                let bg_mask = build_clip_chain_mask(
                    &bx.clip_chain,
                    bx.clip_rect,
                    Some(ClipRegion {
                        rect: bx.rect,
                        radii: bx.border_radii,
                    }),
                    bg_extent,
                    eff_scroll_x,
                    eff_scroll_y,
                    w,
                    h,
                );
                blit_background_image_cpu(
                    &mut pixmap,
                    img,
                    LayoutRect::new(sx, sy, sw, sh),
                    bg_r,
                    bx.background_repeat,
                    bg_mask.as_ref().or(mask_ref),
                );
            }

            let content_box = if bx.content_rect.width > 0.5 && bx.content_rect.height > 0.5 {
                bx.content_rect
            } else {
                bx.rect
            };
            let csx = content_box.x - eff_scroll_x;
            let csy = content_box.y - eff_scroll_y;
            let csw = content_box.width;
            let csh = content_box.height;

            match &bx.kind {
                LayoutBoxKind::HorizontalRule => {
                    fill_rounded_rect_masked(
                        &mut pixmap,
                        sx,
                        sy,
                        sw,
                        sh.max(1.0),
                        0.0,
                        RgbaColor::from_rgba(128, 138, 156, 180),
                        mask_ref,
                    );
                }
                LayoutBoxKind::Image { url, .. } => {
                    if let Some(img) = images.get(url) {
                        let draw_r = object_fit::compute_object_fit_rect(
                            LayoutRect::new(csx, csy, csw, csh),
                            img.width as f32,
                            img.height as f32,
                            bx.object_fit,
                            bx.object_position.0,
                            bx.object_position.1,
                        );
                        let img_mask = build_clip_chain_mask(
                            &bx.clip_chain,
                            bx.clip_rect,
                            Some(ClipRegion {
                                rect: content_box,
                                radii: bx.border_radii,
                            }),
                            LayoutRect::new(
                                draw_r.x + eff_scroll_x,
                                draw_r.y + eff_scroll_y,
                                draw_r.width,
                                draw_r.height,
                            ),
                            eff_scroll_x,
                            eff_scroll_y,
                            w,
                            h,
                        );
                        blit_rgba_scaled_masked(
                            &mut pixmap,
                            img,
                            draw_r.x,
                            draw_r.y,
                            draw_r.width,
                            draw_r.height,
                            img_mask.as_ref().or(mask_ref),
                        );
                    }
                }
                LayoutBoxKind::Svg { source } => {
                    let fallback;
                    let img_opt = if let Some(img) = svg_cache.get(source) {
                        Some(img)
                    } else {
                        fallback = rasterize_svg_str(
                            source,
                            Some(csw.round().max(1.0) as u32),
                            Some(csh.round().max(1.0) as u32),
                        );
                        fallback.as_ref()
                    };
                    if let Some(img) = img_opt {
                        let draw_r = object_fit::compute_object_fit_rect(
                            LayoutRect::new(csx, csy, csw, csh),
                            img.width as f32,
                            img.height as f32,
                            bx.object_fit,
                            bx.object_position.0,
                            bx.object_position.1,
                        );
                        let img_mask = build_clip_chain_mask(
                            &bx.clip_chain,
                            bx.clip_rect,
                            Some(ClipRegion {
                                rect: content_box,
                                radii: bx.border_radii,
                            }),
                            LayoutRect::new(
                                draw_r.x + eff_scroll_x,
                                draw_r.y + eff_scroll_y,
                                draw_r.width,
                                draw_r.height,
                            ),
                            eff_scroll_x,
                            eff_scroll_y,
                            w,
                            h,
                        );
                        blit_rgba_scaled_masked(
                            &mut pixmap,
                            img,
                            draw_r.x,
                            draw_r.y,
                            draw_r.width,
                            draw_r.height,
                            img_mask.as_ref().or(mask_ref),
                        );
                    }
                }
                LayoutBoxKind::Canvas { node_id } => {
                    if let Some(frame) = canvas_frames.get(node_id) {
                        let draw_r = object_fit::compute_object_fit_rect(
                            LayoutRect::new(csx, csy, csw, csh),
                            frame.width as f32,
                            frame.height as f32,
                            bx.object_fit,
                            bx.object_position.0,
                            bx.object_position.1,
                        );
                        blit_rgba_scaled_masked(
                            &mut pixmap,
                            frame,
                            draw_r.x,
                            draw_r.y,
                            draw_r.width,
                            draw_r.height,
                            mask_ref,
                        );
                    } else {
                        fill_rounded_rect_masked(
                            &mut pixmap,
                            sx,
                            sy,
                            sw,
                            sh,
                            2.0,
                            RgbaColor::from_rgba(24, 28, 36, 220),
                            mask_ref,
                        );
                    }
                }
                LayoutBoxKind::Video { media_node, .. } => {
                    if let Some(frame) = video_frames.get(media_node) {
                        let draw_r = object_fit::compute_object_fit_rect(
                            LayoutRect::new(csx, csy, csw, csh),
                            frame.width as f32,
                            frame.height as f32,
                            bx.object_fit,
                            bx.object_position.0,
                            bx.object_position.1,
                        );
                        blit_rgba_scaled_masked(
                            &mut pixmap,
                            frame,
                            draw_r.x,
                            draw_r.y,
                            draw_r.width,
                            draw_r.height,
                            mask_ref,
                        );
                    } else {
                        fill_rounded_rect_masked(
                            &mut pixmap,
                            sx,
                            sy,
                            sw,
                            sh,
                            6.0,
                            RgbaColor::from_rgba(18, 22, 30, 255),
                            mask_ref,
                        );
                    }
                }
                LayoutBoxKind::FormControl {
                    tag,
                    input_type,
                    checked,
                    focused,
                    ..
                } => {
                    if tag == "input"
                        && (input_type == "checkbox" || input_type == "radio")
                        && *checked
                    {
                        fill_rounded_rect_masked(
                            &mut pixmap,
                            sx + 3.0,
                            sy + 3.0,
                            (sw - 6.0).max(4.0),
                            (sh - 6.0).max(4.0),
                            if input_type == "radio" { sw * 0.5 } else { 2.0 },
                            RgbaColor::from_rgba(90, 165, 255, 255),
                            mask_ref,
                        );
                    }
                    if *focused {
                        stroke_rect(
                            &mut pixmap,
                            sx - 1.0,
                            sy - 1.0,
                            sw + 2.0,
                            sh + 2.0,
                            2.0,
                            RgbaColor::from_rgba(96, 165, 250, 255),
                        );
                    }
                }
                _ => {}
            }

            let has_border = bx.border.iter().any(|&bw| bw > 0.0);
            if has_border {
                let mut colors = bx.border_colors;
                for c in &mut colors {
                    c.a = ((c.a as f32) * bx.opacity).round() as u8;
                }
                let uniform_bw = (bx.border[0] - bx.border[1]).abs() < 0.1
                    && (bx.border[0] - bx.border[2]).abs() < 0.1
                    && (bx.border[0] - bx.border[3]).abs() < 0.1
                    && bx.border[0] > 0.0;
                let uniform_col =
                    colors[0] == colors[1] && colors[0] == colors[2] && colors[0] == colors[3];
                let has_radius = bx.border_radii.iter().any(|&r| r > 0.5);
                if uniform_bw && uniform_col && has_radius && !colors[0].is_transparent() {
                    let bw = bx.border[0];
                    let half = bw * 0.5;
                    let radii = [
                        (bx.border_radii[0] - half).max(0.0),
                        (bx.border_radii[1] - half).max(0.0),
                        (bx.border_radii[2] - half).max(0.0),
                        (bx.border_radii[3] - half).max(0.0),
                    ];
                    if let Some(path) = rounded_rect_path(
                        sx + half,
                        sy + half,
                        (sw - bw).max(0.5),
                        (sh - bw).max(0.5),
                        radii,
                    ) {
                        let mut paint = Paint::default();
                        paint.set_color(to_skia_color(colors[0]));
                        paint.anti_alias = true;
                        let stroke = tiny_skia::Stroke {
                            width: bw,
                            ..Default::default()
                        };
                        pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke,
                            Transform::identity(),
                            mask_ref,
                        );
                    }
                } else {
                    // Top, right, bottom, left
                    if bx.border[0] > 0.0 && !colors[0].is_transparent() {
                        fill_rounded_rect_masked(
                            &mut pixmap,
                            sx,
                            sy,
                            sw,
                            bx.border[0].min(sh),
                            0.0,
                            colors[0],
                            mask_ref,
                        );
                    }
                    if bx.border[2] > 0.0 && !colors[2].is_transparent() {
                        let bh = bx.border[2].min(sh);
                        fill_rounded_rect_masked(
                            &mut pixmap,
                            sx,
                            sy + sh - bh,
                            sw,
                            bh,
                            0.0,
                            colors[2],
                            mask_ref,
                        );
                    }
                    if bx.border[3] > 0.0 && !colors[3].is_transparent() {
                        fill_rounded_rect_masked(
                            &mut pixmap,
                            sx,
                            sy,
                            bx.border[3].min(sw),
                            sh,
                            0.0,
                            colors[3],
                            mask_ref,
                        );
                    }
                    if bx.border[1] > 0.0 && !colors[1].is_transparent() {
                        let bw = bx.border[1].min(sw);
                        fill_rounded_rect_masked(
                            &mut pixmap,
                            sx + sw - bw,
                            sy,
                            bw,
                            sh,
                            0.0,
                            colors[1],
                            mask_ref,
                        );
                    }
                }
            }
        } else {
            let run = &layout.text_runs[ti];
            ti += 1;
            let esx = if run.is_fixed { 0.0 } else { scroll_x };
            let esy = if run.is_fixed { 0.0 } else { scroll_y };
            let check_view = if run.is_fixed { viewport_box } else { view_rect };
            if !rects_intersect(run.bounds, check_view) {
                continue;
            }
            if let Some(cr) = run.clip_rect
                && !rects_intersect(run.bounds, cr)
            {
                continue;
            }
            let mask_opt = build_clip_chain_mask(
                &run.clip_chain,
                run.clip_rect,
                None,
                run.bounds,
                esx,
                esy,
                w,
                h,
            );
            let mask_ref = mask_opt.as_ref();

            let mut fg = run.color;
            if fg.is_transparent() {
                fg = RgbaColor::WHITE;
            }

            let mut drew_outlines = false;
            if let Some(asset) = layout.fonts.get(run.font_asset_idx)
                && let Ok(font_ref) = SkrifaFontRef::from_index(&asset.bytes, asset.index)
            {
                let outlines = font_ref.outline_glyphs();
                let size = skrifa::instance::Size::new(run.font_size);
                let skrifa_coords: Vec<skrifa::instance::NormalizedCoord> = run
                    .normalized_coords
                    .iter()
                    .copied()
                    .map(skrifa::instance::NormalizedCoord::from_bits)
                    .collect();
                let loc = if skrifa_coords.is_empty() {
                    skrifa::instance::LocationRef::default()
                } else {
                    skrifa::instance::LocationRef::new(&skrifa_coords)
                };
                let mut pb = PathBuilder::new();
                for g in &run.glyphs {
                    if let Some(og) = outlines.get(GlyphId::from(g.glyph_id)) {
                        let gx = g.x - esx;
                        let gy = run.baseline_y - esy;
                        let mut pen = SkiaGlyphPen(&mut pb, gx, gy);
                        let _ = og.draw(DrawSettings::unhinted(size, loc), &mut pen);
                    }
                }
                if let Some(path) = pb.finish() {
                    let mut paint = Paint::default();
                    paint.set_color(to_skia_color(fg));
                    paint.anti_alias = true;
                    pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), mask_ref);
                }
                drew_outlines = true;
            }
            if !drew_outlines {
                for g in &run.glyphs {
                    let gx = g.x - esx;
                    let gy = run.baseline_y - esy - run.font_size * 0.72;
                    let gw = (g.advance * 0.72).max(2.0);
                    let gh = (run.font_size * 0.72).max(3.0);
                    fill_rounded_rect_masked(&mut pixmap, gx, gy, gw, gh, 0.0, fg, mask_ref);
                }
            }

            if run.underline {
                fill_rounded_rect_masked(
                    &mut pixmap,
                    run.bounds.x - esx,
                    run.baseline_y - esy + 2.0,
                    run.bounds.width,
                    1.2,
                    0.0,
                    fg,
                    mask_ref,
                );
            }
            if run.strikethrough {
                fill_rounded_rect_masked(
                    &mut pixmap,
                    run.bounds.x - esx,
                    run.baseline_y - esy - run.font_size * 0.32,
                    run.bounds.width,
                    1.2,
                    0.0,
                    fg,
                    mask_ref,
                );
            }
        }
    }

    // Text selection highlight overlays
    for r in selection_rects {
        if !rects_intersect(*r, view_rect) {
            continue;
        }
        fill_rounded_rect(
            &mut pixmap,
            r.x - scroll_x,
            r.y - scroll_y,
            r.width,
            r.height,
            2.0,
            RgbaColor::from_rgba(59, 130, 246, 110),
        );
    }

    // Find-in-Page highlight overlays
    for (idx, m) in find_matches.iter().enumerate() {
        if !rects_intersect(m.rect, view_rect) {
            continue;
        }
        let color = if active_match == Some(idx) {
            RgbaColor::from_rgba(255, 150, 40, 190)
        } else {
            RgbaColor::from_rgba(255, 230, 80, 140)
        };
        fill_rounded_rect(
            &mut pixmap,
            m.rect.x - scroll_x,
            m.rect.y - scroll_y,
            m.rect.width,
            m.rect.height,
            2.0,
            color,
        );
    }

    pixmap.take()
}

/// Encode an RGBA pixel buffer (unpremultiplying any translucent pixels) to a
/// PNG file on disk using fast lossless compression.
pub fn save_rgba_png(
    path: &std::path::Path,
    rgba: &[u8],
    width: u32,
    height: u32,
) -> Result<(), String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(4))
        .ok_or_else(|| "Screenshot dimensions overflow".to_string())?;
    if rgba.len() != expected {
        return Err(format!(
            "RGBA buffer length mismatch: got {}, expected {expected}",
            rgba.len()
        ));
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed creating output directory {}: {e}", parent.display()))?;
    }
    let mut straight = rgba.to_vec();
    for px in straight.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a > 0 && a < 255 {
            px[0] = ((px[0] as u16 * 255) / a).min(255) as u8;
            px[1] = ((px[1] as u16 * 255) / a).min(255) as u8;
            px[2] = ((px[2] as u16 * 255) / a).min(255) as u8;
        }
    }
    let file = std::fs::File::create(path)
        .map_err(|e| format!("Failed creating PNG {}: {e}", path.display()))?;
    let writer = std::io::BufWriter::new(file);
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        writer,
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Sub,
    );
    image::ImageEncoder::write_image(
        encoder,
        &straight,
        width,
        height,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| format!("Failed encoding PNG {}: {e}", path.display()))
}

struct WrNotifier {
    dirty: Arc<AtomicBool>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl RenderNotifier for WrNotifier {
    fn clone(&self) -> Box<dyn RenderNotifier> {
        Box::new(WrNotifier {
            dirty: self.dirty.clone(),
            wake: self.wake.clone(),
        })
    }

    fn wake_up(&self, _composite_needed: bool) {
        self.dirty.store(true, Ordering::Release);
        (self.wake)();
    }

    fn new_frame_ready(
        &self,
        _: DocumentId,
        _publish_id: webrender::api::FramePublishId,
        _params: &webrender::api::FrameReadyParams,
    ) {
        self.dirty.store(true, Ordering::Release);
        (self.wake)();
    }
}

pub struct WebRenderViewport {
    gl: Arc<glow::Context>,
    renderer: Renderer,
    api: RenderApi,
    document_id: DocumentId,
    pipeline_id: PipelineId,
    epoch: u32,
    width: u32,
    height: u32,
    fbo: glow::Framebuffer,
    color_tex: glow::Texture,
    font_keys: HashMap<(u64, u32), FontKey>,
    font_instance_keys: HashMap<(FontKey, u32, Vec<i16>), FontInstanceKey>,
    image_keys: HashMap<String, (ImageKey, u32, u32)>,
    video_keys: HashMap<NodeId, (ImageKey, u32, u32)>,
    frame_dirty: Arc<AtomicBool>,
}

impl WebRenderViewport {
    pub fn new(
        gl: Arc<glow::Context>,
        get_proc_address: &dyn Fn(&CStr) -> *const c_void,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        Self::new_with_wake(gl, get_proc_address, width, height, Box::new(|| {}))
    }

    pub fn new_with_wake(
        gl: Arc<glow::Context>,
        get_proc_address: &dyn Fn(&CStr) -> *const c_void,
        width: u32,
        height: u32,
        wake: Box<dyn Fn() + Send + Sync>,
    ) -> Result<Self, String> {
        let w = width.max(1);
        let h = height.max(1);

        let version_str = unsafe { gl.get_parameter_string(glow::VERSION) };
        let gleam_gl: Rc<dyn gleam::gl::Gl> = if version_str.contains("OpenGL ES") {
            unsafe { gleam::gl::GlesFns::load_with(|name| load_cstr(get_proc_address, name)) }
        } else {
            unsafe { gleam::gl::GlFns::load_with(|name| load_cstr(get_proc_address, name)) }
        };

        let frame_dirty = Arc::new(AtomicBool::new(false));
        let notifier = Box::new(WrNotifier {
            dirty: frame_dirty.clone(),
            wake: Arc::from(wake),
        });

        let options = WebRenderOptions {
            clear_color: ColorF::new(0.08, 0.09, 0.12, 1.0),
            enable_aa: true,
            enable_subpixel_aa: false,
            ..Default::default()
        };

        let (renderer, sender) =
            webrender::create_webrender_instance(gleam_gl, notifier, options, None)
                .map_err(|e| format!("WebRender init failed: {e:?}"))?;

        let api = sender.create_api();
        let document_id = api.add_document(DeviceIntSize::new(w as i32, h as i32));
        let pipeline_id = PipelineId(1, 1);

        let (fbo, color_tex) = unsafe { create_offscreen_fbo(&gl, w, h)? };

        Ok(Self {
            gl,
            renderer,
            api,
            document_id,
            pipeline_id,
            epoch: 1,
            width: w,
            height: h,
            fbo,
            color_tex,
            font_keys: HashMap::new(),
            font_instance_keys: HashMap::new(),
            image_keys: HashMap::new(),
            video_keys: HashMap::new(),
            frame_dirty,
        })
    }

    pub fn color_texture(&self) -> glow::Texture {
        self.color_tex
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if w == self.width && h == self.height {
            return;
        }
        self.width = w;
        self.height = h;
        unsafe {
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.color_tex));
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w as i32,
                h as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            self.gl.bind_texture(glow::TEXTURE_2D, None);
        }
        let mut txn = Transaction::new();
        txn.set_document_view(DeviceIntRect::from_origin_and_size(
            DeviceIntPoint::zero(),
            DeviceIntSize::new(w as i32, h as i32),
        ));
        self.api.send_transaction(self.document_id, txn);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_layout(
        &mut self,
        layout: &LayoutDocument,
        images: &HashMap<String, DecodedImage>,
        svg_cache: &HashMap<String, DecodedImage>,
        video_frames: &HashMap<NodeId, DecodedImage>,
        canvas_frames: &HashMap<NodeId, DecodedImage>,
        scroll_x: f32,
        scroll_y: f32,
        find_matches: &[FindMatch],
        active_match: Option<usize>,
        selection_rects: &[LayoutRect],
    ) {
        self.epoch += 1;
        let epoch = Epoch(self.epoch);
        let mut txn = Transaction::new();
        txn.set_root_pipeline(self.pipeline_id);

        // Register fonts from Parley layout
        let mut asset_instance_keys = Vec::with_capacity(layout.fonts.len());
        for asset in &layout.fonts {
            let fkey = *self.font_keys.entry((asset.blob_id, asset.index)).or_insert_with(|| {
                let k = self.api.generate_font_key();
                txn.add_raw_font(k, asset.bytes.to_vec(), asset.index);
                k
            });
            asset_instance_keys.push(fkey);
        }

        // Register static decoded images
        for (url, img) in images {
            if !self.image_keys.contains_key(url) {
                let key = self.api.generate_image_key();
                let desc = ImageDescriptor::new(
                    img.width as i32,
                    img.height as i32,
                    ImageFormat::RGBA8,
                    ImageDescriptorFlags::ALLOW_MIPMAPS,
                );
                txn.add_image(key, desc, ImageData::Raw(Arc::new(img.rgba.clone())), None);
                self.image_keys.insert(url.clone(), (key, img.width, img.height));
            }
        }
        for (svg_src, img) in svg_cache {
            let cache_id = format!("svg:{:x}", hash_str(svg_src));
            if !self.image_keys.contains_key(&cache_id) {
                let key = self.api.generate_image_key();
                let desc = ImageDescriptor::new(
                    img.width as i32,
                    img.height as i32,
                    ImageFormat::RGBA8,
                    ImageDescriptorFlags::empty(),
                );
                txn.add_image(key, desc, ImageData::Raw(Arc::new(img.rgba.clone())), None);
                self.image_keys.insert(cache_id, (key, img.width, img.height));
            }
        }

        // Register or update dynamic <video> & <canvas> RGBA frames
        for (node_id, frame) in video_frames.iter().chain(canvas_frames.iter()) {
            let desc = ImageDescriptor::new(
                frame.width as i32,
                frame.height as i32,
                ImageFormat::RGBA8,
                ImageDescriptorFlags::empty(),
            );
            let data = ImageData::Raw(Arc::new(frame.rgba.clone()));
            if let Some((key, old_w, old_h)) = self.video_keys.get_mut(node_id) {
                if *old_w == frame.width && *old_h == frame.height {
                    txn.update_image(*key, desc, data, &webrender::api::DirtyRect::All);
                } else {
                    txn.update_image(*key, desc, data, &webrender::api::DirtyRect::All);
                    *old_w = frame.width;
                    *old_h = frame.height;
                }
            } else {
                let key = self.api.generate_image_key();
                txn.add_image(key, desc, data, None);
                self.video_keys.insert(*node_id, (key, frame.width, frame.height));
            }
        }

        let mut builder = DisplayListBuilder::new(self.pipeline_id);
        builder.begin();

        let root_space = SpaceAndClipInfo::root_scroll(self.pipeline_id);
        let full_bounds = WrRect::from_origin_and_size(
            WrPoint::zero(),
            WrSize::new(self.width as f32, self.height as f32),
        );
        let root_common = CommonItemProperties {
            clip_rect: full_bounds,
            clip_chain_id: root_space.clip_chain_id,
            spatial_id: root_space.spatial_id,
            flags: PrimitiveFlags::IS_BACKFACE_VISIBLE,
        };

        // Background fill
        builder.push_rect(&root_common, full_bounds, to_wr_color(layout.root_bg));

        let view_rect = LayoutRect::new(scroll_x, scroll_y, self.width as f32, self.height as f32);
        let viewport_box = LayoutRect::new(0.0, 0.0, self.width as f32, self.height as f32);

        let mut bi = 0usize;
        let mut ti = 0usize;
        while bi < layout.boxes.len() || ti < layout.text_runs.len() {
            let take_box = ti >= layout.text_runs.len()
                || (bi < layout.boxes.len()
                    && (layout.boxes[bi].z_index, layout.boxes[bi].paint_order)
                        <= (layout.text_runs[ti].z_index, layout.text_runs[ti].paint_order));

            if take_box {
                let bx = &layout.boxes[bi];
                bi += 1;
                if bx.opacity <= 0.001 {
                    continue;
                }
                let esx = if bx.is_fixed { 0.0 } else { scroll_x };
                let esy = if bx.is_fixed { 0.0 } else { scroll_y };
                let check_view = if bx.is_fixed { viewport_box } else { view_rect };
                if !rects_intersect(bx.rect, check_view) {
                    continue;
                }
                push_layout_box_items(
                    &mut builder,
                    &root_space,
                    bx,
                    esx,
                    esy,
                    &self.image_keys,
                    &self.video_keys,
                );
            } else {
                let run = &layout.text_runs[ti];
                ti += 1;
                let esx = if run.is_fixed { 0.0 } else { scroll_x };
                let esy = if run.is_fixed { 0.0 } else { scroll_y };
                let check_view = if run.is_fixed { viewport_box } else { view_rect };
                if !rects_intersect(run.bounds, check_view) || run.glyphs.is_empty() {
                    continue;
                }
                if let Some(cr) = run.clip_rect
                    && !rects_intersect(run.bounds, cr)
                {
                    continue;
                }
                let Some(&fkey) = asset_instance_keys.get(run.font_asset_idx) else {
                    continue;
                };
                let size_key = (run.font_size * 100.0).round() as u32;
                let inst_key = *self
                    .font_instance_keys
                    .entry((fkey, size_key, run.normalized_coords.clone()))
                    .or_insert_with(|| {
                        let ik = self.api.generate_font_instance_key();
                        let variations = layout
                            .fonts
                            .get(run.font_asset_idx)
                            .map(|asset| {
                                normalized_coords_to_wr_variations(asset, &run.normalized_coords)
                            })
                            .unwrap_or_default();
                        txn.add_font_instance(ik, fkey, run.font_size, None, None, variations);
                        ik
                    });

                push_text_run_items(&mut builder, &root_space, run, esx, esy, inst_key);
            }
        }

        // Text selection highlight overlays
        for r in selection_rects {
            if !rects_intersect(*r, view_rect) {
                continue;
            }
            let srect = WrRect::from_origin_and_size(
                WrPoint::new(r.x - scroll_x, r.y - scroll_y),
                WrSize::new(r.width, r.height),
            );
            let scommon = CommonItemProperties {
                clip_rect: srect,
                clip_chain_id: root_space.clip_chain_id,
                spatial_id: root_space.spatial_id,
                flags: PrimitiveFlags::IS_BACKFACE_VISIBLE,
            };
            builder.push_rect(&scommon, srect, ColorF::new(0.23, 0.51, 0.96, 0.42));
        }

        // Find-in-Page highlight overlay
        for (idx, m) in find_matches.iter().enumerate() {
            if !rects_intersect(m.rect, view_rect) {
                continue;
            }
            let hrect = WrRect::from_origin_and_size(
                WrPoint::new(m.rect.x - scroll_x, m.rect.y - scroll_y),
                WrSize::new(m.rect.width, m.rect.height),
            );
            let hcommon = CommonItemProperties {
                clip_rect: hrect,
                clip_chain_id: root_space.clip_chain_id,
                spatial_id: root_space.spatial_id,
                flags: PrimitiveFlags::IS_BACKFACE_VISIBLE,
            };
            let color = if active_match == Some(idx) {
                ColorF::new(1.0, 0.58, 0.14, 0.72)
            } else {
                ColorF::new(1.0, 0.92, 0.28, 0.52)
            };
            builder.push_rect(&hcommon, hrect, color);
        }

        let dl = builder.end();
        self.frame_dirty.store(false, Ordering::Release);
        txn.set_display_list(epoch, dl);
        txn.generate_frame(self.epoch as u64, true, false, RenderReasons::SCENE);
        self.api.send_transaction(self.document_id, txn);
        self.pump_frame();
    }

    /// Pumps pending WebRender updates and composites into the offscreen FBO when ready.
    pub fn pump_frame(&mut self) -> bool {
        if !self.frame_dirty.swap(false, Ordering::AcqRel) {
            return false;
        }
        let dev_size = DeviceIntSize::new(self.width as i32, self.height as i32);
        unsafe {
            let prev_fbo = self.gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            self.gl.viewport(0, 0, self.width as i32, self.height as i32);

            self.renderer.update();
            let _ = self.renderer.render(dev_size, 0);

            self.gl.bind_framebuffer(
                glow::FRAMEBUFFER,
                std::num::NonZeroU32::new(prev_fbo.max(0) as u32).map(glow::NativeFramebuffer),
            );
        }
        true
    }

    pub fn deinit(self) {
        unsafe {
            self.gl.delete_framebuffer(self.fbo);
            self.gl.delete_texture(self.color_tex);
        }
        self.renderer.deinit();
    }

    pub fn deinit_without_texture(self) {
        unsafe {
            self.gl.delete_framebuffer(self.fbo);
        }
        self.renderer.deinit();
    }
}

fn build_wr_clip_chain(
    builder: &mut DisplayListBuilder,
    root_space: &SpaceAndClipInfo,
    chain: &[ClipRegion],
    fallback_rect: Option<LayoutRect>,
    extra_own: Option<(WrRect, BorderRadius, bool)>,
    esx: f32,
    esy: f32,
) -> ClipChainId {
    let mut clips = Vec::new();
    if !chain.is_empty() {
        for reg in chain {
            let cr_wr = WrRect::from_origin_and_size(
                WrPoint::new(reg.rect.x - esx, reg.rect.y - esy),
                WrSize::new(reg.rect.width.max(0.0), reg.rect.height.max(0.0)),
            );
            if reg.radii.iter().any(|r| *r > 0.5) {
                let r = BorderRadius {
                    top_left: WrSize::new(reg.radii[0], reg.radii[0]),
                    top_right: WrSize::new(reg.radii[1], reg.radii[1]),
                    bottom_right: WrSize::new(reg.radii[2], reg.radii[2]),
                    bottom_left: WrSize::new(reg.radii[3], reg.radii[3]),
                };
                clips.push(builder.define_clip_rounded_rect(
                    root_space.spatial_id,
                    ComplexClipRegion::new(cr_wr, r, ClipMode::Clip),
                ));
            } else {
                clips.push(builder.define_clip_rect(root_space.spatial_id, cr_wr));
            }
        }
    } else if let Some(cr) = fallback_rect {
        let clip_wr = WrRect::from_origin_and_size(
            WrPoint::new(cr.x - esx, cr.y - esy),
            WrSize::new(cr.width.max(0.0), cr.height.max(0.0)),
        );
        clips.push(builder.define_clip_rect(root_space.spatial_id, clip_wr));
    }

    if let Some((own_bounds, own_radius, own_overflow_hidden)) = extra_own {
        let has_radius = own_radius.top_left.width > 0.5
            || own_radius.top_right.width > 0.5
            || own_radius.bottom_right.width > 0.5
            || own_radius.bottom_left.width > 0.5;
        if has_radius {
            clips.push(builder.define_clip_rounded_rect(
                root_space.spatial_id,
                ComplexClipRegion::new(own_bounds, own_radius, ClipMode::Clip),
            ));
        } else if own_overflow_hidden {
            clips.push(builder.define_clip_rect(root_space.spatial_id, own_bounds));
        }
    }

    if clips.is_empty() {
        root_space.clip_chain_id
    } else {
        builder.define_clip_chain(None, clips)
    }
}

fn map_wr_border_style(bs: BorderStyleKind) -> BorderStyle {
    match bs {
        BorderStyleKind::None => BorderStyle::None,
        BorderStyleKind::Solid => BorderStyle::Solid,
        BorderStyleKind::Dashed => BorderStyle::Dashed,
        BorderStyleKind::Dotted => BorderStyle::Dotted,
        BorderStyleKind::Double => BorderStyle::Double,
        BorderStyleKind::Groove => BorderStyle::Groove,
        BorderStyleKind::Ridge => BorderStyle::Ridge,
        BorderStyleKind::Inset => BorderStyle::Inset,
        BorderStyleKind::Outset => BorderStyle::Outset,
    }
}

fn normalized_coords_to_wr_variations(
    asset: &borgor_layout::FontAsset,
    coords: &[i16],
) -> Vec<FontVariation> {
    if coords.is_empty() || !coords.iter().any(|&c| c != 0) {
        return Vec::new();
    }
    let Ok(font_ref) = SkrifaFontRef::from_index(&asset.bytes, asset.index) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, axis) in font_ref.axes().iter().enumerate() {
        let Some(&raw) = coords.get(i) else {
            break;
        };
        if raw == 0 {
            continue;
        }
        let norm = (raw as f32 / 16384.0).clamp(-1.0, 1.0);
        let def = axis.default_value();
        let value = if norm >= 0.0 {
            def + norm * (axis.max_value() - def)
        } else {
            def + norm * (def - axis.min_value())
        };
        let tag = u32::from_be_bytes(axis.tag().to_be_bytes());
        out.push(FontVariation { tag, value });
    }
    out
}

fn push_text_run_items(
    builder: &mut DisplayListBuilder,
    root_space: &SpaceAndClipInfo,
    run: &PositionedTextRun,
    esx: f32,
    esy: f32,
    inst_key: FontInstanceKey,
) {
    let wr_bounds = WrRect::from_origin_and_size(
        WrPoint::new(run.bounds.x - esx, run.bounds.y - esy),
        WrSize::new(run.bounds.width.max(1.0), run.bounds.height.max(1.0)),
    );
    // Inflate text primitive clip_rect so tight CSS line-height never hard-clips
    // glyph descenders/ascenders or italic overhangs; real overflow:hidden clips
    // are enforced accurately via clip_chain_id.
    let pad = (run.font_size * 0.5).max(8.0);
    let text_clip_rect = WrRect::from_origin_and_size(
        WrPoint::new(wr_bounds.min.x - pad, wr_bounds.min.y - pad),
        WrSize::new(wr_bounds.width() + pad * 2.0, wr_bounds.height() + pad * 2.0),
    );
    let clip_chain_id = build_wr_clip_chain(
        builder,
        root_space,
        &run.clip_chain,
        run.clip_rect,
        None,
        esx,
        esy,
    );
    let common = CommonItemProperties {
        clip_rect: text_clip_rect,
        clip_chain_id,
        spatial_id: root_space.spatial_id,
        flags: PrimitiveFlags::IS_BACKFACE_VISIBLE,
    };

    let glyphs: Vec<GlyphInstance> = run
        .glyphs
        .iter()
        .map(|g| GlyphInstance {
            index: g.glyph_id,
            point: WrPoint::new(g.x - esx, g.y - esy),
        })
        .collect();

    let color = if run.color.is_transparent() {
        ColorF::WHITE
    } else {
        to_wr_color(run.color)
    };

    builder.push_text(&common, text_clip_rect, &glyphs, inst_key, color, None);

    if run.underline {
        let urect = WrRect::from_origin_and_size(
            WrPoint::new(run.bounds.x - esx, run.baseline_y - esy + 2.0),
            WrSize::new(run.bounds.width, 1.25),
        );
        let ucommon = CommonItemProperties {
            clip_rect: urect,
            ..common
        };
        builder.push_rect(&ucommon, urect, color);
    }
    if run.strikethrough {
        let srect = WrRect::from_origin_and_size(
            WrPoint::new(
                run.bounds.x - esx,
                run.baseline_y - esy - run.font_size * 0.32,
            ),
            WrSize::new(run.bounds.width, 1.25),
        );
        let scommon = CommonItemProperties {
            clip_rect: srect,
            ..common
        };
        builder.push_rect(&scommon, srect, color);
    }
}

fn push_layout_box_items(
    builder: &mut DisplayListBuilder,
    root_space: &SpaceAndClipInfo,
    bx: &LayoutBox,
    scroll_x: f32,
    scroll_y: f32,
    image_keys: &HashMap<String, (ImageKey, u32, u32)>,
    video_keys: &HashMap<NodeId, (ImageKey, u32, u32)>,
) {
    if bx.opacity <= 0.001 {
        return;
    }
    if let Some(cr) = bx.clip_rect
        && !rects_intersect(bx.rect, cr)
    {
        return;
    }
    let sx = bx.rect.x - scroll_x;
    let sy = bx.rect.y - scroll_y;
    let sw = bx.rect.width;
    let sh = bx.rect.height;
    if sw <= 0.0 || sh <= 0.0 {
        return;
    }

    let bounds = WrRect::from_origin_and_size(WrPoint::new(sx, sy), WrSize::new(sw, sh));
    let radius = BorderRadius {
        top_left: WrSize::new(bx.border_radii[0], bx.border_radii[0]),
        top_right: WrSize::new(bx.border_radii[1], bx.border_radii[1]),
        bottom_right: WrSize::new(bx.border_radii[2], bx.border_radii[2]),
        bottom_left: WrSize::new(bx.border_radii[3], bx.border_radii[3]),
    };

    let ancestor_clip_chain_id = build_wr_clip_chain(
        builder,
        root_space,
        &bx.clip_chain,
        bx.clip_rect,
        None,
        scroll_x,
        scroll_y,
    );
    let clip_chain_id = build_wr_clip_chain(
        builder,
        root_space,
        &bx.clip_chain,
        bx.clip_rect,
        Some((bounds, radius, bx.overflow_hidden)),
        scroll_x,
        scroll_y,
    );

    let common = CommonItemProperties {
        clip_rect: bounds,
        clip_chain_id,
        spatial_id: root_space.spatial_id,
        flags: PrimitiveFlags::IS_BACKFACE_VISIBLE,
    };

    for shd in &bx.box_shadows {
        let shadow_clip = if shd.inset {
            BoxShadowClipMode::Inset
        } else {
            BoxShadowClipMode::Outset
        };
        let outer = WrRect::from_origin_and_size(
            WrPoint::new(
                sx - shd.blur_radius * 2.0 - shd.spread_radius + shd.offset_x.min(0.0),
                sy - shd.blur_radius * 2.0 - shd.spread_radius + shd.offset_y.min(0.0),
            ),
            WrSize::new(
                sw + shd.blur_radius * 4.0 + shd.spread_radius * 2.0 + shd.offset_x.abs(),
                sh + shd.blur_radius * 4.0 + shd.spread_radius * 2.0 + shd.offset_y.abs(),
            ),
        );
        let scommon = CommonItemProperties {
            clip_rect: outer,
            clip_chain_id: if shd.inset { clip_chain_id } else { ancestor_clip_chain_id },
            spatial_id: root_space.spatial_id,
            flags: PrimitiveFlags::IS_BACKFACE_VISIBLE,
        };
        let mut sc = to_wr_color(shd.color);
        sc.a *= bx.opacity;
        builder.push_box_shadow(
            &scommon,
            bounds,
            WrVec2::new(shd.offset_x, shd.offset_y),
            sc,
            shd.blur_radius,
            shd.spread_radius,
            radius,
            radius,
            shadow_clip,
        );
    }

    let img_tint = ColorF::new(1.0, 1.0, 1.0, bx.opacity);

    if !bx.background.is_transparent() {
        let mut bg = to_wr_color(bx.background);
        bg.a *= bx.opacity;
        builder.push_rect(&common, bounds, bg);
    }

    if let Some(grad) = &bx.background_gradient {
        let (p0, p1) = gradient_endpoints(grad.angle_deg, sw, sh);
        let stops: Vec<GradientStop> = grad
            .stops
            .iter()
            .map(|(offset, col)| {
                let mut c = to_wr_color(*col);
                c.a *= bx.opacity;
                GradientStop {
                    offset: *offset,
                    color: c,
                }
            })
            .collect();
        let wr_grad = builder.create_gradient(
            WrPoint::new(p0.0, p0.1),
            WrPoint::new(p1.0, p1.1),
            stops,
            ExtendMode::Clamp,
        );
        builder.push_gradient(
            &common,
            bounds,
            wr_grad,
            WrSize::new(sw, sh),
            WrSize::zero(),
        );
    }

    if let Some(rgrad) = &bx.background_radial_gradient {
        let cx = rgrad.center_x.resolve(sw);
        let cy = rgrad.center_y.resolve(sh);
        let dx = cx.max(sw - cx).max(1.0);
        let dy = cy.max(sh - cy).max(1.0);
        let rad = if rgrad.is_circle {
            let r = (dx * dx + dy * dy).sqrt().max(1.0);
            WrSize::new(r, r)
        } else {
            let s = std::f32::consts::SQRT_2;
            WrSize::new((dx * s).max(1.0), (dy * s).max(1.0))
        };
        let stops: Vec<GradientStop> = rgrad
            .stops
            .iter()
            .map(|(offset, col)| {
                let mut c = to_wr_color(*col);
                c.a *= bx.opacity;
                GradientStop {
                    offset: *offset,
                    color: c,
                }
            })
            .collect();
        let wr_rg = builder.create_radial_gradient(
            WrPoint::new(cx, cy),
            rad,
            stops,
            ExtendMode::Clamp,
        );
        builder.push_radial_gradient(
            &common,
            bounds,
            wr_rg,
            WrSize::new(sw, sh),
            WrSize::zero(),
        );
    }

    if let Some(bg_url) = &bx.background_image_url
        && let Some(&(key, nat_w, nat_h)) = image_keys.get(bg_url)
    {
        let bg_r = object_fit::compute_background_rect(
            LayoutRect::new(sx, sy, sw, sh),
            nat_w as f32,
            nat_h as f32,
            bx.background_size,
            bx.background_position.0,
            bx.background_position.1,
        );
        let tile_w = bg_r.width.max(1.0);
        let tile_h = bg_r.height.max(1.0);
        let covers_box = bg_r.x <= sx + 0.5
            && bg_r.y <= sy + 0.5
            && bg_r.x + tile_w >= sx + sw - 0.5
            && bg_r.y + tile_h >= sy + sh - 0.5;
        if !covers_box && (bx.background_repeat.repeat_x || bx.background_repeat.repeat_y) {
            let rep_x = if bx.background_repeat.repeat_x {
                let mut x = bg_r.x;
                while x > sx {
                    x -= tile_w;
                }
                x
            } else {
                bg_r.x
            };
            let rep_y = if bx.background_repeat.repeat_y {
                let mut y = bg_r.y;
                while y > sy {
                    y -= tile_h;
                }
                y
            } else {
                bg_r.y
            };
            let rep_w = if bx.background_repeat.repeat_x {
                (sx + sw - rep_x).max(tile_w)
            } else {
                tile_w
            };
            let rep_h = if bx.background_repeat.repeat_y {
                (sy + sh - rep_y).max(tile_h)
            } else {
                tile_h
            };
            let rep_bounds = WrRect::from_origin_and_size(
                WrPoint::new(rep_x, rep_y),
                WrSize::new(rep_w, rep_h),
            );
            builder.push_repeating_image(
                &common,
                rep_bounds,
                WrSize::new(tile_w, tile_h),
                WrSize::zero(),
                ImageRendering::Auto,
                AlphaType::Alpha,
                key,
                img_tint,
            );
        } else {
            let draw_wr = WrRect::from_origin_and_size(
                WrPoint::new(bg_r.x, bg_r.y),
                WrSize::new(tile_w, tile_h),
            );
            builder.push_image(
                &common,
                draw_wr,
                ImageRendering::Auto,
                AlphaType::Alpha,
                key,
                img_tint,
            );
        }
    }

    let content_box = if bx.content_rect.width > 0.5 && bx.content_rect.height > 0.5 {
        LayoutRect::new(
            bx.content_rect.x - scroll_x,
            bx.content_rect.y - scroll_y,
            bx.content_rect.width,
            bx.content_rect.height,
        )
    } else {
        LayoutRect::new(sx, sy, sw, sh)
    };
    let content_wr = WrRect::from_origin_and_size(
        WrPoint::new(content_box.x, content_box.y),
        WrSize::new(content_box.width, content_box.height),
    );
    let img_common = CommonItemProperties {
        clip_rect: content_wr,
        ..common
    };

    match &bx.kind {
        LayoutBoxKind::HorizontalRule => {
            builder.push_rect(&common, bounds, ColorF::new(0.5, 0.54, 0.62, 0.7 * bx.opacity));
        }
        LayoutBoxKind::Image { url, .. } => {
            if let Some(&(key, nat_w, nat_h)) = image_keys.get(url) {
                let draw_r = object_fit::compute_object_fit_rect(
                    content_box,
                    nat_w as f32,
                    nat_h as f32,
                    bx.object_fit,
                    bx.object_position.0,
                    bx.object_position.1,
                );
                let draw_wr = WrRect::from_origin_and_size(
                    WrPoint::new(draw_r.x, draw_r.y),
                    WrSize::new(draw_r.width.max(1.0), draw_r.height.max(1.0)),
                );
                builder.push_image(
                    &img_common,
                    draw_wr,
                    ImageRendering::Auto,
                    AlphaType::Alpha,
                    key,
                    img_tint,
                );
            }
        }
        LayoutBoxKind::Svg { source } => {
            let cache_id = format!("svg:{:x}", hash_str(source));
            if let Some(&(key, nat_w, nat_h)) = image_keys.get(&cache_id) {
                let draw_r = object_fit::compute_object_fit_rect(
                    content_box,
                    nat_w as f32,
                    nat_h as f32,
                    bx.object_fit,
                    bx.object_position.0,
                    bx.object_position.1,
                );
                let draw_wr = WrRect::from_origin_and_size(
                    WrPoint::new(draw_r.x, draw_r.y),
                    WrSize::new(draw_r.width.max(1.0), draw_r.height.max(1.0)),
                );
                builder.push_image(
                    &img_common,
                    draw_wr,
                    ImageRendering::Auto,
                    AlphaType::Alpha,
                    key,
                    img_tint,
                );
            }
        }
        LayoutBoxKind::Canvas { node_id } | LayoutBoxKind::Video { media_node: node_id, .. } => {
            if let Some(&(key, nat_w, nat_h)) = video_keys.get(node_id) {
                let draw_r = object_fit::compute_object_fit_rect(
                    content_box,
                    nat_w as f32,
                    nat_h as f32,
                    bx.object_fit,
                    bx.object_position.0,
                    bx.object_position.1,
                );
                let draw_wr = WrRect::from_origin_and_size(
                    WrPoint::new(draw_r.x, draw_r.y),
                    WrSize::new(draw_r.width.max(1.0), draw_r.height.max(1.0)),
                );
                builder.push_image(
                    &img_common,
                    draw_wr,
                    ImageRendering::Auto,
                    AlphaType::Alpha,
                    key,
                    img_tint,
                );
            } else {
                builder.push_rect(&common, bounds, ColorF::new(0.07, 0.08, 0.11, bx.opacity));
            }
        }
        LayoutBoxKind::FormControl {
            tag,
            input_type,
            checked,
            focused,
            ..
        } => {
            if tag == "input" && (input_type == "checkbox" || input_type == "radio") && *checked {
                let inner = WrRect::from_origin_and_size(
                    WrPoint::new(sx + 3.0, sy + 3.0),
                    WrSize::new((sw - 6.0).max(4.0), (sh - 6.0).max(4.0)),
                );
                builder.push_rect(&common, inner, ColorF::new(0.35, 0.65, 1.0, bx.opacity));
            }
            if *focused {
                let fside = BorderSide {
                    color: ColorF::new(0.38, 0.65, 0.98, bx.opacity),
                    style: BorderStyle::Solid,
                };
                builder.push_border(
                    &common,
                    bounds,
                    WrSideOffsets::new_all_same(2.0),
                    BorderDetails::Normal(NormalBorder {
                        left: fside,
                        right: fside,
                        top: fside,
                        bottom: fside,
                        radius,
                        do_aa: true,
                    }),
                );
            }
        }
        _ => {}
    }

    if bx.border.iter().any(|&w| w > 0.0) {
        let make_side = |w: f32, c: RgbaColor, st: BorderStyleKind| {
            let mut wc = to_wr_color(c);
            wc.a *= bx.opacity;
            let mapped = map_wr_border_style(st);
            BorderSide {
                color: wc,
                style: if w > 0.0 && !c.is_transparent() {
                    if mapped == BorderStyle::None {
                        BorderStyle::Solid
                    } else {
                        mapped
                    }
                } else {
                    BorderStyle::None
                },
            }
        };
        builder.push_border(
            &common,
            bounds,
            WrSideOffsets::new(bx.border[0], bx.border[1], bx.border[2], bx.border[3]),
            BorderDetails::Normal(NormalBorder {
                top: make_side(bx.border[0], bx.border_colors[0], bx.border_styles[0]),
                right: make_side(bx.border[1], bx.border_colors[1], bx.border_styles[1]),
                bottom: make_side(bx.border[2], bx.border_colors[2], bx.border_styles[2]),
                left: make_side(bx.border[3], bx.border_colors[3], bx.border_styles[3]),
                radius,
                do_aa: true,
            }),
        );
    }
}

unsafe fn create_offscreen_fbo(
    gl: &glow::Context,
    w: u32,
    h: u32,
) -> Result<(glow::Framebuffer, glow::Texture), String> {
    unsafe {
        let tex = gl
            .create_texture()
            .map_err(|e| format!("Failed creating GL texture: {e}"))?;
        gl.bind_texture(glow::TEXTURE_2D, Some(tex));
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGBA8 as i32,
            w as i32,
            h as i32,
            0,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        gl.bind_texture(glow::TEXTURE_2D, None);

        let fbo = gl
            .create_framebuffer()
            .map_err(|e| format!("Failed creating GL framebuffer: {e}"))?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(tex),
            0,
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        if status != glow::FRAMEBUFFER_COMPLETE {
            return Err(format!("Incomplete offscreen FBO status: 0x{status:x}"));
        }
        Ok((fbo, tex))
    }
}

fn load_cstr(get_proc: &dyn Fn(&CStr) -> *const c_void, name: &str) -> *const c_void {
    if let Ok(cstr) = std::ffi::CString::new(name) {
        get_proc(&cstr)
    } else {
        std::ptr::null()
    }
}

fn to_wr_color(c: RgbaColor) -> ColorF {
    ColorF::new(
        c.r as f32 / 255.0,
        c.g as f32 / 255.0,
        c.b as f32 / 255.0,
        c.a as f32 / 255.0,
    )
}

fn to_skia_color(c: RgbaColor) -> SkiaColor {
    SkiaColor::from_rgba8(c.r, c.g, c.b, c.a)
}

fn rects_intersect(a: LayoutRect, b: LayoutRect) -> bool {
    a.x < b.x + b.width
        && a.x + a.width > b.x
        && a.y < b.y + b.height
        && a.y + a.height > b.y
}

fn fill_rounded_rect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: RgbaColor,
) {
    fill_rounded_rect_masked(pixmap, x, y, w, h, radius, color, None);
}

#[allow(clippy::too_many_arguments)]
fn fill_rounded_rect_masked(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: RgbaColor,
    mask: Option<&Mask>,
) {
    if w <= 0.0 || h <= 0.0 || color.a == 0 {
        return;
    }
    let mut paint = Paint::default();
    paint.set_color(to_skia_color(color));
    paint.anti_alias = true;

    let r = radius.min(w * 0.5).min(h * 0.5).max(0.0);
    if r <= 0.5 {
        if let Some(rect) = Rect::from_xywh(x, y, w, h) {
            pixmap.fill_rect(rect, &paint, Transform::identity(), mask);
        }
        return;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + h - r);
    pb.line_to(x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    if let Some(path) = pb.finish() {
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), mask);
    }
}

fn stroke_rect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    thickness: f32,
    color: RgbaColor,
) {
    if w <= 0.0 || h <= 0.0 || thickness <= 0.0 || color.a == 0 {
        return;
    }
    let t = thickness.min(w * 0.5).min(h * 0.5);
    fill_rounded_rect(pixmap, x, y, w, t, 0.0, color);
    fill_rounded_rect(pixmap, x, y + h - t, w, t, 0.0, color);
    fill_rounded_rect(pixmap, x, y, t, h, 0.0, color);
    fill_rounded_rect(pixmap, x + w - t, y, t, h, 0.0, color);
}

fn blit_rgba_scaled_masked(
    dst: &mut Pixmap,
    src: &DecodedImage,
    dx: f32,
    dy: f32,
    dw: f32,
    dh: f32,
    mask: Option<&Mask>,
) {
    if src.width == 0 || src.height == 0 || dw <= 0.0 || dh <= 0.0 {
        return;
    }
    let Some(mut src_pix) = Pixmap::new(src.width, src.height) else {
        return;
    };
    let mut premul = src.rgba.clone();
    for px in premul.as_chunks_mut::<4>().0 {
        let a = px[3] as u16;
        if a < 255 {
            px[0] = ((px[0] as u16 * a) / 255) as u8;
            px[1] = ((px[1] as u16 * a) / 255) as u8;
            px[2] = ((px[2] as u16 * a) / 255) as u8;
        }
    }
    src_pix.data_mut().copy_from_slice(&premul);
    let paint = tiny_skia::PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..Default::default()
    };
    let transform = Transform::from_translate(dx, dy)
        .pre_scale(dw / src.width as f32, dh / src.height as f32);
    dst.draw_pixmap(0, 0, src_pix.as_ref(), &paint, transform, mask);
}

fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, radii: [f32; 4]) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let max_r = (w * 0.5).min(h * 0.5).max(0.0);
    let r_tl = radii[0].clamp(0.0, max_r);
    let r_tr = radii[1].clamp(0.0, max_r);
    let r_br = radii[2].clamp(0.0, max_r);
    let r_bl = radii[3].clamp(0.0, max_r);
    let mut pb = PathBuilder::new();
    if r_tl <= 0.5 && r_tr <= 0.5 && r_br <= 0.5 && r_bl <= 0.5 {
        pb.push_rect(Rect::from_xywh(x, y, w, h)?);
        return pb.finish();
    }
    pb.move_to(x + r_tl, y);
    pb.line_to(x + w - r_tr, y);
    if r_tr > 0.5 {
        pb.quad_to(x + w, y, x + w, y + r_tr);
    }
    pb.line_to(x + w, y + h - r_br);
    if r_br > 0.5 {
        pb.quad_to(x + w, y + h, x + w - r_br, y + h);
    }
    pb.line_to(x + r_bl, y + h);
    if r_bl > 0.5 {
        pb.quad_to(x, y + h, x, y + h - r_bl);
    }
    pb.line_to(x, y + r_tl);
    if r_tl > 0.5 {
        pb.quad_to(x, y, x + r_tl, y);
    }
    pb.close();
    pb.finish()
}

#[allow(clippy::too_many_arguments)]
fn build_clip_chain_mask(
    chain: &[ClipRegion],
    fallback_rect: Option<LayoutRect>,
    own_clip: Option<ClipRegion>,
    item: LayoutRect,
    esx: f32,
    esy: f32,
    w: u32,
    h: u32,
) -> Option<Mask> {
    let mut regions: Vec<ClipRegion> = Vec::new();
    if !chain.is_empty() {
        regions.extend_from_slice(chain);
    } else if let Some(cr) = fallback_rect {
        regions.push(ClipRegion {
            rect: cr,
            radii: [0.0; 4],
        });
    }
    if let Some(own) = own_clip {
        regions.push(own);
    }
    if regions.is_empty() {
        return None;
    }

    let needs_mask = regions.iter().any(|reg| {
        reg.radii.iter().any(|r| *r > 0.5)
            || item.x < reg.rect.x - 0.5
            || item.y < reg.rect.y - 0.5
            || item.x + item.width > reg.rect.x + reg.rect.width + 0.5
            || item.y + item.height > reg.rect.y + reg.rect.height + 0.5
    });
    if !needs_mask {
        return None;
    }

    let mut mask = Mask::new(w, h)?;
    let mut initialized = false;
    for reg in regions {
        let rx = reg.rect.x - esx;
        let ry = reg.rect.y - esy;
        let rw = reg.rect.width.max(0.1);
        let rh = reg.rect.height.max(0.1);
        let Some(path) = rounded_rect_path(rx, ry, rw, rh, reg.radii) else {
            continue;
        };
        let aa = reg.radii.iter().any(|r| *r > 0.5);
        if !initialized {
            mask.fill_path(&path, FillRule::Winding, aa, Transform::identity());
            initialized = true;
        } else {
            mask.intersect_path(&path, FillRule::Winding, aa, Transform::identity());
        }
    }
    initialized.then_some(mask)
}

fn blit_background_image_cpu(
    dst: &mut Pixmap,
    src: &DecodedImage,
    bounds: LayoutRect,
    bg_r: LayoutRect,
    repeat: borgor_style::BackgroundRepeatMode,
    mask: Option<&Mask>,
) {
    if !repeat.repeat_x && !repeat.repeat_y {
        blit_rgba_scaled_masked(dst, src, bg_r.x, bg_r.y, bg_r.width, bg_r.height, mask);
        return;
    }
    let tw = bg_r.width.max(1.0);
    let th = bg_r.height.max(1.0);
    let start_x = if repeat.repeat_x {
        let mut x = bg_r.x;
        while x > bounds.x {
            x -= tw;
        }
        x
    } else {
        bg_r.x
    };
    let start_y = if repeat.repeat_y {
        let mut y = bg_r.y;
        while y > bounds.y {
            y -= th;
        }
        y
    } else {
        bg_r.y
    };
    let end_x = if repeat.repeat_x {
        bounds.x + bounds.width
    } else {
        bg_r.x + 0.5
    };
    let end_y = if repeat.repeat_y {
        bounds.y + bounds.height
    } else {
        bg_r.y + 0.5
    };
    let mut tiles = 0usize;
    let mut ty = start_y;
    while ty < end_y && tiles < 64 {
        let mut tx = start_x;
        while tx < end_x && tiles < 64 {
            blit_rgba_scaled_masked(dst, src, tx, ty, tw, th, mask);
            tiles += 1;
            if !repeat.repeat_x {
                break;
            }
            tx += tw;
        }
        if !repeat.repeat_y {
            break;
        }
        ty += th;
    }
}

fn gradient_endpoints(angle_deg: f32, w: f32, h: f32) -> ((f32, f32), (f32, f32)) {
    let rad = (angle_deg - 90.0).to_radians();
    let dx = rad.cos();
    let dy = rad.sin();
    let cx = w * 0.5;
    let cy = h * 0.5;
    let len = (dx * w).abs() * 0.5 + (dy * h).abs() * 0.5;
    let sx = cx - dx * len;
    let sy = cy - dy * len;
    let ex = cx + dx * len;
    let ey = cy + dy * len;
    ((sx, sy), (ex, ey))
}

#[allow(clippy::too_many_arguments)]
fn fill_linear_gradient_rect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    spec: &borgor_style::LinearGradientSpec,
    opacity: f32,
    mask: Option<&Mask>,
) {
    if w <= 0.0 || h <= 0.0 || spec.stops.is_empty() {
        return;
    }
    let ((sx0, sy0), (ex0, ey0)) = gradient_endpoints(spec.angle_deg, w, h);
    let stops: Vec<SkiaGradientStop> = spec
        .stops
        .iter()
        .map(|(pos, col)| {
            let mut c = *col;
            c.a = ((c.a as f32) * opacity).round() as u8;
            SkiaGradientStop::new(*pos, to_skia_color(c))
        })
        .collect();
    let Some(shader) = LinearGradient::new(
        SkiaPoint::from_xy(x + sx0, y + sy0),
        SkiaPoint::from_xy(x + ex0, y + ey0),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let mut paint = Paint {
        shader,
        anti_alias: true,
        ..Default::default()
    };
    if let Shader::SolidColor(_) = paint.shader {
        paint.anti_alias = true;
    }
    if let Some(path) = rounded_rect_path(x, y, w, h, [radius; 4]) {
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), mask);
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_radial_gradient_rect(
    pixmap: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    spec: &RadialGradientSpec,
    opacity: f32,
    mask: Option<&Mask>,
) {
    if w <= 0.0 || h <= 0.0 || spec.stops.is_empty() {
        return;
    }
    let cx = x + spec.center_x.resolve(w);
    let cy = y + spec.center_y.resolve(h);
    let dx = (cx - x).max(x + w - cx).max(1.0);
    let dy = (cy - y).max(y + h - cy).max(1.0);
    let end_r = (dx * dx + dy * dy).sqrt().max(1.0);
    let stops: Vec<SkiaGradientStop> = spec
        .stops
        .iter()
        .map(|(pos, col)| {
            let mut c = *col;
            c.a = ((c.a as f32) * opacity).round() as u8;
            SkiaGradientStop::new(*pos, to_skia_color(c))
        })
        .collect();
    let center = SkiaPoint::from_xy(cx, cy);
    let Some(shader) = RadialGradient::new(
        center,
        0.0,
        center,
        end_r,
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Default::default()
    };
    if let Some(path) = rounded_rect_path(x, y, w, h, [radius; 4]) {
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), mask);
    }
}

fn hash_str(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use borgor_dom::Document;
    use borgor_style::{StyleConfig, StyledDocument};

    #[test]
    fn rasterizes_svg_text_gradient_canvas_and_real_glyphs() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40" viewBox="0 0 120 40"><rect width="120" height="40" fill="rgb(220,40,60)"/><text x="12" y="26" font-size="18" fill="rgb(255,255,255)">SVG</text></svg>"#;
        let decoded = rasterize_svg_str(svg, Some(120), Some(40)).expect("svg decoded");
        assert_eq!(decoded.width, 120);
        assert_eq!(decoded.height, 40);
        assert_eq!(&decoded.rgba[0..4], &[220, 40, 60, 255]);
        let has_sys_fonts = std::fs::read_dir("/usr/share/fonts")
            .map(|mut d| d.next().is_some())
            .unwrap_or(false);
        if has_sys_fonts {
            assert!(
                decoded
                    .rgba
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|p| p[0] > 230 && p[1] > 230 && p[2] > 230),
                "SVG text glyphs should rasterize with white pixels via FontdbResolver"
            );
        }

        let html = r#"<!doctype html>
        <html>
          <body style="background-color: #112233;">
            <div style="width: 120px; height: 40px; background-image: linear-gradient(90deg, #ff0000, #0000ff); border-radius: 6px;">Hi</div>
            <button>ClickMe</button>
          </body>
        </html>"#;
        let doc = Document::parse_html(html, "https://example.com");
        let styled = StyledDocument::compute(&doc, &[], &StyleConfig::default());
        let layout = LayoutDocument::build(&doc, &styled, &HashMap::new(), 320.0, 200.0);
        let rgba = render_to_rgba(
            &layout,
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            0.0,
            0.0,
            320,
            200,
            &[],
            None,
            &[],
        );
        assert_eq!(rgba.len(), 320 * 200 * 4);
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[0] > 180 && p[2] < 40)
        );
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[2] > 180 && p[0] < 40)
        );
    }

    #[test]
    fn clips_child_image_to_rounded_parent_and_renders_radial_gradient() {
        let html = r#"<!doctype html>
        <html>
          <body style="margin: 0; background-color: #000000;">
            <div style="width: 100px; height: 100px; border-radius: 50px; overflow: hidden;">
              <img src="https://example.com/solid.png" style="width: 100px; height: 100px; object-fit: cover;">
            </div>
            <div style="width: 80px; height: 80px; background-image: radial-gradient(circle, #00ff00, #0000ff);"></div>
          </body>
        </html>"#;
        let doc = Document::parse_html(html, "https://example.com/");
        let styled = StyledDocument::compute(&doc, &[], &StyleConfig::default());
        let mut images = HashMap::new();
        images.insert(
            "https://example.com/solid.png".to_string(),
            DecodedImage {
                width: 4,
                height: 2,
                rgba: [255u8, 0, 0, 255].repeat(8),
            },
        );
        let mut sizes = HashMap::new();
        sizes.insert("https://example.com/solid.png".to_string(), (4.0, 2.0));
        let layout = LayoutDocument::build(&doc, &styled, &sizes, 200.0, 200.0);
        let rgba = render_to_rgba(
            &layout,
            &images,
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            0.0,
            0.0,
            200,
            200,
            &[],
            None,
            &[],
        );
        // Corner pixel (2, 2) must stay black because parent rounded clip (r=50) clips the red image!
        let corner = &rgba[(2 * 200 + 2) * 4..(2 * 200 + 2) * 4 + 4];
        assert!(corner[0] < 10, "corner pixel should be clipped by border-radius=50: {corner:?}");
        // Center pixel (50, 50) must be bright red from the child image!
        let center = &rgba[(50 * 200 + 50) * 4..(50 * 200 + 50) * 4 + 4];
        assert!(center[0] > 230, "center pixel should be red: {center:?}");
        // Radial gradient center pixel (40, 140) should be green!
        let rg_center = &rgba[(140 * 200 + 40) * 4..(140 * 200 + 40) * 4 + 4];
        assert!(rg_center[1] > 180, "radial gradient center should be green: {rg_center:?}");
    }

    #[test]
    fn background_cover_honors_position_bottom_with_default_repeat() {
        let html = r#"<!doctype html>
        <html>
          <body style="margin: 0; background-color: #000000;">
            <div style="width: 100px; height: 100px; background-image: url(https://example.com/sky.png); background-size: cover; background-position: center bottom;"></div>
          </body>
        </html>"#;
        let doc = Document::parse_html(html, "https://example.com/");
        let styled = StyledDocument::compute(&doc, &[], &StyleConfig::default());
        // 4x8 tall image: top half blue (0, 0, 255), bottom half white (255, 255, 255)
        let mut rgba_src = Vec::with_capacity(4 * 8 * 4);
        for y in 0..8 {
            for _ in 0..4 {
                if y < 4 {
                    rgba_src.extend_from_slice(&[0, 0, 255, 255]);
                } else {
                    rgba_src.extend_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        let mut images = HashMap::new();
        images.insert(
            "https://example.com/sky.png".to_string(),
            DecodedImage {
                width: 4,
                height: 8,
                rgba: rgba_src,
            },
        );
        let layout = LayoutDocument::build(&doc, &styled, &HashMap::new(), 120.0, 120.0);
        let rgba = render_to_rgba(
            &layout,
            &images,
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            0.0,
            0.0,
            120,
            120,
            &[],
            None,
            &[],
        );
        // With background-size: cover + background-position: center bottom, the 100x100 box shows the bottom half (white)!
        let center = &rgba[(50 * 120 + 50) * 4..(50 * 120 + 50) * 4 + 4];
        assert!(
            center[0] > 230 && center[1] > 230 && center[2] > 230,
            "background-position: center bottom must display bottom white clouds, got {center:?}"
        );
    }

    #[test]
    fn cpu_clips_css_sprite_background_to_element_box() {
        let html = r#"<html><head><style>
            body { margin: 0; background: #ffffff; }
            #icon {
                position: absolute;
                left: 40px;
                top: 40px;
                width: 20px;
                height: 20px;
                background-image: url("https://example.com/sprite.png");
                background-position: -30px -30px;
                background-repeat: no-repeat;
            }
        </style></head><body><div id="icon"></div></body></html>"#;
        let doc = Document::parse_html(html, "https://example.com");
        let (css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());
        // 80x80 solid red sprite sheet
        let mut sprite = Vec::with_capacity(80 * 80 * 4);
        for _ in 0..(80 * 80) {
            sprite.extend_from_slice(&[220, 20, 20, 255]);
        }
        let mut images = HashMap::new();
        images.insert(
            "https://example.com/sprite.png".to_string(),
            DecodedImage {
                width: 80,
                height: 80,
                rgba: sprite,
            },
        );
        let layout = LayoutDocument::build(&doc, &styled, &HashMap::new(), 120.0, 120.0);
        let rgba = render_to_rgba(
            &layout,
            &images,
            &HashMap::new(),
            &HashMap::new(),
            &HashMap::new(),
            0.0,
            0.0,
            120,
            120,
            &[],
            None,
            &[],
        );
        // Inside the 20x20 icon at (50, 50): should be red
        let inside = &rgba[(50 * 120 + 50) * 4..(50 * 120 + 50) * 4 + 4];
        assert!(inside[0] > 200 && inside[1] < 40, "inside icon must be sprite red, got {inside:?}");
        // Outside to the top-left (20, 20) where negative background-position (-30, -30) places the sprite origin: MUST remain white!
        let outside_tl = &rgba[(20 * 120 + 20) * 4..(20 * 120 + 20) * 4 + 4];
        assert!(
            outside_tl[0] > 240 && outside_tl[1] > 240 && outside_tl[2] > 240,
            "sprite must not bleed top-left outside element box, got {outside_tl:?}"
        );
        // Outside to the bottom-right (75, 75): MUST remain white!
        let outside_br = &rgba[(75 * 120 + 75) * 4..(75 * 120 + 75) * 4 + 4];
        assert!(
            outside_br[0] > 240 && outside_br[1] > 240 && outside_br[2] > 240,
            "sprite must not bleed bottom-right outside element box, got {outside_br:?}"
        );
    }
}
