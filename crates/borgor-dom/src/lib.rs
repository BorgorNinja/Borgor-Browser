use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use html5ever::tendril::{StrTendril, TendrilSink};
use html5ever::{Attribute, ExpandedName, QualName, ns, parse_document, parse_fragment};
use markup5ever::interface::{ElementFlags, NodeOrText, QuirksMode, TreeSink};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomAttr {
    pub namespace: String,
    pub name: String,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct ElementData {
    pub tag_name: String,
    pub namespace: String,
    pub attrs: Vec<DomAttr>,
    pub id_attr: Option<String>,
    pub classes: Vec<String>,
}

impl ElementData {
    pub fn get_attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(name))
            .map(|a| a.value.as_str())
    }

    pub fn set_attr(&mut self, namespace: &str, name: &str, value: String) {
        if name.eq_ignore_ascii_case("id") {
            self.id_attr = if value.is_empty() {
                None
            } else {
                Some(value.clone())
            };
        } else if name.eq_ignore_ascii_case("class") {
            self.classes = value
                .split_ascii_whitespace()
                .map(str::to_string)
                .collect();
        }
        if let Some(existing) = self
            .attrs
            .iter_mut()
            .find(|a| a.name.eq_ignore_ascii_case(name))
        {
            existing.value = value;
        } else {
            self.attrs.push(DomAttr {
                namespace: namespace.to_string(),
                name: name.to_string(),
                value,
            });
        }
    }

    pub fn remove_attr(&mut self, name: &str) {
        if name.eq_ignore_ascii_case("id") {
            self.id_attr = None;
        } else if name.eq_ignore_ascii_case("class") {
            self.classes.clear();
        }
        self.attrs.retain(|a| !a.name.eq_ignore_ascii_case(name));
    }

    pub fn has_class(&self, cls: &str) -> bool {
        self.classes.iter().any(|c| c == cls)
    }
}

#[derive(Debug, Clone)]
pub enum NodeKind {
    Document,
    Doctype { name: String },
    Element(ElementData),
    Text(String),
    Comment(String),
}

#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub kind: NodeKind,
}

impl Node {
    pub fn as_element(&self) -> Option<&ElementData> {
        match &self.kind {
            NodeKind::Element(el) => Some(el),
            _ => None,
        }
    }

    pub fn as_element_mut(&mut self) -> Option<&mut ElementData> {
        match &mut self.kind {
            NodeKind::Element(el) => Some(el),
            _ => None,
        }
    }

