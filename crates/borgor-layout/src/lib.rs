use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use borgor_dom::{Document, NodeId, NodeKind};
use borgor_fonts::WebFontDescriptor;
use borgor_style::{
    BackgroundRepeatMode, BackgroundSizeMode, BorderStyleKind, LinearGradientSpec, ObjectFitMode,
    PositionOffset, RadialGradientSpec, ResolvedNodeStyle, ResolvedPseudoStyle, ResolvedShadow,
    RgbaColor, StyledDocument, TextAlignMode, TextTransformMode,
};
use parley::{
    Alignment, AlignmentOptions, FontContext, FontFamily, FontStyle, FontWeight, Layout,
    LayoutContext, LineHeight, PositionedLayoutItem, StyleProperty, TextWrapMode,
};
use stylo_atoms::Atom as StyloAtom;
use taffy::prelude::*;
use taffy::ResolveOrZero;
use taffy::style::Overflow;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LayoutRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl LayoutRect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x + self.width && py >= self.y && py <= self.y + self.height
    }

    pub fn intersects(&self, other: LayoutRect) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }
}

/// Ancestor clip region carrying both rectangle bounds and corner radii
/// (`overflow: hidden` + `border-radius`), matching WebRender's clip-chain model.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ClipRegion {
    pub rect: LayoutRect,
    pub radii: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct FontAsset {
    pub blob_id: u64,
    pub index: u32,
    pub bytes: Arc<[u8]>,
}

#[derive(Debug, Clone, Copy)]
pub struct PositionedGlyph {
    pub glyph_id: u32,
    pub x: f32,
    pub y: f32,
    pub advance: f32,
}

#[derive(Debug, Clone)]
pub struct PositionedTextRun {
    pub node_id: NodeId,
    pub text: String,
    pub bounds: LayoutRect,
    pub baseline_y: f32,
    pub font_asset_idx: usize,
    pub font_size: f32,
    pub normalized_coords: Vec<i16>,
    pub color: RgbaColor,
    pub underline: bool,
    pub strikethrough: bool,
    pub is_fixed: bool,
    pub z_index: i32,
    pub paint_order: u32,
    pub clip_rect: Option<LayoutRect>,
    pub clip_chain: Vec<ClipRegion>,
    pub glyphs: Vec<PositionedGlyph>,
    pub link_href: Option<String>,
}

#[derive(Debug, Clone)]
pub enum LayoutBoxKind {
    Container,
    Image {
        url: String,
        alt: String,
    },
    Svg {
        source: String,
    },
    Canvas {
        node_id: NodeId,
    },
    Video {
        media_node: NodeId,
        poster: Option<String>,
    },
    FormControl {
        tag: String,
        input_type: String,
        value: String,
        placeholder: String,
        checked: bool,
        focused: bool,
    },
    HorizontalRule,
    ListBullet {
        marker: String,
    },
}

#[derive(Debug, Clone)]
pub struct LayoutBox {
    pub node_id: NodeId,
    pub rect: LayoutRect,
    pub content_rect: LayoutRect,
    pub border: [f32; 4],
    pub border_colors: [RgbaColor; 4],
    pub border_styles: [BorderStyleKind; 4],
    pub border_radii: [f32; 4],
    pub background: RgbaColor,
    pub background_gradient: Option<LinearGradientSpec>,
    pub background_radial_gradient: Option<RadialGradientSpec>,
    pub background_image_url: Option<String>,
    pub background_size: BackgroundSizeMode,
    pub background_position: (PositionOffset, PositionOffset),
    pub background_repeat: BackgroundRepeatMode,
    pub object_fit: ObjectFitMode,
    pub object_position: (PositionOffset, PositionOffset),
    pub box_shadows: Vec<ResolvedShadow>,
    pub opacity: f32,
    pub overflow_hidden: bool,
    pub clip_rect: Option<LayoutRect>,
    pub clip_chain: Vec<ClipRegion>,
    pub is_fixed: bool,
    pub z_index: i32,
    pub paint_order: u32,
    pub link_href: Option<String>,
    pub kind: LayoutBoxKind,
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub rect: LayoutRect,
    pub node_id: NodeId,
    pub href: Option<String>,
    pub interactive_tag: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FindMatch {
    pub rect: LayoutRect,
    pub snippet: String,
}

#[derive(Debug, Clone)]
pub struct LayoutDocument {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub content_width: f32,
    pub content_height: f32,
    pub root_bg: RgbaColor,
    pub fonts: Vec<FontAsset>,
    pub boxes: Vec<LayoutBox>,
    pub text_runs: Vec<PositionedTextRun>,
    pub hit_regions: Vec<HitRegion>,
    pub node_rects: HashMap<NodeId, LayoutRect>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct TextBrush {
    color: RgbaColor,
    underline: bool,
    strikethrough: bool,
    span_index: usize,
}

#[derive(Debug, Clone)]
struct InlineSpan {
    start: usize,
    end: usize,
    node_id: NodeId,
    link_href: Option<String>,
    color: RgbaColor,
    font_size: f32,
    font_weight: f32,
    italic: bool,
    families: Vec<String>,
    line_height: Option<f32>,
    letter_spacing: f32,
    word_spacing: f32,
    underline: bool,
    strikethrough: bool,
}

struct InlineParagraph {
    text: String,
    spans: Vec<InlineSpan>,
    align: TextAlignMode,
    nowrap: bool,
    preserve_trailing_ws: bool,
    layout: Option<Layout<TextBrush>>,
    last_break_width: Option<f32>,
}

enum LayoutNodeContext {
    Element {
        dom_id: NodeId,
        kind: LayoutBoxKind,
        link_href: Option<String>,
        intrinsic_size: Option<(f32, f32)>,
        aspect_ratio: Option<f32>,
    },
    Pseudo {
        dom_id: NodeId,
        is_before: bool,
        link_href: Option<String>,
    },
    InlineText(InlineParagraph),
}

struct CalcTaffyNode<NodeContext> {
    style: taffy::Style,
    context: Option<NodeContext>,
    children: Vec<taffy::NodeId>,
    unrounded_layout: taffy::Layout,
    final_layout: taffy::Layout,
    hoisted_children: Vec<taffy::NodeId>,
    cache: taffy::Cache,
    detailed_layout_info: taffy::DetailedLayoutInfo,
}

impl<NodeContext> CalcTaffyNode<NodeContext> {
    fn new(style: taffy::Style, context: Option<NodeContext>, children: Vec<taffy::NodeId>) -> Self {
        Self {
            style,
            context,
            children,
            unrounded_layout: taffy::Layout::new(),
            final_layout: taffy::Layout::new(),
            hoisted_children: Vec::new(),
            cache: taffy::Cache::new(),
            detailed_layout_info: taffy::DetailedLayoutInfo::None,
        }
    }
}

struct CalcTaffyTree<NodeContext> {
    nodes: Vec<CalcTaffyNode<NodeContext>>,
}

impl<NodeContext> CalcTaffyTree<NodeContext> {
    fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    fn new_leaf(&mut self, style: taffy::Style) -> Result<taffy::NodeId, ()> {
        let id = taffy::NodeId::from(self.nodes.len());
        self.nodes.push(CalcTaffyNode::new(style, None, Vec::new()));
        Ok(id)
    }

    fn new_leaf_with_context(
        &mut self,
        style: taffy::Style,
        context: NodeContext,
    ) -> Result<taffy::NodeId, ()> {
        let id = taffy::NodeId::from(self.nodes.len());
        self.nodes.push(CalcTaffyNode::new(style, Some(context), Vec::new()));
        Ok(id)
    }

    fn new_with_children(
        &mut self,
        style: taffy::Style,
        children: &[taffy::NodeId],
    ) -> Result<taffy::NodeId, ()> {
        let id = taffy::NodeId::from(self.nodes.len());
        self.nodes.push(CalcTaffyNode::new(style, None, children.to_vec()));
        Ok(id)
    }

    fn set_node_context(
        &mut self,
        id: taffy::NodeId,
        context: Option<NodeContext>,
    ) -> Result<(), ()> {
        let idx: usize = id.into();
        if let Some(node) = self.nodes.get_mut(idx) {
            node.context = context;
            Ok(())
        } else {
            Err(())
        }
    }

    fn get_node_context(&self, id: taffy::NodeId) -> Option<&NodeContext> {
        let idx: usize = id.into();
        self.nodes.get(idx).and_then(|n| n.context.as_ref())
    }

    fn get_node_context_mut(&mut self, id: taffy::NodeId) -> Option<&mut NodeContext> {
        let idx: usize = id.into();
        self.nodes.get_mut(idx).and_then(|n| n.context.as_mut())
    }

    fn style(&self, id: taffy::NodeId) -> Result<&taffy::Style, ()> {
        let idx: usize = id.into();
        self.nodes.get(idx).map(|n| &n.style).ok_or(())
    }

    fn set_style(&mut self, id: taffy::NodeId, style: taffy::Style) -> Result<(), ()> {
        let idx: usize = id.into();
        if let Some(node) = self.nodes.get_mut(idx) {
            node.style = style;
            Ok(())
        } else {
            Err(())
        }
    }

    fn layout(&self, id: taffy::NodeId) -> Result<&taffy::Layout, ()> {
        let idx: usize = id.into();
        self.nodes.get(idx).map(|n| &n.final_layout).ok_or(())
    }

    fn children(&self, id: taffy::NodeId) -> Result<Vec<taffy::NodeId>, ()> {
        let idx: usize = id.into();
        self.nodes.get(idx).map(|n| n.children.clone()).ok_or(())
    }

    fn compute_layout_with_measure<MeasureFunction>(
        &mut self,
        root: taffy::NodeId,
        available_space: Size<AvailableSpace>,
        measure_function: MeasureFunction,
    ) -> Result<(), ()>
    where
        MeasureFunction:
            FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
    {
        let mut view = CalcTaffyView {
            tree: self,
            measure_function,
        };
        taffy::compute_root_layout(&mut view, root, available_space);
        taffy::round_layout(&mut view, root);
        Ok(())
    }
}

struct CalcTaffyView<'t, NodeContext, MeasureFunction> {
    tree: &'t mut CalcTaffyTree<NodeContext>,
    measure_function: MeasureFunction,
}

impl<NodeContext, MeasureFunction> CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    fn compute_child_layout_inner(
        &mut self,
        node_id: taffy::NodeId,
        inputs: taffy::LayoutInput,
        block_ctx: Option<&mut taffy::BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        if inputs.run_mode == taffy::RunMode::PerformHiddenLayout {
            self.tree.nodes[usize::from(node_id)].final_layout = taffy::Layout::with_order(0);
            return taffy::compute_hidden_layout(self, node_id);
        }

        taffy::compute_cached_layout(self, node_id, inputs, |tree, node_id, inputs| {
            let idx = usize::from(node_id);
            let display_mode = tree.tree.nodes[idx].style.display;
            let has_children = !tree.tree.nodes[idx].children.is_empty();

            let mut output = match (display_mode, has_children) {
                (taffy::Display::None, _) => taffy::compute_hidden_layout(tree, node_id),
                (taffy::Display::Block, true) => {
                    taffy::compute_block_layout(tree, node_id, inputs, block_ctx)
                }
                (taffy::Display::FlowRoot, true) => {
                    taffy::compute_block_layout(tree, node_id, inputs, None)
                }
                (taffy::Display::Flex, true) => taffy::compute_flexbox_layout(tree, node_id, inputs),
                (taffy::Display::Grid, true) => taffy::compute_grid_layout(tree, node_id, inputs),
                (_, false) => {
                    let node = &mut tree.tree.nodes[idx];
                    (tree.measure_function)(inputs, node_id, node.context.as_mut(), &node.style)
                }
                #[allow(unreachable_patterns)]
                (_, true) => taffy::compute_block_layout(tree, node_id, inputs, block_ctx),
            };

            if inputs.run_mode == taffy::RunMode::PerformLayout {
                taffy::compute_oof_layout(tree, node_id, &mut output);
            }

            output
        })
    }
}

impl<NodeContext, MeasureFunction> taffy::TraversePartialTree
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    type ChildIter<'a>
        = std::iter::Copied<std::slice::Iter<'a, taffy::NodeId>>
    where
        Self: 'a;

    fn child_ids(&self, parent_node_id: taffy::NodeId) -> Self::ChildIter<'_> {
        self.tree.nodes[usize::from(parent_node_id)]
            .children
            .iter()
            .copied()
    }

    fn child_count(&self, parent_node_id: taffy::NodeId) -> usize {
        self.tree.nodes[usize::from(parent_node_id)].children.len()
    }

    fn get_child_id(&self, parent_node_id: taffy::NodeId, child_index: usize) -> taffy::NodeId {
        self.tree.nodes[usize::from(parent_node_id)].children[child_index]
    }
}

impl<NodeContext, MeasureFunction> taffy::TraverseTree
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
}

impl<NodeContext, MeasureFunction> taffy::LayoutPartialTree
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    type CoreContainerStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;
    type CustomIdent = String;

    fn get_core_container_style(&self, node_id: taffy::NodeId) -> Self::CoreContainerStyle<'_> {
        &self.tree.nodes[usize::from(node_id)].style
    }

    fn set_unrounded_layout(&mut self, node_id: taffy::NodeId, layout: &taffy::Layout) {
        self.tree.nodes[usize::from(node_id)].unrounded_layout = *layout;
    }

    fn resolve_calc_value(&self, val: taffy::CalcHandle, basis: f32) -> f32 {
        stylo_taffy::convert::resolve_calc_value(val, basis)
    }

    fn compute_child_layout(
        &mut self,
        node_id: taffy::NodeId,
        inputs: taffy::LayoutInput,
    ) -> taffy::LayoutOutput {
        self.compute_child_layout_inner(node_id, inputs, None)
    }
}

impl<NodeContext, MeasureFunction> taffy::LayoutContainingBlock
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    type OofItemStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;

    fn get_oof_item_style(&self, node_id: taffy::NodeId) -> Self::OofItemStyle<'_> {
        &self.tree.nodes[usize::from(node_id)].style
    }

    fn clear_hoisted_children(&mut self, node_id: taffy::NodeId) {
        self.tree.nodes[usize::from(node_id)]
            .hoisted_children
            .clear();
    }

    fn add_hoisted_children(&mut self, node_id: taffy::NodeId, hoisted: &[taffy::NodeId]) {
        self.tree.nodes[usize::from(node_id)]
            .hoisted_children
            .extend_from_slice(hoisted);
    }

    fn get_detailed_layout_info(&self, node_id: taffy::NodeId) -> &taffy::DetailedLayoutInfo {
        &self.tree.nodes[usize::from(node_id)].detailed_layout_info
    }
}

impl<NodeContext, MeasureFunction> taffy::CacheTree
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    fn cache_get(&self, node_id: taffy::NodeId, input: &taffy::LayoutInput) -> Option<taffy::LayoutOutput> {
        self.tree.nodes[usize::from(node_id)].cache.get(input)
    }

    fn cache_store(
        &mut self,
        node_id: taffy::NodeId,
        input: &taffy::LayoutInput,
        layout_output: taffy::LayoutOutput,
    ) {
        self.tree.nodes[usize::from(node_id)]
            .cache
            .store(input, layout_output);
    }

    fn cache_clear(&mut self, node_id: taffy::NodeId) {
        self.tree.nodes[usize::from(node_id)].cache.clear();
    }
}

impl<NodeContext, MeasureFunction> taffy::LayoutBlockContainer
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    type BlockContainerStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;
    type BlockItemStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;

    fn get_block_container_style(&self, node_id: taffy::NodeId) -> Self::BlockContainerStyle<'_> {
        &self.tree.nodes[usize::from(node_id)].style
    }

    fn get_block_child_style(&self, child_node_id: taffy::NodeId) -> Self::BlockItemStyle<'_> {
        &self.tree.nodes[usize::from(child_node_id)].style
    }

    fn compute_block_child_layout(
        &mut self,
        node_id: taffy::NodeId,
        inputs: taffy::LayoutInput,
        block_ctx: Option<&mut taffy::BlockContext<'_>>,
    ) -> taffy::LayoutOutput {
        self.compute_child_layout_inner(node_id, inputs, block_ctx)
    }
}

impl<NodeContext, MeasureFunction> taffy::LayoutFlexboxContainer
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    type FlexboxContainerStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;

    fn get_flexbox_container_style(
        &self,
        node_id: taffy::NodeId,
    ) -> Self::FlexboxContainerStyle<'_> {
        &self.tree.nodes[usize::from(node_id)].style
    }

    fn get_flexbox_child_style(&self, child_node_id: taffy::NodeId) -> Self::FlexboxItemStyle<'_> {
        &self.tree.nodes[usize::from(child_node_id)].style
    }
}

