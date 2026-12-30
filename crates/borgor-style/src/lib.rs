use std::cell::Cell;
use std::fmt;
use std::hash::{Hash, Hasher};

use app_units::Au;
use borgor_dom::{Document, ElementData as DomElementData, NodeId, NodeKind};
use euclid::{Scale, Size2D};
use selectors::attr::{AttrSelectorOperation, CaseSensitivity, NamespaceConstraint};
use selectors::bloom::BloomFilter;
use selectors::context::MatchingContext;
use selectors::matching::ElementSelectorFlags;
use selectors::sink::Push;
use selectors::{Element as _, OpaqueElement};
use servo_arc::Arc;
use style::animation::DocumentAnimationSet;
use style::applicable_declarations::ApplicableDeclarationBlock;
use style::context::{
    QuirksMode, RegisteredSpeculativePainter, RegisteredSpeculativePainters, SharedStyleContext,
    StyleContext, StyleSystemOptions, ThreadLocalStyleContext,
};
use style::data::{ElementDataMut, ElementDataRef, ElementDataWrapper};
use style::device::Device;
use style::device::servo::{FontMetricsProvider, MediaData};
use style::dom::{LayoutIterator, NodeInfo, OpaqueNode, TDocument, TElement, TNode, TShadowRoot};
use style::font_metrics::FontMetrics;
use style::media_queries::{MediaList, MediaType};
use style::properties::declaration_block::parse_style_attribute;
use style::properties::longhands::display::computed_value::T as Display;
use style::properties::longhands::overflow_x::computed_value::T as Overflow;
use style::properties::longhands::text_align::computed_value::T as TextAlign;
use style::properties::longhands::visibility::computed_value::T as Visibility;
use style::properties::longhands::white_space_collapse::computed_value::T as WhiteSpaceCollapse;
use style::properties::style_structs::Font;
use style::properties::{ComputedValues, PropertyDeclarationBlock};
use style::queries::values::{
    PrefersColorScheme, PrefersContrast, PrefersReducedMotion, PrefersReducedTransparency,
};
use style::selector_parser::{PseudoElement, SelectorImpl, SnapshotMap};
use style::servo::media_features::PointerCapabilities;
use style::servo::selector_parser::NonTSPseudoClass;
use style::shared_lock::{Locked, SharedRwLock, StylesheetGuards};
use style::style_resolver::{PseudoElementResolution, StyleResolverForElement};
use style::stylesheets::{AllowImportRules, CssRuleType, Origin, Stylesheet, UrlExtraData};
use style::stylist::{RuleInclusion, Stylist};
use style::thread_state::{self, ThreadState};
use style::traversal_flags::TraversalFlags;
use style::values::computed::font::GenericFontFamily;
use style::values::computed::{CSSPixelLength, Length};
use style::values::specified::TextDecorationLine;
use style::values::specified::box_::{DisplayInside, DisplayOutside};
use style::values::specified::font::{
    FONT_MEDIUM_CAP_PX, FONT_MEDIUM_CH_PX, FONT_MEDIUM_EX_PX, FONT_MEDIUM_IC_PX, FONT_MEDIUM_PX,
    QueryFontMetricsFlags,
};
use style::values::{AtomIdent, GenericAtomIdent};
use style::Atom;
use style_traits::ToCss as _;
use stylo_atoms::Atom as StyloAtom;
use stylo_dom::ElementState;
use stylo_taffy::CopyStyleGetters as _;
use url::Url;

const HTML_NS: &str = "http://www.w3.org/1999/xhtml";

const USER_AGENT_CSS: &str = r#"
html, body, div, section, article, main, header, footer, nav, aside,
address, blockquote, dd, details, dialog, dl, dt, fieldset, figcaption,
figure, form, h1, h2, h3, h4, h5, h6, hgroup, hr, legend, menu, ol, p,
pre, search, summary, ul {
    display: block;
}
head, meta, link, title, style, script, noscript, source, track, param {
    display: none;
}
template, [hidden], dialog:not([open]) {
    display: none !important;
}
[popover] {
    display: none;
}
details:not([open]) > :not(summary) {
    display: none;
}
html {
    font-size: 16px;
    line-height: 1.45;
}
body {
    margin: 8px;
}
h1 { font-size: 2em; font-weight: 700; margin-top: 0.67em; margin-bottom: 0.67em; }
h2 { font-size: 1.5em; font-weight: 700; margin-top: 0.83em; margin-bottom: 0.83em; }
h3 { font-size: 1.17em; font-weight: 700; margin-top: 1em; margin-bottom: 1em; }
h4 { font-size: 1em; font-weight: 700; margin-top: 1.33em; margin-bottom: 1.33em; }
h5 { font-size: 0.83em; font-weight: 700; margin-top: 1.67em; margin-bottom: 1.67em; }
h6 { font-size: 0.67em; font-weight: 700; margin-top: 2.33em; margin-bottom: 2.33em; }
p, blockquote, ul, ol, dl, pre {
    margin-top: 1em;
    margin-bottom: 1em;
}
ul, ol {
    padding-left: 32px;
}
li {
    display: list-item;
}
blockquote {
    margin-left: 24px;
    margin-right: 24px;
}
pre, code, kbd, samp, tt {
    font-family: monospace;
}
pre {
    white-space: pre;
    overflow-x: auto;
}
strong, b { font-weight: 700; }
em, i, cite, var, dfn { font-style: italic; }
u, ins { text-decoration: underline; }
s, strike, del { text-decoration: line-through; }
small { font-size: 0.833em; }
sub, sup { font-size: 0.75em; }
a:any-link {
    text-decoration: underline;
    cursor: pointer;
}
hr {
    border-top-width: 1px;
    border-top-style: solid;
    margin-top: 0.5em;
    margin-bottom: 0.5em;
}
table { display: table; border-collapse: collapse; text-align: start; }
thead { display: table-header-group; }
tbody { display: table-row-group; }
tfoot { display: table-footer-group; }
tr { display: table-row; }
td, th { display: table-cell; padding: 2px 4px; vertical-align: middle; }
th { font-weight: 700; text-align: center; }
img, svg, video, canvas, iframe {
    display: inline-block;
}
button, input, select, textarea {
    display: inline-block;
    font-family: inherit;
    font-size: 14px;
    padding: 4px 8px;
    border-width: 1px;
    border-style: solid;
    border-radius: 4px;
}
button, input[type="submit"], input[type="button"], input[type="reset"] {
    cursor: pointer;
}
center {
    display: block;
    text-align: center;
}
"#;