    pub fn as_text(&self) -> Option<&str> {
        match &self.kind {
            NodeKind::Text(t) => Some(t.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptEntry {
    pub node_id: NodeId,
    pub src: Option<String>,
    pub inline_code: String,
    pub is_module: bool,
    pub is_defer: bool,
    pub is_async: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormControlState {
    pub value: String,
    pub checked: bool,
}

#[derive(Debug, Clone)]
pub struct Document {
    pub nodes: Vec<Node>,
    pub root: NodeId,
    pub base_url: String,
    pub quirks_mode: QuirksMode,
    pub hovered_node: Option<NodeId>,
    pub focused_node: Option<NodeId>,
    pub form_states: HashMap<NodeId, FormControlState>,
    pub dirty_generation: u64,
}

impl Document {
    pub fn new(base_url: impl Into<String>) -> Self {
        let root = NodeId(0);
        Self {
            nodes: vec![Node {
                id: root,
                parent: None,
                children: Vec::new(),
                kind: NodeKind::Document,
            }],
            root,
            base_url: base_url.into(),
            quirks_mode: QuirksMode::NoQuirks,
            hovered_node: None,
            focused_node: None,
            form_states: HashMap::new(),
            dirty_generation: 1,
        }
    }

    pub fn parse_html(html: &str, base_url: &str) -> Self {
        let sink = DomTreeSink::new(base_url);
        parse_document(sink, Default::default())
            .from_utf8()
            .read_from(&mut html.as_bytes())
            .expect("infallible HTML5 UTF-8 slice reader")
    }

    pub fn node(&self, id: NodeId) -> &Node {
        &self.nodes[id.0]
    }

    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        &mut self.nodes[id.0]
    }

    pub fn alloc_node(&mut self, kind: NodeKind) -> NodeId {
        let id = NodeId(self.nodes.len());
        self.nodes.push(Node {
            id,
            parent: None,
            children: Vec::new(),
            kind,
        });
        id
    }

    pub fn create_element(&mut self, tag_name: &str, namespace: &str) -> NodeId {
        self.dirty_generation += 1;
        self.alloc_node(NodeKind::Element(ElementData {
            tag_name: tag_name.to_ascii_lowercase(),
            namespace: namespace.to_string(),
            attrs: Vec::new(),
            id_attr: None,
            classes: Vec::new(),
        }))
    }

    pub fn create_text(&mut self, text: impl Into<String>) -> NodeId {
        self.dirty_generation += 1;
        self.alloc_node(NodeKind::Text(text.into()))
    }

    fn is_ancestor_or_self(&self, candidate_ancestor: NodeId, mut node: NodeId) -> bool {
        loop {
            if node == candidate_ancestor {
                return true;
            }
            match self.nodes[node.0].parent {
                Some(p) => node = p,
                None => return false,
            }
        }
    }

    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        if self.is_ancestor_or_self(child, parent) {
            return;
        }
        if let Some(old_parent) = self.nodes[child.0].parent {
            self.nodes[old_parent.0].children.retain(|&c| c != child);
        }
        self.nodes[child.0].parent = Some(parent);
        if !self.nodes[parent.0].children.contains(&child) {
            self.nodes[parent.0].children.push(child);
        }
        self.dirty_generation += 1;
    }

    pub fn remove_child(&mut self, parent: NodeId, child: NodeId) {
        self.nodes[parent.0].children.retain(|&c| c != child);
        if self.nodes[child.0].parent == Some(parent) {
            self.nodes[child.0].parent = None;
        }
        self.dirty_generation += 1;
    }

    pub fn set_attr(&mut self, node: NodeId, name: &str, value: impl Into<String>) {
        if let Some(el) = self.nodes[node.0].as_element_mut() {
            el.set_attr("", name, value.into());
            self.dirty_generation += 1;
        }
    }

    pub fn set_text_content(&mut self, node: NodeId, text: &str) {
        let children: Vec<NodeId> = self.nodes[node.0].children.clone();
        for c in children {
            self.remove_child(node, c);
        }
        if matches!(self.nodes[node.0].kind, NodeKind::Text(_)) {
            self.nodes[node.0].kind = NodeKind::Text(text.to_string());
        } else {
            let tid = self.create_text(text);
            self.append_child(node, tid);
        }
        self.dirty_generation += 1;
    }

    pub fn insert_before(&mut self, parent: NodeId, new_child: NodeId, ref_child: Option<NodeId>) {
        if self.is_ancestor_or_self(new_child, parent) {
            return;
        }
        if let Some(old_parent) = self.nodes[new_child.0].parent {
            self.nodes[old_parent.0].children.retain(|&c| c != new_child);
        }
        self.nodes[new_child.0].parent = Some(parent);
        let children = &mut self.nodes[parent.0].children;
        children.retain(|&c| c != new_child);
        if let Some(rc) = ref_child
            && let Some(pos) = children.iter().position(|&c| c == rc)
        {
            children.insert(pos, new_child);
        } else {
            children.push(new_child);
        }
        self.dirty_generation += 1;
    }

    pub fn clone_node(&mut self, node: NodeId, deep: bool) -> NodeId {
        let kind = self.nodes[node.0].kind.clone();
        let cloned = self.alloc_node(kind);
        if deep {
            let kids = self.nodes[node.0].children.clone();
            for kid in kids {
                let ck = self.clone_node(kid, true);
                self.append_child(cloned, ck);
            }
        }
        self.dirty_generation += 1;
        cloned
    }

    pub fn outer_html(&self, node: NodeId) -> String {
        let mut out = String::new();
        self.serialize_node_html(node, &mut out);
        out
    }

    pub fn inner_html(&self, node: NodeId) -> String {
        let mut out = String::new();
        for &cid in &self.nodes[node.0].children {
            self.serialize_node_html(cid, &mut out);
        }
        out
    }

    fn serialize_node_html(&self, node: NodeId, out: &mut String) {
        match &self.nodes[node.0].kind {
            NodeKind::Document => {
                for &cid in &self.nodes[node.0].children {
                    self.serialize_node_html(cid, out);
                }
            }
            NodeKind::Doctype { name } => {
                out.push_str("<!DOCTYPE ");
                out.push_str(name);
                out.push('>');
            }
            NodeKind::Comment(c) => {
                out.push_str("<!--");
                out.push_str(c);
                out.push_str("-->");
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
            NodeKind::Element(el) => {
                out.push('<');
                out.push_str(&el.tag_name);
                for a in &el.attrs {
                    out.push(' ');
                    out.push_str(&a.name);
                    out.push_str("=\"");
                    for ch in a.value.chars() {
                        match ch {
                            '&' => out.push_str("&amp;"),
                            '"' => out.push_str("&quot;"),
                            '<' => out.push_str("&lt;"),
                            _ => out.push(ch),
                        }
                    }
                    out.push('"');
                }
                out.push('>');
                let void_tag = matches!(
                    el.tag_name.as_str(),
                    "area" | "base" | "br" | "col" | "embed" | "hr" | "img" | "input"
                        | "link" | "meta" | "param" | "source" | "track" | "wbr"
                );
                if !void_tag {
                    for &cid in &self.nodes[node.0].children {
                        self.serialize_node_html(cid, out);
                    }
                    out.push_str("</");
                    out.push_str(&el.tag_name);
                    out.push('>');
                }
            }
        }
    }

    pub fn set_inner_html(&mut self, node: NodeId, html: &str) {
        let children: Vec<NodeId> = self.nodes[node.0].children.clone();
        for c in children {
            self.remove_child(node, c);
        }

        let context = QualName::new(None, ns!(html), "div".into());
        let parsed = parse_fragment(
            DomTreeSink::new(&self.base_url),
            Default::default(),
            context,
            Vec::new(),
            false,
        )
        .from_utf8()
        .read_from(&mut html.as_bytes())
        .expect("infallible fragment parse");

        // Root of fragment parse holds <html> container created by html5ever
        let fragment_root = parsed
            .first_element_by_tag("html")
            .unwrap_or(parsed.root);
        for &kid in &parsed.node(fragment_root).children {
            let cloned = self.import_subtree(&parsed, kid);
            self.append_child(node, cloned);
        }
        self.dirty_generation += 1;
    }

    fn import_subtree(&mut self, other: &Document, other_id: NodeId) -> NodeId {
        let cloned_id = self.alloc_node(other.node(other_id).kind.clone());
        for &child in &other.node(other_id).children {
            let cloned_child = self.import_subtree(other, child);
            self.append_child(cloned_id, cloned_child);
        }
        cloned_id
    }

    pub fn text_content(&self, node: NodeId) -> String {
        let mut out = String::new();
        self.collect_text(node, &mut out);
        out
    }

    fn collect_text(&self, node: NodeId, out: &mut String) {
        match &self.nodes[node.0].kind {
            NodeKind::Text(t) => out.push_str(t),
            NodeKind::Element(_) | NodeKind::Document => {
                for &child in &self.nodes[node.0].children {
                    self.collect_text(child, out);
                }
            }
            NodeKind::Doctype { .. } | NodeKind::Comment(_) => {}
        }
    }

    pub fn html_element(&self) -> Option<NodeId> {
        self.first_element_by_tag("html")
    }

    pub fn body_element(&self) -> Option<NodeId> {
        self.first_element_by_tag("body")
    }

    pub fn title(&self) -> String {
        let mut fallback = None;
        for (i, node) in self.nodes.iter().enumerate() {
            if let Some(el) = node.as_element()
                && el.tag_name == "title"
            {
                let id = NodeId(i);
                let mut inside_svg = false;
                let mut p = node.parent;
                while let Some(pid) = p {
                    if let Some(pel) = self.nodes[pid.0].as_element()
                        && pel.tag_name == "svg"
                    {
                        inside_svg = true;
                        break;
                    }
                    p = self.nodes[pid.0].parent;
                }
                let raw = self.text_content(id);
                let normalized = raw.split_whitespace().collect::<Vec<_>>().join(" ");
                if normalized.is_empty() {
                    continue;
                }
                if !inside_svg {
                    return normalized;
                }
                if fallback.is_none() {
                    fallback = Some(normalized);
                }
            }
        }
        fallback.unwrap_or_default()
    }

    pub fn effective_base_url(&self) -> String {
        if let Some(base_id) = self.first_element_by_tag("base")
            && let Some(el) = self.nodes[base_id.0].as_element()
            && let Some(href) = el.get_attr("href")
            && let Ok(base) = url::Url::parse(&self.base_url)
            && let Ok(joined) = base.join(href)
        {
            return joined.to_string();
        }
        self.base_url.clone()
    }

    pub fn first_element_by_tag(&self, tag: &str) -> Option<NodeId> {
        self.nodes
            .iter()
            .find(|n| {
                n.parent.is_some()
                    && n.as_element()
                        .is_some_and(|e| e.tag_name.eq_ignore_ascii_case(tag))
            })
            .map(|n| n.id)
    }

    pub fn get_element_by_id(&self, id: &str) -> Option<NodeId> {
        self.nodes
            .iter()
            .find(|n| {
                n.parent.is_some()
                    && n.as_element()
                        .and_then(|e| e.id_attr.as_deref())
                        .is_some_and(|v| v == id)
            })
            .map(|n| n.id)
    }

    pub fn query_selector_simple(&self, selector: &str) -> Vec<NodeId> {
        self.query_selector_within(self.root, selector)
    }

    pub fn query_selector_within(&self, scope: NodeId, selector: &str) -> Vec<NodeId> {
        let complexes = parse_selector_list(selector);
        if complexes.is_empty() {
            return Vec::new();
        }
        let mut results = Vec::new();
        self.walk_preorder(scope, &mut |id| {
            if id == scope {
                return;
            }
            if self.nodes[id.0].as_element().is_none() {
                return;
            }
            if complexes.iter().any(|chain| self.matches_complex(id, chain, None)) {
                results.push(id);
            }
        });
        results
    }

    pub fn matches_selector(&self, id: NodeId, selector: &str) -> bool {
        if self.nodes.get(id.0).and_then(|n| n.as_element()).is_none() {
            return false;
        }
        let complexes = parse_selector_list(selector);
        complexes.iter().any(|chain| self.matches_complex(id, chain, None))
    }

    fn element_siblings(&self, id: NodeId) -> Vec<NodeId> {
        let Some(parent) = self.nodes.get(id.0).and_then(|n| n.parent) else {
            return Vec::new();
        };
        self.nodes[parent.0]
            .children
            .iter()
            .copied()
            .filter(|cid| self.nodes[cid.0].as_element().is_some())
            .collect()
    }

    fn prev_element_sibling(&self, id: NodeId) -> Option<NodeId> {
        let parent = self.nodes.get(id.0)?.parent?;
        let mut prev = None;
        for &cid in &self.nodes[parent.0].children {
            if cid == id {
                return prev;
            }
            if self.nodes[cid.0].as_element().is_some() {
                prev = Some(cid);
            }
        }
        None
    }

    fn matches_complex(
        &self,
        id: NodeId,
        chain: &[(Combinator, CompoundSelector)],
        idx_opt: Option<usize>,
    ) -> bool {
        if chain.is_empty() {
            return false;
        }
        let idx = idx_opt.unwrap_or(chain.len() - 1);
        let (comb, ref compound) = chain[idx];
        if !self.matches_compound(id, compound) {
            return false;
        }
        if idx == 0 {
            return true;
        }
        match comb {
            Combinator::None => true,
            Combinator::Child => {
                let Some(parent) = self.nodes[id.0].parent else {
                    return false;
                };
                self.nodes[parent.0].as_element().is_some()
                    && self.matches_complex(parent, chain, Some(idx - 1))
            }
            Combinator::Descendant => {
                let mut cur = self.nodes[id.0].parent;
                while let Some(pid) = cur {
                    if self.nodes[pid.0].as_element().is_some()
                        && self.matches_complex(pid, chain, Some(idx - 1))
                    {
                        return true;
                    }
                    cur = self.nodes[pid.0].parent;
                }
                false
            }
            Combinator::AdjacentSibling => {
                let Some(prev) = self.prev_element_sibling(id) else {
                    return false;
                };
                self.matches_complex(prev, chain, Some(idx - 1))
            }
            Combinator::GeneralSibling => {
                let mut cur = self.prev_element_sibling(id);
                while let Some(prev) = cur {
                    if self.matches_complex(prev, chain, Some(idx - 1)) {
                        return true;
                    }
                    cur = self.prev_element_sibling(prev);
                }
                false
            }
        }
    }

    fn matches_compound(&self, id: NodeId, comp: &CompoundSelector) -> bool {
        if comp.invalid {
            return false;
        }
        let Some(el) = self.nodes[id.0].as_element() else {
            return false;
        };
        if let Some(ref tag) = comp.tag
            && !el.tag_name.eq_ignore_ascii_case(tag)
        {
            return false;
        }
        if let Some(ref req_id) = comp.id
            && el.id_attr.as_deref() != Some(req_id.as_str())
        {
            return false;
        }
        for cls in &comp.classes {
            if !el.has_class(cls) {
                return false;
            }
        }
        for attr in &comp.attrs {
            let Some(val) = el.get_attr(&attr.name) else {
                return false;
            };
            if let Some(ref op) = attr.op {
                let (lhs, rhs) = if attr.case_insensitive {
                    (val.to_ascii_lowercase(), attr.value.to_ascii_lowercase())
                } else {
                    (val.to_string(), attr.value.clone())
                };
                let ok = match op {
                    AttrOp::Exact => lhs == rhs,
                    AttrOp::Includes => !rhs.is_empty() && lhs.split_ascii_whitespace().any(|w| w == rhs),
                    AttrOp::DashMatch => lhs == rhs || lhs.starts_with(&format!("{rhs}-")),
                    AttrOp::Prefix => !rhs.is_empty() && lhs.starts_with(&rhs),
                    AttrOp::Suffix => !rhs.is_empty() && lhs.ends_with(&rhs),
                    AttrOp::Substring => !rhs.is_empty() && lhs.contains(&rhs),
                };
                if !ok {
                    return false;
                }
            }
        }
        for pseudo in &comp.pseudos {
            let ok = match pseudo {
                PseudoMatcher::Not(inner) => !self.matches_selector(id, inner),
                PseudoMatcher::Is(inner) => self.matches_selector(id, inner),
                PseudoMatcher::FirstChild => {
                    self.element_siblings(id).first().copied() == Some(id)
                }
                PseudoMatcher::LastChild => {
                    self.element_siblings(id).last().copied() == Some(id)
                }
                PseudoMatcher::OnlyChild => {
                    let sibs = self.element_siblings(id);
                    sibs.len() == 1 && sibs[0] == id
                }
                PseudoMatcher::NthChild { a, b } => {
                    let sibs = self.element_siblings(id);
                    if let Some(pos) = sibs.iter().position(|&s| s == id) {
                        let idx1 = (pos + 1) as i32;
                        if *a == 0 {
                            idx1 == *b
                        } else {
                            let diff = idx1 - *b;
                            diff % *a == 0 && diff / *a >= 0
                        }
                    } else {
                        false
                    }
                }
                PseudoMatcher::Empty => self.nodes[id.0].children.is_empty(),
                PseudoMatcher::Root => el.tag_name.eq_ignore_ascii_case("html"),
                PseudoMatcher::Checked => el.get_attr("checked").is_some(),
                PseudoMatcher::Disabled => el.get_attr("disabled").is_some(),
                PseudoMatcher::Enabled => {
                    matches!(
                        el.tag_name.as_str(),
                        "button" | "input" | "select" | "textarea" | "option" | "optgroup"
                    ) && el.get_attr("disabled").is_none()
                }
                PseudoMatcher::Link => {
                    matches!(el.tag_name.as_str(), "a" | "area") && el.get_attr("href").is_some()
                }
                PseudoMatcher::Never => false,
            };
            if !ok {
                return false;
            }
        }
        true
    }

    pub fn collect_stylesheets(&self) -> (Vec<String>, Vec<String>) {
        let mut inline_css = Vec::new();
        let mut external_urls = Vec::new();
        let base = self.effective_base_url();

        self.walk_preorder(self.root, &mut |id| {
            let Some(el) = self.nodes[id.0].as_element() else {
                return;
            };
            if el.tag_name == "style" {
                let text = self.text_content(id);
                if !text.trim().is_empty() {
                    inline_css.push(text);
                }
            } else if el.tag_name == "link"
                && let Some(rel) = el.get_attr("rel")
                && rel.split_ascii_whitespace().any(|r| r.eq_ignore_ascii_case("stylesheet"))
                && let Some(href) = el.get_attr("href")
                && let Ok(parsed_base) = url::Url::parse(&base)
                && let Ok(joined) = parsed_base.join(href.trim())
            {
                external_urls.push(joined.to_string());
            }
        });
        (inline_css, external_urls)
    }

    pub fn collect_import_maps(&self) -> Vec<String> {
        let mut maps = Vec::new();
        self.walk_preorder(self.root, &mut |id| {
            let Some(el) = self.nodes[id.0].as_element() else {
                return;
            };
            if el.tag_name == "script"
                && el
                    .get_attr("type")
                    .is_some_and(|t| t.trim().eq_ignore_ascii_case("importmap"))
            {
                let text = self.text_content(id);
                if !text.trim().is_empty() {
                    maps.push(text);
                }
            }
        });
        maps
    }

    pub fn collect_module_preloads(&self) -> Vec<String> {
        let mut urls = Vec::new();
        let base = self.effective_base_url();
        let Ok(parsed_base) = url::Url::parse(&base) else {
            return urls;
        };
        self.walk_preorder(self.root, &mut |id| {
            let Some(el) = self.nodes[id.0].as_element() else {
                return;
            };
            if el.tag_name == "link"
                && let Some(rel) = el.get_attr("rel")
                && rel
                    .split_ascii_whitespace()
                    .any(|r| r.eq_ignore_ascii_case("modulepreload"))
                && let Some(href) = el.get_attr("href")
                && let Ok(joined) = parsed_base.join(href.trim())
            {
                urls.push(joined.to_string());
            }
        });
        urls
    }

    pub fn collect_scripts(&self) -> Vec<ScriptEntry> {
        let mut scripts = Vec::new();
        let base = self.effective_base_url();

        self.walk_preorder(self.root, &mut |id| {
            let Some(el) = self.nodes[id.0].as_element() else {
                return;
            };
            if el.tag_name != "script" {
                return;
            }
            let ty = el.get_attr("type").unwrap_or("").trim();
            let is_module = ty.eq_ignore_ascii_case("module");
            let executable = ty.is_empty()
                || is_module
                || ty.eq_ignore_ascii_case("text/javascript")
                || ty.eq_ignore_ascii_case("application/javascript")
                || ty.eq_ignore_ascii_case("application/ecmascript");
            if !executable {
                return;
            }

            let src = el.get_attr("src").and_then(|s| {
                url::Url::parse(&base)
                    .ok()
                    .and_then(|b| b.join(s.trim()).ok())
                    .map(|u| u.to_string())
            });
            let inline_code = if src.is_none() {
                self.text_content(id)
            } else {
                String::new()
            };
            scripts.push(ScriptEntry {
                node_id: id,
                src,
                inline_code,
                is_module,
                is_defer: el.get_attr("defer").is_some(),
                is_async: el.get_attr("async").is_some(),
            });
        });
        scripts
    }

    pub fn collect_image_urls(&self) -> Vec<String> {
        let base = self.effective_base_url();
        let mut seen = HashSet::new();
        let mut urls = Vec::new();
        self.walk_preorder(self.root, &mut |id| {
            let Some(el) = self.nodes[id.0].as_element() else {
                return;
            };
            if el.tag_name == "img"
                && let Some(src) = el.get_attr("src").filter(|s| !s.trim().is_empty())
                && let Ok(parsed_base) = url::Url::parse(&base)
                && let Ok(joined) = parsed_base.join(src.trim())
            {
                let u = joined.to_string();
                if seen.insert(u.clone()) {
                    urls.push(u);
                }
            }
        });
        urls
    }

    pub fn collect_media_urls(&self) -> Vec<(NodeId, String, bool)> {
        let base = self.effective_base_url();
        let mut items = Vec::new();
        self.walk_preorder(self.root, &mut |id| {
            let Some(el) = self.nodes[id.0].as_element() else {
                return;
            };
            if el.tag_name != "video" && el.tag_name != "audio" {
                return;
            }
            let autoplay = el.get_attr("autoplay").is_some();
            if let Some(src) = el.get_attr("src").filter(|s| !s.trim().is_empty())
                && let Ok(b) = url::Url::parse(&base)
                && let Ok(u) = b.join(src.trim())
            {
                items.push((id, u.to_string(), autoplay));
                return;
            }
            for &child in &self.nodes[id.0].children {
                if let Some(cel) = self.nodes[child.0].as_element()
                    && cel.tag_name == "source"
                    && let Some(src) = cel.get_attr("src").filter(|s| !s.trim().is_empty())
                    && let Ok(b) = url::Url::parse(&base)
                    && let Ok(u) = b.join(src.trim())
                {
                    items.push((id, u.to_string(), autoplay));
                    break;
                }
            }
        });
        items
    }

    pub fn walk_preorder(&self, root: NodeId, f: &mut impl FnMut(NodeId)) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            f(id);
            stack.extend(self.nodes[id.0].children.iter().rev().copied());
        }
    }

    pub fn form_value(&self, node: NodeId) -> String {
        if let Some(state) = self.form_states.get(&node) {
            return state.value.clone();
        }
        if let Some(el) = self.nodes[node.0].as_element() {
            if el.tag_name == "textarea" {
                return self.text_content(node);
            }
            return el.get_attr("value").unwrap_or("").to_string();
        }
        String::new()
    }

    pub fn form_checked(&self, node: NodeId) -> bool {
        if let Some(state) = self.form_states.get(&node) {
            return state.checked;
        }
        self.nodes[node.0]
            .as_element()
            .is_some_and(|e| e.get_attr("checked").is_some())
    }

    pub fn set_form_value(&mut self, node: NodeId, value: String) {
        let checked = self.form_checked(node);
        self.form_states
            .insert(node, FormControlState { value, checked });
        self.dirty_generation += 1;
    }

    pub fn toggle_form_checked(&mut self, node: NodeId) {
        let value = self.form_value(node);
        let checked = !self.form_checked(node);
        self.form_states
            .insert(node, FormControlState { value, checked });
        self.dirty_generation += 1;
    }

    pub fn ancestor_href(&self, mut node: NodeId) -> Option<String> {
        let base = self.effective_base_url();
        loop {
            if let Some(el) = self.nodes[node.0].as_element()
                && el.tag_name == "a"
                && let Some(href) = el.get_attr("href")
                && !href.trim().is_empty()
            {
                if let Ok(b) = url::Url::parse(&base)
                    && let Ok(u) = b.join(href.trim())
                {
                    return Some(u.to_string());
                }
                return Some(href.trim().to_string());
            }
            node = self.nodes[node.0].parent?;
        }
    }

    pub fn find_parent(&self, child: NodeId) -> Option<NodeId> {
        self.nodes.get(child.0).and_then(|n| n.parent)
    }

    pub fn prev_sibling(&self, node: NodeId) -> Option<NodeId> {
        let parent = self.nodes.get(node.0)?.parent?;
        let children = &self.nodes[parent.0].children;
        let idx = children.iter().position(|&c| c == node)?;
        idx.checked_sub(1).and_then(|i| children.get(i).copied())
    }

    pub fn next_sibling(&self, node: NodeId) -> Option<NodeId> {
        let parent = self.nodes.get(node.0)?.parent?;
        let children = &self.nodes[parent.0].children;
        let idx = children.iter().position(|&c| c == node)?;
        children.get(idx + 1).copied()
    }

    pub fn ancestor_chain(&self, mut node: NodeId) -> Vec<NodeId> {
        let mut chain = Vec::new();
        loop {
            chain.push(node);
            if let Some(p) = self.nodes.get(node.0).and_then(|n| n.parent) {
                node = p;
            } else {
                break;
            }
        }
        chain.reverse();
        chain
    }

    pub fn collect_focusable_nodes(&self) -> Vec<NodeId> {
        let mut out = Vec::new();
        self.walk_preorder(self.root, &mut |id| {
            let Some(el) = self.nodes[id.0].as_element() else {
                return;
            };
            if el.get_attr("disabled").is_some() {
                return;
            }
            let is_hidden_input = el.tag_name == "input"
                && el
                    .get_attr("type")
                    .is_some_and(|t| t.eq_ignore_ascii_case("hidden"));
            let focusable = matches!(
                el.tag_name.as_str(),
                "input" | "textarea" | "select" | "button"
            ) && !is_hidden_input
                || (el.tag_name == "a" && el.get_attr("href").is_some())
                || el.get_attr("tabindex").is_some_and(|t| t.trim() != "-1");
            if focusable {
                out.push(id);
            }
        });
        out
    }

    pub fn select_options(&self, select_id: NodeId) -> Vec<(String, String)> {
        let mut opts = Vec::new();
        let Some(el) = self.nodes.get(select_id.0).and_then(|n| n.as_element()) else {
            return opts;
        };
        if el.tag_name != "select" {
            return opts;
        }
        for &cid in &self.nodes[select_id.0].children {
            if let Some(opt_el) = self.nodes[cid.0].as_element()
                && opt_el.tag_name == "option"
            {
                let label = self.text_content(cid).trim().to_string();
                let val = opt_el
                    .get_attr("value")
                    .map(str::to_string)
                    .unwrap_or_else(|| label.clone());
                opts.push((val, label));
            }
        }
        opts
    }

    /// Collect closest enclosing `<form>` fields and serialize into `(method, url, body)`.
    pub fn serialize_form_submission(&self, trigger_id: NodeId) -> Option<(String, String, String)> {
        let mut cur = Some(trigger_id);
        let mut form_id = None;
        while let Some(nid) = cur {
            if let Some(el) = self.nodes[nid.0].as_element()
                && el.tag_name == "form"
            {
                form_id = Some(nid);
                break;
            }
            cur = self.nodes[nid.0].parent;
        }
        let form_id = form_id?;
        let form_el = self.nodes[form_id.0].as_element()?;
        let method = form_el
            .get_attr("method")
            .unwrap_or("get")
            .trim()
            .to_ascii_uppercase();
        let action_raw = form_el.get_attr("action").unwrap_or("").trim();
        let base = self.effective_base_url();
        let action_url = if action_raw.is_empty() {
            base
        } else {
            url::Url::parse(&base)
                .ok()
                .and_then(|b| b.join(action_raw).ok())
                .map(|u| u.to_string())
                .unwrap_or_else(|| action_raw.to_string())
        };

        let mut pairs: Vec<(String, String)> = Vec::new();
        self.walk_preorder(form_id, &mut |nid| {
            let Some(el) = self.nodes[nid.0].as_element() else {
                return;
            };
            if el.get_attr("disabled").is_some() {
                return;
            }
            let Some(name) = el.get_attr("name").filter(|n| !n.is_empty()) else {
                return;
            };
            match el.tag_name.as_str() {
                "input" => {
                    let ty = el.get_attr("type").unwrap_or("text").to_ascii_lowercase();
                    if matches!(ty.as_str(), "submit" | "button" | "reset") && nid != trigger_id {
                        return;
                    }
                    if (ty == "checkbox" || ty == "radio") && !self.form_checked(nid) {
                        return;
                    }
                    pairs.push((name.to_string(), self.form_value(nid)));
                }
                "textarea" | "select" => {
                    pairs.push((name.to_string(), self.form_value(nid)));
                }
                "button" if nid == trigger_id => {
                    let v = self.form_value(nid);
                    pairs.push((name.to_string(), v));
                }
                _ => {}
            }
        });

        let mut serializer = url::form_urlencoded::Serializer::new(String::new());
        for (k, v) in &pairs {
            serializer.append_pair(k, v);
        }
        let encoded = serializer.finish();

        if method == "POST" {
            Some(("POST".to_string(), action_url, encoded))
        } else {
            let mut u = url::Url::parse(&action_url).ok()?;
            u.set_query(if encoded.is_empty() { None } else { Some(&encoded) });
            Some(("GET".to_string(), u.to_string(), String::new()))
        }
    }
}

struct DomTreeSink {
    doc: RefCell<Document>,
    names: RefCell<Vec<QualName>>,
}

impl DomTreeSink {
    fn new(base_url: &str) -> Self {
        Self {
            doc: RefCell::new(Document::new(base_url)),
            names: RefCell::new(vec![QualName::new(None, ns!(), "".into())]),
        }
    }
}

impl TreeSink for DomTreeSink {
    type Handle = NodeId;
    type Output = Document;
    type ElemName<'a>
        = std::cell::Ref<'a, QualName>
    where
        Self: 'a;

    fn finish(self) -> Self::Output {
        self.doc.into_inner()
    }

    fn parse_error(&self, _msg: Cow<'static, str>) {}

    fn get_document(&self) -> Self::Handle {
        NodeId(0)
    }

    fn elem_name<'a>(&'a self, target: &'a Self::Handle) -> Self::ElemName<'a> {
        std::cell::Ref::map(self.names.borrow(), |vec| &vec[target.0])
    }

    fn create_element(
        &self,
        name: QualName,
        attrs: Vec<Attribute>,
        _flags: ElementFlags,
    ) -> Self::Handle {
        let mut el = ElementData {
            tag_name: str::to_ascii_lowercase(&name.local),
            namespace: name.ns.to_string(),
            attrs: Vec::with_capacity(attrs.len()),
            id_attr: None,
            classes: Vec::new(),
        };
        for attr in attrs {
            el.set_attr(
                &attr.name.ns,
                &attr.name.local,
                attr.value.to_string(),
            );
        }
        let id = self.doc.borrow_mut().alloc_node(NodeKind::Element(el));
        let mut names = self.names.borrow_mut();
        if names.len() <= id.0 {
            names.resize_with(id.0 + 1, || QualName::new(None, ns!(), "".into()));
        }
        names[id.0] = name;
        id
    }

    fn create_comment(&self, text: StrTendril) -> Self::Handle {
        let id = self
            .doc
            .borrow_mut()
            .alloc_node(NodeKind::Comment(text.to_string()));
        let mut names = self.names.borrow_mut();
        if names.len() <= id.0 {
            names.resize_with(id.0 + 1, || QualName::new(None, ns!(), "".into()));
        }
        id
    }

    fn create_pi(&self, _target: StrTendril, data: StrTendril) -> Self::Handle {
        self.create_comment(data)
    }

    fn append(&self, parent: &Self::Handle, child: NodeOrText<Self::Handle>) {
        let mut doc = self.doc.borrow_mut();
        match child {
            NodeOrText::AppendNode(cid) => doc.append_child(*parent, cid),
            NodeOrText::AppendText(text) => {
                if let Some(&last_id) = doc.node(*parent).children.last()
                    && let NodeKind::Text(ref mut existing) = doc.node_mut(last_id).kind
                {
                    existing.push_str(&text);
                    return;
                }
                let tid = doc.alloc_node(NodeKind::Text(text.to_string()));
                let mut names = self.names.borrow_mut();
                if names.len() <= tid.0 {
                    names.resize_with(tid.0 + 1, || QualName::new(None, ns!(), "".into()));
                }
                doc.append_child(*parent, tid);
            }
        }
    }

    fn append_based_on_parent_node(
        &self,
        element: &Self::Handle,
        prev_element: &Self::Handle,
        child: NodeOrText<Self::Handle>,
    ) {
        let has_parent = self.doc.borrow().node(*element).parent.is_some();
        if has_parent {
            self.append_before_sibling(element, child);
        } else {
            self.append(prev_element, child);
        }
    }

    fn append_doctype_to_document(
        &self,
        name: StrTendril,
        _public_id: StrTendril,
        _system_id: StrTendril,
    ) {
        let mut doc = self.doc.borrow_mut();
        let id = doc.alloc_node(NodeKind::Doctype {
            name: name.to_string(),
        });
        let mut names = self.names.borrow_mut();
        if names.len() <= id.0 {
            names.resize_with(id.0 + 1, || QualName::new(None, ns!(), "".into()));
        }
        let root = doc.root;
        doc.append_child(root, id);
    }

    fn get_template_contents(&self, target: &Self::Handle) -> Self::Handle {
        *target
    }

    fn same_node(&self, x: &Self::Handle, y: &Self::Handle) -> bool {
        x == y
    }

    fn set_quirks_mode(&self, mode: QuirksMode) {
        self.doc.borrow_mut().quirks_mode = mode;
    }

    fn append_before_sibling(&self, sibling: &Self::Handle, new_node: NodeOrText<Self::Handle>) {
        let mut doc = self.doc.borrow_mut();
        let Some(parent) = doc.node(*sibling).parent else {
            return;
        };
        let child_id = match new_node {
            NodeOrText::AppendNode(id) => id,
            NodeOrText::AppendText(text) => {
                if let Some(prev) = doc.prev_sibling(*sibling)
                    && let NodeKind::Text(ref mut existing) = doc.node_mut(prev).kind
                {
                    existing.push_str(&text);
                    return;
                }
                let tid = doc.alloc_node(NodeKind::Text(text.to_string()));
                let mut names = self.names.borrow_mut();
                if names.len() <= tid.0 {
                    names.resize_with(tid.0 + 1, || QualName::new(None, ns!(), "".into()));
                }
                tid
            }
        };

        if let Some(old_parent) = doc.node(child_id).parent {
            doc.node_mut(old_parent).children.retain(|&c| c != child_id);
        }
        doc.node_mut(child_id).parent = Some(parent);
        let children = &mut doc.node_mut(parent).children;
        if let Some(pos) = children.iter().position(|&c| c == *sibling) {
            children.insert(pos, child_id);
        } else {
            children.push(child_id);
        }
    }

    fn add_attrs_if_missing(&self, target: &Self::Handle, attrs: Vec<Attribute>) {
        let mut doc = self.doc.borrow_mut();
        if let Some(el) = doc.node_mut(*target).as_element_mut() {
            for attr in attrs {
                let name = attr.name.local.as_ref();
                if el.get_attr(name).is_none() {
                    el.set_attr(attr.name.ns.as_ref(), name, attr.value.to_string());
                }
            }
        }
    }

    fn remove_from_parent(&self, target: &Self::Handle) {
        let mut doc = self.doc.borrow_mut();
        if let Some(parent) = doc.node(*target).parent {
            doc.remove_child(parent, *target);
        }
    }

    fn reparent_children(&self, node: &Self::Handle, new_parent: &Self::Handle) {
        let mut doc = self.doc.borrow_mut();
        let kids = doc.node(*node).children.clone();
        for kid in kids {
            doc.append_child(*new_parent, kid);
        }
    }

    fn set_current_line(&self, _line_number: u64) {}

    fn maybe_clone_an_option_into_selectedcontent(&self, _option: &Self::Handle) {}

    fn pop(&self, _node: &Self::Handle) {}

    fn is_mathml_annotation_xml_integration_point(&self, handle: &Self::Handle) -> bool {
        let doc = self.doc.borrow();
        doc.node(*handle).as_element().is_some_and(|el| {
            el.tag_name == "annotation-xml"
                && el
                    .get_attr("encoding")
                    .is_some_and(|v| {
                        v.eq_ignore_ascii_case("text/html")
                            || v.eq_ignore_ascii_case("application/xhtml+xml")
                    })
        })
    }
}

#[allow(dead_code)]
fn _assert_expanded_name(_n: ExpandedName<'_>) {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Combinator {
    None,
    Descendant,
    Child,
    AdjacentSibling,
    GeneralSibling,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum AttrOp {
    Exact,
    Includes,
    DashMatch,
    Prefix,
    Suffix,
    Substring,
}

#[derive(Clone, Debug)]
struct AttrMatcher {
    name: String,
    op: Option<AttrOp>,
    value: String,
    case_insensitive: bool,
}

#[derive(Clone, Debug)]
enum PseudoMatcher {
    Not(String),
    Is(String),
    FirstChild,
    LastChild,
    OnlyChild,
    NthChild { a: i32, b: i32 },
    Empty,
    Root,
    Checked,
    Disabled,
    Enabled,
    Link,
    Never,
}

#[derive(Clone, Debug, Default)]
struct CompoundSelector {
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
    attrs: Vec<AttrMatcher>,
    pseudos: Vec<PseudoMatcher>,
    invalid: bool,
}

fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut quote: Option<char> = None;
    let mut escape = false;
    let mut start = 0usize;
    for (idx, ch) in input.char_indices() {
        if escape {
            escape = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' {
                escape = true;
            } else if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            ',' if paren == 0 && bracket == 0 => {
                let s = input[start..idx].trim();
                if !s.is_empty() {
                    parts.push(s);
                }
                start = idx + 1;
            }
            _ => {}
        }
    }
    let tail = input[start..].trim();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

type ParsedSelectorList = std::rc::Rc<Vec<Vec<(Combinator, CompoundSelector)>>>;

fn parse_selector_list(selector: &str) -> ParsedSelectorList {
    thread_local! {
        static SELECTOR_CACHE: std::cell::RefCell<std::collections::HashMap<String, ParsedSelectorList>> =
            std::cell::RefCell::new(std::collections::HashMap::new());
    }
    SELECTOR_CACHE.with(|cache| {
        if let Some(hit) = cache.borrow().get(selector) {
            return hit.clone();
        }
        let parsed: ParsedSelectorList = std::rc::Rc::new(
            split_top_level_commas(selector)
                .into_iter()
                .filter_map(parse_complex_selector)
                .collect(),
        );
        let mut map = cache.borrow_mut();
        if map.len() > 4096 {
            map.clear();
        }
        map.insert(selector.to_string(), parsed.clone());
        parsed
    })
}

fn parse_complex_selector(sel: &str) -> Option<Vec<(Combinator, CompoundSelector)>> {
    let s = sel.trim();
    if s.is_empty() {
        return None;
    }
    let mut tokens: Vec<(Combinator, CompoundSelector)> = Vec::new();
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut i = 0usize;
    let mut pending_comb = Combinator::None;

    while i < chars.len() {
        while i < chars.len() && chars[i].1.is_ascii_whitespace() {
            if !tokens.is_empty() && pending_comb == Combinator::None {
                pending_comb = Combinator::Descendant;
            }
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let ch = chars[i].1;
        if matches!(ch, '>' | '+' | '~') {
            if tokens.is_empty() {
                return None;
            }
            pending_comb = match ch {
                '>' => Combinator::Child,
                '+' => Combinator::AdjacentSibling,
                _ => Combinator::GeneralSibling,
            };
            i += 1;
            while i < chars.len() && chars[i].1.is_ascii_whitespace() {
                i += 1;
            }
            continue;
        }

        let comp_start = chars[i].0;
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut quote: Option<char> = None;
        let mut escape = false;
        while i < chars.len() {
            let c = chars[i].1;
            if escape {
                escape = false;
                i += 1;
                continue;
            }
            if let Some(q) = quote {
                if c == '\\' {
                    escape = true;
                } else if c == q {
                    quote = None;
                }
                i += 1;
                continue;
            }
            match c {
                '\\' => escape = true,
                '"' | '\'' => quote = Some(c),
                '(' => paren += 1,
                ')' => paren = (paren - 1).max(0),
                '[' => bracket += 1,
                ']' => bracket = (bracket - 1).max(0),
                c if paren == 0 && bracket == 0 && (c.is_ascii_whitespace() || matches!(c, '>' | '+' | '~')) => {
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        let comp_end = if i < chars.len() { chars[i].0 } else { s.len() };
        let comp_str = &s[comp_start..comp_end];
        let comp = parse_compound_selector(comp_str);
        tokens.push((pending_comb, comp));
        pending_comb = Combinator::None;
    }

    if tokens.is_empty() {
        None
    } else {
        Some(tokens)
    }
}

fn read_css_ident(s: &str, start: usize) -> (String, usize) {
    let mut out = String::new();
    let mut i = start;
    let bytes = s.as_bytes();
    while i < bytes.len() {
        let rest = &s[i..];
        let ch = rest.chars().next().unwrap();
        if ch == '\\' {
            i += 1;
            if i < bytes.len() {
                let esc = s[i..].chars().next().unwrap();
                out.push(esc);
                i += esc.len_utf8();
            }
            continue;
        }
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' || !ch.is_ascii() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    (out, i)
}

fn parse_compound_selector(input: &str) -> CompoundSelector {
    let mut comp = CompoundSelector::default();
    let mut i = 0usize;
    let len = input.len();
    let mut first = true;

    while i < len {
        let ch = input[i..].chars().next().unwrap();
        if ch == '*' && first {
            first = false;
            i += 1;
            continue;
        }
        if first && (ch.is_ascii_alphabetic() || ch == '_' || !ch.is_ascii()) {
            first = false;
            let (ident, next_i) = read_css_ident(input, i);
            i = next_i;
            if i < len && input.as_bytes()[i] == b'|' {
                i += 1;
                if i < len && input.as_bytes()[i] == b'*' {
                    i += 1;
                } else {
                    let (local, next2) = read_css_ident(input, i);
                    i = next2;
                    if !local.is_empty() {
                        comp.tag = Some(local);
                    }
                }
            } else if !ident.is_empty() {
                comp.tag = Some(ident);
            }
            continue;
        }
        first = false;
        match ch {
            '#' => {
                i += 1;
                let (id, next_i) = read_css_ident(input, i);
                i = next_i;
                if id.is_empty() {
                    comp.invalid = true;
                } else {
                    comp.id = Some(id);
                }
            }
            '.' => {
                i += 1;
                let (cls, next_i) = read_css_ident(input, i);
                i = next_i;
                if cls.is_empty() {
                    comp.invalid = true;
                } else {
                    comp.classes.push(cls);
                }
            }
            '[' => {
                if let Some((attr, next_i)) = parse_attr_matcher(input, i) {
                    comp.attrs.push(attr);
                    i = next_i;
                } else {
                    comp.invalid = true;
                    break;
                }
            }
            ':' => {
                if input[i..].starts_with("::") {
                    comp.pseudos.push(PseudoMatcher::Never);
                    break;
                }
                i += 1;
                let (pname, next_i) = read_css_ident(input, i);
                i = next_i;
                let mut arg: Option<String> = None;
                if i < len && input.as_bytes()[i] == b'(' {
                    let start_arg = i + 1;
                    let mut depth = 1i32;
                    let mut j = start_arg;
                    let mut q: Option<char> = None;
                    while j < len && depth > 0 {
                        let c = input[j..].chars().next().unwrap();
                        if let Some(qc) = q {
                            if c == qc {
                                q = None;
                            }
                        } else {
                            match c {
                                '"' | '\'' => q = Some(c),
                                '(' => depth += 1,
                                ')' => depth -= 1,
                                _ => {}
                            }
                        }
                        if depth > 0 {
                            j += c.len_utf8();
                        } else {
                            arg = Some(input[start_arg..j].trim().to_string());
                            j += 1;
                            break;
                        }
                    }
                    i = j;
                }
                let lower_name = pname.to_ascii_lowercase();
                match lower_name.as_str() {
                    "not" => comp.pseudos.push(PseudoMatcher::Not(arg.unwrap_or_default())),
                    "is" | "where" => comp.pseudos.push(PseudoMatcher::Is(arg.unwrap_or_default())),
                    "first-child" => comp.pseudos.push(PseudoMatcher::FirstChild),
                    "last-child" => comp.pseudos.push(PseudoMatcher::LastChild),
                    "only-child" => comp.pseudos.push(PseudoMatcher::OnlyChild),
                    "empty" => comp.pseudos.push(PseudoMatcher::Empty),
                    "root" => comp.pseudos.push(PseudoMatcher::Root),
                    "checked" => comp.pseudos.push(PseudoMatcher::Checked),
                    "disabled" => comp.pseudos.push(PseudoMatcher::Disabled),
                    "enabled" => comp.pseudos.push(PseudoMatcher::Enabled),
                    "link" => comp.pseudos.push(PseudoMatcher::Link),
                    "nth-child" => {
                        if let Some((a, b)) = parse_nth_expr(arg.as_deref().unwrap_or("")) {
                            comp.pseudos.push(PseudoMatcher::NthChild { a, b });
                        } else {
                            comp.pseudos.push(PseudoMatcher::Never);
                        }
                    }
                    _ => comp.pseudos.push(PseudoMatcher::Never),
                }
            }
            _ => {
                comp.invalid = true;
                break;
            }
        }
    }
    comp
}

fn parse_attr_matcher(input: &str, start: usize) -> Option<(AttrMatcher, usize)> {
    let mut i = start + 1;
    let len = input.len();
    let mut quote: Option<char> = None;
    let mut escape = false;
    while i < len {
        let ch = input[i..].chars().next().unwrap();
        if escape {
            escape = false;
            i += ch.len_utf8();
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' {
                escape = true;
            } else if ch == q {
                quote = None;
            }
            i += ch.len_utf8();
            continue;
        }
        match ch {
            '\\' => escape = true,
            '"' | '\'' => quote = Some(ch),
            ']' => break,
            _ => {}
        }
        i += ch.len_utf8();
    }
    if i >= len || input.as_bytes()[i] != b']' {
        return None;
    }
    let inner = input[start + 1..i].trim();
    let next_i = i + 1;
    if inner.is_empty() {
        return None;
    }
    let (name_raw, op_pos) = {
        let mut p = 0usize;
        while p < inner.len() {
            let b = inner.as_bytes()[p];
            if b.is_ascii_whitespace() || matches!(b, b'=' | b'~' | b'|' | b'^' | b'$' | b'*') {
                break;
            }
            p += 1;
        }
        (inner[..p].trim(), p)
    };
    if name_raw.is_empty() {
        return None;
    }
    let rest = inner[op_pos..].trim_start();
    if rest.is_empty() {
        return Some((
            AttrMatcher {
                name: name_raw.to_string(),
                op: None,
                value: String::new(),
                case_insensitive: false,
            },
            next_i,
        ));
    }
    let (op, after_op) = if let Some(r) = rest.strip_prefix("~=") {
        (AttrOp::Includes, r)
    } else if let Some(r) = rest.strip_prefix("|=") {
        (AttrOp::DashMatch, r)
    } else if let Some(r) = rest.strip_prefix("^=") {
        (AttrOp::Prefix, r)
    } else if let Some(r) = rest.strip_prefix("$=") {
        (AttrOp::Suffix, r)
    } else if let Some(r) = rest.strip_prefix("*=") {
        (AttrOp::Substring, r)
    } else {
        let r = rest.strip_prefix('=')?;
        (AttrOp::Exact, r)
    };
    let mut val_rest = after_op.trim();
    let mut case_insensitive = false;
    let value = if val_rest.starts_with('"') || val_rest.starts_with('\'') {
        let q = val_rest.chars().next().unwrap();
        let mut v = String::new();
        let mut idx = 1usize;
        let mut esc = false;
        while idx < val_rest.len() {
            let c = val_rest[idx..].chars().next().unwrap();
            if esc {
                v.push(c);
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == q {
                idx += 1;
                break;
            } else {
                v.push(c);
            }
            idx += c.len_utf8();
        }
        val_rest = val_rest[idx..].trim();
        if val_rest.eq_ignore_ascii_case("i") {
            case_insensitive = true;
        }
        v
    } else {
        let parts: Vec<&str> = val_rest.split_ascii_whitespace().collect();
        if parts.len() >= 2 && parts[1].eq_ignore_ascii_case("i") {
            case_insensitive = true;
        }
        parts.first().copied().unwrap_or("").to_string()
    };
    Some((
        AttrMatcher {
            name: name_raw.to_string(),
            op: Some(op),
            value,
            case_insensitive,
        },
        next_i,
    ))
}

fn parse_nth_expr(expr: &str) -> Option<(i32, i32)> {
    let s: String = expr
        .chars()
        .filter(|c| !c.is_ascii_whitespace())
        .collect::<String>()
        .to_ascii_lowercase();
    if s == "odd" {
        return Some((2, 1));
    }
    if s == "even" {
        return Some((2, 0));
    }
    if let Ok(n) = s.parse::<i32>() {
        return Some((0, n));
    }
    if let Some((a_part, b_part)) = s.split_once('n') {
        let a = match a_part {
            "" | "+" => 1,
            "-" => -1,
            other => other.parse::<i32>().ok()?,
        };
        let b = if b_part.is_empty() {
            0
        } else {
            b_part.parse::<i32>().ok()?
        };
        return Some((a, b));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_html5_document_and_queries_elements() {
        let html = r#"<!doctype html>
        <html>
          <head><title>Borgor Rust DOM</title><style>body { color: #fff; }</style></head>
          <body>
            <main id="app" class="shell dark">
              <a href="/next">Click Me</a>
              <img src="logo.png" alt="Logo">
            </main>
          </body>
        </html>"#;
        let doc = Document::parse_html(html, "https://example.com/start");
        assert_eq!(doc.title(), "Borgor Rust DOM");
        let main = doc.get_element_by_id("app").expect("main#app exists");
        assert!(doc.node(main).as_element().unwrap().has_class("dark"));
        let (styles, _) = doc.collect_stylesheets();
        assert_eq!(styles.len(), 1);
        assert_eq!(doc.collect_image_urls(), vec!["https://example.com/logo.png"]);
    }

    #[test]
    fn supports_dom_mutation_serialization_and_forms() {
        let html = r#"<html><body>
          <form id="f" action="/submit" method="POST">
            <input name="user" value="alice">
            <input type="checkbox" name="agree" value="yes" checked>
            <button id="go" type="submit" name="btn" value="1">Send</button>
          </form>
        </body></html>"#;
        let mut doc = Document::parse_html(html, "https://example.com/app");
        let go = doc.get_element_by_id("go").unwrap();
        let (method, url, body) = doc.serialize_form_submission(go).expect("form serialized");
        assert_eq!(method, "POST");
        assert_eq!(url, "https://example.com/submit");
        assert!(body.contains("user=alice"));
        assert!(body.contains("agree=yes"));
        assert!(body.contains("btn=1"));

        let f = doc.get_element_by_id("f").unwrap();
        let span = doc.create_element("span", "");
        doc.set_text_content(span, "cloned");
        let span2 = doc.clone_node(span, true);
        doc.insert_before(f, span2, Some(go));
        assert!(doc.outer_html(f).contains("<span>cloned</span>"));
        assert!(doc.ancestor_chain(go).len() >= 4);
    }

    #[test]
    fn supports_complex_css_selectors_and_import_maps() {
        let html = r#"<!doctype html>
        <html>
          <head>
            <script type="importmap">{"imports":{"lit":"/js/lit.js"}}</script>
          </head>
          <body>
            <div id="root" class="container theme-dark">
              <ul class="nav">
                <li class="item active"><a href="/home" data-testid="home-link">Home</a></li>
                <li class="item"><a href="/about" data-testid="about-link">About</a></li>
              </ul>
              <input type="email" name="email" required />
            </div>
          </body>
        </html>"#;
        let doc = Document::parse_html(html, "https://example.com/");
        assert_eq!(doc.query_selector_simple("div#root.theme-dark").len(), 1);
        assert_eq!(
            doc.query_selector_simple("ul.nav > li:not(.active) a[data-testid^='about']").len(),
            1
        );
        assert_eq!(
            doc.query_selector_simple("li + li > a, input[name=\"email\"][required]").len(),
            2
        );
        assert_eq!(
            doc.query_selector_simple("ul.nav > li:first-child").len(),
            1
        );
        let root_id = doc.get_element_by_id("root").unwrap();
        assert!(doc.matches_selector(root_id, "body > div.container#root"));
        assert_eq!(doc.collect_import_maps().len(), 1);
    }
}