impl<NodeContext, MeasureFunction> taffy::LayoutGridContainer
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    type GridContainerStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a taffy::Style
    where
        Self: 'a;

    fn get_grid_container_style(&self, node_id: taffy::NodeId) -> Self::GridContainerStyle<'_> {
        &self.tree.nodes[usize::from(node_id)].style
    }

    fn get_grid_child_style(&self, child_node_id: taffy::NodeId) -> Self::GridItemStyle<'_> {
        &self.tree.nodes[usize::from(child_node_id)].style
    }

    fn set_detailed_grid_info(
        &mut self,
        node_id: taffy::NodeId,
        detailed_grid_info: taffy::DetailedGridInfo,
    ) {
        self.tree.nodes[usize::from(node_id)].detailed_layout_info =
            taffy::DetailedLayoutInfo::Grid(Box::new(detailed_grid_info));
    }
}

impl<NodeContext, MeasureFunction> taffy::RoundTree
    for CalcTaffyView<'_, NodeContext, MeasureFunction>
where
    MeasureFunction:
        FnMut(taffy::LayoutInput, taffy::NodeId, Option<&mut NodeContext>, &taffy::Style) -> taffy::LayoutOutput,
{
    fn get_unrounded_layout(&self, node: taffy::NodeId) -> taffy::Layout {
        self.tree.nodes[usize::from(node)].unrounded_layout
    }

    fn set_final_layout(&mut self, node_id: taffy::NodeId, layout: &taffy::Layout) {
        self.tree.nodes[usize::from(node_id)].final_layout = *layout;
    }

    fn is_out_of_flow(&self, node_id: taffy::NodeId) -> bool {
        let node = &self.tree.nodes[usize::from(node_id)];
        node.style.position.is_out_of_flow() && node.style.display != taffy::Display::None
    }

    fn hoisted_child_count(&self, node_id: taffy::NodeId) -> usize {
        self.tree.nodes[usize::from(node_id)].hoisted_children.len()
    }

    fn get_hoisted_child_id(&self, node_id: taffy::NodeId, index: usize) -> taffy::NodeId {
        self.tree.nodes[usize::from(node_id)].hoisted_children[index]
    }
}

pub struct LayoutEngine {
    font_cx: FontContext,
    layout_cx: LayoutContext<TextBrush>,
}

impl Default for LayoutEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutEngine {
    pub fn new() -> Self {
        Self {
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
        }
    }

    pub fn register_font_bytes(&mut self, bytes: Vec<u8>) {
        self.register_webfont_bytes(&bytes, None);
    }

    pub fn register_webfont_bytes(
        &mut self,
        bytes: &[u8],
        desc: Option<&WebFontDescriptor>,
    ) -> bool {
        borgor_fonts::register_webfont_into_collection(&mut self.font_cx.collection, bytes, desc)
    }

    pub fn compute_layout(
        &mut self,
        doc: &Document,
        styled: &StyledDocument,
        media_sizes: &HashMap<String, (f32, f32)>,
        viewport_w: f32,
        viewport_h: f32,
    ) -> LayoutDocument {
        let vw = viewport_w.max(64.0);
        let vh = viewport_h.max(64.0);
        let mut taffy: CalcTaffyTree<LayoutNodeContext> = CalcTaffyTree::new();

        let root_el = find_root_element(doc);
        let taffy_root = if let Some(root_id) = root_el {
            build_taffy_element(
                doc,
                styled,
                media_sizes,
                root_id,
                None,
                &mut taffy,
                &mut self.font_cx,
                &mut self.layout_cx,
            )
            .unwrap_or_else(|| taffy.new_leaf(taffy::Style::default()).unwrap())
        } else {
            taffy.new_leaf(taffy::Style::default()).unwrap()
        };

        // CSS Initial Containing Block: resolve percentage heights on <html> (and
        // direct <body> child when <html> has auto height) against viewport height `vh`
        // so full-viewport web apps (`html, body, #root { height: 100%; overflow: hidden }`)
        // do not collapse to 0px under MaxContent scrollable layout.
        let resolve_pct_h = |raw: taffy::CompactLength| -> Option<f32> {
            if raw.tag() == taffy::CompactLength::PERCENT_TAG {
                Some(vh * raw.value())
            } else {
                None
            }
        };
        if let Ok(mut root_st) = taffy.style(taffy_root).cloned() {
            let mut root_changed = false;
            if let Some(h) = resolve_pct_h(root_st.size.height.into_raw()) {
                root_st.size.height = taffy::Dimension::length(h);
                root_changed = true;
            }
            if let Some(h) = resolve_pct_h(root_st.min_size.height.into_raw()) {
                root_st.min_size.height = taffy::LengthPercentageAuto::length(h);
                root_changed = true;
            }
            if root_changed {
                let _ = taffy.set_style(taffy_root, root_st);
            } else if root_st.size.height == taffy::Dimension::AUTO
                && let Ok(root_children) = taffy.children(taffy_root)
            {
                for cid in root_children {
                    if let Ok(mut cst) = taffy.style(cid).cloned() {
                        let mut c_changed = false;
                        if let Some(h) = resolve_pct_h(cst.size.height.into_raw()) {
                            cst.size.height = taffy::Dimension::length(h);
                            c_changed = true;
                        }
                        if let Some(h) = resolve_pct_h(cst.min_size.height.into_raw()) {
                            cst.min_size.height = taffy::LengthPercentageAuto::length(h);
                            c_changed = true;
                        }
                        if c_changed {
                            let _ = taffy.set_style(cid, cst);
                        }
                    }
                }
            }
        }

        let _ = taffy.compute_layout_with_measure(
            taffy_root,
            Size {
                width: AvailableSpace::Definite(vw),
                height: AvailableSpace::MaxContent,
            },
            |inputs, _taffy_id, node_context, style| {
                taffy::compute_leaf_layout(
                    inputs,
                    style,
                    stylo_taffy::convert::resolve_calc_value,
                    |known_dimensions, available_space| {
                        measure_leaf(
                            known_dimensions,
                            available_space,
                            node_context,
                            &mut self.font_cx,
                            &mut self.layout_cx,
                        )
                    },
                )
            },
        );

        let mut out = LayoutDocument {
            viewport_width: vw,
            viewport_height: vh,
            content_width: vw,
            content_height: vh,
            root_bg: styled.root_bg,
            fonts: Vec::new(),
            boxes: Vec::new(),
            text_runs: Vec::new(),
            hit_regions: Vec::new(),
            node_rects: HashMap::new(),
        };
        let mut font_map: HashMap<(u64, u32), usize> = HashMap::new();

        let mut next_order = 0u32;
        collect_layout_results(
            doc,
            &mut taffy,
            taffy_root,
            0.0,
            0.0,
            None,
            false,
            false,
            1.0,
            0,
            None,
            &[],
            styled,
            &mut self.font_cx,
            &mut self.layout_cx,
            &mut font_map,
            &mut next_order,
            &mut out,
        );

        out.boxes.sort_by_key(|b| (b.z_index, b.paint_order));
        out.text_runs.sort_by_key(|t| (t.z_index, t.paint_order));

        let mut max_w = vw;
        let mut max_h = vh;
        for bx in &out.boxes {
            max_w = max_w.max(bx.rect.x + bx.rect.width);
            max_h = max_h.max(bx.rect.y + bx.rect.height);
        }
        for tr in &out.text_runs {
            max_w = max_w.max(tr.bounds.x + tr.bounds.width);
            max_h = max_h.max(tr.bounds.y + tr.bounds.height);
        }
        out.content_width = max_w;
        out.content_height = max_h;
        out
    }
}

impl LayoutDocument {
    pub fn build(
        doc: &Document,
        styled: &StyledDocument,
        media_sizes: &HashMap<String, (f32, f32)>,
        viewport_w: f32,
        viewport_h: f32,
    ) -> Self {
        let mut engine = LayoutEngine::new();
        engine.compute_layout(doc, styled, media_sizes, viewport_w, viewport_h)
    }

    pub fn build_with_fonts(
        doc: &Document,
        styled: &StyledDocument,
        media_sizes: &HashMap<String, (f32, f32)>,
        custom_fonts: &[Vec<u8>],
        viewport_w: f32,
        viewport_h: f32,
    ) -> Self {
        let mut engine = LayoutEngine::new();
        for f in custom_fonts {
            engine.register_font_bytes(f.clone());
        }
        engine.compute_layout(doc, styled, media_sizes, viewport_w, viewport_h)
    }

    pub fn hit_test(&self, doc_x: f32, doc_y: f32) -> Option<&HitRegion> {
        self.hit_regions
            .iter()
            .rev()
            .find(|r| r.rect.contains(doc_x, doc_y))
    }

    pub fn scroll_clamp(&self, sx: f32, sy: f32) -> (f32, f32) {
        let max_x = (self.content_width - self.viewport_width).max(0.0);
        let max_y = (self.content_height - self.viewport_height).max(0.0);
        (sx.clamp(0.0, max_x), sy.clamp(0.0, max_y))
    }