const USER_AGENT_LIGHT_THEME_CSS: &str = r#"
html {
    background-color: #ffffff;
    color: #1a1c22;
}
body {
    color: #1a1c22;
}
a:any-link { color: #0969da; }
a:visited { color: #6e40c9; }
hr { border-color: #d0d7de; }
button, input, select, textarea {
    background-color: #f6f8fa;
    color: #1a1c22;
    border-color: #c8cfd8;
}
pre, code {
    background-color: #f1f3f6;
}
"#;

const USER_AGENT_DARK_THEME_CSS: &str = r#"
html {
    background-color: #14171f;
    color: #e8ecf4;
}
body {
    color: #e8ecf4;
}
a:any-link { color: #6cb6ff; }
a:visited { color: #b88cff; }
hr { border-color: #343b4a; }
button, input, select, textarea {
    background-color: #212633;
    color: #e8ecf4;
    border-color: #3c4456;
}
pre, code {
    background-color: #1b202b;
}
"#;

#[derive(Debug, Clone)]
pub struct StyleConfig {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub device_pixel_ratio: f32,
    pub dark_mode: bool,
    pub active_node: Option<NodeId>,
    pub hover_node: Option<NodeId>,
    pub focus_node: Option<NodeId>,
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            viewport_width: 1280.0,
            viewport_height: 800.0,
            device_pixel_ratio: 1.0,
            dark_mode: true,
            active_node: None,
            hover_node: None,
            focus_node: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub const TRANSPARENT: Self = Self { r: 0, g: 0, b: 0, a: 0 };
    pub const BLACK: Self = Self { r: 0, g: 0, b: 0, a: 255 };
    pub const WHITE: Self = Self { r: 255, g: 255, b: 255, a: 255 };

    pub fn from_rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn is_transparent(&self) -> bool {
        self.a == 0
    }

    pub fn to_f32_array(&self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    fn from_stylo_srgb(c: &style::color::AbsoluteColor) -> Self {
        let srgb = c.to_color_space(style::color::ColorSpace::Srgb);
        let comp = srgb.raw_components();
        let clamp_u8 = |v: f32| -> u8 {
            if v.is_nan() {
                0
            } else {
                (v.clamp(0.0, 1.0) * 255.0).round() as u8
            }
        };
        Self {
            r: clamp_u8(comp[0]),
            g: clamp_u8(comp[1]),
            b: clamp_u8(comp[2]),
            a: clamp_u8(comp[3]),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlignMode {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextTransformMode {
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ObjectFitMode {
    #[default]
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PositionOffset {
    pub frac: f32,
    pub px: f32,
}

impl PositionOffset {
    pub const ZERO: Self = Self { frac: 0.0, px: 0.0 };
    pub const CENTER: Self = Self { frac: 0.5, px: 0.0 };

    #[inline]
    pub fn resolve(self, basis: f32) -> f32 {
        basis * self.frac + self.px
    }
}

impl Default for PositionOffset {
    fn default() -> Self {
        Self::CENTER
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum BackgroundSizeMode {
    #[default]
    Auto,
    Cover,
    Contain,
    Explicit {
        width: Option<PositionOffset>,
        height: Option<PositionOffset>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BackgroundRepeatMode {
    pub repeat_x: bool,
    pub repeat_y: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BorderStyleKind {
    #[default]
    None,
    Solid,
    Dashed,
    Dotted,
    Double,
    Groove,
    Ridge,
    Inset,
    Outset,
}

#[derive(Debug, Clone)]
pub struct ResolvedShadow {
    pub offset_x: f32,
    pub offset_y: f32,
    pub blur_radius: f32,
    pub spread_radius: f32,
    pub color: RgbaColor,
    pub inset: bool,
}

#[derive(Debug, Clone)]
pub struct LinearGradientSpec {
    pub angle_deg: f32,
    pub stops: Vec<(f32, RgbaColor)>,
}

#[derive(Debug, Clone)]
pub struct RadialGradientSpec {
    pub center_x: PositionOffset,
    pub center_y: PositionOffset,
    pub is_circle: bool,
    pub stops: Vec<(f32, RgbaColor)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FontFaceSpec {
    pub family: String,
    pub url: String,
    pub weight: Option<f32>,
    pub italic: Option<bool>,
    pub is_latin_preferred: bool,
}

#[derive(Debug, Clone)]
pub struct ResolvedPseudoStyle {
    pub style: ResolvedNodeStyle,
    pub content_text: String,
}

#[derive(Debug, Clone)]
pub struct ResolvedNodeStyle {
    pub node_id: NodeId,
    pub computed: Arc<ComputedValues>,
    pub taffy: taffy::Style<StyloAtom>,
    pub before: Option<Box<ResolvedPseudoStyle>>,
    pub after: Option<Box<ResolvedPseudoStyle>>,
}

impl ResolvedNodeStyle {
    pub fn is_display_none(&self) -> bool {
        self.computed.clone_display() == Display::None
    }

    pub fn is_display_contents(&self) -> bool {
        self.computed.is_display_contents()
    }

    pub fn is_inline(&self) -> bool {
        let d = self.computed.clone_display();
        d.outside() == DisplayOutside::Inline && !d.is_list_item()
    }

    pub fn is_inline_block(&self) -> bool {
        let d = self.computed.clone_display();
        d == Display::InlineBlock
            || (d.outside() == DisplayOutside::Inline
                && matches!(
                    d.inside(),
                    DisplayInside::FlowRoot
                        | DisplayInside::Flex
                        | DisplayInside::Grid
                        | DisplayInside::GridLanes
                        | DisplayInside::Table
                ))
    }

    pub fn is_table(&self) -> bool {
        self.computed.clone_display().inside() == DisplayInside::Table
    }

    pub fn is_table_row_group(&self) -> bool {
        matches!(
            self.computed.clone_display().inside(),
            DisplayInside::TableRowGroup
                | DisplayInside::TableHeaderGroup
                | DisplayInside::TableFooterGroup
        )
    }

    pub fn is_table_row(&self) -> bool {
        self.computed.clone_display().inside() == DisplayInside::TableRow
    }

    pub fn is_table_cell(&self) -> bool {
        self.computed.clone_display().inside() == DisplayInside::TableCell
    }

    pub fn float_side(&self) -> taffy::Float {
        self.taffy.float
    }

    pub fn clear_side(&self) -> taffy::Clear {
        self.taffy.clear
    }

    pub fn is_list_item(&self) -> bool {
        self.computed.clone_display().is_list_item()
    }

    pub fn visibility_hidden(&self) -> bool {
        self.computed.clone_visibility() != Visibility::Visible
    }

    fn raw_color(&self) -> RgbaColor {
        let abs = self.computed.clone_color();
        RgbaColor::from_stylo_srgb(&abs)
    }

    /// `color: transparent` over a gradient background is the classic
    /// `background-clip: text` idiom (stylo's servo build drops the `text`
    /// keyword), so the gradient is meant to show through the glyphs only.
    pub fn is_gradient_text(&self) -> bool {
        self.raw_color().a == 0 && self.background_linear_gradient().is_some()
    }

    pub fn color(&self) -> RgbaColor {
        let c = self.raw_color();
        if c.a == 0
            && let Some(g) = self.background_linear_gradient()
            && let Some((_, stop)) = g.stops.get(g.stops.len() / 2)
        {
            return RgbaColor::from_rgba(stop.r, stop.g, stop.b, 255);
        }
        c
    }

    pub fn background_color(&self) -> RgbaColor {
        let current = self.computed.clone_color();
        let bg = &self.computed.get_background().background_color;
        let abs = bg.resolve_to_absolute(&current);
        RgbaColor::from_stylo_srgb(&abs)
    }

    pub fn font_size_raw_px(&self) -> f32 {
        self.computed.get_font().font_size.computed_size().px()
    }

    pub fn font_size_px(&self) -> f32 {
        self.font_size_raw_px().max(1.0)
    }

    pub fn font_weight(&self) -> f32 {
        self.computed.get_font().font_weight.value()
    }

    pub fn font_italic(&self) -> bool {
        self.computed.get_font().font_style != style::values::computed::FontStyle::NORMAL
    }

    pub fn font_families(&self) -> Vec<String> {
        self.computed
            .get_font()
            .font_family
            .families
            .iter()
            .map(|f| f.to_css_string())
            .collect()
    }

    pub fn line_height_px(&self) -> Option<f32> {
        use style::values::computed::LineHeight;
        match self.computed.get_font().line_height {
            LineHeight::Normal => None,
            LineHeight::Number(n) => Some(self.font_size_px() * n.0),
            LineHeight::Length(len) => Some(len.0.px()),
        }
    }

    pub fn text_align_mode(&self) -> TextAlignMode {
        match self.computed.clone_text_align() {
            TextAlign::Center | TextAlign::MozCenter => TextAlignMode::Center,
            TextAlign::Right | TextAlign::MozRight | TextAlign::End => TextAlignMode::Right,
            TextAlign::Justify => TextAlignMode::Justify,
            _ => TextAlignMode::Left,
        }
    }

    pub fn text_underline(&self) -> bool {
        self.computed
            .get_text()
            .text_decoration_line
            .contains(TextDecorationLine::UNDERLINE)
    }

    pub fn text_line_through(&self) -> bool {
        self.computed
            .get_text()
            .text_decoration_line
            .contains(TextDecorationLine::LINE_THROUGH)
    }

    pub fn white_space_pre(&self) -> bool {
        matches!(
            self.computed.clone_white_space_collapse(),
            WhiteSpaceCollapse::Preserve | WhiteSpaceCollapse::PreserveBreaks
        )
    }

    pub fn white_space_nowrap(&self) -> bool {
        use style::properties::longhands::text_wrap_mode::computed_value::T as TextWrapMode;
        self.computed.clone_text_wrap_mode() == TextWrapMode::Nowrap
    }

    pub fn text_transform_mode(&self) -> TextTransformMode {
        let tt = self.computed.clone_text_transform();
        if tt.case() == style::values::specified::text::TextTransformCase::Uppercase {
            TextTransformMode::Uppercase
        } else if tt.case() == style::values::specified::text::TextTransformCase::Lowercase {
            TextTransformMode::Lowercase
        } else if tt.case() == style::values::specified::text::TextTransformCase::Capitalize {
            TextTransformMode::Capitalize
        } else {
            TextTransformMode::None
        }
    }

    pub fn border_widths(&self) -> [f32; 4] {
        let b = self.computed.get_border();
        let top = if b.border_top_style.none_or_hidden() {
            0.0
        } else {
            b.border_top_width.0.to_f32_px()
        };
        let right = if b.border_right_style.none_or_hidden() {
            0.0
        } else {
            b.border_right_width.0.to_f32_px()
        };
        let bottom = if b.border_bottom_style.none_or_hidden() {
            0.0
        } else {
            b.border_bottom_width.0.to_f32_px()
        };
        let left = if b.border_left_style.none_or_hidden() {
            0.0
        } else {
            b.border_left_width.0.to_f32_px()
        };
        [top, right, bottom, left]
    }

    pub fn border_colors(&self) -> [RgbaColor; 4] {
        let current = self.computed.clone_color();
        let b = self.computed.get_border();
        [
            RgbaColor::from_stylo_srgb(&b.border_top_color.resolve_to_absolute(&current)),
            RgbaColor::from_stylo_srgb(&b.border_right_color.resolve_to_absolute(&current)),
            RgbaColor::from_stylo_srgb(&b.border_bottom_color.resolve_to_absolute(&current)),
            RgbaColor::from_stylo_srgb(&b.border_left_color.resolve_to_absolute(&current)),
        ]
    }

    pub fn border_radii(&self, box_w: f32, box_h: f32) -> [f32; 4] {
        let b = self.computed.get_border();
        let resolve = |r: &style::values::computed::BorderCornerRadius| -> f32 {
            let w = r.0.width().0.to_pixel_length(Au::from_f32_px(box_w.max(0.0))).px();
            let h = r.0.height().0.to_pixel_length(Au::from_f32_px(box_h.max(0.0))).px();
            w.min(h).max(0.0)
        };
        [
            resolve(&b.border_top_left_radius),
            resolve(&b.border_top_right_radius),
            resolve(&b.border_bottom_right_radius),
            resolve(&b.border_bottom_left_radius),
        ]
    }

    pub fn opacity(&self) -> f32 {
        self.computed.get_effects().opacity.clamp(0.0, 1.0)
    }

    pub fn overflow_hidden(&self) -> bool {
        matches!(
            self.computed.clone_overflow_x(),
            Overflow::Hidden | Overflow::Clip
        ) || matches!(
            self.computed.clone_overflow_y(),
            Overflow::Hidden | Overflow::Clip
        )
    }

    pub fn is_visually_clipped(&self) -> bool {
        let clip_css = self.computed.get_effects().clip.to_css_string();
        if clip_css.starts_with("rect(") {
            let nums: Vec<f32> = clip_css
                .trim_start_matches("rect(")
                .trim_end_matches(')')
                .split(|c: char| c == ',' || c.is_ascii_whitespace())
                .filter_map(|t| t.trim().trim_end_matches("px").parse::<f32>().ok())
                .collect();
            if nums.len() == 4
                && ((nums[1] - nums[3]).abs() <= 1.5 || (nums[2] - nums[0]).abs() <= 1.5)
            {
                return true;
            }
        }
        let cp_css = self.computed.get_svg().clip_path.to_css_string();
        if cp_css.contains("inset(50%") || cp_css.contains("rect(0") {
            return true;
        }
        let ti = self
            .computed
            .get_inherited_text()
            .text_indent
            .length
            .to_pixel_length(Au::from_f32_px(0.0))
            .px();
        if ti <= -500.0 {
            return true;
        }
        if self.overflow_hidden() {
            let pos = self.computed.get_position();
            let w_s = pos.width.to_css_string();
            let h_s = pos.height.to_css_string();
            if matches!(w_s.as_str(), "0px" | "1px") && matches!(h_s.as_str(), "0px" | "1px") {
                return true;
            }
        }
        false
    }

    pub fn is_background_clip_text(&self) -> bool {
        self.is_gradient_text()
            || self
                .computed
                .get_background()
                .background_clip
                .0
                .iter()
                .any(|c| c.to_css_string().eq_ignore_ascii_case("text"))
    }

    pub fn mask_image_url(&self) -> Option<String> {
        use style::values::generics::image::GenericImage;
        for img in &self.computed.get_svg().mask_image.0 {
            if let GenericImage::Url(u) = img {
                let raw = u.to_css_string();
                let inner = raw
                    .trim()
                    .strip_prefix("url(")
                    .and_then(|s| s.strip_suffix(')'))
                    .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
                    .filter(|s| !s.is_empty());
                if inner.is_some() {
                    return inner;
                }
            }
        }
        None
    }

    pub fn z_index(&self) -> i32 {
        match self.computed.get_position().z_index {
            style::values::computed::ZIndex::Integer(i) => i,
            style::values::computed::ZIndex::Auto => 0,
        }
    }

    pub fn box_shadows(&self) -> Vec<ResolvedShadow> {
        let current = self.computed.clone_color();
        self.computed
            .get_effects()
            .box_shadow
            .0
            .iter()
            .map(|s| ResolvedShadow {
                offset_x: s.base.horizontal.px(),
                offset_y: s.base.vertical.px(),
                blur_radius: s.base.blur.px(),
                spread_radius: s.spread.px(),
                color: RgbaColor::from_stylo_srgb(&s.base.color.resolve_to_absolute(&current)),
                inset: s.inset,
            })
            .collect()
    }

    pub fn is_fixed(&self) -> bool {
        use style::values::generics::box_::PositionProperty;
        self.computed.clone_position() == PositionProperty::Fixed
    }

    pub fn is_sticky(&self) -> bool {
        use style::values::generics::box_::PositionProperty;
        self.computed.clone_position() == PositionProperty::Sticky
    }

    pub fn transform_translate(&self, ref_w: f32, ref_h: f32) -> (f32, f32) {
        use style::values::generics::transform::GenericTransformOperation;
        let mut tx = 0.0f32;
        let mut ty = 0.0f32;
        let basis_w = Length::new(ref_w.max(0.0));
        let basis_h = Length::new(ref_h.max(0.0));
        for op in self.computed.get_box().transform.0.iter() {
            match op {
                GenericTransformOperation::Translate(x, y) => {
                    tx += x.percentage_relative_to(basis_w).px();
                    ty += y.percentage_relative_to(basis_h).px();
                }
                GenericTransformOperation::TranslateX(x) => {
                    tx += x.percentage_relative_to(basis_w).px();
                }
                GenericTransformOperation::TranslateY(y) => {
                    ty += y.percentage_relative_to(basis_h).px();
                }
                GenericTransformOperation::Translate3D(x, y, _) => {
                    tx += x.percentage_relative_to(basis_w).px();
                    ty += y.percentage_relative_to(basis_h).px();
                }
                GenericTransformOperation::Matrix(m) => {
                    tx += m.e;
                    ty += m.f;
                }
                _ => {}
            }
        }
        (tx, ty)
    }

    pub fn background_image_url(&self) -> Option<String> {
        use style::values::generics::image::GenericImage;
        for img in &self.computed.get_background().background_image.0 {
            if let GenericImage::Url(u) = img {
                let raw = u.to_css_string();
                let inner = raw
                    .trim()
                    .strip_prefix("url(")
                    .and_then(|s| s.strip_suffix(')'))
                    .map(|s| s.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
                    .filter(|s| !s.is_empty());
                if inner.is_some() {
                    return inner;
                }
            }
        }
        None
    }

    pub fn background_linear_gradient(&self) -> Option<LinearGradientSpec> {
        use style::values::computed::image::LineDirection;
        use style::values::generics::image::{GenericGradient, GenericImage};
        use style::values::specified::position::{
            HorizontalPositionKeyword, VerticalPositionKeyword,
        };
        let current = self.computed.clone_color();
        for img in &self.computed.get_background().background_image.0 {
            if let GenericImage::Gradient(grad) = img
                && let GenericGradient::Linear {
                    direction, items, ..
                } = &**grad
            {
                let angle_deg = match direction {
                    LineDirection::Angle(a) => a.degrees(),
                    LineDirection::Horizontal(HorizontalPositionKeyword::Right) => 90.0,
                    LineDirection::Horizontal(HorizontalPositionKeyword::Left) => 270.0,
                    LineDirection::Vertical(VerticalPositionKeyword::Top) => 0.0,
                    LineDirection::Vertical(VerticalPositionKeyword::Bottom) => 180.0,
                    LineDirection::Corner(h, v) => match (h, v) {
                        (HorizontalPositionKeyword::Right, VerticalPositionKeyword::Top) => 45.0,
                        (HorizontalPositionKeyword::Right, VerticalPositionKeyword::Bottom) => 135.0,
                        (HorizontalPositionKeyword::Left, VerticalPositionKeyword::Bottom) => 225.0,
                        (HorizontalPositionKeyword::Left, VerticalPositionKeyword::Top) => 315.0,
                    },
                };
                if let Some(stops) = extract_gradient_stops(items, &current) {
                    return Some(LinearGradientSpec { angle_deg, stops });
                }
            }
        }
        None
    }

    pub fn background_radial_gradient(&self) -> Option<RadialGradientSpec> {
        use style::values::generics::image::{GenericEndingShape, GenericGradient, GenericImage};
        let current = self.computed.clone_color();
        for img in &self.computed.get_background().background_image.0 {
            if let GenericImage::Gradient(grad) = img
                && let GenericGradient::Radial {
                    shape,
                    position,
                    items,
                    ..
                } = &**grad
                && let Some(stops) = extract_gradient_stops(items, &current)
            {
                let is_circle = matches!(shape, GenericEndingShape::Circle(_));
                return Some(RadialGradientSpec {
                    center_x: lp_to_position_offset(&position.horizontal),
                    center_y: lp_to_position_offset(&position.vertical),
                    is_circle,
                    stops,
                });
            }
        }
        None
    }

    pub fn object_fit(&self) -> ObjectFitMode {
        use style::values::specified::position::ObjectFit;
        match self.computed.get_position().object_fit {
            ObjectFit::Fill => ObjectFitMode::Fill,
            ObjectFit::Contain => ObjectFitMode::Contain,
            ObjectFit::Cover => ObjectFitMode::Cover,
            ObjectFit::None => ObjectFitMode::None,
            ObjectFit::ScaleDown => ObjectFitMode::ScaleDown,
        }
    }

    pub fn object_position(&self) -> (PositionOffset, PositionOffset) {
        let pos = &self.computed.get_position().object_position;
        (
            lp_to_position_offset(&pos.horizontal),
            lp_to_position_offset(&pos.vertical),
        )
    }

    pub fn background_size(&self) -> BackgroundSizeMode {
        use style::values::generics::background::GenericBackgroundSize;
        use style::values::generics::length::GenericLengthPercentageOrAuto;
        let Some(first) = self.computed.get_background().background_size.0.first() else {
            return BackgroundSizeMode::Auto;
        };
        match first {
            GenericBackgroundSize::Cover => BackgroundSizeMode::Cover,
            GenericBackgroundSize::Contain => BackgroundSizeMode::Contain,
            GenericBackgroundSize::ExplicitSize { width, height } => {
                let w = match width {
                    GenericLengthPercentageOrAuto::Auto => None,
                    GenericLengthPercentageOrAuto::LengthPercentage(lp) => {
                        Some(lp_to_position_offset(&lp.0))
                    }
                };
                let h = match height {
                    GenericLengthPercentageOrAuto::Auto => None,
                    GenericLengthPercentageOrAuto::LengthPercentage(lp) => {
                        Some(lp_to_position_offset(&lp.0))
                    }
                };
                if w.is_none() && h.is_none() {
                    BackgroundSizeMode::Auto
                } else {
                    BackgroundSizeMode::Explicit {
                        width: w,
                        height: h,
                    }
                }
            }
        }
    }

    pub fn background_position(&self) -> (PositionOffset, PositionOffset) {
        let bg = self.computed.get_background();
        let x = bg
            .background_position_x
            .0
            .first()
            .map(lp_to_position_offset)
            .unwrap_or(PositionOffset::ZERO);
        let y = bg
            .background_position_y
            .0
            .first()
            .map(lp_to_position_offset)
            .unwrap_or(PositionOffset::ZERO);
        (x, y)
    }

    pub fn background_repeat(&self) -> BackgroundRepeatMode {
        use style::values::specified::background::BackgroundRepeatKeyword;
        let Some(first) = self.computed.get_background().background_repeat.0.first() else {
            return BackgroundRepeatMode {
                repeat_x: true,
                repeat_y: true,
            };
        };
        BackgroundRepeatMode {
            repeat_x: first.0 != BackgroundRepeatKeyword::NoRepeat,
            repeat_y: first.1 != BackgroundRepeatKeyword::NoRepeat,
        }
    }

    pub fn border_styles(&self) -> [BorderStyleKind; 4] {
        use style::values::specified::border::BorderStyle;
        let map = |bs: BorderStyle| match bs {
            BorderStyle::None | BorderStyle::Hidden => BorderStyleKind::None,
            BorderStyle::Solid => BorderStyleKind::Solid,
            BorderStyle::Dashed => BorderStyleKind::Dashed,
            BorderStyle::Dotted => BorderStyleKind::Dotted,
            BorderStyle::Double => BorderStyleKind::Double,
            BorderStyle::Groove => BorderStyleKind::Groove,
            BorderStyle::Ridge => BorderStyleKind::Ridge,
            BorderStyle::Inset => BorderStyleKind::Inset,
            BorderStyle::Outset => BorderStyleKind::Outset,
        };
        let b = self.computed.get_border();
        [
            map(b.border_top_style),
            map(b.border_right_style),
            map(b.border_bottom_style),
            map(b.border_left_style),
        ]
    }

    pub fn appearance_none(&self) -> bool {
        use style::values::specified::box_::Appearance;
        self.computed.get_box().appearance == Appearance::None
    }

    pub fn letter_spacing_px(&self) -> f32 {
        let ls = &self.computed.get_inherited_text().letter_spacing.0;
        let v = ls.percentage_relative_to(Length::new(self.font_size_px())).px();
        if v.is_finite() { v } else { 0.0 }
    }

    pub fn word_spacing_px(&self) -> f32 {
        let ws = &self.computed.get_inherited_text().word_spacing;
        let v = ws.percentage_relative_to(Length::new(self.font_size_px())).px();
        if v.is_finite() { v } else { 0.0 }
    }
}

fn lp_to_position_offset(lp: &style::values::computed::LengthPercentage) -> PositionOffset {
    let at_0 = lp.percentage_relative_to(Length::new(0.0)).px();
    let at_100 = lp.percentage_relative_to(Length::new(100.0)).px();
    let px = if at_0.is_finite() { at_0 } else { 0.0 };
    let frac = if at_100.is_finite() && at_0.is_finite() {
        (at_100 - at_0) / 100.0
    } else {
        0.0
    };
    PositionOffset { frac, px }
}

fn extract_gradient_stops(
    items: &[style::values::generics::image::GenericGradientItem<
        style::values::computed::Color,
        style::values::computed::LengthPercentage,
    >],
    current: &style::color::AbsoluteColor,
) -> Option<Vec<(f32, RgbaColor)>> {
    use style::values::generics::image::GenericGradientItem;
    let mut raw_stops: Vec<(Option<f32>, RgbaColor)> = Vec::new();
    for item in items.iter() {
        match item {
            GenericGradientItem::SimpleColorStop(c) => {
                raw_stops.push((
                    None,
                    RgbaColor::from_stylo_srgb(&c.resolve_to_absolute(current)),
                ));
            }
            GenericGradientItem::ComplexColorStop { color, position } => {
                let pos = position.percentage_relative_to(Length::new(1.0)).px();
                raw_stops.push((
                    Some(pos.clamp(0.0, 1.0)),
                    RgbaColor::from_stylo_srgb(&color.resolve_to_absolute(current)),
                ));
            }
            GenericGradientItem::InterpolationHint(_) => {}
        }
    }
    if raw_stops.len() < 2 {
        return None;
    }
    let last = raw_stops.len() - 1;
    if raw_stops[0].0.is_none() {
        raw_stops[0].0 = Some(0.0);
    }
    if raw_stops[last].0.is_none() {
        raw_stops[last].0 = Some(1.0);
    }
    let mut i = 0;
    while i < raw_stops.len() {
        if raw_stops[i].0.is_none() {
            let start_idx = i - 1;
            let mut end_idx = i + 1;
            while end_idx < raw_stops.len() && raw_stops[end_idx].0.is_none() {
                end_idx += 1;
            }
            let p0 = raw_stops[start_idx].0.unwrap_or(0.0);
            let p1 = raw_stops[end_idx].0.unwrap_or(1.0);
            let span = (end_idx - start_idx) as f32;
            for (offset, stop) in raw_stops[start_idx + 1..end_idx].iter_mut().enumerate() {
                let k = start_idx + 1 + offset;
                let t = (k - start_idx) as f32 / span;
                stop.0 = Some(p0 + (p1 - p0) * t);
            }
            i = end_idx;
        } else {
            i += 1;
        }
    }
    Some(
        raw_stops
            .into_iter()
            .map(|(p, c)| (p.unwrap_or(0.0).clamp(0.0, 1.0), c))
            .collect(),
    )
}

#[derive(Debug, Clone)]
pub struct StyledDocument {
    pub styles: Vec<Option<ResolvedNodeStyle>>,
    pub root_bg: RgbaColor,
    pub root_fg: RgbaColor,
    pub font_faces: Vec<FontFaceSpec>,
}

fn score_font_source(
    url: &str,
    format_hint: Option<&style::font_face::FontFaceSourceFormat>,
) -> u8 {
    use style::font_face::{FontFaceSourceFormat, FontFaceSourceFormatKeyword};
    if let Some(hint) = format_hint {
        match hint {
            FontFaceSourceFormat::Keyword(FontFaceSourceFormatKeyword::Woff2) => return 4,
            FontFaceSourceFormat::Keyword(
                FontFaceSourceFormatKeyword::Truetype
                | FontFaceSourceFormatKeyword::Opentype
                | FontFaceSourceFormatKeyword::Collection,
            ) => return 3,
            FontFaceSourceFormat::Keyword(FontFaceSourceFormatKeyword::Woff) => return 2,
            FontFaceSourceFormat::Keyword(
                FontFaceSourceFormatKeyword::EmbeddedOpentype | FontFaceSourceFormatKeyword::Svg,
            ) => return 0,
            FontFaceSourceFormat::String(s) => {
                let lower = s.to_ascii_lowercase();
                if lower.contains("woff2") {
                    return 4;
                }
                if lower.contains("truetype") || lower.contains("opentype") {
                    return 3;
                }
                if lower.contains("woff") {
                    return 2;
                }
                if lower.contains("embedded-opentype") || lower.contains("svg") {
                    return 0;
                }
            }
            _ => {}
        }
    }
    let path = url.split(['?', '#']).next().unwrap_or(url).to_ascii_lowercase();
    if path.ends_with(".woff2") {
        4
    } else if path.ends_with(".ttf") || path.ends_with(".otf") || path.ends_with(".ttc") {
        3
    } else if path.ends_with(".woff") {
        2
    } else if path.ends_with(".eot") || path.ends_with(".svg") {
        0
    } else {
        1
    }
}

fn collect_font_faces_from_rules(
    rules: &[style::stylesheets::CssRule],
    guard: &style::shared_lock::SharedRwLockReadGuard<'_>,
    base_url: &Url,
    out: &mut Vec<FontFaceSpec>,
) {
    use style::font_face::Source;
    use style::stylesheets::CssRule;
    for rule in rules {
        match rule {
            CssRule::FontFace(ff) => {
                let rule_data = ff.read_with(guard);
                let Some(ref fam) = rule_data.descriptors.font_family else {
                    continue;
                };
                let family = fam
                    .to_css_string()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .to_string();
                if family.is_empty() {
                    continue;
                }
                let weight = rule_data
                    .descriptors
                    .font_weight
                    .as_ref()
                    .and_then(|r| r.compute())
                    .and_then(|c| {
                        let min_w = c.0.value();
                        let max_w = c.1.value();
                        if (max_w - min_w).abs() < 0.5 {
                            Some(min_w)
                        } else {
                            None
                        }
                    });
                let italic = rule_data.descriptors.font_style.as_ref().map(|s| {
                    let css = s.to_css_string().to_ascii_lowercase();
                    css.contains("italic") || css.contains("oblique")
                });
                let range_covers_latin = match rule_data.descriptors.unicode_range.as_ref() {
                    None => true,
                    Some(ranges) if ranges.is_empty() => true,
                    Some(ranges) => ranges.iter().any(|r| r.start <= 0x0041 && r.end >= 0x0041),
                };

                let mut best: Option<(u8, String)> = None;
                if let Some(ref src_list) = rule_data.descriptors.src {
                    for src in &src_list.0 {
                        if let Source::Url(u) = src {
                            let raw = u.url.to_css_string();
                            let inner = raw
                                .trim()
                                .strip_prefix("url(")
                                .and_then(|s| s.strip_suffix(')'))
                                .map(|s| {
                                    s.trim()
                                        .trim_matches(|c| c == '"' || c == '\'')
                                        .to_string()
                                })
                                .unwrap_or_default();
                            if inner.is_empty() {
                                continue;
                            }
                            let score = score_font_source(&inner, u.format_hint.as_ref());
                            if score == 0 {
                                continue;
                            }
                            if best.as_ref().is_none_or(|(bs, _)| score > *bs) {
                                let resolved = base_url
                                    .join(&inner)
                                    .map(|x| x.to_string())
                                    .unwrap_or(inner);
                                best = Some((score, resolved));
                            }
                        }
                    }
                }
                if let Some((_, url)) = best {
                    let lower_url = url.to_ascii_lowercase();
                    let url_non_latin = [
                        "cyrillic",
                        "greek",
                        "vietnamese",
                        "hebrew",
                        "arabic",
                        "devanagari",
                        "latin-ext",
                    ]
                    .iter()
                    .any(|kw| lower_url.contains(kw));
                    let is_latin_preferred = range_covers_latin && !url_non_latin;
                    out.push(FontFaceSpec {
                        family,
                        url,
                        weight,
                        italic,
                        is_latin_preferred,
                    });
                }
            }
            CssRule::Media(m) => {
                collect_font_faces_from_rules(
                    &m.rules.read_with(guard).0,
                    guard,
                    base_url,
                    out,
                );
            }
            CssRule::Supports(s) => {
                collect_font_faces_from_rules(
                    &s.rules.read_with(guard).0,
                    guard,
                    base_url,
                    out,
                );
            }
            CssRule::LayerBlock(l) => {
                collect_font_faces_from_rules(
                    &l.rules.read_with(guard).0,
                    guard,
                    base_url,
                    out,
                );
            }
            _ => {}
        }
    }
}

fn init_stylo_prefs() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        stylo_static_prefs::set_pref!("layout.css.masking.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.background-clip.text.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.webkit-text-fill-color.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.has-selector.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.nth-child-of.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.display-webkit-box.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.line-clamp.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.backdrop-filter.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.contain.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.text-overflow.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.word-break.break-word.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.appearance.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.svg-properties.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.at-scope.enabled", true);
        stylo_static_prefs::set_pref!("layout.css.zoom.enabled", true);
    });
}

impl StyledDocument {
    pub fn get(&self, id: NodeId) -> Option<&ResolvedNodeStyle> {
        self.styles.get(id.0).and_then(|s| s.as_ref())
    }

    pub fn compute(doc: &Document, author_stylesheets: &[&str], config: &StyleConfig) -> Self {
        init_stylo_prefs();
        thread_state::initialize(ThreadState::LAYOUT);

        let shared_lock = SharedRwLock::new();
        let default_values =
            ComputedValues::initial_values_with_font_override(Font::initial_values());
        let media_data = MediaData {
            media_type: MediaType::screen(),
            viewport_size: Size2D::new(
                config.viewport_width.max(1.0),
                config.viewport_height.max(1.0),
            ),
            device_size: Size2D::new(
                config.viewport_width.max(1.0) * config.device_pixel_ratio,
                config.viewport_height.max(1.0) * config.device_pixel_ratio,
            ),
            device_pixel_ratio: Scale::new(config.device_pixel_ratio.max(0.5)),
            quirks_mode: QuirksMode::NoQuirks,
            prefers_color_scheme: if config.dark_mode {
                PrefersColorScheme::Dark
            } else {
                PrefersColorScheme::Light
            },
            prefers_contrast: PrefersContrast::NoPreference,
            prefers_reduced_motion: PrefersReducedMotion::NoPreference,
            prefers_reduced_transparency: PrefersReducedTransparency::NoPreference,
            primary_pointer_capabilities: PointerCapabilities::default(),
            all_pointer_capabilities: PointerCapabilities::default(),
        };

        let device = Device::new(
            default_values,
            Box::new(BorgorFontMetricsProvider),
            Box::from("Submit"),
            (0x424f_5247, 0x4f52_5253),
            media_data,
        );

        let mut stylist = Stylist::new(device, QuirksMode::NoQuirks);
        let base_url = Url::parse(&doc.effective_base_url())
            .or_else(|_| Url::parse(&doc.base_url))
            .unwrap_or_else(|_| Url::parse("about:blank").unwrap());
        let url_data = UrlExtraData(Arc::new(base_url.clone()));
        let empty_media = Arc::new(shared_lock.wrap(MediaList::empty()));

        let parse_sheet = |css: &str, origin: Origin| -> style::stylesheets::DocumentStyleSheet {
            let sheet = Stylesheet::from_str(
                css,
                url_data.clone(),
                origin,
                empty_media.clone(),
                shared_lock.clone(),
                None,
                None,
                QuirksMode::NoQuirks,
                AllowImportRules::No,
            );
            style::stylesheets::DocumentStyleSheet(Arc::new(sheet))
        };

        let ua_sheet = parse_sheet(USER_AGENT_CSS, Origin::UserAgent);
        let is_internal_page =
            doc.base_url.starts_with("borgor://") || doc.base_url.starts_with("about:");
        let theme_sheet = parse_sheet(
            if config.dark_mode && is_internal_page {
                USER_AGENT_DARK_THEME_CSS
            } else {
                USER_AGENT_LIGHT_THEME_CSS
            },
            Origin::UserAgent,
        );

        let mut author_sheets = Vec::with_capacity(author_stylesheets.len());
        for css in author_stylesheets {
            author_sheets.push(parse_sheet(css, Origin::Author));
        }

        let mut font_faces = Vec::new();
        {
            let guard = shared_lock.read();
            stylist.append_stylesheet(ua_sheet, &guard);
            stylist.append_stylesheet(theme_sheet, &guard);
            for sheet in &author_sheets {
                collect_font_faces_from_rules(
                    &sheet.0.contents.read_with(&guard).rules.read_with(&guard).0,
                    &guard,
                    &base_url,
                    &mut font_faces,
                );
                stylist.append_stylesheet(sheet.clone(), &guard);
            }
            font_faces.sort_by_key(|ff| !ff.is_latin_preferred);
            let guards = StylesheetGuards::same(&guard);
            stylist.flush(&guards);
        }

        let guard = shared_lock.read();
        let guards = StylesheetGuards::same(&guard);
        let snapshot_map = SnapshotMap::new();
        let painters = DummySpeculativePainters;

        let shared_ctx = SharedStyleContext {
            stylist: &stylist,
            visited_styles_enabled: false,
            options: StyleSystemOptions::default(),
            guards,
            current_time_for_animations: 0.0,
            traversal_flags: TraversalFlags::empty(),
            snapshot_map: &snapshot_map,
            animations: DocumentAnimationSet::default(),
            registered_speculative_painters: &painters,
        };

        let root_element_id = find_root_element(doc);
        let node_count = doc.nodes.len();
        let mut node_slots = Vec::with_capacity(node_count);
        for id in 0..node_count {
            let nid = NodeId(id);
            let el_opt = doc.node(nid).as_element();
            let inline_style = el_opt
                .and_then(|el| el.get_attr("style"))
                .filter(|s| !s.trim().is_empty())
                .map(|raw| {
                    let block = parse_style_attribute(
                        raw,
                        &url_data,
                        None,
                        QuirksMode::NoQuirks,
                        CssRuleType::Style,
                    );
                    Arc::new(shared_lock.wrap(block))
                });
            let (local_name, namespace) = if let Some(el) = el_opt {
                let ns_str = if el.namespace.is_empty() {
                    HTML_NS
                } else {
                    el.namespace.as_str()
                };
                (
                    web_atoms::LocalName::from(el.tag_name.as_str()),
                    web_atoms::Namespace::from(ns_str),
                )
            } else {
                (web_atoms::LocalName::from(""), web_atoms::Namespace::from(""))
            };
            let id_atom = el_opt
                .and_then(|el| el.id_attr.as_deref())
                .map(Atom::from);
            let pres_css = el_opt.map(synthesize_legacy_attr_css).unwrap_or_default();
            let pres_hint = (!pres_css.is_empty()).then(|| {
                let block = parse_style_attribute(
                    &pres_css,
                    &url_data,
                    None,
                    QuirksMode::NoQuirks,
                    CssRuleType::Style,
                );
                Arc::new(shared_lock.wrap(block))
            });
            let state = compute_element_state(doc, nid, config);
            node_slots.push(StyleNodeSlot {
                id: nid,
                dom: Cell::new(std::ptr::null()),
                data: ElementDataWrapper::default(),
                has_data: Cell::new(false),
                inline_style,
                pres_hint,
                state,
                selector_flags: Cell::new(ElementSelectorFlags::empty()),
                local_name,
                namespace,
                id_atom,
            });
        }

        let dom_wrapper = Box::pin(StyleDom {
            doc,
            slots: node_slots,
            shared_lock: shared_lock.clone(),
            root_element: root_element_id,
        });
        let dom_ptr: *const StyleDom<'_> = &*dom_wrapper;
        for slot in &dom_wrapper.slots {
            slot.dom.set(dom_ptr);
        }

        let mut tls = ThreadLocalStyleContext::<StyleElement<'_>>::new();
        let mut style_ctx = StyleContext {
            shared: &shared_ctx,
            thread_local: &mut tls,
        };

        let mut styles: Vec<Option<ResolvedNodeStyle>> = vec![None; node_count];
        if let Some(root_id) = root_element_id {
            let root_el = dom_wrapper.element(root_id);
            resolve_subtree(&dom_wrapper, &mut style_ctx, root_el, None, None, &mut styles);
        }

        let default_bg = if config.dark_mode && is_internal_page {
            RgbaColor::from_rgba(20, 23, 31, 255)
        } else {
            RgbaColor::WHITE
        };
        let default_fg = if config.dark_mode && is_internal_page {
            RgbaColor::from_rgba(232, 236, 244, 255)
        } else {
            RgbaColor::from_rgba(26, 28, 34, 255)
        };

        let body_id = doc.first_element_by_tag("body");
        let html_id = doc.first_element_by_tag("html").or(root_element_id);

        let body_bg = body_id
            .and_then(|id| styles.get(id.0)?.as_ref())
            .map(|s| s.background_color())
            .filter(|c| !c.is_transparent());
        let html_bg = html_id
            .and_then(|id| styles.get(id.0)?.as_ref())
            .map(|s| s.background_color())
            .filter(|c| !c.is_transparent());
        let root_bg = body_bg.or(html_bg).unwrap_or(default_bg);

        let root_fg = body_id
            .and_then(|id| styles.get(id.0)?.as_ref())
            .map(|s| s.color())
            .or_else(|| {
                html_id
                    .and_then(|id| styles.get(id.0)?.as_ref())
                    .map(|s| s.color())
            })
            .unwrap_or(default_fg);

        Self {
            styles,
            root_bg,
            root_fg,
            font_faces,
        }
    }
}

fn find_root_element(doc: &Document) -> Option<NodeId> {
    doc.node(doc.root)
        .children
        .iter()
        .copied()
        .find(|&cid| doc.node(cid).as_element().is_some())
        .or_else(|| doc.first_element_by_tag("html"))
}

fn resolve_subtree<'a>(
    dom: &'a StyleDom<'a>,
    ctx: &mut StyleContext<'_, StyleElement<'a>>,
    element: StyleElement<'a>,
    parent_style: Option<&ComputedValues>,
    layout_parent_style: Option<&ComputedValues>,
    out: &mut [Option<ResolvedNodeStyle>],
) {
    ctx.thread_local.bloom_filter.rebuild(element);
    ctx.thread_local.current_dom_depth = ctx.thread_local.bloom_filter.matching_depth();
    let resolved = StyleResolverForElement::new(
        element,
        ctx,
        RuleInclusion::All,
        PseudoElementResolution::IfApplicable,
    )
    .resolve_style(parent_style, layout_parent_style);

    let computed = resolved.primary_style().clone();
    if parent_style.is_none() {
        let device = ctx.shared.stylist.device();
        device.set_root_style(&computed);
        let root_px = computed.get_font().font_size.computed_size().px();
        if root_px.is_finite() && root_px > 0.0 {
            device.set_root_font_size(root_px);
        }
    }
    let taffy = stylo_taffy::to_taffy_style(&computed);
    let before = resolved
        .pseudos
        .get(&PseudoElement::Before)
        .and_then(|pc| extract_pseudo_style(element.id(), pc));
    let after = resolved
        .pseudos
        .get(&PseudoElement::After)
        .and_then(|pc| extract_pseudo_style(element.id(), pc));
    out[element.id().0] = Some(ResolvedNodeStyle {
        node_id: element.id(),
        computed: computed.clone(),
        taffy,
        before,
        after,
    });

    {
        let mut edata = unsafe { element.ensure_data() };
        edata.styles.primary = Some(computed.clone());
        edata.styles.pseudos = resolved.pseudos;
    }

    if computed.clone_display() == Display::None {
        return;
    }

    let next_layout_parent = if computed.is_display_contents() {
        layout_parent_style
    } else {
        Some(&*computed)
    };

    let children = dom.doc.node(element.id()).children.clone();
    for child_id in children {
        if dom.doc.node(child_id).as_element().is_some() {
            let child_el = dom.element(child_id);
            resolve_subtree(
                dom,
                ctx,
                child_el,
                Some(&*computed),
                next_layout_parent,
                out,
            );
        }
    }
}

fn extract_pseudo_style(
    node_id: NodeId,
    pseudo_computed: &Arc<ComputedValues>,
) -> Option<Box<ResolvedPseudoStyle>> {
    use style::values::generics::counters::{Content, ContentItem};

    if pseudo_computed.clone_display() == Display::None {
        return None;
    }
    let Content::Items(items) = &pseudo_computed.get_counters().content else {
        return None;
    };
    let mut text = String::new();
    for item in items.items.iter().take(items.alt_start) {
        if let ContentItem::String(s) = item {
            text.push_str(s.as_ref());
        }
    }
    let taffy = stylo_taffy::to_taffy_style(pseudo_computed);
    Some(Box::new(ResolvedPseudoStyle {
        style: ResolvedNodeStyle {
            node_id,
            computed: pseudo_computed.clone(),
            taffy,
            before: None,
            after: None,
        },
        content_text: text,
    }))
}

fn compute_element_state(doc: &Document, id: NodeId, config: &StyleConfig) -> ElementState {
    let mut state = ElementState::empty();
    let Some(el) = doc.node(id).as_element() else {
        return state;
    };
    if !el.tag_name.contains('-') {
        state |= ElementState::DEFINED;
    }
    if (el.tag_name == "a" || el.tag_name == "area") && el.get_attr("href").is_some() {
        state |= ElementState::UNVISITED;
    }
    if el.get_attr("disabled").is_some() {
        state |= ElementState::DISABLED;
    } else if matches!(
        el.tag_name.as_str(),
        "button" | "input" | "select" | "textarea" | "option" | "optgroup"
    ) {
        state |= ElementState::ENABLED;
    }
    if doc.form_checked(id) {
        state |= ElementState::CHECKED;
    }
    if config.hover_node == Some(id) {
        state |= ElementState::HOVER;
    }
    if config.active_node == Some(id) {
        state |= ElementState::ACTIVE;
    }
    if config.focus_node == Some(id) {
        state |= ElementState::FOCUS | ElementState::FOCUSRING;
    }
    state
}

#[derive(Debug)]
struct BorgorFontMetricsProvider;

impl FontMetricsProvider for BorgorFontMetricsProvider {
    fn query_font_metrics(
        &self,
        _vertical: bool,
        _font: &Font,
        base_size: CSSPixelLength,
        _flags: QueryFontMetricsFlags,
    ) -> FontMetrics {
        let ratio = base_size.px() / FONT_MEDIUM_PX;
        FontMetrics {
            ascent: Length::new(base_size.px() * 0.8),
            x_height: Some(Length::new(FONT_MEDIUM_EX_PX * ratio)),
            cap_height: Some(Length::new(FONT_MEDIUM_CAP_PX * ratio)),
            zero_advance_measure: Some(Length::new(FONT_MEDIUM_CH_PX * ratio)),
            ic_width: Some(Length::new(FONT_MEDIUM_IC_PX * ratio)),
            script_percent_scale_down: None,
            script_script_percent_scale_down: None,
        }
    }

    fn base_size_for_generic(&self, generic: GenericFontFamily) -> Length {
        let px = match generic {
            GenericFontFamily::Monospace => 13.0,
            _ => FONT_MEDIUM_PX,
        };
        Length::new(px)
    }
}

struct DummySpeculativePainters;

impl RegisteredSpeculativePainters for DummySpeculativePainters {
    fn get(&self, _name: &Atom) -> Option<&dyn RegisteredSpeculativePainter> {
        None
    }
}

fn synthesize_legacy_attr_css(el: &DomElementData) -> String {
    let mut out = String::new();
    let tag = el.tag_name.as_str();
    if let Some(bg) = el.get_attr("bgcolor").map(str::trim).filter(|s| !s.is_empty())
        && matches!(tag, "body" | "table" | "thead" | "tbody" | "tfoot" | "tr" | "td" | "th")
    {
        out.push_str("background-color:");
        out.push_str(bg);
        out.push(';');
    }
    if tag == "font"
        && let Some(col) = el.get_attr("color").map(str::trim).filter(|s| !s.is_empty())
    {
        out.push_str("color:");
        out.push_str(col);
        out.push(';');
    }
    if let Some(align) = el.get_attr("align").map(str::trim).filter(|s| !s.is_empty()) {
        match align.to_ascii_lowercase().as_str() {
            "left" | "right" | "center" | "justify" => {
                out.push_str("text-align:");
                out.push_str(&align.to_ascii_lowercase());
                out.push(';');
            }
            _ => {}
        }
    }
    if let Some(valign) = el.get_attr("valign").map(str::trim).filter(|s| !s.is_empty())
        && matches!(tag, "td" | "th" | "tr" | "thead" | "tbody" | "tfoot")
    {
        match valign.to_ascii_lowercase().as_str() {
            "top" | "middle" | "bottom" | "baseline" => {
                out.push_str("vertical-align:");
                out.push_str(&valign.to_ascii_lowercase());
                out.push(';');
            }
            _ => {}
        }
    }
    if matches!(tag, "table" | "td" | "th" | "img" | "hr") {
        if let Some(w) = el.get_attr("width").map(str::trim).filter(|s| !s.is_empty()) {
            out.push_str("width:");
            if w.chars().all(|c| c.is_ascii_digit()) {
                out.push_str(w);
                out.push_str("px");
            } else {
                out.push_str(w);
            }
            out.push(';');
        }
        if let Some(h) = el.get_attr("height").map(str::trim).filter(|s| !s.is_empty()) {
            out.push_str("height:");
            if h.chars().all(|c| c.is_ascii_digit()) {
                out.push_str(h);
                out.push_str("px");
            } else {
                out.push_str(h);
            }
            out.push(';');
        }
    }
    if tag == "table"
        && let Some(b) = el
            .get_attr("border")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|&v| v > 0.0)
    {
        out.push_str(&format!("border-width:{b}px;border-style:solid;"));
    }
    out
}

struct StyleNodeSlot<'a> {
    id: NodeId,
    dom: Cell<*const StyleDom<'a>>,
    data: ElementDataWrapper,
    has_data: Cell<bool>,
    inline_style: Option<Arc<Locked<PropertyDeclarationBlock>>>,
    pres_hint: Option<Arc<Locked<PropertyDeclarationBlock>>>,
    state: ElementState,
    selector_flags: Cell<ElementSelectorFlags>,
    local_name: web_atoms::LocalName,
    namespace: web_atoms::Namespace,
    id_atom: Option<Atom>,
}

struct StyleDom<'a> {
    doc: &'a Document,
    slots: Vec<StyleNodeSlot<'a>>,
    shared_lock: SharedRwLock,
    root_element: Option<NodeId>,
}

impl<'a> StyleDom<'a> {
    #[inline]
    fn node(&'a self, id: NodeId) -> StyleNode<'a> {
        StyleNode(&self.slots[id.0])
    }

    #[inline]
    fn element(&'a self, id: NodeId) -> StyleElement<'a> {
        StyleElement(&self.slots[id.0])
    }
}

#[derive(Clone, Copy)]
struct StyleDoc<'a> {
    dom: &'a StyleDom<'a>,
}

#[derive(Clone, Copy)]
struct StyleNode<'a>(&'a StyleNodeSlot<'a>);

#[derive(Clone, Copy)]
struct StyleElement<'a>(&'a StyleNodeSlot<'a>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct StyleShadowRoot<'a>(std::marker::PhantomData<&'a ()>);

impl<'a> StyleNode<'a> {
    #[inline]
    fn dom(&self) -> &'a StyleDom<'a> {
        unsafe { &*self.0.dom.get() }
    }

    #[inline]
    fn id(&self) -> NodeId {
        self.0.id
    }
}

impl<'a> fmt::Debug for StyleNode<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StyleNode({:?})", self.id())
    }
}

impl<'a> fmt::Debug for StyleElement<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "StyleElement({:?})", self.id())
    }
}

impl<'a> PartialEq for StyleNode<'a> {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl<'a> PartialEq for StyleElement<'a> {
    fn eq(&self, other: &Self) -> bool {
        self.id() == other.id()
    }
}

impl<'a> Eq for StyleElement<'a> {}

impl<'a> Hash for StyleElement<'a> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id().hash(state);
    }
}

impl<'a> StyleElement<'a> {
    #[inline]
    fn dom(&self) -> &'a StyleDom<'a> {
        unsafe { &*self.0.dom.get() }
    }

    #[inline]
    fn id(&self) -> NodeId {
        self.0.id
    }

    #[inline]
    fn el_data(&self) -> &'a DomElementData {
        self.dom()
            .doc
            .node(self.id())
            .as_element()
            .expect("StyleElement must be an element")
    }
}

impl<'a> NodeInfo for StyleNode<'a> {
    fn is_element(&self) -> bool {
        self.dom().doc.node(self.id()).as_element().is_some()
    }

    fn is_text_node(&self) -> bool {
        matches!(self.dom().doc.node(self.id()).kind, NodeKind::Text(_))
    }
}

impl<'a> TDocument for StyleDoc<'a> {
    type ConcreteNode = StyleNode<'a>;

    fn as_node(&self) -> Self::ConcreteNode {
        self.dom.node(self.dom.doc.root)
    }

    fn is_html_document(&self) -> bool {
        true
    }

    fn quirks_mode(&self) -> QuirksMode {
        QuirksMode::NoQuirks
    }

    fn shared_lock(&self) -> &SharedRwLock {
        &self.dom.shared_lock
    }
}

impl<'a> TShadowRoot for StyleShadowRoot<'a> {
    type ConcreteNode = StyleNode<'a>;

    fn as_node(&self) -> Self::ConcreteNode {
        unreachable!("shadow roots are not used directly")
    }

    fn host(&self) -> <Self::ConcreteNode as TNode>::ConcreteElement {
        unreachable!("shadow roots are not used directly")
    }

    fn style_data<'b>(&self) -> Option<&'b style::stylist::CascadeData>
    where
        Self: 'b,
    {
        None
    }
}

struct ChildNodeIter<'a> {
    dom: &'a StyleDom<'a>,
    children: &'a [NodeId],
    idx: usize,
}

impl<'a> Iterator for ChildNodeIter<'a> {
    type Item = StyleNode<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let id = *self.children.get(self.idx)?;
        self.idx += 1;
        Some(self.dom.node(id))
    }
}

impl<'a> TNode for StyleNode<'a> {
    type ConcreteDocument = StyleDoc<'a>;
    type ConcreteElement = StyleElement<'a>;
    type ConcreteShadowRoot = StyleShadowRoot<'a>;

    fn parent_node(&self) -> Option<Self> {
        let dom = self.dom();
        dom.doc.node(self.id()).parent.map(|pid| dom.node(pid))
    }

    fn first_child(&self) -> Option<Self> {
        let dom = self.dom();
        dom.doc
            .node(self.id())
            .children
            .first()
            .copied()
            .map(|cid| dom.node(cid))
    }

    fn last_child(&self) -> Option<Self> {
        let dom = self.dom();
        dom.doc
            .node(self.id())
            .children
            .last()
            .copied()
            .map(|cid| dom.node(cid))
    }

    fn prev_sibling(&self) -> Option<Self> {
        let dom = self.dom();
        dom.doc.prev_sibling(self.id()).map(|sid| dom.node(sid))
    }

    fn next_sibling(&self) -> Option<Self> {
        let dom = self.dom();
        dom.doc.next_sibling(self.id()).map(|sid| dom.node(sid))
    }

    fn owner_doc(&self) -> Self::ConcreteDocument {
        StyleDoc { dom: self.dom() }
    }

    fn is_in_document(&self) -> bool {
        true
    }

    fn traversal_parent(&self) -> Option<Self::ConcreteElement> {
        self.parent_element()
    }

    fn opaque(&self) -> OpaqueNode {
        OpaqueNode(self.id().0 + 1)
    }

    fn debug_id(self) -> usize {
        self.id().0
    }

    fn as_element(&self) -> Option<Self::ConcreteElement> {
        if self.is_element() {
            Some(StyleElement(self.0))
        } else {
            None
        }
    }

    fn as_document(&self) -> Option<Self::ConcreteDocument> {
        let dom = self.dom();
        if matches!(dom.doc.node(self.id()).kind, NodeKind::Document) {
            Some(StyleDoc { dom })
        } else {
            None
        }
    }

    fn as_shadow_root(&self) -> Option<Self::ConcreteShadowRoot> {
        None
    }
}

impl<'a> selectors::Element for StyleElement<'a> {
    type Impl = SelectorImpl;

    fn opaque(&self) -> OpaqueElement {
        OpaqueElement::new(self.0)
    }

    fn parent_element(&self) -> Option<Self> {
        let dom = self.dom();
        let mut p = dom.doc.node(self.id()).parent;
        while let Some(pid) = p {
            if dom.doc.node(pid).as_element().is_some() {
                return Some(dom.element(pid));
            }
            p = dom.doc.node(pid).parent;
        }
        None
    }

    fn parent_node_is_shadow_root(&self) -> bool {
        false
    }

    fn containing_shadow_host(&self) -> Option<Self> {
        None
    }

    fn is_pseudo_element(&self) -> bool {
        false
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        let dom = self.dom();
        let mut cur = dom.doc.prev_sibling(self.id());
        while let Some(sid) = cur {
            if dom.doc.node(sid).as_element().is_some() {
                return Some(dom.element(sid));
            }
            cur = dom.doc.prev_sibling(sid);
        }
        None
    }

    fn next_sibling_element(&self) -> Option<Self> {
        let dom = self.dom();
        let mut cur = dom.doc.next_sibling(self.id());
        while let Some(sid) = cur {
            if dom.doc.node(sid).as_element().is_some() {
                return Some(dom.element(sid));
            }
            cur = dom.doc.next_sibling(sid);
        }
        None
    }

    fn first_element_child(&self) -> Option<Self> {
        let dom = self.dom();
        for &cid in &dom.doc.node(self.id()).children {
            if dom.doc.node(cid).as_element().is_some() {
                return Some(dom.element(cid));
            }
        }
        None
    }

    fn is_html_element_in_html_document(&self) -> bool {
        let ns = &self.el_data().namespace;
        ns.is_empty() || ns == HTML_NS
    }

    fn has_local_name(&self, local_name: &web_atoms::LocalName) -> bool {
        self.el_data().tag_name == **local_name
    }

    fn has_namespace(&self, ns: &web_atoms::Namespace) -> bool {
        let expected: &str = ns;
        let actual = &self.el_data().namespace;
        if expected.is_empty() {
            actual.is_empty()
        } else if actual.is_empty() && expected == HTML_NS {
            true
        } else {
            actual == expected
        }
    }

    fn is_same_type(&self, other: &Self) -> bool {
        self.el_data().tag_name == other.el_data().tag_name
            && self.el_data().namespace == other.el_data().namespace
    }

    fn attr_matches(
        &self,
        ns: &NamespaceConstraint<&style::Namespace>,
        local_name: &style::LocalName,
        operation: &AttrSelectorOperation<&style::selector_parser::AttrValue>,
    ) -> bool {
        let el = self.el_data();
        let target_local: &str = local_name;
        for attr in &el.attrs {
            if attr.name != target_local {
                continue;
            }
            let ns_ok = match ns {
                NamespaceConstraint::Any => true,
                NamespaceConstraint::Specific(want_ns) => {
                    let w: &str = want_ns;
                    if w.is_empty() {
                        attr.namespace.is_empty()
                    } else {
                        attr.namespace == w
                    }
                }
            };
            if !ns_ok {
                continue;
            }
            if operation.eval_str(&attr.value) {
                return true;
            }
        }
        false
    }

    fn match_non_ts_pseudo_class(
        &self,
        pc: &NonTSPseudoClass,
        _context: &mut MatchingContext<Self::Impl>,
    ) -> bool {
        let state = self.0.state;
        match pc {
            NonTSPseudoClass::Lang(lang) => self
                .el_data()
                .get_attr("lang")
                .is_some_and(|v| v.eq_ignore_ascii_case(lang)),
            _ => {
                let flag = pc.state_flag();
                !flag.is_empty() && state.intersects(flag)
            }
        }
    }

    fn match_pseudo_element(
        &self,
        _pe: &PseudoElement,
        _context: &mut MatchingContext<Self::Impl>,
    ) -> bool {
        false
    }

    fn apply_selector_flags(&self, flags: ElementSelectorFlags) {
        let cur = self.0.selector_flags.get();
        self.0.selector_flags.set(cur | flags);
    }

    fn is_link(&self) -> bool {
        let el = self.el_data();
        (el.tag_name == "a" || el.tag_name == "area") && el.get_attr("href").is_some()
    }

    fn is_html_slot_element(&self) -> bool {
        false
    }

    fn has_id(&self, id: &AtomIdent, case_sensitivity: CaseSensitivity) -> bool {
        let Some(actual) = &self.el_data().id_attr else {
            return false;
        };
        case_sensitivity.eq(actual.as_bytes(), id.0.as_bytes())
    }

    fn has_class(&self, name: &AtomIdent, case_sensitivity: CaseSensitivity) -> bool {
        let needle = name.0.as_bytes();
        self.el_data()
            .classes
            .iter()
            .any(|c| case_sensitivity.eq(c.as_bytes(), needle))
    }

    fn has_custom_state(&self, _name: &AtomIdent) -> bool {
        false
    }

    fn imported_part(&self, _name: &AtomIdent) -> Option<AtomIdent> {
        None
    }

    fn is_part(&self, _name: &AtomIdent) -> bool {
        false
    }

    fn is_empty(&self) -> bool {
        let dom = self.dom();
        for &cid in &dom.doc.node(self.id()).children {
            match &dom.doc.node(cid).kind {
                NodeKind::Element(_) => return false,
                NodeKind::Text(t) if !t.is_empty() => return false,
                _ => {}
            }
        }
        true
    }

    fn is_root(&self) -> bool {
        self.dom().root_element == Some(self.id())
    }

    fn add_element_unique_hashes(&self, filter: &mut BloomFilter) -> bool {
        let el = self.el_data();
        let local = style::LocalName::from(el.tag_name.as_str());
        filter.insert_hash(local.get_hash() as u32);
        if let Some(id) = &el.id_attr {
            let id_atom = Atom::from(id.as_str());
            filter.insert_hash(id_atom.get_hash() as u32);
        }
        for c in &el.classes {
            let c_atom = Atom::from(c.as_str());
            filter.insert_hash(c_atom.get_hash() as u32);
        }
        true
    }
}

impl<'a> TElement for StyleElement<'a> {
    type ConcreteNode = StyleNode<'a>;
    type TraversalChildrenIterator = ChildNodeIter<'a>;

    fn as_node(&self) -> Self::ConcreteNode {
        StyleNode(self.0)
    }

    fn traversal_children(&self) -> LayoutIterator<Self::TraversalChildrenIterator> {
        let dom = self.dom();
        LayoutIterator(ChildNodeIter {
            dom,
            children: &dom.doc.node(self.id()).children,
            idx: 0,
        })
    }

    fn is_html_element(&self) -> bool {
        self.is_html_element_in_html_document()
    }

    fn is_mathml_element(&self) -> bool {
        false
    }

    fn is_svg_element(&self) -> bool {
        self.el_data().namespace == "http://www.w3.org/2000/svg"
    }

    fn style_attribute(&self) -> Option<servo_arc::ArcBorrow<'_, Locked<PropertyDeclarationBlock>>> {
        self.0.inline_style.as_ref().map(|a| a.borrow_arc())
    }

    fn animation_rule(
        &self,
        _context: &SharedStyleContext,
    ) -> Option<Arc<Locked<PropertyDeclarationBlock>>> {
        None
    }

    fn transition_rule(
        &self,
        _context: &SharedStyleContext,
    ) -> Option<Arc<Locked<PropertyDeclarationBlock>>> {
        None
    }

    fn state(&self) -> ElementState {
        self.0.state
    }

    fn has_part_attr(&self) -> bool {
        false
    }

    fn exports_any_part(&self) -> bool {
        false
    }

    fn id(&self) -> Option<&Atom> {
        self.0.id_atom.as_ref()
    }

    fn each_class<F>(&self, mut callback: F)
    where
        F: FnMut(&AtomIdent),
    {
        for cls in &self.el_data().classes {
            let atom = GenericAtomIdent(Atom::from(cls.as_str()));
            callback(&atom);
        }
    }

    fn each_attr_name<F>(&self, mut callback: F)
    where
        F: FnMut(&style::LocalName),
    {
        for attr in &self.el_data().attrs {
            let name = style::LocalName::from(attr.name.as_str());
            callback(&name);
        }
    }

    fn has_dirty_descendants(&self) -> bool {
        true
    }

    fn has_snapshot(&self) -> bool {
        false
    }

    fn handled_snapshot(&self) -> bool {
        true
    }

    unsafe fn set_handled_snapshot(&self) {}

    unsafe fn set_dirty_descendants(&self) {}

    unsafe fn unset_dirty_descendants(&self) {}

    fn store_children_to_process(&self, _n: isize) {}

    fn did_process_child(&self) -> isize {
        0
    }

    unsafe fn ensure_data(&self) -> ElementDataMut<'_> {
        self.0.has_data.set(true);
        self.0.data.borrow_mut()
    }

    unsafe fn clear_data(&self) {
        self.0.has_data.set(false);
    }

    fn has_data(&self) -> bool {
        self.0.has_data.get()
    }

    fn borrow_data(&self) -> Option<ElementDataRef<'_>> {
        if self.has_data() {
            Some(self.0.data.borrow())
        } else {
            None
        }
    }

    fn mutate_data(&self) -> Option<ElementDataMut<'_>> {
        if self.has_data() {
            Some(self.0.data.borrow_mut())
        } else {
            None
        }
    }

    fn skip_item_display_fixup(&self) -> bool {
        false
    }

    fn may_have_animations(&self) -> bool {
        false
    }

    fn set_may_have_animations(&self) {}

    fn has_animations(&self, _context: &SharedStyleContext) -> bool {
        false
    }

    fn has_css_animations(&self, _context: &SharedStyleContext, _pseudo: Option<PseudoElement>) -> bool {
        false
    }

    fn has_css_transitions(&self, _context: &SharedStyleContext, _pseudo: Option<PseudoElement>) -> bool {
        false
    }

    fn shadow_root(&self) -> Option<StyleShadowRoot<'a>> {
        None
    }

    fn containing_shadow(&self) -> Option<StyleShadowRoot<'a>> {
        None
    }

    fn lang_attr(&self) -> Option<style::selector_parser::AttrValue> {
        self.el_data()
            .get_attr("lang")
            .map(|v| style::values::AtomString(Atom::from(v)))
    }

    fn match_element_lang(
        &self,
        _override_lang: Option<Option<style::selector_parser::AttrValue>>,
        value: &style::selector_parser::Lang,
    ) -> bool {
        self.el_data()
            .get_attr("lang")
            .is_some_and(|v| v.eq_ignore_ascii_case(value))
    }

    fn is_html_document_body_element(&self) -> bool {
        self.el_data().tag_name == "body"
    }

    fn synthesize_presentational_hints_for_legacy_attributes<'b, V>(&self, hints: &mut V)
    where
        V: Push<ApplicableDeclarationBlock<'b>>,
        Self: 'b,
    {
        if let Some(ref block) = self.0.pres_hint {
            hints.push(ApplicableDeclarationBlock::from_declarations(
                style::rule_tree::StyleSourceBorrow::from_declarations(block.borrow_arc()),
                style::rule_tree::CascadeLevel::new(style::rule_tree::CascadeOrigin::PresHints),
                style::stylesheets::layer_rule::LayerOrder::root(),
            ));
        }
    }

    fn local_name(&self) -> &web_atoms::LocalName {
        &self.0.local_name
    }

    fn namespace(&self) -> &web_atoms::Namespace {
        &self.0.namespace
    }

    fn query_container_size(&self, _display: &Display) -> euclid::default::Size2D<Option<Au>> {
        Size2D::new(None, None)
    }

    fn has_selector_flags(&self, flags: ElementSelectorFlags) -> bool {
        self.0.selector_flags.get().intersects(flags)
    }

    fn relative_selector_search_direction(&self) -> ElementSelectorFlags {
        ElementSelectorFlags::empty()
    }

    fn get_attr(&self, attr: &style::LocalName, namespace: &style::Namespace) -> Option<String> {
        let want_ns: &str = namespace;
        let want_name: &str = attr;
        self.el_data()
            .attrs
            .iter()
            .find(|a| a.name == want_name && (want_ns.is_empty() || a.namespace == want_ns))
            .map(|a| a.value.clone())
    }

    fn each_custom_state<F>(&self, _callback: F)
    where
        F: FnMut(&AtomIdent),
    {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_cascade_inline_and_taffy_styles() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <style>
              .box { display: flex; flex-direction: column; width: 320px; padding: 12px; color: #ff0000; }
              #hero { background-color: #102030; font-size: 24px; }
            </style>
          </head>
          <body>
            <div id="hero" class="box" style="margin-top: 16px;">Hello Stylo</div>
          </body>
        </html>"#;

        let doc = Document::parse_html(html, "https://example.com");
        let (inline_css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());

        let hero_id = doc.get_element_by_id("hero").expect("hero exists");
        let hero_style = styled.get(hero_id).expect("hero styled");

        assert_eq!(hero_style.color(), RgbaColor::from_rgba(255, 0, 0, 255));
        assert_eq!(
            hero_style.background_color(),
            RgbaColor::from_rgba(0x10, 0x20, 0x30, 255)
        );
        assert!((hero_style.font_size_px() - 24.0).abs() < 0.01);
        assert_eq!(hero_style.taffy.display, taffy::Display::Flex);
        assert_eq!(
            hero_style.taffy.flex_direction,
            taffy::FlexDirection::Column
        );
        assert_eq!(hero_style.taffy.size.width, taffy::Dimension::length(320.0));
        assert_eq!(
            hero_style.taffy.margin.top,
            taffy::LengthPercentageAuto::length(16.0)
        );
    }

    #[test]
    fn resolves_gradients_fixed_transforms_and_font_faces() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <style>
              @font-face {
                font-family: "CustomBrand";
                src: url("/fonts/brand.woff2");
              }
              .banner {
                position: fixed;
                background-image: linear-gradient(90deg, #ff0000 0%, #0000ff 100%);
                transform: translate(12px, -8px);
              }
            </style>
          </head>
          <body>
            <div id="b" class="banner">Fixed Header</div>
          </body>
        </html>"#;
        let doc = Document::parse_html(html, "https://example.com/page");
        let (inline_css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());

        assert_eq!(styled.font_faces.len(), 1);
        assert_eq!(styled.font_faces[0].family, "CustomBrand");
        assert_eq!(styled.font_faces[0].url, "https://example.com/fonts/brand.woff2");

        let b_id = doc.get_element_by_id("b").unwrap();
        let bs = styled.get(b_id).unwrap();
        assert!(bs.is_fixed());
        let (tx, ty) = bs.transform_translate(100.0, 100.0);
        assert!((tx - 12.0).abs() < 0.01 && (ty + 8.0).abs() < 0.01);
        let grad = bs.background_linear_gradient().expect("gradient parsed");
        assert!((grad.angle_deg - 90.0).abs() < 0.1);
        assert_eq!(grad.stops.len(), 2);
        assert_eq!(grad.stops[0].1, RgbaColor::from_rgba(255, 0, 0, 255));
        assert_eq!(grad.stops[1].1, RgbaColor::from_rgba(0, 0, 255, 255));
    }

    #[test]
    fn resolves_object_fit_backgrounds_radial_borders_and_font_face_priority() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <style>
              @font-face {
                font-family: "TestFace";
                font-weight: 700;
                font-style: italic;
                unicode-range: U+0400-045F;
                src: url("/fonts/cyrillic.woff") format("woff"), url("/fonts/cyrillic.woff2") format("woff2");
              }
              @font-face {
                font-family: "TestFace";
                font-weight: 400;
                unicode-range: U+0000-00FF;
                src: url("/fonts/latin.eot") format("embedded-opentype"), url("/fonts/latin.woff2") format("woff2"), url("/fonts/latin.woff") format("woff");
              }
              @font-face {
                font-family: "VarFace";
                font-weight: 100 900;
                src: url("/fonts/var.woff2") format("woff2");
              }
              #img {
                object-fit: cover;
                object-position: 25% 10px;
              }
              #card {
                background-size: contain;
                background-position: right 20px;
                background-repeat: no-repeat;
                background-image: radial-gradient(circle at 30% 70%, #ff0000, #00ff00);
                border-top: 2px dashed #111;
                border-right: 2px dotted #222;
                border-bottom: 3px double #333;
                border-left: 1px solid #444;
                letter-spacing: 1.5px;
                word-spacing: 4px;
              }
              #sel {
                appearance: none;
              }
            </style>
          </head>
          <body>
            <img id="img" src="x.png">
            <div id="card">Hi</div>
            <select id="sel"><option>en</option></select>
          </body>
        </html>"#;
        let doc = Document::parse_html(html, "https://example.com/");
        let (inline_css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());

        assert_eq!(styled.font_faces.len(), 3);
        assert_eq!(styled.font_faces[0].url, "https://example.com/fonts/latin.woff2");
        assert!(styled.font_faces[0].is_latin_preferred);
        assert_eq!(styled.font_faces[0].weight, Some(400.0));
        assert_eq!(styled.font_faces[1].url, "https://example.com/fonts/var.woff2");
        assert!(styled.font_faces[1].is_latin_preferred);
        assert_eq!(styled.font_faces[1].weight, None);
        assert_eq!(styled.font_faces[2].url, "https://example.com/fonts/cyrillic.woff2");
        assert!(!styled.font_faces[2].is_latin_preferred);
        assert_eq!(styled.font_faces[2].weight, Some(700.0));
        assert_eq!(styled.font_faces[2].italic, Some(true));

        let img = styled.get(doc.get_element_by_id("img").unwrap()).unwrap();
        assert_eq!(img.object_fit(), ObjectFitMode::Cover);
        let (ox, oy) = img.object_position();
        assert!((ox.frac - 0.25).abs() < 0.01 && ox.px.abs() < 0.01);
        assert!(oy.frac.abs() < 0.01 && (oy.px - 10.0).abs() < 0.01);

        let card = styled.get(doc.get_element_by_id("card").unwrap()).unwrap();
        assert_eq!(card.background_size(), BackgroundSizeMode::Contain);
        let (bx, by) = card.background_position();
        assert!((bx.frac - 1.0).abs() < 0.01);
        assert!((by.px - 20.0).abs() < 0.01);
        assert_eq!(
            card.background_repeat(),
            BackgroundRepeatMode {
                repeat_x: false,
                repeat_y: false
            }
        );
        let rg = card.background_radial_gradient().expect("radial gradient");
        assert!(rg.is_circle);
        assert!((rg.center_x.frac - 0.30).abs() < 0.01);
        assert!((rg.center_y.frac - 0.70).abs() < 0.01);
        assert_eq!(rg.stops.len(), 2);
        assert_eq!(
            card.border_styles(),
            [
                BorderStyleKind::Dashed,
                BorderStyleKind::Dotted,
                BorderStyleKind::Double,
                BorderStyleKind::Solid,
            ]
        );
        assert!((card.letter_spacing_px() - 1.5).abs() < 0.01);
        assert!((card.word_spacing_px() - 4.0).abs() < 0.01);

        let sel = styled.get(doc.get_element_by_id("sel").unwrap()).unwrap();
        assert!(sel.appearance_none());
    }

    #[test]
    fn ua_hides_closed_dialog_popover_and_details() {
        let html = r#"<html><body>
            <dialog id="closed-dlg">Hidden Modal</dialog>
            <dialog id="open-dlg" open>Visible Modal</dialog>
            <div id="pop" popover>Hidden Popover</div>
            <div id="hid" hidden>Hidden Attr</div>
            <details id="det">
                <summary id="sum">Summary</summary>
                <p id="det-body">Collapsed detail</p>
            </details>
        </body></html>"#;
        let doc = Document::parse_html(html, "https://example.com");
        let styled = StyledDocument::compute(&doc, &[], &StyleConfig::default());

        assert!(styled.get(doc.get_element_by_id("closed-dlg").unwrap()).unwrap().is_display_none());
        assert!(!styled.get(doc.get_element_by_id("open-dlg").unwrap()).unwrap().is_display_none());
        assert!(styled.get(doc.get_element_by_id("pop").unwrap()).unwrap().is_display_none());
        assert!(styled.get(doc.get_element_by_id("hid").unwrap()).unwrap().is_display_none());
        assert!(!styled.get(doc.get_element_by_id("sum").unwrap()).unwrap().is_display_none());
        assert!(styled.get(doc.get_element_by_id("det-body").unwrap()).unwrap().is_display_none());
    }
}