    pub fn find_text_matches(&self, query: &str) -> Vec<FindMatch> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        for run in &self.text_runs {
            let lower = run.text.to_ascii_lowercase();
            let mut search_from = 0;
            while let Some(pos) = lower[search_from..].find(&needle) {
                let start_byte = search_from + pos;
                let end_byte = start_byte + needle.len();
                let total_chars = run.text.chars().count().max(1) as f32;
                let start_chars = run.text[..start_byte].chars().count() as f32;
                let match_chars = run.text[start_byte..end_byte].chars().count().max(1) as f32;
                let frac_x = start_chars / total_chars;
                let frac_w = match_chars / total_chars;
                let rx = run.bounds.x + run.bounds.width * frac_x;
                let rw = (run.bounds.width * frac_w).max(8.0);
                matches.push(FindMatch {
                    rect: LayoutRect::new(rx, run.bounds.y, rw, run.bounds.height),
                    snippet: run.text[start_byte..end_byte].to_string(),
                });
                search_from = end_byte;
            }
        }
        matches
    }

    /// Extract selected plain text and highlight rectangles between two document points.
    pub fn extract_text_range(
        &self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
    ) -> (String, Vec<LayoutRect>) {
        let ((sx, sy), (ex, ey)) = if (y1 < y0) || ((y1 - y0).abs() < 6.0 && x1 < x0) {
            ((x1, y1), (x0, y0))
        } else {
            ((x0, y0), (x1, y1))
        };
        let mut runs: Vec<&PositionedTextRun> = self
            .text_runs
            .iter()
            .filter(|r| !r.text.is_empty() && !r.glyphs.is_empty())
            .collect();
        runs.sort_by(|a, b| {
            a.bounds
                .y
                .partial_cmp(&b.bounds.y)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| {
                    a.bounds
                        .x
                        .partial_cmp(&b.bounds.x)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
        });

        let mut text_out = String::new();
        let mut rects = Vec::new();
        let mut prev_y: Option<f32> = None;

        for run in runs {
            let cy = run.bounds.y + run.bounds.height * 0.5;
            if run.bounds.y + run.bounds.height < sy - 2.0 || run.bounds.y > ey + 2.0 {
                continue;
            }
            let same_top = (run.bounds.y - sy).abs() < run.bounds.height * 0.6
                || (sy >= run.bounds.y && sy <= run.bounds.y + run.bounds.height);
            let same_bot = (run.bounds.y - ey).abs() < run.bounds.height * 0.6
                || (ey >= run.bounds.y && ey <= run.bounds.y + run.bounds.height);

            let min_x = if same_top { sx } else { f32::NEG_INFINITY };
            let max_x = if same_bot { ex } else { f32::INFINITY };
            if same_top && same_bot && (run.bounds.x + run.bounds.width < min_x || run.bounds.x > max_x) {
                continue;
            }
            if run.bounds.x + run.bounds.width < min_x || run.bounds.x > max_x {
                continue;
            }

            let left = run.bounds.x.max(min_x);
            let right = (run.bounds.x + run.bounds.width).min(max_x);
            if right <= left + 1.0 {
                continue;
            }

            let chars: Vec<char> = run.text.chars().collect();
            let total = chars.len().max(1) as f32;
            let f0 = ((left - run.bounds.x) / run.bounds.width.max(1.0)).clamp(0.0, 1.0);
            let f1 = ((right - run.bounds.x) / run.bounds.width.max(1.0)).clamp(0.0, 1.0);
            let i0 = (f0 * total).floor() as usize;
            let i1 = (f1 * total).ceil().min(total) as usize;
            if i1 <= i0 {
                continue;
            }
            let slice: String = chars[i0..i1].iter().collect();
            if slice.trim().is_empty() && slice.is_empty() {
                continue;
            }
            if let Some(py) = prev_y {
                if (cy - py).abs() > run.bounds.height * 0.7 {
                    text_out.push('\n');
                } else if !text_out.ends_with(' ') && !slice.starts_with(' ') {
                    text_out.push(' ');
                }
            }
            prev_y = Some(cy);
            text_out.push_str(&slice);
            rects.push(LayoutRect::new(left, run.bounds.y, right - left, run.bounds.height));
        }

        (text_out.trim().to_string(), rects)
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

fn resolve_element_href(doc: &Document, id: NodeId, inherited_href: Option<&str>) -> Option<String> {
    if let Some(el) = doc.node(id).as_element()
        && (el.tag_name == "a" || el.tag_name == "area")
        && let Some(raw) = el.get_attr("href")
        && !raw.trim().is_empty()
    {
        return doc.ancestor_href(id).or_else(|| Some(raw.trim().to_string()));
    }
    inherited_href.map(str::to_string)
}

#[allow(clippy::too_many_arguments)]
fn build_taffy_element(
    doc: &Document,
    styled: &StyledDocument,
    media_sizes: &HashMap<String, (f32, f32)>,
    el_id: NodeId,
    inherited_href: Option<&str>,
    taffy: &mut CalcTaffyTree<LayoutNodeContext>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<TextBrush>,
) -> Option<taffy::NodeId> {
    let style_ref = styled.get(el_id)?;
    if style_ref.is_display_none() || style_ref.is_visually_clipped() {
        return None;
    }

    let el = doc.node(el_id).as_element()?;
    if el.tag_name == "noscript" {
        return None;
    }
    let link_href = resolve_element_href(doc, el_id, inherited_href);

    if is_replaced_or_form(doc, el_id, el.tag_name.as_str()) {
        return Some(build_replaced_taffy_node(
            doc,
            styled,
            media_sizes,
            el_id,
            style_ref,
            link_href,
            taffy,
            font_cx,
            layout_cx,
        ));
    }

    let mut taffy_style = atom_style_to_taffy_style(&style_ref.taffy);
    if el.tag_name == "html" && taffy_style.size.width == taffy::Dimension::AUTO {
        taffy_style.size.width = taffy::Dimension::percent(1.0);
    }

    if style_ref.is_table() {
        if doc
            .node(el_id)
            .parent
            .and_then(|pid| styled.get(pid))
            .is_some_and(|ps| ps.text_align_mode() == TextAlignMode::Center)
            && taffy_style.margin.left == taffy::LengthPercentageAuto::length(0.0)
            && taffy_style.margin.right == taffy::LengthPercentageAuto::length(0.0)
        {
            taffy_style.margin.left = taffy::LengthPercentageAuto::AUTO;
            taffy_style.margin.right = taffy::LengthPercentageAuto::AUTO;
        }
        return build_taffy_table(
            doc,
            styled,
            media_sizes,
            el_id,
            style_ref,
            taffy_style,
            link_href,
            taffy,
            font_cx,
            layout_cx,
        );
    }

    let is_flex_or_grid = matches!(
        taffy_style.display,
        taffy::Display::Flex | taffy::Display::Grid | taffy::Display::GridLanes
    );

    if el.tag_name == "button"
        && matches!(
            taffy_style.display,
            taffy::Display::Block | taffy::Display::FlowRoot
        )
    {
        taffy_style.display = taffy::Display::Flex;
        taffy_style.flex_direction = taffy::FlexDirection::Row;
        if taffy_style.align_items == taffy::AlignItems::NORMAL {
            taffy_style.align_items = taffy::AlignItems::CENTER;
        }
        if taffy_style.justify_content == taffy::JustifyContent::NORMAL {
            taffy_style.justify_content = taffy::JustifyContent::CENTER;
        }
    } else if style_ref.is_inline_block()
        && matches!(
            taffy_style.display,
            taffy::Display::Block | taffy::Display::FlowRoot
        )
        && taffy_style.size.width == taffy::Dimension::AUTO
    {
        // Emulate CSS shrink-to-fit sizing for `display: inline-block; width: auto`.
        taffy_style.display = taffy::Display::Flex;
        taffy_style.flex_direction = taffy::FlexDirection::Column;
    }

    let container_text_align = style_ref.text_align_mode();
    let row_justify = match container_text_align {
        TextAlignMode::Center => taffy::JustifyContent::CENTER,
        TextAlignMode::Right => taffy::JustifyContent::FLEX_END,
        _ => taffy::JustifyContent::NORMAL,
    };

    let row_nowrap = style_ref.white_space_nowrap();

    let mut built_blocks: Vec<(taffy::NodeId, taffy::Float, taffy::Clear)> = Vec::new();
    let mut inline_buf = InlineAccumulator::new(style_ref);
    let mut inline_row_items: Vec<taffy::NodeId> = Vec::new();
    let mut inline_row_has_shrink_ib = false;

    let flush_inline_to_row = |buf: &mut InlineAccumulator,
                               row_items: &mut Vec<taffy::NodeId>,
                               taffy: &mut CalcTaffyTree<LayoutNodeContext>,
                               trim_blank: bool,
                               keep_trailing_ws: bool| {
        if let Some(para) = buf.take_paragraph_ex(keep_trailing_ws) {
            if trim_blank && para.text.trim().is_empty() {
                return;
            }
            let pstyle = taffy::Style {
                display: taffy::Display::Block,
                flex_shrink: 1.0,
                ..Default::default()
            };
            if let Ok(leaf) = taffy.new_leaf_with_context(pstyle, LayoutNodeContext::InlineText(para)) {
                row_items.push(leaf);
            }
        }
    };

    let flush_inline_row = |buf: &mut InlineAccumulator,
                            row_items: &mut Vec<taffy::NodeId>,
                            row_has_shrink_ib: &mut bool,
                            blocks: &mut Vec<(taffy::NodeId, taffy::Float, taffy::Clear)>,
                            taffy: &mut CalcTaffyTree<LayoutNodeContext>| {
        if row_items.is_empty() {
            *row_has_shrink_ib = false;
            buf.preserve_leading_ws = false;
            if let Some(para) = buf.take_paragraph() {
                let pstyle = taffy::Style {
                    display: taffy::Display::Block,
                    ..Default::default()
                };
                if let Ok(leaf) =
                    taffy.new_leaf_with_context(pstyle, LayoutNodeContext::InlineText(para))
                {
                    blocks.push((leaf, taffy::Float::None, taffy::Clear::None));
                }
            }
            return;
        }
        flush_inline_to_row(buf, row_items, taffy, true, false);
        buf.preserve_leading_ws = false;
        let has_shrink_ib = *row_has_shrink_ib;
        *row_has_shrink_ib = false;
        if row_items.len() == 1 && row_justify == taffy::JustifyContent::NORMAL && !has_shrink_ib {
            blocks.push((row_items.remove(0), taffy::Float::None, taffy::Clear::None));
        } else {
            let row_style = taffy::Style {
                display: taffy::Display::Flex,
                flex_direction: taffy::FlexDirection::Row,
                flex_wrap: if row_nowrap {
                    taffy::FlexWrap::NoWrap
                } else {
                    taffy::FlexWrap::Wrap
                },
                align_items: if has_shrink_ib && row_items.len() == 1 {
                    taffy::AlignItems::FLEX_START
                } else {
                    taffy::AlignItems::CENTER
                },
                justify_content: row_justify,
                ..Default::default()
            };
            let items = std::mem::take(row_items);
            if let Ok(row_nid) = taffy.new_with_children(row_style, &items) {
                blocks.push((row_nid, taffy::Float::None, taffy::Clear::None));
            }
        }
    };

    let push_pseudo = |pseudo: &ResolvedPseudoStyle,
                       is_before: bool,
                       buf: &mut InlineAccumulator,
                       row_items: &mut Vec<taffy::NodeId>,
                       row_has_shrink_ib: &mut bool,
                       blocks: &mut Vec<(taffy::NodeId, taffy::Float, taffy::Clear)>,
                       taffy: &mut CalcTaffyTree<LayoutNodeContext>| {
        if pseudo.style.is_display_none() || pseudo.style.is_visually_clipped() {
            return;
        }
        let is_plain_inline_text = !is_flex_or_grid
            && pseudo.style.float_side() == taffy::Float::None
            && pseudo.style.is_inline()
            && !pseudo.style.is_inline_block()
            && pseudo.style.taffy.position != taffy::Position::Absolute
            && !pseudo_needs_box(pseudo);
        if is_plain_inline_text {
            push_pseudo_inline_text(pseudo, el_id, link_href.as_deref(), buf);
        } else if !is_flex_or_grid
            && pseudo.style.float_side() == taffy::Float::None
            && (pseudo.style.is_inline_block() || pseudo.style.is_inline())
            && pseudo.style.taffy.position != taffy::Position::Absolute
        {
            let row_empty = row_items.is_empty();
            flush_inline_to_row(buf, row_items, taffy, row_empty, true);
            if let Some(pid) =
                build_pseudo_taffy_node(pseudo, el_id, is_before, link_href.clone(), taffy)
            {
                if pseudo.style.is_inline_block()
                    && pseudo.style.taffy.size.width == taffy::Dimension::AUTO
                {
                    *row_has_shrink_ib = true;
                }
                row_items.push(pid);
                buf.preserve_leading_ws = true;
            }
        } else {
            flush_inline_row(buf, row_items, row_has_shrink_ib, blocks, taffy);
            if let Some(pid) =
                build_pseudo_taffy_node(pseudo, el_id, is_before, link_href.clone(), taffy)
            {
                blocks.push((pid, pseudo.style.float_side(), pseudo.style.clear_side()));
            }
        }
    };

    if let Some(before) = style_ref.before.as_deref() {
        push_pseudo(
            before,
            true,
            &mut inline_buf,
            &mut inline_row_items,
            &mut inline_row_has_shrink_ib,
            &mut built_blocks,
            taffy,
        );
    }

    let raw_children = collect_effective_children(doc, styled, el_id);
    for (child_id, effective_parent_style) in raw_children {
        match &doc.node(child_id).kind {
            NodeKind::Text(raw_text) => {
                let p_style = styled.get(effective_parent_style).unwrap_or(style_ref);
                if p_style.visibility_hidden()
                    || p_style.font_size_raw_px() <= 0.5
                    || p_style.is_visually_clipped()
                {
                    continue;
                }
                let processed = process_text_for_style(raw_text, p_style);
                if processed.is_empty() {
                    continue;
                }
                if is_flex_or_grid {
                    if processed.trim().is_empty() {
                        continue;
                    }
                    let mut single = InlineAccumulator::new(p_style);
                    single.push_text(&processed, el_id, p_style, link_href.as_deref());
                    if let Some(para) = single.take_paragraph()
                        && let Ok(leaf) = taffy.new_leaf_with_context(
                            taffy::Style::default(),
                            LayoutNodeContext::InlineText(para),
                        )
                    {
                        built_blocks.push((leaf, taffy::Float::None, taffy::Clear::None));
                    }
                } else {
                    inline_buf.push_text(&processed, el_id, p_style, link_href.as_deref());
                }
            }
            NodeKind::Element(cel) => {
                if cel.tag_name == "noscript" {
                    continue;
                }
                let Some(cstyle) = styled.get(child_id) else {
                    continue;
                };
                if cstyle.is_display_none() {
                    continue;
                }
                let child_href = resolve_element_href(doc, child_id, link_href.as_deref());

                if cel.tag_name == "br" {
                    if !is_flex_or_grid {
                        if !inline_row_items.is_empty() {
                            flush_inline_row(
                                &mut inline_buf,
                                &mut inline_row_items,
                                &mut inline_row_has_shrink_ib,
                                &mut built_blocks,
                                taffy,
                            );
                        } else {
                            inline_buf.push_text("\n", child_id, cstyle, child_href.as_deref());
                        }
                    }
                    continue;
                }

                let treat_as_inline_text = !is_flex_or_grid
                    && cstyle.float_side() == taffy::Float::None
                    && cstyle.is_inline()
                    && !cstyle.is_inline_block()
                    && !has_box_pseudo(cstyle)
                    && !is_replaced_or_form(doc, child_id, cel.tag_name.as_str())
                    && !has_non_inline_descendant(doc, styled, child_id);

                if treat_as_inline_text {
                    collect_inline_element_spans(
                        doc,
                        styled,
                        child_id,
                        child_href.as_deref(),
                        &mut inline_buf,
                    );
                } else if !is_flex_or_grid
                    && cstyle.float_side() == taffy::Float::None
                    && (cstyle.is_inline_block() || cstyle.is_inline())
                {
                    let row_empty = inline_row_items.is_empty();
                    flush_inline_to_row(
                        &mut inline_buf,
                        &mut inline_row_items,
                        taffy,
                        row_empty,
                        true,
                    );
                    if let Some(cid) = build_taffy_element(
                        doc,
                        styled,
                        media_sizes,
                        child_id,
                        link_href.as_deref(),
                        taffy,
                        font_cx,
                        layout_cx,
                    ) {
                        if cstyle.is_inline_block()
                            && cstyle.taffy.size.width == taffy::Dimension::AUTO
                        {
                            inline_row_has_shrink_ib = true;
                        }
                        inline_row_items.push(cid);
                        inline_buf.preserve_leading_ws = true;
                    }
                } else {
                    flush_inline_row(
                        &mut inline_buf,
                        &mut inline_row_items,
                        &mut inline_row_has_shrink_ib,
                        &mut built_blocks,
                        taffy,
                    );
                    if let Some(cid) = build_taffy_element(
                        doc,
                        styled,
                        media_sizes,
                        child_id,
                        link_href.as_deref(),
                        taffy,
                        font_cx,
                        layout_cx,
                    ) {
                        built_blocks.push((cid, cstyle.float_side(), cstyle.clear_side()));
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(after) = style_ref.after.as_deref() {
        push_pseudo(
            after,
            false,
            &mut inline_buf,
            &mut inline_row_items,
            &mut inline_row_has_shrink_ib,
            &mut built_blocks,
            taffy,
        );
    }
    flush_inline_row(
        &mut inline_buf,
        &mut inline_row_items,
        &mut inline_row_has_shrink_ib,
        &mut built_blocks,
        taffy,
    );

    let child_nodes = if !is_flex_or_grid
        && built_blocks.iter().any(|(_, fl, _)| *fl != taffy::Float::None)
    {
        wrap_float_blocks(built_blocks, taffy)
    } else {
        built_blocks.into_iter().map(|(id, _, _)| id).collect()
    };

    let ctx = LayoutNodeContext::Element {
        dom_id: el_id,
        kind: LayoutBoxKind::Container,
        link_href,
        intrinsic_size: None,
        aspect_ratio: None,
    };

    taffy.new_with_children(taffy_style, &child_nodes).ok().inspect(|&nid| {
        let _ = taffy.set_node_context(nid, Some(ctx));
    })
}

#[allow(clippy::too_many_arguments)]
fn build_taffy_table(
    doc: &Document,
    styled: &StyledDocument,
    media_sizes: &HashMap<String, (f32, f32)>,
    el_id: NodeId,
    _style_ref: &ResolvedNodeStyle,
    mut taffy_style: taffy::Style<String>,
    link_href: Option<String>,
    taffy: &mut CalcTaffyTree<LayoutNodeContext>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<TextBrush>,
) -> Option<taffy::NodeId> {
    let mut raw_rows: Vec<(Option<NodeId>, Vec<NodeId>)> = Vec::new();
    let mut orphan_cells: Vec<NodeId> = Vec::new();

    let push_row_group = |group_id: NodeId,
                          raw_rows: &mut Vec<(Option<NodeId>, Vec<NodeId>)>,
                          orphan_cells: &mut Vec<NodeId>| {
        for &cid in &doc.node(group_id).children {
            let Some(cel) = doc.node(cid).as_element() else {
                continue;
            };
            let Some(cstyle) = styled.get(cid) else {
                continue;
            };
            if cstyle.is_display_none() || cel.tag_name == "noscript" {
                continue;
            }
            if cstyle.is_table_row() || cel.tag_name == "tr" {
                let mut cells = Vec::new();
                for &cell_id in &doc.node(cid).children {
                    if let Some(cell_el) = doc.node(cell_id).as_element()
                        && cell_el.tag_name != "noscript"
                        && styled.get(cell_id).is_some_and(|s| !s.is_display_none())
                    {
                        cells.push(cell_id);
                    }
                }
                raw_rows.push((Some(cid), cells));
            } else if cstyle.is_table_cell() || matches!(cel.tag_name.as_str(), "td" | "th") {
                orphan_cells.push(cid);
            }
        }
    };

    for &cid in &doc.node(el_id).children {
        let Some(cel) = doc.node(cid).as_element() else {
            continue;
        };
        let Some(cstyle) = styled.get(cid) else {
            continue;
        };
        if cstyle.is_display_none() || cel.tag_name == "noscript" {
            continue;
        }
        if cstyle.is_table_row_group() || matches!(cel.tag_name.as_str(), "thead" | "tbody" | "tfoot") {
            push_row_group(cid, &mut raw_rows, &mut orphan_cells);
        } else if cstyle.is_table_row() || cel.tag_name == "tr" {
            let mut cells = Vec::new();
            for &cell_id in &doc.node(cid).children {
                if let Some(cell_el) = doc.node(cell_id).as_element()
                    && cell_el.tag_name != "noscript"
                    && styled.get(cell_id).is_some_and(|s| !s.is_display_none())
                {
                    cells.push(cell_id);
                }
            }
            raw_rows.push((Some(cid), cells));
        } else if cstyle.is_table_cell() || matches!(cel.tag_name.as_str(), "td" | "th") {
            orphan_cells.push(cid);
        }
    }
    if !orphan_cells.is_empty() {
        raw_rows.push((None, orphan_cells));
    }

    let mut occupied: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
    let mut max_cols = 1usize;
    struct PlacedCell {
        dom_id: NodeId,
        row: usize,
        col: usize,
        rowspan: usize,
        colspan: usize,
    }
    let mut placed_rows: Vec<(Option<NodeId>, usize, Vec<PlacedCell>)> = Vec::with_capacity(raw_rows.len());

    for (r_idx, (tr_opt, cells)) in raw_rows.into_iter().enumerate() {
        let mut row_cells = Vec::with_capacity(cells.len());
        let mut c_cursor = 0usize;
        for cell_id in cells {
            while occupied.contains(&(r_idx, c_cursor)) {
                c_cursor += 1;
            }
            let el = doc.node(cell_id).as_element();
            let colspan = el
                .and_then(|e| e.get_attr("colspan"))
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(1)
                .clamp(1, 32);
            let rowspan = el
                .and_then(|e| e.get_attr("rowspan"))
                .and_then(|v| v.trim().parse::<usize>().ok())
                .unwrap_or(1)
                .clamp(1, 64);
            for dr in 0..rowspan {
                for dc in 0..colspan {
                    occupied.insert((r_idx + dr, c_cursor + dc));
                }
            }
            max_cols = max_cols.max(c_cursor + colspan);
            row_cells.push(PlacedCell {
                dom_id: cell_id,
                row: r_idx,
                col: c_cursor,
                rowspan,
                colspan,
            });
            c_cursor += colspan;
        }
        placed_rows.push((tr_opt, r_idx, row_cells));
    }

    taffy_style.display = taffy::Display::Grid;
    taffy_style.grid_template_columns = vec![taffy::TrackSizingFunction::AUTO.into(); max_cols];
    taffy_style.grid_template_rows = Vec::new();
    taffy_style.grid_auto_flow = taffy::GridAutoFlow::Row;

    let mut child_nodes = Vec::new();
    for (tr_opt, r_idx, row_cells) in placed_rows {
        if let Some(tr_id) = tr_opt
            && let Some(tr_style) = styled.get(tr_id)
        {
            let has_tr_visual = !tr_style.background_color().is_transparent()
                || tr_style.border_widths().iter().any(|&w| w > 0.0)
                || tr_style.background_linear_gradient().is_some();
            if has_tr_visual {
                let mut bg_style = atom_style_to_taffy_style(&tr_style.taffy);
                bg_style.display = taffy::Display::Block;
                bg_style.grid_row = taffy::Line {
                    start: taffy::GridPlacement::Line(((r_idx + 1) as i16).into()),
                    end: taffy::GridPlacement::Span(1),
                };
                bg_style.grid_column = taffy::Line {
                    start: taffy::GridPlacement::Line(1i16.into()),
                    end: taffy::GridPlacement::Line(((max_cols + 1) as i16).into()),
                };
                let tr_ctx = LayoutNodeContext::Element {
                    dom_id: tr_id,
                    kind: LayoutBoxKind::Container,
                    link_href: resolve_element_href(doc, tr_id, link_href.as_deref()),
                    intrinsic_size: None,
                    aspect_ratio: None,
                };
                if let Ok(tr_nid) = taffy.new_leaf_with_context(bg_style, tr_ctx) {
                    child_nodes.push(tr_nid);
                }
            }
        }

        let cell_parent_href = tr_opt
            .and_then(|tr_id| resolve_element_href(doc, tr_id, link_href.as_deref()))
            .or_else(|| link_href.clone());
        for pc in row_cells {
            if let Some(cid) = build_taffy_element(
                doc,
                styled,
                media_sizes,
                pc.dom_id,
                cell_parent_href.as_deref(),
                taffy,
                font_cx,
                layout_cx,
            ) && let Ok(cur) = taffy.style(cid).cloned()
            {
                let mut next = cur;
                next.grid_row = taffy::Line {
                    start: taffy::GridPlacement::Line(((pc.row + 1) as i16).into()),
                    end: taffy::GridPlacement::Span(pc.rowspan as u16),
                };
                next.grid_column = taffy::Line {
                    start: taffy::GridPlacement::Line(((pc.col + 1) as i16).into()),
                    end: taffy::GridPlacement::Span(pc.colspan as u16),
                };
                let _ = taffy.set_style(cid, next);
                child_nodes.push(cid);
            }
        }
    }

    let ctx = LayoutNodeContext::Element {
        dom_id: el_id,
        kind: LayoutBoxKind::Container,
        link_href,
        intrinsic_size: None,
        aspect_ratio: None,
    };
    taffy.new_with_children(taffy_style, &child_nodes).ok().inspect(|&nid| {
        let _ = taffy.set_node_context(nid, Some(ctx));
    })
}

fn wrap_float_blocks(
    blocks: Vec<(taffy::NodeId, taffy::Float, taffy::Clear)>,
    taffy: &mut CalcTaffyTree<LayoutNodeContext>,
) -> Vec<taffy::NodeId> {
    let mut out = Vec::new();
    let mut left_floats: Vec<taffy::NodeId> = Vec::new();
    let mut right_floats: Vec<taffy::NodeId> = Vec::new();
    let mut flow_nodes: Vec<taffy::NodeId> = Vec::new();

    let flush_group = |left: &mut Vec<taffy::NodeId>,
                       right: &mut Vec<taffy::NodeId>,
                       flow: &mut Vec<taffy::NodeId>,
                       out: &mut Vec<taffy::NodeId>,
                       taffy: &mut CalcTaffyTree<LayoutNodeContext>| {
        if left.is_empty() && right.is_empty() {
            out.append(flow);
            return;
        }
        let mut row_children = Vec::new();
        for &id in left.iter().chain(right.iter()).chain(flow.iter()) {
            if let Ok(mut st) = taffy.style(id).cloned() {
                st.float = taffy::Float::None;
                st.clear = taffy::Clear::None;
                let _ = taffy.set_style(id, st);
            }
        }
        if !left.is_empty() {
            let l_items = std::mem::take(left);
            if l_items.len() == 1 {
                row_children.push(l_items[0]);
            } else if let Ok(row) = taffy.new_with_children(
                taffy::Style {
                    display: taffy::Display::Flex,
                    flex_direction: taffy::FlexDirection::Row,
                    flex_wrap: taffy::FlexWrap::Wrap,
                    align_items: taffy::AlignItems::FLEX_START,
                    flex_shrink: 1.0,
                    ..Default::default()
                },
                &l_items,
            ) {
                row_children.push(row);
            }
        }
        if !flow.is_empty() {
            let f_items = std::mem::take(flow);
            if let Ok(col) = taffy.new_with_children(
                taffy::Style {
                    display: taffy::Display::Flex,
                    flex_direction: taffy::FlexDirection::Column,
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    min_size: taffy::Size {
                        width: taffy::LengthPercentageAuto::length(0.0),
                        height: taffy::LengthPercentageAuto::AUTO,
                    },
                    ..Default::default()
                },
                &f_items,
            ) {
                row_children.push(col);
            }
        }
        if !right.is_empty() {
            let r_items = std::mem::take(right);
            let auto_left = row_children.is_empty() || r_items.len() == 1 && flow.is_empty();
            if r_items.len() == 1 {
                if let Ok(mut st) = taffy.style(r_items[0]).cloned() {
                    if row_children.is_empty() {
                        st.margin.left = taffy::LengthPercentageAuto::AUTO;
                    }
                    st.flex_shrink = 0.0;
                    let _ = taffy.set_style(r_items[0], st);
                }
                row_children.push(r_items[0]);
            } else if let Ok(row) = taffy.new_with_children(
                taffy::Style {
                    display: taffy::Display::Flex,
                    flex_direction: taffy::FlexDirection::Row,
                    flex_wrap: taffy::FlexWrap::Wrap,
                    align_items: taffy::AlignItems::FLEX_START,
                    flex_shrink: 1.0,
                    margin: taffy::Rect {
                        left: if auto_left && row_children.is_empty() {
                            taffy::LengthPercentageAuto::AUTO
                        } else {
                            taffy::LengthPercentageAuto::length(0.0)
                        },
                        ..taffy::Rect::zero()
                    },
                    ..Default::default()
                },
                &r_items,
            ) {
                row_children.push(row);
            }
        }
        if let Ok(row) = taffy.new_with_children(
            taffy::Style {
                display: taffy::Display::Flex,
                flex_direction: taffy::FlexDirection::Row,
                align_items: taffy::AlignItems::FLEX_START,
                size: taffy::Size {
                    width: taffy::Dimension::percent(1.0),
                    height: taffy::Dimension::AUTO,
                },
                ..Default::default()
            },
            &row_children,
        ) {
            out.push(row);
        }
    };

    for (nid, fl, clr) in blocks {
        if clr != taffy::Clear::None {
            flush_group(&mut left_floats, &mut right_floats, &mut flow_nodes, &mut out, taffy);
        }
        match fl {
            taffy::Float::Left => {
                if !flow_nodes.is_empty() {
                    flush_group(&mut left_floats, &mut right_floats, &mut flow_nodes, &mut out, taffy);
                }
                left_floats.push(nid);
            }
            taffy::Float::Right => {
                if !flow_nodes.is_empty() {
                    flush_group(&mut left_floats, &mut right_floats, &mut flow_nodes, &mut out, taffy);
                }
                right_floats.push(nid);
            }
            taffy::Float::None => {
                flow_nodes.push(nid);
            }
        }
    }
    flush_group(&mut left_floats, &mut right_floats, &mut flow_nodes, &mut out, taffy);
    out
}

fn collect_effective_children(
    doc: &Document,
    styled: &StyledDocument,
    container_id: NodeId,
) -> Vec<(NodeId, NodeId)> {
    let mut out = Vec::new();
    for &cid in &doc.node(container_id).children {
        if let Some(cs) = styled.get(cid)
            && cs.is_display_contents()
        {
            out.extend(collect_effective_children(doc, styled, cid));
        } else {
            out.push((cid, container_id));
        }
    }
    out
}

fn has_non_inline_descendant(doc: &Document, styled: &StyledDocument, node_id: NodeId) -> bool {
    for &cid in &doc.node(node_id).children {
        if let Some(cel) = doc.node(cid).as_element() {
            if cel.tag_name == "br" || cel.tag_name == "noscript" {
                continue;
            }
            if is_replaced_or_form(doc, cid, cel.tag_name.as_str()) {
                return true;
            }
            if let Some(cs) = styled.get(cid) {
                if cs.is_display_none() {
                    continue;
                }
                if (!cs.is_inline() && !cs.is_display_contents()) || cs.is_inline_block() {
                    return true;
                }
            }
            if has_non_inline_descendant(doc, styled, cid) {
                return true;
            }
        }
    }
    false
}

fn pseudo_needs_box(pseudo: &ResolvedPseudoStyle) -> bool {
    !pseudo.style.is_inline()
        || pseudo.style.is_inline_block()
        || pseudo.style.taffy.position == taffy::Position::Absolute
        || !pseudo.style.background_color().is_transparent()
        || pseudo.style.background_linear_gradient().is_some()
        || pseudo.style.background_radial_gradient().is_some()
        || pseudo.style.background_image_url().is_some()
        || pseudo.style.border_widths().iter().any(|&w| w > 0.0)
        || pseudo.content_text.is_empty()
}

fn has_box_pseudo(style: &ResolvedNodeStyle) -> bool {
    [style.before.as_deref(), style.after.as_deref()]
        .into_iter()
        .flatten()
        .any(pseudo_needs_box)
}

fn push_pseudo_inline_text(
    pseudo: &ResolvedPseudoStyle,
    owner_id: NodeId,
    href: Option<&str>,
    buf: &mut InlineAccumulator,
) {
    if pseudo.style.is_display_none()
        || pseudo.style.visibility_hidden()
        || pseudo.style.font_size_raw_px() <= 0.5
        || pseudo.style.is_visually_clipped()
        || pseudo.content_text.is_empty()
    {
        return;
    }
    let processed = process_text_for_style(&pseudo.content_text, &pseudo.style);
    if processed.is_empty() {
        return;
    }
    let has_left_gap = pseudo.style.taffy.margin.left.resolve_or_zero(
        None,
        stylo_taffy::convert::resolve_calc_value,
    ) > 1.0;
    let has_right_gap = pseudo.style.taffy.margin.right.resolve_or_zero(
        None,
        stylo_taffy::convert::resolve_calc_value,
    ) > 1.0;
    if has_left_gap || has_right_gap {
        let mut spaced = String::with_capacity(processed.len() + 2);
        if has_left_gap && !processed.starts_with(' ') {
            spaced.push(' ');
        }
        spaced.push_str(&processed);
        if has_right_gap && !processed.ends_with(' ') {
            spaced.push(' ');
        }
        buf.push_text(&spaced, owner_id, &pseudo.style, href);
    } else {
        buf.push_text(&processed, owner_id, &pseudo.style, href);
    }
}

fn build_pseudo_taffy_node(
    pseudo: &ResolvedPseudoStyle,
    dom_id: NodeId,
    is_before: bool,
    link_href: Option<String>,
    taffy: &mut CalcTaffyTree<LayoutNodeContext>,
) -> Option<taffy::NodeId> {
    let taffy_style = atom_style_to_taffy_style(&pseudo.style.taffy);
    let mut children = Vec::new();
    if !pseudo.content_text.is_empty()
        && !pseudo.style.visibility_hidden()
        && pseudo.style.font_size_raw_px() > 0.5
        && !pseudo.style.is_visually_clipped()
    {
        let processed = process_text_for_style(&pseudo.content_text, &pseudo.style);
        if !processed.is_empty() {
            let mut single = InlineAccumulator::new(&pseudo.style);
            single.push_text(&processed, dom_id, &pseudo.style, link_href.as_deref());
            if let Some(para) = single.take_paragraph()
                && let Ok(leaf) = taffy.new_leaf_with_context(
                    taffy::Style {
                        display: taffy::Display::Block,
                        ..Default::default()
                    },
                    LayoutNodeContext::InlineText(para),
                )
            {
                children.push(leaf);
            }
        }
    }
    let ctx = LayoutNodeContext::Pseudo {
        dom_id,
        is_before,
        link_href,
    };
    if children.is_empty() {
        taffy.new_leaf_with_context(taffy_style, ctx).ok()
    } else {
        taffy
            .new_with_children(taffy_style, &children)
            .ok()
            .inspect(|&nid| {
                let _ = taffy.set_node_context(nid, Some(ctx));
            })
    }
}

fn collect_inline_element_spans(
    doc: &Document,
    styled: &StyledDocument,
    el_id: NodeId,
    inherited_href: Option<&str>,
    buf: &mut InlineAccumulator,
) {
    if let Some(el) = doc.node(el_id).as_element()
        && el.tag_name == "noscript"
    {
        return;
    }
    let Some(style_ref) = styled.get(el_id) else {
        return;
    };
    if style_ref.is_display_none()
        || style_ref.visibility_hidden()
        || style_ref.font_size_raw_px() <= 0.5
        || style_ref.is_visually_clipped()
    {
        return;
    }
    let left_gap = style_ref
        .taffy
        .margin
        .left
        .resolve_or_zero(None, stylo_taffy::convert::resolve_calc_value)
        + style_ref
            .taffy
            .padding
            .left
            .resolve_or_zero(None, stylo_taffy::convert::resolve_calc_value);
    let right_gap = style_ref
        .taffy
        .margin
        .right
        .resolve_or_zero(None, stylo_taffy::convert::resolve_calc_value)
        + style_ref
            .taffy
            .padding
            .right
            .resolve_or_zero(None, stylo_taffy::convert::resolve_calc_value);
    let before_len = buf.text.len();
    if left_gap >= 2.5 && before_len > 0 && !buf.text.ends_with(' ') {
        buf.push_text(" ", el_id, style_ref, inherited_href);
    }
    let href = resolve_element_href(doc, el_id, inherited_href);
    if let Some(before) = style_ref.before.as_deref() {
        push_pseudo_inline_text(before, el_id, href.as_deref(), buf);
    }
    for &cid in &doc.node(el_id).children {
        match &doc.node(cid).kind {
            NodeKind::Text(raw) => {
                let processed = process_text_for_style(raw, style_ref);
                if !processed.is_empty() {
                    buf.push_text(&processed, el_id, style_ref, href.as_deref());
                }
            }
            NodeKind::Element(cel) => {
                if cel.tag_name == "br" {
                    buf.push_text("\n", cid, style_ref, href.as_deref());
                } else {
                    collect_inline_element_spans(doc, styled, cid, href.as_deref(), buf);
                }
            }
            _ => {}
        }
    }
    if let Some(after) = style_ref.after.as_deref() {
        push_pseudo_inline_text(after, el_id, href.as_deref(), buf);
    }
    if right_gap >= 2.5 && buf.text.len() > before_len && !buf.text.ends_with(' ') {
        buf.push_text(" ", el_id, style_ref, inherited_href);
    }
}

fn is_replaced_or_form(doc: &Document, el_id: NodeId, tag: &str) -> bool {
    if tag == "button" {
        return !doc
            .node(el_id)
            .children
            .iter()
            .any(|&cid| matches!(doc.node(cid).kind, NodeKind::Element(_)));
    }
    matches!(
        tag,
        "img" | "svg" | "video" | "audio" | "canvas" | "input" | "textarea" | "select" | "hr"
    )
}

#[allow(clippy::too_many_arguments)]
fn build_replaced_taffy_node(
    doc: &Document,
    styled: &StyledDocument,
    media_sizes: &HashMap<String, (f32, f32)>,
    el_id: NodeId,
    style_ref: &ResolvedNodeStyle,
    link_href: Option<String>,
    taffy: &mut CalcTaffyTree<LayoutNodeContext>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<TextBrush>,
) -> taffy::NodeId {
    let el = doc.node(el_id).as_element().expect("element expected");
    let mut taffy_style = atom_style_to_taffy_style(&style_ref.taffy);
    taffy_style.item_is_replaced = true;

    let parse_dim_attr = |attr: &str| -> Option<f32> {
        el.get_attr(attr)
            .and_then(|v| v.trim().trim_end_matches("px").parse::<f32>().ok())
            .filter(|v| *v > 0.0 && v.is_finite())
    };

    let (kind, intrinsic_size, aspect_ratio) = match el.tag_name.as_str() {
        "hr" => {
            if taffy_style.size.width == taffy::Dimension::AUTO {
                taffy_style.size.width = taffy::Dimension::percent(1.0);
            }
            (LayoutBoxKind::HorizontalRule, Some((100.0, 2.0)), None)
        }
        "img" => {
            let raw_src = el.get_attr("src").map(str::trim).unwrap_or("");
            let resolved = if raw_src.is_empty() {
                String::new()
            } else {
                url::Url::parse(&doc.effective_base_url())
                    .ok()
                    .and_then(|b| b.join(raw_src).ok())
                    .map(|u| u.to_string())
                    .unwrap_or_else(|| raw_src.to_string())
            };
            let alt = el.get_attr("alt").unwrap_or("").to_string();
            let fetched_dim = if resolved.is_empty() {
                None
            } else {
                media_sizes.get(&resolved).copied()
            };
            let attr_w = parse_dim_attr("width");
            let attr_h = parse_dim_attr("height");
            let (iw, ih) = match (attr_w, attr_h, fetched_dim) {
                (Some(w), Some(h), _) => (w, h),
                (Some(w), None, Some((fw, fh))) if fw > 0.0 => (w, w * fh / fw),
                (None, Some(h), Some((fw, fh))) if fh > 0.0 => (h * fw / fh, h),
                (None, None, Some((fw, fh))) => (fw, fh),
                (Some(w), None, None) | (Some(w), None, Some(_)) => (w, (w * 0.75).max(24.0)),
                (None, Some(h), None) | (None, Some(h), Some(_)) => ((h * 1.33).max(24.0), h),
                (None, None, None) if resolved.is_empty() => (0.0, 0.0),
                (None, None, None) => (140.0, 48.0),
            };
            let ar = if ih > 0.0 { Some(iw / ih) } else { None };
            (LayoutBoxKind::Image { url: resolved, alt }, Some((iw, ih)), ar)
        }
        "svg" => {
            let fg = style_ref.color();
            let source = serialize_svg_with_color(doc, el_id, Some(fg));
            let vb_dims = el
                .get_attr("viewBox")
                .or_else(|| el.get_attr("viewbox"))
                .and_then(|vb| {
                    let parts: Vec<f32> = vb
                        .split(|c: char| c.is_ascii_whitespace() || c == ',')
                        .filter(|s| !s.is_empty())
                        .filter_map(|s| s.parse::<f32>().ok())
                        .collect();
                    (parts.len() == 4 && parts[2] > 0.0 && parts[3] > 0.0)
                        .then_some((parts[2], parts[3]))
                });
            let (iw, ih) = match (parse_dim_attr("width"), parse_dim_attr("height"), vb_dims) {
                (Some(w), Some(h), _) => (w, h),
                (Some(w), None, Some((vw, vh))) => (w, (w * vh / vw).max(1.0)),
                (None, Some(h), Some((vw, vh))) => ((h * vw / vh).max(1.0), h),
                (None, None, Some((vw, vh))) => (vw, vh),
                (Some(w), None, None) => (w, w),
                (None, Some(h), None) => (h, h),
                (None, None, None) => (24.0, 24.0),
            };
            (LayoutBoxKind::Svg { source }, Some((iw, ih)), Some(iw / ih.max(1.0)))
        }
        "video" => {
            let poster = el.get_attr("poster").map(str::to_string);
            let iw = parse_dim_attr("width").unwrap_or(640.0);
            let ih = parse_dim_attr("height").unwrap_or(360.0);
            (
                LayoutBoxKind::Video {
                    media_node: el_id,
                    poster,
                },
                Some((iw, ih)),
                Some(iw / ih.max(1.0)),
            )
        }
        "audio" => (
            LayoutBoxKind::Video {
                media_node: el_id,
                poster: None,
            },
            Some((300.0, 48.0)),
            None,
        ),
        "canvas" => {
            let iw = parse_dim_attr("width").unwrap_or(300.0);
            let ih = parse_dim_attr("height").unwrap_or(150.0);
            (LayoutBoxKind::Canvas { node_id: el_id }, Some((iw, ih)), Some(iw / ih.max(1.0)))
        }
        "button" | "input" | "textarea" | "select" => {
            let input_type = el
                .get_attr("type")
                .unwrap_or(if el.tag_name == "button" { "submit" } else { "text" })
                .to_ascii_lowercase();
            let mut value = doc.form_value(el_id);
            if el.tag_name == "button" && value.is_empty() {
                value = doc.text_content(el_id).trim().to_string();
            } else if el.tag_name == "select" && value.is_empty() {
                value = doc
                    .node(el_id)
                    .children
                    .iter()
                    .find_map(|&cid| {
                        doc.node(cid)
                            .as_element()
                            .filter(|o| o.tag_name == "option")
                            .map(|_| doc.text_content(cid).trim().to_string())
                    })
                    .unwrap_or_else(|| "Select".to_string());
            }
            let placeholder = el.get_attr("placeholder").unwrap_or("").to_string();
            let checked = doc.form_checked(el_id);
            let focused = doc.focused_node == Some(el_id);

            let (iw, ih) = if el.tag_name == "input"
                && (input_type == "checkbox" || input_type == "radio")
            {
                (18.0, 18.0)
            } else if el.tag_name == "textarea" {
                (320.0, 96.0)
            } else if el.tag_name == "select" {
                let sample = if value.is_empty() { "Select" } else { value.as_str() };
                let mut builder = layout_cx.ranged_builder(font_cx, sample, 1.0, false);
                builder.push_default(StyleProperty::FontSize(style_ref.font_size_px()));
                if let Some(fam) = map_font_families(&style_ref.font_families()) {
                    builder.push_default(fam);
                }
                let mut layout = builder.build(sample);
                layout.break_all_lines(None);
                let arrow_room = if style_ref.appearance_none() { 8.0 } else { 22.0 };
                (
                    (layout.width() + arrow_room).clamp(52.0, 240.0),
                    (layout.height() + 6.0).max(24.0),
                )
            } else if el.tag_name == "button"
                || (el.tag_name == "input"
                    && matches!(input_type.as_str(), "submit" | "button" | "reset"))
            {
                let label = if !value.is_empty() {
                    value.as_str()
                } else if el.tag_name == "input" && input_type == "submit" {
                    "Submit"
                } else if el.tag_name == "input" && input_type == "reset" {
                    "Reset"
                } else {
                    ""
                };
                if label.is_empty() {
                    (28.0, 28.0)
                } else {
                    let mut builder =
                        layout_cx.ranged_builder(font_cx, label, 1.0, false);
                    builder.push_default(StyleProperty::FontSize(style_ref.font_size_px()));
                    if let Some(fam) = map_font_families(&style_ref.font_families()) {
                        builder.push_default(fam);
                    }
                    let mut layout = builder.build(label);
                    layout.break_all_lines(None);
                    ((layout.width() + 24.0).max(56.0), (layout.height() + 12.0).max(30.0))
                }
            } else if el.tag_name == "input" && input_type == "hidden" {
                taffy_style.display = taffy::Display::None;
                (0.0, 0.0)
            } else {
                (220.0, 32.0)
            };

            let _ = styled;
            (
                LayoutBoxKind::FormControl {
                    tag: el.tag_name.clone(),
                    input_type,
                    value,
                    placeholder,
                    checked,
                    focused,
                },
                Some((iw, ih)),
                None,
            )
        }
        _ => (LayoutBoxKind::Container, Some((64.0, 32.0)), None),
    };

    if taffy_style.aspect_ratio.is_none()
        && let Some(ar) = aspect_ratio
        && ar > 0.0
        && ar.is_finite()
    {
        taffy_style.aspect_ratio = Some(ar);
    }

    taffy.new_leaf_with_context(
        taffy_style,
        LayoutNodeContext::Element {
            dom_id: el_id,
            kind,
            link_href,
            intrinsic_size,
            aspect_ratio,
        },
    )
    .expect("leaf creation succeeds")
}

fn serialize_svg_with_color(doc: &Document, node_id: NodeId, inject_color: Option<RgbaColor>) -> String {
    let mut out = String::new();
    match &doc.node(node_id).kind {
        NodeKind::Element(el) => {
            out.push('<');
            out.push_str(&el.tag_name);
            let mut has_xmlns = false;
            let mut has_style = false;
            for a in &el.attrs {
                if a.name == "xmlns" {
                    has_xmlns = true;
                }
                if a.name == "style" {
                    has_style = true;
                }
                out.push(' ');
                out.push_str(&a.name);
                out.push_str("=\"");
                let mut val_buf = a.value.clone();
                if a.name == "style"
                    && let Some(c) = inject_color
                {
                    val_buf = format!("color:rgb({},{},{});{}", c.r, c.g, c.b, val_buf);
                }
                for ch in val_buf.chars() {
                    match ch {
                        '"' => out.push_str("&quot;"),
                        '&' => out.push_str("&amp;"),
                        '<' => out.push_str("&lt;"),
                        '>' => out.push_str("&gt;"),
                        _ => out.push(ch),
                    }
                }
                out.push('"');
            }
            if inject_color.is_some() && !has_xmlns && el.tag_name == "svg" {
                out.push_str(" xmlns=\"http://www.w3.org/2000/svg\"");
            }
            if !has_style
                && let Some(c) = inject_color
            {
                out.push_str(&format!(" style=\"color:rgb({},{},{})\"", c.r, c.g, c.b));
            }
            out.push('>');
            for &cid in &doc.node(node_id).children {
                out.push_str(&serialize_svg_with_color(doc, cid, None));
            }
            out.push_str("</");
            out.push_str(&el.tag_name);
            out.push('>');
        }
        NodeKind::Text(t) => {
            for ch in t.chars() {
                match ch {
                    '&' => out.push_str("&amp;"),
                    '<' => out.push_str("&lt;"),
                    '>' => out.push_str("&gt;"),
                    _ => out.push(ch),
                }
            }
        }
        _ => {}
    }
    out
}

fn process_text_for_style(raw: &str, style: &ResolvedNodeStyle) -> String {
    let collapsed = if style.white_space_pre() {
        raw.to_string()
    } else {
        let mut out = String::with_capacity(raw.len());
        let mut prev_ws = false;
        for ch in raw.chars() {
            if ch.is_ascii_whitespace() {
                if !prev_ws {
                    out.push(' ');
                    prev_ws = true;
                }
            } else {
                prev_ws = false;
                out.push(ch);
            }
        }
        out
    };
    match style.text_transform_mode() {
        TextTransformMode::None => collapsed,
        TextTransformMode::Uppercase => collapsed.to_uppercase(),
        TextTransformMode::Lowercase => collapsed.to_lowercase(),
        TextTransformMode::Capitalize => {
            let mut res = String::with_capacity(collapsed.len());
            let mut start_word = true;
            for ch in collapsed.chars() {
                if ch.is_whitespace() {
                    start_word = true;
                    res.push(ch);
                } else if start_word {
                    start_word = false;
                    res.extend(ch.to_uppercase());
                } else {
                    res.push(ch);
                }
            }
            res
        }
    }
}

struct InlineAccumulator {
    text: String,
    spans: Vec<InlineSpan>,
    align: TextAlignMode,
    nowrap: bool,
    preserve_leading_ws: bool,
}

impl InlineAccumulator {
    fn new(container_style: &ResolvedNodeStyle) -> Self {
        Self {
            text: String::new(),
            spans: Vec::new(),
            align: container_style.text_align_mode(),
            nowrap: container_style.white_space_nowrap(),
            preserve_leading_ws: false,
        }
    }

    fn push_text(
        &mut self,
        chunk: &str,
        node_id: NodeId,
        style: &ResolvedNodeStyle,
        link_href: Option<&str>,
    ) {
        let mut s = chunk;
        if self.text.is_empty() {
            if !self.preserve_leading_ws {
                s = s.trim_start_matches(' ');
            } else if s.starts_with(' ') {
                let after = s.trim_start_matches(' ');
                let keep_start = s.len() - after.len() - 1;
                s = &s[keep_start..];
            }
        } else if self.text.ends_with(' ') && s.starts_with(' ') {
            s = &s[1..];
        }
        if s.is_empty() {
            return;
        }
        self.preserve_leading_ws = false;
        let start = self.text.len();
        self.text.push_str(s);
        let end = self.text.len();
        self.spans.push(InlineSpan {
            start,
            end,
            node_id,
            link_href: link_href.map(str::to_string),
            color: style.color(),
            font_size: style.font_size_px(),
            font_weight: style.font_weight(),
            italic: style.font_italic(),
            families: style.font_families(),
            line_height: style.line_height_px(),
            letter_spacing: style.letter_spacing_px(),
            word_spacing: style.word_spacing_px(),
            underline: style.text_underline(),
            strikethrough: style.text_line_through(),
        });
    }

    fn take_paragraph(&mut self) -> Option<InlineParagraph> {
        self.take_paragraph_ex(false)
    }

    fn take_paragraph_ex(&mut self, preserve_trailing_ws: bool) -> Option<InlineParagraph> {
        if !preserve_trailing_ws {
            let trimmed_end = self.text.trim_end_matches(' ').len();
            self.text.truncate(trimmed_end);
            for sp in &mut self.spans {
                if sp.end > trimmed_end {
                    sp.end = trimmed_end;
                }
            }
        }
        self.spans.retain(|sp| sp.start < sp.end);
        if self.text.is_empty() {
            self.spans.clear();
            return None;
        }
        let has_trailing_ws = preserve_trailing_ws && self.text.ends_with(' ');
        let text = std::mem::take(&mut self.text);
        let spans = std::mem::take(&mut self.spans);
        Some(InlineParagraph {
            text,
            spans,
            align: self.align,
            nowrap: self.nowrap,
            preserve_trailing_ws: has_trailing_ws,
            layout: None,
            last_break_width: None,
        })
    }
}

fn ensure_parley_built(
    para: &mut InlineParagraph,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<TextBrush>,
) {
    if para.layout.is_some() {
        return;
    }
    let mut builder = layout_cx.ranged_builder(font_cx, &para.text, 1.0, false);
    builder.push_default(StyleProperty::FontSize(16.0));
    builder.push_default(StyleProperty::LineHeight(LineHeight::FontSizeRelative(1.35)));
    if para.nowrap {
        builder.push_default(StyleProperty::TextWrapMode(TextWrapMode::NoWrap));
    }
    for (span_index, sp) in para.spans.iter().enumerate() {
        let range = sp.start..sp.end;
        if range.is_empty() {
            continue;
        }
        let brush = TextBrush {
            color: sp.color,
            underline: sp.underline,
            strikethrough: sp.strikethrough,
            span_index,
        };
        builder.push(StyleProperty::Brush(brush), range.clone());
        builder.push(StyleProperty::FontSize(sp.font_size), range.clone());
        builder.push(StyleProperty::FontWeight(FontWeight::new(sp.font_weight)), range.clone());
        if sp.italic {
            builder.push(StyleProperty::FontStyle(FontStyle::Italic), range.clone());
        }
        if sp.underline {
            builder.push(StyleProperty::Underline(true), range.clone());
        }
        if sp.strikethrough {
            builder.push(StyleProperty::Strikethrough(true), range.clone());
        }
        if let Some(lh) = sp.line_height {
            builder.push(StyleProperty::LineHeight(LineHeight::Absolute(lh)), range.clone());
        }
        if sp.letter_spacing.abs() > 0.01 {
            builder.push(StyleProperty::LetterSpacing(sp.letter_spacing), range.clone());
        }
        if sp.word_spacing.abs() > 0.01 {
            builder.push(StyleProperty::WordSpacing(sp.word_spacing), range.clone());
        }
        if let Some(fam) = map_font_families(&sp.families) {
            builder.push(fam, range);
        }
    }
    para.layout = Some(builder.build(&para.text));
}

fn build_parley_layout(
    para: &mut InlineParagraph,
    max_width: Option<f32>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<TextBrush>,
) {
    ensure_parley_built(para, font_cx, layout_cx);

    let eff_width = if para.nowrap { None } else { max_width };
    if para.last_break_width != eff_width || para.last_break_width.is_none() {
        let layout = para.layout.as_mut().unwrap();
        layout.break_all_lines(eff_width);
        let alignment = match para.align {
            TextAlignMode::Left => Alignment::Start,
            TextAlignMode::Center => Alignment::Center,
            TextAlignMode::Right => Alignment::End,
            TextAlignMode::Justify => Alignment::Justify,
        };
        layout.align(alignment, AlignmentOptions::default());
        para.last_break_width = eff_width;
    }
}

fn map_font_families(families: &[String]) -> Option<StyleProperty<'static, TextBrush>> {
    let stack = borgor_fonts::format_css_font_stack(families)?;
    Some(StyleProperty::FontFamily(FontFamily::Source(Cow::Owned(stack))))
}

fn measure_leaf(
    known_dimensions: taffy::geometry::Size<Option<f32>>,
    available_space: taffy::geometry::Size<AvailableSpace>,
    node_context: Option<&mut LayoutNodeContext>,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<TextBrush>,
) -> taffy::geometry::Size<f32> {
    if let (Some(w), Some(h)) = (known_dimensions.width, known_dimensions.height) {
        return taffy::geometry::Size { width: w, height: h };
    }
    match node_context {
        None | Some(LayoutNodeContext::Pseudo { .. }) => taffy::geometry::Size::ZERO,
        Some(LayoutNodeContext::Element {
            intrinsic_size,
            aspect_ratio,
            ..
        }) => {
            let (iw, ih) = intrinsic_size.unwrap_or((0.0, 0.0));
            let ar_opt = aspect_ratio.filter(|ar| *ar > 0.0 && ar.is_finite());
            if let Some(h) = known_dimensions.height {
                let w = if let Some(ar) = ar_opt { h * ar } else { iw };
                return taffy::geometry::Size { width: w, height: h };
            }
            let w = known_dimensions.width.unwrap_or_else(|| match available_space.width {
                AvailableSpace::Definite(aw) => iw.min(aw.max(1.0)),
                AvailableSpace::MinContent | AvailableSpace::MaxContent => iw,
            });
            let h = if let Some(ar) = ar_opt
                && (known_dimensions.width.is_some() || (iw > 0.0 && w < iw - 0.5))
            {
                w / ar
            } else {
                ih
            };
            taffy::geometry::Size { width: w, height: h }
        }
        Some(LayoutNodeContext::InlineText(para)) => {
            ensure_parley_built(para, font_cx, layout_cx);
            let width_constraint = if let Some(kw) = known_dimensions.width {
                Some(kw.max(1.0))
            } else {
                match available_space.width {
                    AvailableSpace::Definite(w) => Some(w.max(1.0)),
                    AvailableSpace::MinContent => {
                        let cw = para.layout.as_ref().unwrap().calculate_content_widths();
                        Some(cw.min.ceil().max(1.0))
                    }
                    AvailableSpace::MaxContent => None,
                }
            };
            build_parley_layout(para, width_constraint, font_cx, layout_cx);
            let layout = para.layout.as_ref().unwrap();
            let measured_w = if para.preserve_trailing_ws {
                let fw = layout.full_width().ceil();
                match width_constraint {
                    Some(wc) => fw.min(wc.ceil()),
                    None => fw,
                }
            } else {
                layout.width().ceil()
            };
            taffy::geometry::Size {
                width: known_dimensions.width.unwrap_or(measured_w),
                height: known_dimensions.height.unwrap_or_else(|| layout.height().ceil()),
            }
        }
    }
}

fn style_for_ctx<'a>(
    styled: &'a StyledDocument,
    ctx: &LayoutNodeContext,
) -> Option<&'a ResolvedNodeStyle> {
    match ctx {
        LayoutNodeContext::Element { dom_id, .. } => styled.get(*dom_id),
        LayoutNodeContext::Pseudo {
            dom_id, is_before, ..
        } => styled.get(*dom_id).and_then(|s| {
            if *is_before {
                s.before.as_deref().map(|p| &p.style)
            } else {
                s.after.as_deref().map(|p| &p.style)
            }
        }),
        LayoutNodeContext::InlineText(_) => None,
    }
}

fn resolve_asset_url(doc: &Document, raw: &str) -> String {
    url::Url::parse(&doc.effective_base_url())
        .ok()
        .and_then(|base| base.join(raw.trim()).ok())
        .map(|u| u.to_string())
        .unwrap_or_else(|| raw.to_string())
}

fn intersect_rect(a: LayoutRect, b: LayoutRect) -> LayoutRect {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = (a.x + a.width).min(b.x + b.width);
    let y1 = (a.y + a.height).min(b.y + b.height);
    LayoutRect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

#[allow(clippy::too_many_arguments)]
fn collect_layout_results(
    doc: &Document,
    taffy: &mut CalcTaffyTree<LayoutNodeContext>,
    taffy_id: taffy::NodeId,
    origin_x: f32,
    origin_y: f32,
    parent_content_right: Option<f32>,
    ancestor_fixed: bool,
    ancestor_hidden: bool,
    parent_opacity: f32,
    parent_z: i32,
    clip_rect: Option<LayoutRect>,
    clip_chain: &[ClipRegion],
    styled: &StyledDocument,
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<TextBrush>,
    font_map: &mut HashMap<(u64, u32), usize>,
    next_order: &mut u32,
    out: &mut LayoutDocument,
) {
    let Ok(layout) = taffy.layout(taffy_id).copied() else {
        return;
    };
    let mut abs_x = origin_x + layout.location.x;
    let mut abs_y = origin_y + layout.location.y;
    let mut is_fixed = ancestor_fixed;
    let mut is_hidden = ancestor_hidden;
    let mut effective_opacity = parent_opacity;
    let mut self_overflow_hidden = false;
    let mut self_radii = [0.0f32; 4];
    let mut effective_z = parent_z;

    let mut effective_clip = clip_rect;
    let mut effective_chain: Vec<ClipRegion> = clip_chain.to_vec();
    if let Some(ctx) = taffy.get_node_context(taffy_id)
        && let Some(nstyle) = style_for_ctx(styled, ctx)
    {
        let own_fixed = nstyle.is_fixed();
        if own_fixed {
            let inset = &nstyle.taffy.inset;
            let resolve_inset_x = |lpa: taffy::LengthPercentageAuto| -> Option<f32> {
                if lpa.is_auto() {
                    None
                } else {
                    Some(lpa.resolve_or_zero(
                        Some(out.viewport_width),
                        stylo_taffy::convert::resolve_calc_value,
                    ))
                }
            };
            let resolve_inset_y = |lpa: taffy::LengthPercentageAuto| -> Option<f32> {
                if lpa.is_auto() {
                    None
                } else {
                    Some(lpa.resolve_or_zero(
                        Some(out.viewport_height),
                        stylo_taffy::convert::resolve_calc_value,
                    ))
                }
            };
            if let Some(lx) = resolve_inset_x(inset.left) {
                abs_x = lx;
            } else if let Some(rx) = resolve_inset_x(inset.right) {
                abs_x = out.viewport_width - rx - layout.size.width;
            }
            if let Some(ty) = resolve_inset_y(inset.top) {
                abs_y = ty;
            } else if let Some(by) = resolve_inset_y(inset.bottom) {
                abs_y = out.viewport_height - by - layout.size.height;
            }
            effective_clip = None;
            effective_chain.clear();
        }
        is_fixed |= own_fixed;
        is_hidden = nstyle.visibility_hidden();
        effective_opacity = (parent_opacity * nstyle.opacity()).clamp(0.0, 1.0);
        self_overflow_hidden = nstyle.overflow_hidden();
        self_radii = nstyle.border_radii(layout.size.width, layout.size.height);
        let own_z = nstyle.z_index();
        if own_z != 0 {
            effective_z = own_z;
        }
        let (tx, ty) = nstyle.transform_translate(layout.size.width, layout.size.height);
        abs_x += tx;
        abs_y += ty;
    }

    let is_invisible = is_hidden || effective_opacity <= 0.001;
    let rect = LayoutRect::new(abs_x, abs_y, layout.size.width, layout.size.height);
    if let Some(LayoutNodeContext::Element { dom_id, .. }) = taffy.get_node_context(taffy_id) {
        out.node_rects.insert(*dom_id, rect);
    }
    let next_clip = if self_overflow_hidden {
        Some(match effective_clip {
            Some(prev) => intersect_rect(prev, rect),
            None => rect,
        })
    } else {
        effective_clip
    };
    let mut next_chain = effective_chain.clone();
    if self_overflow_hidden {
        next_chain.push(ClipRegion {
            rect,
            radii: self_radii,
        });
    }

    // Re-align non-left InlineText across its full resolved container width before emitting glyphs
    let mut inline_align_w = layout.size.width;
    if !is_invisible
        && let Some(LayoutNodeContext::InlineText(para)) = taffy.get_node_context_mut(taffy_id)
    {
        if para.align != TextAlignMode::Left
            && let Some(p_right) = parent_content_right
        {
            inline_align_w = (p_right - abs_x).max(layout.size.width);
        }
        if !para.nowrap
            && inline_align_w > 1.0
            && para.last_break_width.is_none_or(|w| (w - inline_align_w).abs() > 0.5)
        {
            build_parley_layout(para, Some(inline_align_w), font_cx, layout_cx);
        }
    }

    if !is_invisible
        && let Some(ctx) = taffy.get_node_context(taffy_id)
    {
        match ctx {
            LayoutNodeContext::Pseudo {
                dom_id,
                link_href,
                ..
            } => {
                if let Some(nstyle) = style_for_ctx(styled, ctx) {
                    let bw = nstyle.border_widths();
                    let pad = [
                        layout.padding.top,
                        layout.padding.right,
                        layout.padding.bottom,
                        layout.padding.left,
                    ];
                    let content_rect = LayoutRect::new(
                        abs_x + bw[3] + pad[3],
                        abs_y + bw[0] + pad[0],
                        (layout.size.width - bw[3] - bw[1] - pad[3] - pad[1]).max(0.0),
                        (layout.size.height - bw[0] - bw[2] - pad[0] - pad[2]).max(0.0),
                    );
                    let mask_url = nstyle
                        .mask_image_url()
                        .map(|raw| resolve_asset_url(doc, &raw));
                    let clip_text = nstyle.is_background_clip_text();
                    let direct_bg_img = nstyle
                        .background_image_url()
                        .map(|raw| resolve_asset_url(doc, &raw));
                    let used_mask_as_bg = direct_bg_img.is_none() && mask_url.is_some();
                    let bg_image_url = direct_bg_img.or_else(|| mask_url.clone());
                    let suppress_solid_bg = clip_text || mask_url.is_some();
                    let bg_grad = if suppress_solid_bg {
                        None
                    } else {
                        nstyle.background_linear_gradient()
                    };
                    let bg_radial = if suppress_solid_bg {
                        None
                    } else {
                        nstyle.background_radial_gradient()
                    };
                    let has_visual = !nstyle.background_color().is_transparent()
                        || bg_grad.is_some()
                        || bg_radial.is_some()
                        || bg_image_url.is_some()
                        || bw.iter().any(|&w| w > 0.0)
                        || !nstyle.box_shadows().is_empty();
                    if has_visual {
                        let box_order = *next_order;
                        *next_order += 1;
                        out.boxes.push(LayoutBox {
                            node_id: *dom_id,
                            rect,
                            content_rect,
                            border: bw,
                            border_colors: nstyle.border_colors(),
                            border_styles: nstyle.border_styles(),
                            border_radii: self_radii,
                            background: if suppress_solid_bg {
                                RgbaColor::TRANSPARENT
                            } else {
                                nstyle.background_color()
                            },
                            background_gradient: bg_grad,
                            background_radial_gradient: bg_radial,
                            background_image_url: bg_image_url,
                            background_size: if used_mask_as_bg {
                                BackgroundSizeMode::Contain
                            } else {
                                nstyle.background_size()
                            },
                            background_position: if used_mask_as_bg {
                                (PositionOffset::CENTER, PositionOffset::CENTER)
                            } else {
                                nstyle.background_position()
                            },
                            background_repeat: if used_mask_as_bg {
                                BackgroundRepeatMode::default()
                            } else {
                                nstyle.background_repeat()
                            },
                            object_fit: nstyle.object_fit(),
                            object_position: nstyle.object_position(),
                            box_shadows: nstyle.box_shadows(),
                            opacity: effective_opacity,
                            overflow_hidden: nstyle.overflow_hidden(),
                            clip_rect: effective_clip,
                            clip_chain: effective_chain.clone(),
                            is_fixed,
                            z_index: effective_z,
                            paint_order: box_order,
                            link_href: link_href.clone(),
                            kind: LayoutBoxKind::Container,
                        });
                    }
                }
            }
            LayoutNodeContext::Element {
                dom_id,
                kind,
                link_href,
                ..
            } => {
                if let Some(nstyle) = styled.get(*dom_id) {
                    let bw = nstyle.border_widths();
                    let pad = [
                        layout.padding.top,
                        layout.padding.right,
                        layout.padding.bottom,
                        layout.padding.left,
                    ];
                    let content_rect = LayoutRect::new(
                        abs_x + bw[3] + pad[3],
                        abs_y + bw[0] + pad[0],
                        (layout.size.width - bw[3] - bw[1] - pad[3] - pad[1]).max(0.0),
                        (layout.size.height - bw[0] - bw[2] - pad[0] - pad[2]).max(0.0),
                    );
                    let interactive_tag = match kind {
                        LayoutBoxKind::FormControl { tag, .. } => Some(tag.clone()),
                        LayoutBoxKind::Video { .. } => Some("video".to_string()),
                        _ => None,
                    };
                    let clipped_empty = next_clip.is_some_and(|c| c.width <= 1.5 || c.height <= 1.5);
                    if !clipped_empty && (link_href.is_some() || interactive_tag.is_some()) {
                        out.hit_regions.push(HitRegion {
                            rect,
                            node_id: *dom_id,
                            href: link_href.clone(),
                            interactive_tag,
                        });
                    }
                    let mask_url = nstyle
                        .mask_image_url()
                        .map(|raw| resolve_asset_url(doc, &raw));
                    let clip_text = nstyle.is_background_clip_text();
                    let direct_bg_img = nstyle
                        .background_image_url()
                        .map(|raw| resolve_asset_url(doc, &raw));
                    let used_mask_as_bg = direct_bg_img.is_none() && mask_url.is_some();
                    let bg_image_url = direct_bg_img.or_else(|| mask_url.clone());
                    let suppress_solid_bg = clip_text || mask_url.is_some();
                    let bg_grad = if suppress_solid_bg {
                        None
                    } else {
                        nstyle.background_linear_gradient()
                    };
                    let bg_radial = if suppress_solid_bg {
                        None
                    } else {
                        nstyle.background_radial_gradient()
                    };
                    // CSS 2.2 Appendix E: the root <html> and <body> canvas backgrounds paint
                    // behind negative z-index descendants in the root stacking context.
                    let is_canvas_root = matches!(
                        doc.node(*dom_id).as_element().map(|e| e.tag_name.as_str()),
                        Some("html" | "body")
                    );
                    let box_z = if is_canvas_root && effective_z == 0 && !is_fixed {
                        i32::MIN
                    } else {
                        effective_z
                    };
                    let box_order = *next_order;
                    *next_order += 1;
                    out.boxes.push(LayoutBox {
                        node_id: *dom_id,
                        rect,
                        content_rect,
                        border: bw,
                        border_colors: nstyle.border_colors(),
                        border_styles: nstyle.border_styles(),
                        border_radii: self_radii,
                        background: if suppress_solid_bg {
                            RgbaColor::TRANSPARENT
                        } else {
                            nstyle.background_color()
                        },
                        background_gradient: bg_grad,
                        background_radial_gradient: bg_radial,
                        background_image_url: bg_image_url,
                        background_size: if used_mask_as_bg {
                            BackgroundSizeMode::Contain
                        } else {
                            nstyle.background_size()
                        },
                        background_position: if used_mask_as_bg {
                            (PositionOffset::CENTER, PositionOffset::CENTER)
                        } else {
                            nstyle.background_position()
                        },
                        background_repeat: if used_mask_as_bg {
                            BackgroundRepeatMode::default()
                        } else {
                            nstyle.background_repeat()
                        },
                        object_fit: nstyle.object_fit(),
                        object_position: nstyle.object_position(),
                        box_shadows: nstyle.box_shadows(),
                        opacity: effective_opacity,
                        overflow_hidden: nstyle.overflow_hidden(),
                        clip_rect: effective_clip,
                        clip_chain: effective_chain.clone(),
                        is_fixed,
                        z_index: box_z,
                        paint_order: box_order,
                        link_href: link_href.clone(),
                        kind: kind.clone(),
                    });

                    // Emit shaped glyph runs for FormControl labels, inputs, placeholders, and selects
                    if !clipped_empty
                        && let LayoutBoxKind::FormControl {
                            tag,
                            input_type,
                            value,
                            placeholder,
                            ..
                        } = kind
                    {
                        let is_check =
                            tag == "input" && (input_type == "checkbox" || input_type == "radio" || input_type == "hidden");
                        if !is_check && layout.size.width > 8.0 && layout.size.height > 8.0 {
                            let is_button = tag == "button"
                                || (tag == "input"
                                    && matches!(input_type.as_str(), "submit" | "button" | "reset"));
                            let (display_text, is_placeholder) = if !value.is_empty() {
                                let txt = if tag == "input" && input_type == "password" {
                                    "\u{2022}".repeat(value.chars().count())
                                } else if tag == "select" {
                                    if nstyle.appearance_none() {
                                        value.clone()
                                    } else {
                                        format!("{value} \u{25BE}")
                                    }
                                } else {
                                    value.clone()
                                };
                                (txt, false)
                            } else if tag == "input" && input_type == "submit" {
                                ("Submit".to_string(), false)
                            } else if tag == "input" && input_type == "reset" {
                                ("Reset".to_string(), false)
                            } else if is_button {
                                (String::new(), false)
                            } else if !placeholder.is_empty() {
                                (placeholder.clone(), true)
                            } else {
                                (String::new(), false)
                            };

                            if !display_text.is_empty() {
                                let font_size = nstyle.font_size_px().clamp(11.0, 24.0);
                                let mut fg = nstyle.color();
                                if fg.is_transparent() {
                                    fg = RgbaColor::from_rgba(232, 236, 244, 255);
                                }
                                if is_placeholder {
                                    fg.a = ((fg.a as f32) * 0.55) as u8;
                                }
                                if effective_opacity < 0.999 {
                                    fg.a = ((fg.a as f32) * effective_opacity)
                                        .round()
                                        .clamp(0.0, 255.0)
                                        as u8;
                                }
                                let brush = TextBrush {
                                    color: fg,
                                    underline: false,
                                    strikethrough: false,
                                    span_index: 0,
                                };
                                let mut bld = layout_cx.ranged_builder(font_cx, &display_text, 1.0, false);
                                bld.push_default(StyleProperty::FontSize(font_size));
                                bld.push_default(StyleProperty::FontWeight(FontWeight::new(nstyle.font_weight())));
                                if let Some(fam) = map_font_families(&nstyle.font_families()) {
                                    bld.push_default(fam);
                                }
                                let ls = nstyle.letter_spacing_px();
                                if ls.abs() > 0.01 {
                                    bld.push_default(StyleProperty::LetterSpacing(ls));
                                }
                                bld.push_default(StyleProperty::Brush(brush));
                                let mut ctrl_layout = bld.build(&display_text);
                                let pad_left = bw[3] + pad[3];
                                let pad_right = bw[1] + pad[1];
                                let start_x = if pad_left > 0.5 {
                                    abs_x + pad_left
                                } else {
                                    abs_x + 6.0
                                };
                                let right_inset = if pad_right > 0.5 { pad_right } else { 6.0 };
                                let max_w = (abs_x + layout.size.width - right_inset - start_x).max(8.0);
                                ctrl_layout.break_all_lines(Some(max_w));
                                let align = if is_button {
                                    Alignment::Center
                                } else {
                                    match nstyle.text_align_mode() {
                                        TextAlignMode::Center => Alignment::Center,
                                        TextAlignMode::Right => Alignment::End,
                                        _ => Alignment::Start,
                                    }
                                };
                                ctrl_layout.align(align, AlignmentOptions::default());

                                let total_h = ctrl_layout.height().max(font_size);
                                let start_y = if tag == "textarea" {
                                    abs_y + (bw[0] + pad[0]).max(6.0)
                                } else {
                                    abs_y + ((layout.size.height - total_h) * 0.5).max(2.0)
                                };
                                let mut ctrl_clip_chain = next_chain.clone();
                                ctrl_clip_chain.push(ClipRegion {
                                    rect,
                                    radii: self_radii,
                                });

                                for line in ctrl_layout.lines() {
                                    let metrics = line.metrics();
                                    let line_h = (metrics.ascent + metrics.descent)
                                        .max(metrics.ascent + metrics.descent + metrics.leading)
                                        .max(12.0);
                                    let baseline_y = start_y + metrics.baseline;
                                    let line_range = line.text_range();
                                    let slice = display_text.get(line_range).unwrap_or("");
                                    for item in line.items() {
                                        if let PositionedLayoutItem::GlyphRun(glyph_run) = item {
                                            let run = glyph_run.run();
                                            let font = run.font();
                                            let blob_id = font.data.id();
                                            let font_idx = font.index;
                                            let font_asset_idx = *font_map
                                                .entry((blob_id, font_idx))
                                                .or_insert_with(|| {
                                                    let idx = out.fonts.len();
                                                    let bytes: Arc<[u8]> = Arc::from(font.data.as_ref());
                                                    out.fonts.push(FontAsset {
                                                        blob_id,
                                                        index: font_idx,
                                                        bytes,
                                                    });
                                                    idx
                                                });
                                            let glyphs: Vec<PositionedGlyph> = glyph_run
                                                .positioned_glyphs()
                                                .map(|g| PositionedGlyph {
                                                    glyph_id: g.id,
                                                    x: start_x + g.x,
                                                    y: start_y + g.y,
                                                    advance: g.advance,
                                                })
                                                .collect();
                                            let run_rect = LayoutRect::new(
                                                start_x + glyph_run.offset(),
                                                baseline_y - metrics.ascent,
                                                glyph_run.advance().max(1.0),
                                                line_h,
                                            );
                                            let text_order = *next_order;
                                            *next_order += 1;
                                            out.text_runs.push(PositionedTextRun {
                                                node_id: *dom_id,
                                                text: slice.to_string(),
                                                bounds: run_rect,
                                                baseline_y,
                                                font_asset_idx,
                                                font_size: run.font_size(),
                                                normalized_coords: run.normalized_coords().to_vec(),
                                                color: fg,
                                                underline: false,
                                                strikethrough: false,
                                                is_fixed,
                                                z_index: effective_z,
                                                paint_order: text_order,
                                                clip_rect: Some(match next_clip {
                                                    Some(c) => intersect_rect(c, rect),
                                                    None => rect,
                                                }),
                                                clip_chain: ctrl_clip_chain.clone(),
                                                glyphs,
                                                link_href: link_href.clone(),
                                            });
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            LayoutNodeContext::InlineText(para) => {
                if let Some(playout) = para.layout.as_ref() {
                    for line in playout.lines() {
                        let metrics = line.metrics();
                        let line_h = (metrics.ascent + metrics.descent)
                            .max(metrics.ascent + metrics.descent + metrics.leading)
                            .max(12.0);
                        let baseline_y = abs_y + metrics.baseline;
                        let extra_x = if para.nowrap && para.align != TextAlignMode::Left && inline_align_w > 1.0 {
                            let adv = (metrics.advance - metrics.trailing_whitespace).max(0.0);
                            match para.align {
                                TextAlignMode::Center => ((inline_align_w - adv) * 0.5).max(0.0),
                                TextAlignMode::Right => (inline_align_w - adv).max(0.0),
                                _ => 0.0,
                            }
                        } else {
                            0.0
                        };
                        for item in line.items() {
                            if let PositionedLayoutItem::GlyphRun(glyph_run) = item {
                                let run = glyph_run.run();
                                let font = run.font();
                                let blob_id = font.data.id();
                                let font_idx = font.index;
                                let font_asset_idx =
                                    *font_map.entry((blob_id, font_idx)).or_insert_with(|| {
                                        let idx = out.fonts.len();
                                        let bytes: Arc<[u8]> =
                                            Arc::from(font.data.as_ref());
                                        out.fonts.push(FontAsset {
                                            blob_id,
                                            index: font_idx,
                                            bytes,
                                        });
                                        idx
                                    });

                                let mut glyphs = Vec::new();
                                for g in glyph_run.positioned_glyphs() {
                                    glyphs.push(PositionedGlyph {
                                        glyph_id: g.id,
                                        x: abs_x + extra_x + g.x,
                                        y: abs_y + g.y,
                                        advance: g.advance,
                                    });
                                }

                                let brush = glyph_run.style().brush;
                                let span_match = para.spans.get(brush.span_index);
                                let line_range = line.text_range();
                                let slice = if let Some(sp) = span_match {
                                    let s = line_range.start.max(sp.start);
                                    let e = line_range.end.min(sp.end);
                                    if s < e {
                                        para.text.get(s..e).unwrap_or("")
                                    } else {
                                        ""
                                    }
                                } else {
                                    para.text.get(line_range).unwrap_or("")
                                };

                                let link_href = span_match.and_then(|s| s.link_href.clone());
                                let node_id = span_match.map(|s| s.node_id).unwrap_or(NodeId(0));

                                let run_rect = LayoutRect::new(
                                    abs_x + extra_x + glyph_run.offset(),
                                    baseline_y - metrics.ascent,
                                    glyph_run.advance().max(1.0),
                                    line_h,
                                );

                                if let Some(clip) = next_clip
                                    && (clip.width <= 1.5
                                        || clip.height <= 1.5
                                        || !run_rect.intersects(clip))
                                {
                                    continue;
                                }

                                if let Some(ref href) = link_href {
                                    out.hit_regions.push(HitRegion {
                                        rect: run_rect,
                                        node_id,
                                        href: Some(href.clone()),
                                        interactive_tag: None,
                                    });
                                }

                                let text_order = *next_order;
                                *next_order += 1;
                                let mut text_color = brush.color;
                                if effective_opacity < 0.999 {
                                    text_color.a = ((text_color.a as f32) * effective_opacity)
                                        .round()
                                        .clamp(0.0, 255.0)
                                        as u8;
                                }
                                out.text_runs.push(PositionedTextRun {
                                    node_id,
                                    text: slice.to_string(),
                                    bounds: run_rect,
                                    baseline_y,
                                    font_asset_idx,
                                    font_size: run.font_size(),
                                    normalized_coords: run.normalized_coords().to_vec(),
                                    color: text_color,
                                    underline: brush.underline,
                                    strikethrough: brush.strikethrough,
                                    is_fixed,
                                    z_index: effective_z,
                                    paint_order: text_order,
                                    clip_rect: next_clip,
                                    clip_chain: next_chain.clone(),
                                    glyphs,
                                    link_href,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    let child_content_right = taffy.style(taffy_id).ok().and_then(|st| {
        let is_block_or_stretch_col = matches!(
            st.display,
            taffy::Display::Block | taffy::Display::FlowRoot
        ) || (st.display == taffy::Display::Flex
            && st.flex_direction == taffy::FlexDirection::Column
            && st.align_items.is_stretch_or_normal());
        if is_block_or_stretch_col {
            Some(abs_x + layout.size.width - layout.border.right - layout.padding.right)
        } else {
            None
        }
    });

    if let Ok(children) = taffy.children(taffy_id) {
        for cid in children {
            collect_layout_results(
                doc,
                taffy,
                cid,
                abs_x,
                abs_y,
                child_content_right,
                is_fixed,
                is_hidden,
                effective_opacity,
                effective_z,
                next_clip,
                &next_chain,
                styled,
                font_cx,
                layout_cx,
                font_map,
                next_order,
                out,
            );
        }
    }
}

fn map_grid_template(
    items: &[taffy::GridTemplateComponent<StyloAtom>],
) -> Vec<taffy::GridTemplateComponent<String>> {
    items
        .iter()
        .map(|item| match item {
            taffy::GridTemplateComponent::Single(tsf) => {
                taffy::GridTemplateComponent::Single(*tsf)
            }
            taffy::GridTemplateComponent::Repeat(rep) => {
                taffy::GridTemplateComponent::Repeat(taffy::GridTemplateRepetition {
                    count: rep.count,
                    tracks: rep.tracks.clone(),
                    line_names: rep
                        .line_names
                        .iter()
                        .map(|names| names.iter().map(|a| a.to_string()).collect())
                        .collect(),
                })
            }
        })
        .collect()
}

fn map_grid_placement(p: &taffy::GridPlacement<StyloAtom>) -> taffy::GridPlacement<String> {
    match p {
        taffy::GridPlacement::Auto => taffy::GridPlacement::Auto,
        taffy::GridPlacement::Line(l) => taffy::GridPlacement::Line(*l),
        taffy::GridPlacement::NamedLine(s, idx) => taffy::GridPlacement::NamedLine(s.to_string(), *idx),
        taffy::GridPlacement::Span(n) => taffy::GridPlacement::Span(*n),
        taffy::GridPlacement::NamedSpan(s, n) => taffy::GridPlacement::NamedSpan(s.to_string(), *n),
    }
}

fn atom_style_to_taffy_style(s: &taffy::Style<StyloAtom>) -> taffy::Style<String> {
    taffy::Style {
        dummy: core::marker::PhantomData,
        display: s.display,
        box_sizing: s.box_sizing,
        item_is_table: s.item_is_table,
        item_is_replaced: s.item_is_replaced,
        item_is_compressible_replaced: s.item_is_compressible_replaced,
        position: s.position,
        overflow: s.overflow,
        direction: s.direction,
        scrollbar_width: s.scrollbar_width,
        contain: s.contain,
        float: s.float,
        clear: s.clear,
        size: s.size,
        min_size: s.min_size,
        max_size: s.max_size,
        aspect_ratio: s.aspect_ratio,
        inset: s.inset,
        margin: s.margin,
        padding: s.padding,
        border: s.border,
        gap: s.gap,
        align_content: s.align_content,
        justify_content: s.justify_content,
        align_items: s.align_items,
        align_self: s.align_self,
        justify_items: s.justify_items,
        justify_self: s.justify_self,
        text_align: s.text_align,
        flex_direction: s.flex_direction,
        flex_wrap: s.flex_wrap,
        flex_line_count: s.flex_line_count,
        flex_grow: s.flex_grow,
        flex_shrink: s.flex_shrink,
        flex_basis: s.flex_basis,
        grid_auto_flow: s.grid_auto_flow,
        grid_lanes_direction: s.grid_lanes_direction,
        fit_tolerance: s.fit_tolerance,
        grid_template_rows: map_grid_template(&s.grid_template_rows),
        grid_template_columns: map_grid_template(&s.grid_template_columns),
        grid_template_row_names: s.grid_template_row_names
            .iter()
            .map(|row| row.iter().map(|a| a.to_string()).collect())
            .collect(),
        grid_template_column_names: s.grid_template_column_names
            .iter()
            .map(|col| col.iter().map(|a| a.to_string()).collect())
            .collect(),
        grid_template_areas: s.grid_template_areas.as_ref().map(|gta| {
            taffy::GridTemplateAreas {
                areas: gta
                    .areas
                    .iter()
                    .map(|area| taffy::GridTemplateArea {
                        name: area.name.to_string(),
                        row_start: area.row_start,
                        row_end: area.row_end,
                        column_start: area.column_start,
                        column_end: area.column_end,
                    })
                    .collect(),
                row_count: gta.row_count,
                column_count: gta.column_count,
            }
        }),
        grid_auto_rows: s.grid_auto_rows.clone(),
        grid_auto_columns: s.grid_auto_columns.clone(),
        grid_row: taffy::Line {
            start: map_grid_placement(&s.grid_row.start),
            end: map_grid_placement(&s.grid_row.end),
        },
        grid_column: taffy::Line {
            start: map_grid_placement(&s.grid_column.start),
            end: map_grid_placement(&s.grid_column.end),
        },
    }
}

#[allow(dead_code)]
fn _check_overflow(_o: Overflow, _a: StyloAtom) {}

#[cfg(test)]
mod tests {
    use super::*;
    use borgor_style::StyleConfig;

    #[test]
    fn lays_out_flex_text_wrapping_and_links() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <style>
              .row { display: flex; flex-direction: row; gap: 16px; width: 600px; }
              .col { width: 280px; padding: 10px; background-color: #202530; }
            </style>
          </head>
          <body>
            <div class="row">
              <div id="left" class="col"><p>Hello world <a id="lnk" href="/target">Click Here</a> inside flexbox.</p></div>
              <div id="right" class="col"><button>Action</button></div>
            </div>
          </body>
        </html>"#;

        let doc = Document::parse_html(html, "https://example.com");
        let (inline_css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());
        let layout = LayoutDocument::build(&doc, &styled, &HashMap::new(), 1280.0, 800.0);

        let left_id = doc.get_element_by_id("left").unwrap();
        let right_id = doc.get_element_by_id("right").unwrap();
        let left_box = layout.boxes.iter().find(|b| b.node_id == left_id).unwrap();
        let right_box = layout.boxes.iter().find(|b| b.node_id == right_id).unwrap();

        assert!(right_box.rect.x > left_box.rect.x + 250.0);
        assert!(!layout.text_runs.is_empty());

        let link_run = layout
            .text_runs
            .iter()
            .find(|r| r.link_href.as_deref() == Some("https://example.com/target"))
            .expect("inline link hit resolved");
        let hit = layout
            .hit_test(link_run.bounds.x + 2.0, link_run.bounds.y + 2.0)
            .expect("link hit_test works");
        assert_eq!(hit.href.as_deref(), Some("https://example.com/target"));

        let matches = layout.find_text_matches("Click");
        assert!(!matches.is_empty());

        let action_run = layout
            .text_runs
            .iter()
            .find(|r| r.text.contains("Action"))
            .expect("button form control label produces a shaped text run");
        assert!(!action_run.glyphs.is_empty());

        let (selected, rects) = layout.extract_text_range(
            link_run.bounds.x - 1.0,
            link_run.bounds.y + 1.0,
            link_run.bounds.x + link_run.bounds.width + 1.0,
            link_run.bounds.y + link_run.bounds.height - 1.0,
        );
        assert!(selected.contains("Click Here"), "selected={selected:?}");
        assert!(!rects.is_empty());
    }

    #[test]
    fn lays_out_before_aspect_ratio_and_after_content() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <style>
              #thumb { display: block; position: relative; width: 500px; }
              #thumb::before { display: block; content: ""; padding-top: 56.11%; }
              #inner { position: absolute; top: 0; right: 0; bottom: 0; left: 0; }
              #lazy { visibility: hidden; width: 100%; height: 100%; min-width: 1px; min-height: 1px; }
              .meta::after { content: "•"; margin: 0 4px; }
            </style>
          </head>
          <body>
            <div id="thumb"><a id="inner" href="/watch"><img id="lazy" /></a></div>
            <div><span class="meta">2.7M</span><span>5y ago</span></div>
          </body>
        </html>"#;

        let doc = Document::parse_html(html, "https://example.com");
        let (inline_css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());
        let layout = LayoutDocument::build(&doc, &styled, &HashMap::new(), 1280.0, 800.0);

        let thumb_id = doc.get_element_by_id("thumb").unwrap();
        let inner_id = doc.get_element_by_id("inner").unwrap();
        let lazy_id = doc.get_element_by_id("lazy").unwrap();
        let thumb_box = layout.boxes.iter().find(|b| b.node_id == thumb_id).unwrap();
        let inner_box = layout.boxes.iter().find(|b| b.node_id == inner_id).unwrap();

        assert!(
            (thumb_box.rect.width - 500.0).abs() < 1.0 && (thumb_box.rect.height - 280.55).abs() < 2.0,
            "thumb rect={:?}",
            thumb_box.rect
        );
        assert!(
            (inner_box.rect.width - 500.0).abs() < 1.0 && (inner_box.rect.height - 280.55).abs() < 2.0,
            "inner rect={:?}",
            inner_box.rect
        );
        assert!(
            layout.boxes.iter().all(|b| b.node_id != lazy_id),
            "visibility:hidden img must not paint a LayoutBox"
        );
        let lazy_rect = layout.node_rects.get(&lazy_id).expect("visibility:hidden img must still record layout rect");
        assert!(
            lazy_rect.width >= 1.0 && lazy_rect.height >= 1.0,
            "lazy_rect={lazy_rect:?}"
        );
        let all_text: String = layout.text_runs.iter().map(|r| r.text.as_str()).collect();
        assert!(all_text.contains('•'), "expected ::after bullet in {all_text:?}");
    }

    #[test]
    fn lays_out_aspect_ratio_inline_block_centering_forms_and_clip_chains() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <style>
              body { margin: 0; }
              #logo { width: 80px; }
              #logo2 { width: 80px; height: auto; }
              #hdr { display: inline-block; }
              #cta { display: inline-block; width: 300px; text-align: center; }
              #lang { appearance: none; }
              #search { width: 240px; padding-left: 36px; box-sizing: border-box; }
              #card { width: 200px; height: 120px; overflow: hidden; border-radius: 12px; }
              #thumb { width: 100%; height: 100%; object-fit: cover; }
              .hnname { margin-right: 6px; }
            </style>
          </head>
          <body>
            <img id="logo" src="/logo.svg">
            <img id="logo2" src="/logo2.svg" width="144" height="144">
            <header id="hdr">Why Rust?</header>
            <a id="cta" href="/learn">GET STARTED</a>
            <select id="lang"><option>en-US</option></select>
            <input id="search" type="text" placeholder="Search">
            <div id="card"><img id="thumb" src="/t.jpg" width="480" height="360"></div>
            <div><b class="hnname">Hacker News</b><a href="/newest">new</a></div>
          </body>
        </html>"#;

        let doc = Document::parse_html(html, "https://example.com/");
        let (inline_css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());
        let mut media_sizes = HashMap::new();
        media_sizes.insert("https://example.com/logo.svg".to_string(), (144.0, 144.0));
        let layout = LayoutDocument::build(&doc, &styled, &media_sizes, 1280.0, 800.0);

        let logo = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("logo").unwrap()).unwrap();
        assert!(
            (logo.rect.width - 80.0).abs() < 1.0 && (logo.rect.height - 80.0).abs() < 1.0,
            "logo must preserve 1:1 aspect ratio, got {:?}",
            logo.rect
        );
        let logo2 = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("logo2").unwrap()).unwrap();
        assert!(
            (logo2.rect.width - 80.0).abs() < 1.0 && (logo2.rect.height - 80.0).abs() < 1.0,
            "logo2 with height:auto must preserve 1:1 aspect ratio, got {:?}",
            logo2.rect
        );

        let hdr = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("hdr").unwrap()).unwrap();
        assert!(
            hdr.rect.width > 40.0 && hdr.rect.width < 260.0,
            "inline-block header should shrink-to-fit, got {:?}",
            hdr.rect
        );

        let cta_box = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("cta").unwrap()).unwrap();
        let cta_run = layout.text_runs.iter().find(|r| r.text.contains("GET STARTED")).unwrap();
        let cta_mid = cta_box.rect.x + cta_box.rect.width * 0.5;
        let run_mid = cta_run.bounds.x + cta_run.bounds.width * 0.5;
        assert!(
            (cta_mid - run_mid).abs() < 12.0,
            "GET STARTED should be centered: cta_mid={cta_mid}, run_mid={run_mid}, run={:?}",
            cta_run.bounds
        );

        let lang_box = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("lang").unwrap()).unwrap();
        assert!(
            lang_box.rect.width < 150.0,
            "select width should fit content, got {:?}",
            lang_box.rect
        );
        let lang_run = layout.text_runs.iter().find(|r| r.text.contains("en-US")).unwrap();
        assert!(
            !lang_run.text.contains('\u{25BE}'),
            "appearance:none select must not append default caret: {:?}",
            lang_run.text
        );

        let search_box = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("search").unwrap()).unwrap();
        let search_run = layout.text_runs.iter().find(|r| r.text.contains("Search")).unwrap();
        assert!(
            search_run.bounds.x >= search_box.rect.x + 34.0,
            "placeholder must honor padding-left=36px: box={:?}, run={:?}",
            search_box.rect,
            search_run.bounds
        );

        let thumb_box = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("thumb").unwrap()).unwrap();
        assert_eq!(thumb_box.object_fit, ObjectFitMode::Cover);
        assert!(
            thumb_box.clip_chain.iter().any(|c| c.radii[0] >= 11.5),
            "thumb must inherit rounded clip chain from #card: {:?}",
            thumb_box.clip_chain
        );

        let all_text: String = layout.text_runs.iter().map(|r| r.text.as_str()).collect();
        assert!(
            all_text.contains("Hacker News") && !all_text.contains("Hacker Newsnew"),
            "margin-right on inline <b> should preserve word separation: {all_text:?}"
        );
    }

    #[test]
    fn lays_out_rustlang_highlight_wiki_cslist_and_github_carets() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <style>
              body { margin: 0; }
              .wrap { width: 1100px; }
              section header { display: inline-block; padding: 10px 0 30px 0; }
              section header h2 { margin: 0; font-size: 48px; }
              .highlight { height: 12px; width: 120%; max-width: 90vw; background: #2e2459; }

              .mw-parser-output ul.cslist { margin: 0; padding: 0; display: inline-block; list-style: none; }
              .mw-parser-output .cslist li { margin: 0; padding: 0 0.25em 0 0; display: inline-block; }
              .mw-parser-output .cslist li:after { content: ", "; }
              .mw-parser-output .cslist li:last-child:after { content: none; }

              .gh-bar { display: flex; justify-content: flex-end; gap: 16px; width: 900px; }
              .select-menu-button { display: inline-block; padding: 0 15px; white-space: nowrap; }
              .select-menu-button:after { content: ""; border: 4px solid #333; border-bottom-color: transparent; border-left-color: transparent; border-right-color: transparent; width: 0; height: 0; display: inline-block; }
            </style>
          </head>
          <body>
            <section>
              <div class="wrap">
                <header id="why-hdr">
                  <h2>Why Rust?</h2>
                  <div id="why-bar" class="highlight"></div>
                </header>
                <div>Next block</div>
              </div>
            </section>
            <div class="mw-parser-output">
              <table style="width: 300px"><tr><th>Paradigms</th><td>
                <ul class="cslist">
                  <li id="li1"><a href="/m">Multi-paradigm</a>: <a href="/c">concurrent</a></li>
                  <li id="li2"><a href="/f">functional</a></li>
                  <li id="li3"><a href="/g">generic</a></li>
                </ul>
              </td></tr></table>
            </div>
            <div class="gh-bar">
              <details><summary id="gh-sum" class="select-menu-button">Spoken Language: <span class="text-bold">Any</span></summary></details>
            </div>
          </body>
        </html>"#;

        let doc = Document::parse_html(html, "https://example.com/");
        let (inline_css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = inline_css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());
        let layout = LayoutDocument::build(&doc, &styled, &HashMap::new(), 1280.0, 800.0);

        let why_hdr = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("why-hdr").unwrap()).unwrap();
        let why_bar = layout.boxes.iter().find(|b| b.node_id == doc.get_element_by_id("why-bar").unwrap()).unwrap();
        assert!(
            why_hdr.rect.width < 450.0,
            "standalone inline-block header must shrink-to-fit, got {:?}",
            why_hdr.rect
        );
        assert!(
            why_bar.rect.width < 550.0 && why_bar.rect.width > why_hdr.rect.width,
            "highlight bar (120%) should match header width, got bar={:?}, hdr={:?}",
            why_bar.rect,
            why_hdr.rect
        );

        let li2_runs: Vec<_> = layout
            .text_runs
            .iter()
            .filter(|r| r.text.contains("functional") || r.text.contains(','))
            .collect();
        let func_run = li2_runs
            .iter()
            .find(|r| r.text.contains("functional"))
            .unwrap();
        let comma_near_func = li2_runs
            .iter()
            .find(|r| (r.bounds.y - func_run.bounds.y).abs() < 4.0 && r.text.contains(','));
        assert!(
            comma_near_func.is_some(),
            "Wikipedia .cslist comma must sit on the same line as 'functional': runs={:?}",
            li2_runs.iter().map(|r| (&r.text, r.bounds)).collect::<Vec<_>>()
        );

        let gh_sum_id = doc.get_element_by_id("gh-sum").unwrap();
        let gh_text = layout.text_runs.iter().find(|r| r.text.contains("Spoken Language")).unwrap();
        let gh_caret = layout.boxes.iter().rev().find(|b| b.node_id == gh_sum_id && b.border[0] >= 3.5).unwrap();
        assert!(
            (gh_caret.rect.y - gh_text.bounds.y).abs() < 16.0 && gh_caret.rect.x > gh_text.bounds.x + 50.0,
            "GitHub caret must sit inline right of text: text={:?}, caret={:?}",
            gh_text.bounds,
            gh_caret.rect
        );
    }

    #[test]
    fn resolves_root_percent_height_opacity_canvas_z_and_inline_block_spaces() {
        // 1. Full-viewport 100% height app should not collapse to 0px under overflow: hidden
        let html_vh = r#"<html><head><style>
            html, body { height: 100%; margin: 0; }
            #root { height: 100%; overflow: hidden; background: #18181b; }
        </style></head><body><div id="root"><p>Live Stream</p></div></body></html>"#;
        let doc_vh = Document::parse_html(html_vh, "https://example.com");
        let (css_vh, _) = doc_vh.collect_stylesheets();
        let css_vh_refs: Vec<&str> = css_vh.iter().map(String::as_str).collect();
        let styled_vh = StyledDocument::compute(&doc_vh, &css_vh_refs, &StyleConfig::default());
        let layout_vh = LayoutDocument::build(&doc_vh, &styled_vh, &HashMap::new(), 1280.0, 720.0);
        let root_id = doc_vh.get_element_by_id("root").unwrap();
        let root_box = layout_vh.boxes.iter().find(|b| b.node_id == root_id).unwrap();
        assert!(
            (root_box.rect.height - 720.0).abs() < 1.0,
            "root height:100% should resolve to viewport 720px, got {:?}",
            root_box.rect
        );

        // 2. CSS 2.2 Appendix E: negative z-index hero paints on top of <body> background
        // 3. Ancestor opacity: 0 hides child boxes and text; opacity: 0.5 propagates
        // 4. Inline spaces around inline-block siblings are preserved
        let html = r#"<html><head><style>
            body { background: #ffffff; margin: 0; }
            #hero-bg { position: relative; z-index: -10; width: 400px; height: 200px; background: #7360f2; }
            #ghost { opacity: 0; }
            #ghost-child { width: 40px; height: 40px; background: #000000; }
            #half { opacity: 0.5; }
            #half-child { width: 40px; height: 40px; background: #ff0000; }
            .pill { display: inline-block; }
        </style></head><body id="pg-body">
            <div id="hero-bg">Hero</div>
            <div id="ghost"><div id="ghost-child">Hidden Text</div></div>
            <div id="half"><div id="half-child">Half</div></div>
            <p id="sentence">and <span class="pill">agents</span> in <span class="pill">channels</span></p>
        </body></html>"#;
        let doc = Document::parse_html(html, "https://example.com");
        let (css, _) = doc.collect_stylesheets();
        let css_refs: Vec<&str> = css.iter().map(String::as_str).collect();
        let styled = StyledDocument::compute(&doc, &css_refs, &StyleConfig::default());
        let layout = LayoutDocument::build(&doc, &styled, &HashMap::new(), 1280.0, 720.0);

        let body_id = doc.get_element_by_id("pg-body").unwrap();
        let hero_id = doc.get_element_by_id("hero-bg").unwrap();
        let body_idx = layout.boxes.iter().position(|b| b.node_id == body_id).unwrap();
        let hero_idx = layout.boxes.iter().position(|b| b.node_id == hero_id).unwrap();
        assert!(
            hero_idx > body_idx,
            "z-index:-10 hero must paint after body canvas background (body_idx={body_idx}, hero_idx={hero_idx})"
        );

        let ghost_child = doc.get_element_by_id("ghost-child").unwrap();
        assert!(
            !layout.boxes.iter().any(|b| b.node_id == ghost_child),
            "opacity:0 ancestor must hide child boxes"
        );
        assert!(
            !layout.text_runs.iter().any(|t| t.text.contains("Hidden Text")),
            "opacity:0 ancestor must hide child text"
        );

        let half_child = doc.get_element_by_id("half-child").unwrap();
        let half_box = layout.boxes.iter().find(|b| b.node_id == half_child).unwrap();
        assert!(
            (half_box.opacity - 0.5).abs() < 0.01,
            "opacity:0.5 must propagate to child box, got {}",
            half_box.opacity
        );

        let and_run = layout.text_runs.iter().find(|r| r.text.contains("and")).unwrap();
        let agents_run = layout.text_runs.iter().find(|r| r.text.contains("agents")).unwrap();
        let in_run = layout.text_runs.iter().find(|r| r.text.trim() == "in").unwrap();
        let channels_run = layout.text_runs.iter().find(|r| r.text.contains("channels")).unwrap();
        assert!(and_run.text.ends_with(' '), "expected trailing space on 'and ': {:?}", and_run.text);
        assert!(in_run.text.starts_with(' ') && in_run.text.ends_with(' '), "expected spaces on ' in ': {:?}", in_run.text);
        let d_end = and_run.glyphs[2].x + and_run.glyphs[2].advance;
        assert!(
            agents_run.bounds.x > d_end + 3.0,
            "expected visual space between 'and' (end={d_end}) and 'agents' (x={})",
            agents_run.bounds.x
        );
        let agents_end = agents_run.bounds.x + agents_run.bounds.width;
        let i_start = in_run.glyphs[1].x;
        assert!(
            i_start > agents_end + 3.0,
            "expected visual space between 'agents' (end={agents_end}) and 'in' (i_x={i_start})"
        );
        let n_end = in_run.glyphs[2].x + in_run.glyphs[2].advance;
        assert!(
            channels_run.bounds.x > n_end + 3.0,
            "expected visual space between 'in' (end={n_end}) and 'channels' (x={})",
            channels_run.bounds.x
        );
    }
}
