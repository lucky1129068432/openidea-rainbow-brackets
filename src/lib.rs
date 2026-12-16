//! Rainbow Brackets for OpenIDEA.
//!
//! The plugin implements the `syntax-decorations` provider: the IDE hands it a
//! bounded syntax snapshot of the visible editor ranges and the plugin answers
//! with foreground marks. It also implements `document-highlights` to mark the
//! matching bracket pair next to the caret, `hover` to describe the bracket
//! under the pointer, and `inlay-hints` to show nesting-depth numbers after
//! opening brackets. It also provides an `open-settings` command with a
//! status-bar entry for quick access to its settings page.
//!
//! Users can choose a colour palette, a colouring mode, and individual rules
//! through the plugin's `settings.schema.json` page:
//! * six 12-colour palettes (`classic`, `pastel`, `vivid`, `solarized`,
//!   `contrast`, `colorblind`), each with separate dark and light theme colours;
//! * `line` mode spreads colours by absolute line and ordinal in the line, while
//!   `depth` mode colours by the nesting depth in the syntax tree;
//! * brackets, generic angle brackets and HTML/JSX tag pairs can be switched on
//!   or off independently;
//! * `disabledLanguages` turns all plugin features off for selected editor
//!   language IDs (a comma-separated list, case-insensitive).
//!
//! Bracket pairing works on the syntax tree: delimiter tokens that share a
//! parent node are matched with a stack, with a document-order fallback for
//! tokens whose partner has a different parent. When HTML/JSX tag pairing is
//! enabled, an opening and closing tag container under the same parent belong
//! to one colour unit, and their complete tag ranges are coloured together.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use openidea_plugin::host;
use openidea_plugin::hover::{Hover, HoverProvider};
use openidea_plugin::inlay_hints::{InlayHint, InlayHints, InlayKind};
use openidea_plugin::language_features::{Document, Highlight, LanguageFeatures};
use openidea_plugin::syntax_decorations::{
    SyntaxDecorationRequest, SyntaxDecorations, SyntaxMark, SyntaxNode,
};
use openidea_plugin::text;
use openidea_plugin::{Error, Invocation, Plugin, Position, Range};

/// Dark-theme and light-theme colour for each Classic palette entry.
pub const CLASSIC_PALETTE: [(&str, &str); 12] = [
    ("#ffd166", "#b26a00"), // amber
    ("#c792ea", "#6a1b9a"), // violet
    ("#82aaff", "#1565c0"), // blue
    ("#ff7eb6", "#c2185b"), // pink
    ("#c3e88d", "#2e7d32"), // green
    ("#ff9e64", "#d84315"), // orange
    ("#7fdbff", "#00838f"), // cyan
    ("#ff6b6b", "#c62828"), // red
    ("#b39ddb", "#512da8"), // lavender
    ("#4ec9b0", "#00695c"), // teal
    ("#e6ee9c", "#827717"), // yellow-green
    ("#ff69b4", "#ad1457"), // magenta
];

/// Dark-theme and light-theme colour for each Pastel palette entry.
pub const PASTEL_PALETTE: [(&str, &str); 12] = [
    ("#ffb3ba", "#c2185b"), // pink
    ("#ffd6a5", "#a15c00"), // peach
    ("#fdffb6", "#6b6b00"), // lemon
    ("#caffbf", "#1b7a3d"), // mint
    ("#9bf6ff", "#00767d"), // aqua
    ("#a0c4ff", "#0d5ba8"), // sky
    ("#bdb2ff", "#5a35a8"), // periwinkle
    ("#ffc6ff", "#9c1a86"), // lilac
    ("#f1c0e8", "#8e2a5c"), // rose
    ("#ffdfba", "#8a4b00"), // apricot
    ("#e2f0cb", "#4f6b00"), // lime
    ("#b5ead7", "#2f7d64"), // powder
];

/// Dark-theme and light-theme colour for each Vivid palette entry.
pub const VIVID_PALETTE: [(&str, &str); 12] = [
    ("#ff3366", "#c2185b"), // hot pink
    ("#ffd000", "#b26a00"), // gold
    ("#33ff99", "#0b7a3e"), // spring green
    ("#00d4ff", "#006a8f"), // electric cyan
    ("#b566ff", "#5b21b6"), // purple
    ("#ff8a00", "#d84315"), // orange
    ("#ff4dff", "#ad1457"), // magenta
    ("#7dff3a", "#33691e"), // lime
    ("#00f0ff", "#00838f"), // cyan
    ("#ff5555", "#c62828"), // red
    ("#4d7cff", "#1d4ed8"), // blue
    ("#f4ff4d", "#827717"), // acid yellow
];

/// Dark-theme and light-theme colour for each Solarized palette entry.
pub const SOLARIZED_PALETTE: [(&str, &str); 12] = [
    ("#b58900", "#9c6f00"), // yellow
    ("#cb4b16", "#a63d0f"), // orange
    ("#dc322f", "#b3261e"), // red
    ("#d33682", "#a8226a"), // magenta
    ("#6c71c4", "#4a4aa8"), // violet
    ("#268bd2", "#1a65a8"), // blue
    ("#2aa198", "#1c7c74"), // cyan
    ("#859900", "#5a6b00"), // green
    ("#e6c35c", "#8a6d00"), // light yellow
    ("#ff8a65", "#b35900"), // salmon
    ("#8ab4f8", "#3b5bdb"), // light blue
    ("#c792ea", "#7b3fa8"), // lilac
];

/// Dark-theme and light-theme colour for each High contrast palette entry.
pub const HIGH_CONTRAST_PALETTE: [(&str, &str); 12] = [
    ("#ff6b6b", "#c62828"), // red
    ("#ffa94d", "#d9480f"), // orange
    ("#ffd43b", "#9a6700"), // gold
    ("#a9e34b", "#4d7c0f"), // lime
    ("#51cf66", "#2b8a3e"), // green
    ("#20c997", "#0b7a5f"), // teal
    ("#38d9a9", "#0c7a73"), // turquoise
    ("#4dabf7", "#1864ab"), // blue
    ("#748ffc", "#364fc7"), // indigo
    ("#9775fa", "#5f3dc4"), // violet
    ("#da77f2", "#9c36b5"), // magenta
    ("#f783ac", "#a61e4d"), // pink
];

/// Dark-theme and light-theme colour for each Colorblind-friendly palette entry.
/// The hues are based on the Okabe-Ito and Paul Tol colorblind-safe palettes,
/// with distinct lightness steps so colour names alone are not the only cue.
pub const COLORBLIND_PALETTE: [(&str, &str); 12] = [
    ("#e69f00", "#a86500"), // orange
    ("#56b4e9", "#1f78b4"), // sky blue
    ("#00d1a0", "#007a5a"), // bluish green
    ("#f0e442", "#8a7a00"), // yellow
    ("#5aa9e6", "#0050a0"), // blue
    ("#ff7a45", "#b34700"), // vermillion
    ("#cc79a7", "#a0528c"), // reddish purple
    ("#ee6677", "#c0392b"), // rose
    ("#9f79ee", "#5b3bb5"), // violet
    ("#66ccaa", "#147a73"), // teal
    ("#ddcc77", "#7a6a00"), // sand
    ("#b8b8b8", "#555555"), // grey
];

/// Backwards-compatible alias for the default Classic palette.
pub const PALETTE: [(&str, &str); 12] = CLASSIC_PALETTE;

/// Number of colours in every palette.
pub const PALETTE_SIZE: usize = 12;

/// Colour advance between consecutive lines in `line` mode (coprime with 12).
pub const LINE_STRIDE: usize = 7;

/// The host keeps at most this many marks per request.
pub const MAX_MARKS: usize = 10_000;

/// The host keeps at most this many inlay hints per request.
pub const MAX_INLAY_HINTS: usize = 10_000;

/// Command id declared in `plugin.toml` for opening the plugin settings page.
pub const OPEN_SETTINGS_COMMAND: &str = "open-settings";

/// Selectable palettes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PaletteId {
    #[default]
    Classic,
    Pastel,
    Vivid,
    Solarized,
    Contrast,
    Colorblind,
}

impl PaletteId {
    pub fn from_key(value: &str) -> Self {
        match value {
            "pastel" => Self::Pastel,
            "vivid" => Self::Vivid,
            "solarized" => Self::Solarized,
            "contrast" => Self::Contrast,
            "colorblind" => Self::Colorblind,
            _ => Self::Classic,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Pastel => "pastel",
            Self::Vivid => "vivid",
            Self::Solarized => "solarized",
            Self::Contrast => "contrast",
            Self::Colorblind => "colorblind",
        }
    }

    pub fn colors(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Classic => &CLASSIC_PALETTE,
            Self::Pastel => &PASTEL_PALETTE,
            Self::Vivid => &VIVID_PALETTE,
            Self::Solarized => &SOLARIZED_PALETTE,
            Self::Contrast => &HIGH_CONTRAST_PALETTE,
            Self::Colorblind => &COLORBLIND_PALETTE,
        }
    }
}

/// Selectable colouring algorithms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Algorithm {
    #[default]
    Line,
    Depth,
}

impl Algorithm {
    pub fn from_key(value: &str) -> Self {
        match value {
            "depth" => Self::Depth,
            _ => Self::Line,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Depth => "depth",
        }
    }
}

/// Effective plugin settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub palette: PaletteId,
    pub algorithm: Algorithm,
    pub match_only: bool,
    pub angle_brackets: bool,
    pub tag_pairs: bool,
    pub hover_info: bool,
    pub depth_hints: bool,
    pub disabled_languages: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            palette: PaletteId::Classic,
            algorithm: Algorithm::Line,
            match_only: false,
            angle_brackets: true,
            tag_pairs: true,
            hover_info: false,
            depth_hints: false,
            disabled_languages: String::new(),
        }
    }
}

impl Settings {
    /// Reads the plugin's declared settings from the host, falling back to the
    /// defaults for absent or unknown values.
    pub fn from_host() -> Self {
        let mut settings = Self::default();
        if let Some(value) = host::setting_bool("enabled") {
            settings.enabled = value;
        }
        if let Some(value) = host::setting_string("palette") {
            settings.palette = PaletteId::from_key(&value);
        }
        if let Some(value) = host::setting_string("algorithm") {
            settings.algorithm = Algorithm::from_key(&value);
        }
        if let Some(value) = host::setting_bool("matchOnly") {
            settings.match_only = value;
        }
        if let Some(value) = host::setting_bool("angleBrackets") {
            settings.angle_brackets = value;
        }
        if let Some(value) = host::setting_bool("tagPairs") {
            settings.tag_pairs = value;
        }
        if let Some(value) = host::setting_bool("hoverInfo") {
            settings.hover_info = value;
        }
        if let Some(value) = host::setting_bool("depthHints") {
            settings.depth_hints = value;
        }
        if let Some(value) = host::setting_string("disabledLanguages") {
            settings.disabled_languages = value;
        }
        settings
    }

    /// Whether all plugin features should stay off for `language`. The setting
    /// holds comma/semicolon-separated language IDs; `*` disables every language.
    pub fn language_disabled(&self, language: &str) -> bool {
        let language = language.trim();
        if language.is_empty() {
            return false;
        }
        self.disabled_languages
            .split([';', ',', '\n'])
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .any(|item| item == "*" || item.eq_ignore_ascii_case(language))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BracketKind {
    Paren,
    Square,
    Curly,
    Angle,
    Tag,
}

/// Parent node names that make a literal `<` / `>` token a generic delimiter
/// rather than a comparison operator. The names come from the editor's Lezer
/// grammars (TypeScript, Rust, C++, Go, Java).
fn is_angle_container(parent: &str) -> bool {
    matches!(
        parent,
        "TypeArgList"
            | "TypeParamList"
            | "TypeArgumentList"
            | "TypeParameterList"
            | "TemplateArgumentList"
            | "TemplateParameterList"
            | "TypeArguments"
            | "TypeParameters"
    )
}

fn is_html_tag_container(parent: &str) -> bool {
    matches!(parent, "OpenTag" | "CloseTag" | "SelfClosingTag")
}

fn is_jsx_tag_container(parent: &str) -> bool {
    matches!(
        parent,
        "JSXOpenTag" | "JSXCloseTag" | "JSXSelfClosingTag" | "JSXFragmentTag"
    )
}

fn is_tag_container(name: &str) -> bool {
    is_html_tag_container(name) || is_jsx_tag_container(name)
}

fn is_self_closing_tag(name: &str) -> bool {
    matches!(name, "SelfClosingTag" | "JSXSelfClosingTag")
}

/// Returns the delimiter kind and whether the token opens a pair. `parent` is
/// the name of the token's parent syntax node, when available.
fn classify(name: &str, parent: Option<&str>) -> Option<(BracketKind, bool)> {
    match name {
        "(" => Some((BracketKind::Paren, true)),
        ")" => Some((BracketKind::Paren, false)),
        "[" => Some((BracketKind::Square, true)),
        "]" => Some((BracketKind::Square, false)),
        "{" => Some((BracketKind::Curly, true)),
        "}" => Some((BracketKind::Curly, false)),
        "<" if parent.is_some_and(is_angle_container) => Some((BracketKind::Angle, true)),
        ">" if parent.is_some_and(is_angle_container) => Some((BracketKind::Angle, false)),
        // HTML / XML / Vue / Svelte / Angular tag delimiters.
        "StartTag" if parent.is_some_and(is_html_tag_container) => Some((BracketKind::Tag, true)),
        "StartCloseTag" if parent == Some("CloseTag") => Some((BracketKind::Tag, true)),
        "EndTag" if parent.is_some_and(is_html_tag_container) => {
            Some((BracketKind::Tag, false))
        }
        "SelfCloseEndTag" if parent == Some("SelfClosingTag") => {
            Some((BracketKind::Tag, false))
        }
        // JSX tag delimiters.
        "JSXStartTag" if parent.is_some_and(is_jsx_tag_container) => {
            Some((BracketKind::Tag, true))
        }
        "JSXStartCloseTag" if parent == Some("JSXCloseTag") => Some((BracketKind::Tag, true)),
        "JSXEndTag" if parent.is_some_and(is_jsx_tag_container) => {
            Some((BracketKind::Tag, false))
        }
        "JSXSelfCloseEndTag" if parent == Some("JSXSelfClosingTag") => {
            Some((BracketKind::Tag, false))
        }
        _ => None,
    }
}

fn classify_node(nodes: &[SyntaxNode], index: usize) -> Option<(BracketKind, bool)> {
    let node = &nodes[index];
    let parent = node
        .parent
        .and_then(|parent| nodes.get(parent as usize))
        .map(|parent| parent.name.as_str());
    classify(&node.name, parent)
}

const MAX_SYNTAX_SNAPSHOTS: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SyntaxBracket {
    range: Range,
    kind: BracketKind,
    opens: bool,
}

struct SyntaxSnapshot {
    path: String,
    language: String,
    version: u64,
    serial: u64,
    brackets: Vec<SyntaxBracket>,
}

/// The plugin: static rainbow colouring, live matching-pair highlights, bracket
/// hover details, nesting-depth inlay hints, and a command that opens its
/// settings page.
#[derive(Default)]
pub struct RainbowBrackets {
    cache: BracketCache,
    syntax: HashMap<String, SyntaxSnapshot>,
    syntax_serial: u64,
}

impl RainbowBrackets {
    fn record_syntax_snapshot(&mut self, request: &SyntaxDecorationRequest) {
        let mut brackets = Vec::new();
        for index in 0..request.nodes.len() {
            let Some((kind, opens)) = classify_node(&request.nodes, index) else {
                continue;
            };
            if !matches!(kind, BracketKind::Paren | BracketKind::Square | BracketKind::Curly) {
                continue;
            }
            brackets.push(SyntaxBracket {
                range: request.nodes[index].range.clone(),
                kind,
                opens,
            });
        }
        brackets.sort_by(|a, b| cmp_range(&a.range, &b.range));
        brackets.dedup_by(|a, b| {
            a.range == b.range && a.kind == b.kind && a.opens == b.opens
        });

        self.syntax_serial = self.syntax_serial.wrapping_add(1);
        let path = request.document.path.clone();
        if self.syntax.len() >= MAX_SYNTAX_SNAPSHOTS && !self.syntax.contains_key(&path) {
            self.syntax.clear();
        }
        self.syntax.insert(
            path.clone(),
            SyntaxSnapshot {
                path,
                language: request.document.language.clone(),
                version: request.document.version,
                serial: self.syntax_serial,
                brackets,
            },
        );
    }

    fn document_highlights_with_settings(
        &mut self,
        doc: &Document,
        at: Position,
        settings: &Settings,
    ) -> Vec<Highlight> {
        if !settings.enabled || settings.language_disabled(&doc.language) {
            return Vec::new();
        }
        let Some(offset) = text::offset(&doc.text, at) else {
            return Vec::new();
        };
        let Some((target_offset, _, _)) = bracket_near_caret(doc.text.as_bytes(), offset) else {
            return Vec::new();
        };
        let snapshot = match self.syntax.get(&doc.path) {
            Some(snapshot)
                if snapshot.path == doc.path
                    && snapshot.language == doc.language
                    && snapshot.version == doc.version =>
            {
                snapshot
            }
            _ => return Vec::new(),
        };
        let target_position = text::position(&doc.text, target_offset);
        let Some(target_index) =
            syntax_bracket_at(snapshot, &doc.text, target_offset, target_position)
        else {
            return Vec::new();
        };
        let Some((open_index, close_index, _)) =
            self.cache.match_at(doc, snapshot, target_offset, target_index)
        else {
            return Vec::new();
        };
        let open = &snapshot.brackets[open_index];
        let close = &snapshot.brackets[close_index];
        if !bracket_range_matches(&doc.text, open) || !bracket_range_matches(&doc.text, close) {
            return Vec::new();
        }
        vec![
            Highlight {
                range: open.range.clone(),
                kind: "text".into(),
            },
            Highlight {
                range: close.range.clone(),
                kind: "text".into(),
            },
        ]
    }

    fn hover_with_settings(
        &mut self,
        doc: &Document,
        at: Position,
        settings: &Settings,
    ) -> Option<Hover> {
        if !(settings.enabled && settings.hover_info)
            || settings.language_disabled(&doc.language)
        {
            return None;
        }
        let offset = text::offset(&doc.text, at)?;
        let byte = *doc.text.as_bytes().get(offset)?;
        let (kind, opens) = bracket_char_kind(byte)?;
        let snapshot = match self.syntax.get(&doc.path) {
            Some(snapshot)
                if snapshot.path == doc.path
                    && snapshot.language == doc.language
                    && snapshot.version == doc.version =>
            {
                snapshot
            }
            _ => return None,
        };
        let target_position = text::position(&doc.text, offset);
        let target_index = syntax_bracket_at(snapshot, &doc.text, offset, target_position)?;
        let matched = self.cache.match_at(doc, snapshot, offset, target_index);
        let matched_ranges = matched.and_then(|(open_index, close_index, depth)| {
            let open = &snapshot.brackets[open_index];
            let close = &snapshot.brackets[close_index];
            (bracket_range_matches(&doc.text, open) && bracket_range_matches(&doc.text, close))
                .then(|| (open.range.clone(), close.range.clone(), depth))
        });
        Some(hover_for_bracket(
            doc,
            offset,
            byte,
            kind,
            opens,
            matched_ranges,
        ))
    }
}

impl Plugin for RainbowBrackets {
    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        match id {
            OPEN_SETTINGS_COMMAND => {
                host::open_settings(None)?;
                Ok(None)
            }
            _ => Err(Error::NotFound(id.to_owned())),
        }
    }
}

impl SyntaxDecorations for RainbowBrackets {
    fn syntax_decorations(&mut self, request: &SyntaxDecorationRequest) -> Vec<SyntaxMark> {
        let settings = Settings::from_host();
        self.record_syntax_snapshot(request);
        rainbow_marks_with(request, &settings)
    }
}

impl LanguageFeatures for RainbowBrackets {
    fn document_highlights(&mut self, doc: &Document, at: Position) -> Vec<Highlight> {
        self.document_highlights_with_settings(doc, at, &Settings::from_host())
    }
}

impl HoverProvider for RainbowBrackets {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> {
        self.hover_with_settings(doc, at, &Settings::from_host())
    }
}

impl InlayHints for RainbowBrackets {
    fn inlay_hints(&mut self, doc: &Document, range: Range) -> Vec<InlayHint> {
        let settings = Settings::from_host();
        if !(settings.enabled && settings.depth_hints)
            || settings.language_disabled(&doc.language)
        {
            return Vec::new();
        }
        depth_inlay_hints(doc, range)
    }
}

openidea_plugin::register_plugin!(
    RainbowBrackets,
    syntax_decorations,
    language_features,
    hover,
    inlay_hints
);

/// Builds the marks for one request with the default settings. Exposed for
/// tests and reuse.
pub fn rainbow_marks(request: &SyntaxDecorationRequest) -> Vec<SyntaxMark> {
    rainbow_marks_with(request, &Settings::default())
}

#[derive(Clone, Debug)]
struct ColorUnit {
    tokens: Vec<usize>,
    spans: Vec<usize>,
    start_index: usize,
    depth: usize,
}

/// Builds the marks for one request and explicit settings.
pub fn rainbow_marks_with(request: &SyntaxDecorationRequest, settings: &Settings) -> Vec<SyntaxMark> {
    if !settings.enabled || settings.language_disabled(&request.document.language) {
        return Vec::new();
    }
    let nodes = &request.nodes;
    let count = nodes.len();
    if count == 0 || request.ranges.is_empty() {
        return Vec::new();
    }

    let brackets: Vec<usize> = (0..count)
        .filter(|&index| {
            classify_node(nodes, index).is_some_and(|(kind, _)| {
                kind != BracketKind::Angle || settings.angle_brackets
            })
        })
        .collect();
    if brackets.is_empty() {
        return Vec::new();
    }

    let (mates, paired) = pair_brackets(nodes, &brackets);

    let mut tag_tokens_by_container: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for &index in &brackets {
        if matches!(classify_node(nodes, index), Some((BracketKind::Tag, _))) {
            if let Some(parent) = nodes[index].parent.filter(|&p| (p as usize) < count) {
                tag_tokens_by_container.entry(parent).or_default().push(index);
            }
        }
    }

    // Full tag ranges that should share their parent's tag-pair colour.
    let mut span_units: Vec<(Vec<usize>, Vec<usize>)> = Vec::new();
    if settings.tag_pairs {
        let mut containers_by_parent: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (index, node) in nodes.iter().enumerate() {
            if is_tag_container(&node.name) {
                if let Some(parent) = node.parent.filter(|&p| (p as usize) < count) {
                    containers_by_parent.entry(parent).or_default().push(index);
                }
            }
        }
        for (_parent, mut containers) in containers_by_parent {
            containers.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
            let mut non_self = Vec::new();
            for container in containers {
                let tokens = tag_tokens_by_container
                    .get(&(container as u32))
                    .cloned()
                    .unwrap_or_default();
                if tokens.is_empty() {
                    continue;
                }
                if is_self_closing_tag(&nodes[container].name) {
                    span_units.push((tokens, vec![container]));
                } else {
                    non_self.push(container);
                }
            }
            for pair in non_self.chunks(2) {
                if pair.len() == 2 {
                    let mut tokens = Vec::new();
                    tokens.extend(
                        tag_tokens_by_container
                            .get(&(pair[0] as u32))
                            .cloned()
                            .unwrap_or_default(),
                    );
                    tokens.extend(
                        tag_tokens_by_container
                            .get(&(pair[1] as u32))
                            .cloned()
                            .unwrap_or_default(),
                    );
                    span_units.push((tokens, vec![pair[0], pair[1]]));
                }
            }
        }
    }

    let mut assigned = vec![false; count];
    let mut units: Vec<ColorUnit> = Vec::new();
    span_units.sort_by(|a, b| cmp_range(&nodes[a.1[0]].range, &nodes[b.1[0]].range));
    for (mut tokens, mut spans) in span_units {
        tokens.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
        tokens.dedup();
        spans.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
        spans.dedup();
        for &token in &tokens {
            assigned[token] = true;
        }
        let start_index = spans[0];
        let depth = node_depth(nodes, start_index);
        units.push(ColorUnit {
            tokens,
            spans,
            start_index,
            depth,
        });
    }

    let mut ordered = brackets.clone();
    ordered.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
    for index in ordered {
        if assigned[index] {
            continue;
        }
        assigned[index] = true;
        let mut tokens = vec![index];
        if let Some(mate) = mates[index] {
            if !assigned[mate] {
                assigned[mate] = true;
                tokens.push(mate);
            }
        }
        tokens.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
        let start_index = tokens[0];
        let depth = node_depth(nodes, start_index);
        units.push(ColorUnit {
            tokens,
            spans: Vec::new(),
            start_index,
            depth,
        });
    }

    units.retain(|unit| {
        !settings.match_only || !unit.spans.is_empty() || (unit.tokens.len() >= 2 && paired[unit.tokens[1]])
    });

    units.sort_by(|a, b| cmp_range(&nodes[a.start_index].range, &nodes[b.start_index].range));

    let palette = settings.palette.colors();
    let mut colour_indices = vec![0usize; units.len()];
    match settings.algorithm {
        Algorithm::Line => {
            let mut line_ordinals: BTreeMap<u32, usize> = BTreeMap::new();
            for (unit_index, unit) in units.iter().enumerate() {
                let line = nodes[unit.start_index].range.start.line;
                let ordinal = line_ordinals.entry(line).or_insert(0);
                colour_indices[unit_index] = ((line as usize).wrapping_mul(LINE_STRIDE))
                    .wrapping_add(*ordinal)
                    % palette.len();
                *ordinal += 1;
            }
        }
        Algorithm::Depth => {
            for (unit_index, unit) in units.iter().enumerate() {
                colour_indices[unit_index] = unit.depth % palette.len();
            }
        }
    }

    let mut seen: HashSet<(u32, u32, u32, u32)> = HashSet::new();
    let mut marks: Vec<SyntaxMark> = Vec::new();
    'units: for (unit_index, unit) in units.iter().enumerate() {
        let (dark, light) = palette[colour_indices[unit_index]];
        let indexes: &[usize] = if unit.spans.is_empty() {
            &unit.tokens
        } else {
            &unit.spans
        };
        for &node_index in indexes {
            if marks.len() >= MAX_MARKS {
                break 'units;
            }
            let range = &nodes[node_index].range;
            if !request
                .ranges
                .iter()
                .any(|window| ranges_overlap(range, window))
            {
                continue;
            }
            let key = (
                range.start.line,
                range.start.character,
                range.end.line,
                range.end.character,
            );
            if !seen.insert(key) {
                continue;
            }
            marks.push(SyntaxMark::colored(range.clone(), dark, light));
        }
    }
    marks
}

fn bracket_char_kind(byte: u8) -> Option<(BracketKind, bool)> {
    match byte {
        b'(' => Some((BracketKind::Paren, true)),
        b')' => Some((BracketKind::Paren, false)),
        b'[' => Some((BracketKind::Square, true)),
        b']' => Some((BracketKind::Square, false)),
        b'{' => Some((BracketKind::Curly, true)),
        b'}' => Some((BracketKind::Curly, false)),
        _ => None,
    }
}

/// Finds a bracket immediately after the caret, or failing that, immediately
/// before it. The returned offset is a byte offset into `bytes`.
fn bracket_near_caret(bytes: &[u8], offset: usize) -> Option<(usize, BracketKind, bool)> {
    if offset < bytes.len() {
        if let Some((kind, opens)) = bracket_char_kind(bytes[offset]) {
            return Some((offset, kind, opens));
        }
    }
    if offset > 0 {
        if let Some((kind, opens)) = bracket_char_kind(bytes[offset - 1]) {
            return Some((offset - 1, kind, opens));
        }
    }
    None
}

/// Remembers bracket-pair lookups for the most recently seen document version
/// and syntax snapshot, so moving the caret inside the same bracket pair does
/// not rescan the visible syntax tokens.
#[derive(Default)]
struct BracketCache {
    path: String,
    language: String,
    version: u64,
    text_len: usize,
    syntax_serial: u64,
    entries: HashMap<usize, Option<(usize, usize, usize)>>,
}

impl BracketCache {
    fn ensure(&mut self, doc: &Document, syntax_serial: u64) {
        if self.path == doc.path
            && self.language == doc.language
            && self.version == doc.version
            && self.text_len == doc.text.len()
            && self.syntax_serial == syntax_serial
        {
            return;
        }
        self.path.clone_from(&doc.path);
        self.language.clone_from(&doc.language);
        self.version = doc.version;
        self.text_len = doc.text.len();
        self.syntax_serial = syntax_serial;
        self.entries.clear();
    }

    fn match_at(
        &mut self,
        doc: &Document,
        snapshot: &SyntaxSnapshot,
        offset: usize,
        target_index: usize,
    ) -> Option<(usize, usize, usize)> {
        self.ensure(doc, snapshot.serial);
        if let Some(&cached) = self.entries.get(&offset) {
            return cached;
        }
        let result = match_syntax_bracket(&snapshot.brackets, target_index);
        self.entries.insert(offset, result);
        result
    }
}

/// Finds the matching bracket for the target syntax-token index using a
/// nesting-aware stack. The syntax snapshot contains only visible tokens, so a
/// pair whose other half is outside the snapshot stays unmatched and is not
/// highlighted.
fn match_syntax_bracket(
    brackets: &[SyntaxBracket],
    target_index: usize,
) -> Option<(usize, usize, usize)> {
    let mut stack: Vec<usize> = Vec::new();
    for (index, bracket) in brackets.iter().enumerate() {
        if bracket.opens {
            stack.push(index);
        } else if stack
            .last()
            .is_some_and(|&top| brackets[top].kind == bracket.kind)
        {
            let open_index = stack.pop().expect("stack is non-empty");
            let depth = stack.len() + 1;
            if open_index == target_index || index == target_index {
                return Some((open_index, index, depth));
            }
        }
    }
    None
}

fn syntax_bracket_at(
    snapshot: &SyntaxSnapshot,
    text: &str,
    target_offset: usize,
    position: Position,
) -> Option<usize> {
    let index = snapshot
        .brackets
        .binary_search_by(|bracket| cmp_position(&bracket.range.start, &position))
        .ok()?;
    let bracket = &snapshot.brackets[index];
    let byte = *text.as_bytes().get(target_offset)?;
    let (kind, opens) = bracket_char_kind(byte)?;
    if bracket.kind != kind || bracket.opens != opens || !bracket_range_matches(text, bracket) {
        return None;
    }
    Some(index)
}

fn bracket_range_matches(text: &str, bracket: &SyntaxBracket) -> bool {
    let Some(start) = text::offset(text, bracket.range.start) else {
        return false;
    };
    let Some(end) = text::offset(text, bracket.range.end) else {
        return false;
    };
    if end != start + 1 {
        return false;
    }
    let Some(byte) = text.as_bytes().get(start) else {
        return false;
    };
    match bracket_char_kind(*byte) {
        Some((kind, opens)) => kind == bracket.kind && opens == bracket.opens,
        None => false,
    }
}

fn char_range(text: &str, offset: usize) -> Range {
    let start = text::position(text, offset);
    let end = text::position(text, offset + 1);
    Range { start, end }
}

fn bracket_symbol(kind: BracketKind, opens: bool) -> char {
    match (kind, opens) {
        (BracketKind::Paren, true) => '(',
        (BracketKind::Paren, false) => ')',
        (BracketKind::Square, true) => '[',
        (BracketKind::Square, false) => ']',
        (BracketKind::Curly, true) => '{',
        (BracketKind::Curly, false) => '}',
        _ => '?',
    }
}

fn hover_for_bracket(
    doc: &Document,
    offset: usize,
    byte: u8,
    kind: BracketKind,
    opens: bool,
    matched: Option<(Range, Range, usize)>,
) -> Hover {
    let kind_name = match kind {
        BracketKind::Paren => "圆括号",
        BracketKind::Square => "方括号",
        BracketKind::Curly => "花括号",
        _ => "括号",
    };
    let body = match matched {
        Some((open_range, close_range, depth)) => {
            let mate = if opens {
                close_range.start
            } else {
                open_range.start
            };
            let mate_symbol = bracket_symbol(kind, !opens);
            format!(
                "**Rainbow Brackets**\n\n括号：`{}`（{}）\n\n匹配括号：`{}`，第 {} 行第 {} 列\n\n嵌套层级：{}",
                byte as char,
                kind_name,
                mate_symbol,
                mate.line + 1,
                mate.character + 1,
                depth
            )
        }
        None => format!(
            "**Rainbow Brackets**\n\n括号：`{}`（{}）\n\n未找到匹配的括号",
            byte as char, kind_name
        ),
    };
    Hover::new(body).range(char_range(&doc.text, offset))
}

fn position_in_range(visible: &Range, at: &Position) -> bool {
    cmp_position(&visible.start, at) != Ordering::Greater
        && cmp_position(at, &visible.end) != Ordering::Greater
}

/// Returns one inlay hint after every opening `()[]{}` bracket in the visible
/// range, showing its nesting depth (the outermost bracket is 1). Mismatched
/// closing brackets are ignored and do not pop the stack. Positions are tracked
/// incrementally in one pass and the scan stops as soon as it passes the end of
/// the visible range.
pub fn depth_inlay_hints(doc: &Document, range: Range) -> Vec<InlayHint> {
    let mut stack: Vec<BracketKind> = Vec::new();
    let mut hints: Vec<InlayHint> = Vec::new();
    let mut line: u32 = 0;
    let mut character: u32 = 0;
    for ch in doc.text.chars() {
        let is_newline = ch == '\n';
        let after = if is_newline {
            Position::new(line + 1, 0)
        } else {
            Position::new(line, character + ch.len_utf16() as u32)
        };
        if cmp_position(&after, &range.end) == Ordering::Greater {
            break;
        }
        if !is_newline && ch.is_ascii() {
            if let Some((kind, opens)) = bracket_char_kind(ch as u8) {
                if opens {
                    stack.push(kind);
                    if position_in_range(&range, &after) {
                        let depth = stack.len();
                        hints.push(
                            InlayHint::new(after, depth.to_string())
                                .kind(InlayKind::Other)
                                .tooltip(format!("括号嵌套层级：{depth}（从 1 开始）"))
                                .padding_left()
                                .padding_right(),
                        );
                        if hints.len() >= MAX_INLAY_HINTS {
                            break;
                        }
                    }
                } else if stack.last() == Some(&kind) {
                    stack.pop();
                }
            }
        }
        if is_newline {
            line += 1;
            character = 0;
        } else {
            character = after.character;
        }
    }
    hints
}

fn pair_brackets(nodes: &[SyntaxNode], brackets: &[usize]) -> (Vec<Option<usize>>, Vec<bool>) {
    let count = nodes.len();
    let mut mates: Vec<Option<usize>> = vec![None; count];
    let mut paired = vec![false; count];

    // Bracket tokens that share a parent node, e.g. the "(" and ")" of one
    // `parenthesized_expression` or `arguments` node.
    let mut groups: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut remaining: Vec<usize> = Vec::new();
    for &index in brackets {
        match nodes[index].parent {
            Some(parent) if (parent as usize) < count => {
                groups.entry(parent).or_default().push(index);
            }
            _ => remaining.push(index),
        }
    }

    for (_parent, mut members) in groups {
        members.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
        let mut stack: Vec<usize> = Vec::new();
        for &index in &members {
            let (kind, opens) = classify_node(nodes, index).expect("bracket node");
            if opens {
                stack.push(index);
            } else if let Some(position) = stack
                .iter()
                .rposition(|&open| classify_node(nodes, open).map(|(k, _)| k) == Some(kind))
            {
                let opener = stack[position];
                stack.truncate(position);
                mates[index] = Some(opener);
                mates[opener] = Some(index);
                paired[index] = true;
                paired[opener] = true;
            }
        }
        remaining.extend(members.into_iter().filter(|&index| !paired[index]));
    }

    // Fallback for tokens whose matching partner lives under another parent:
    // pair them in document order.
    remaining.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
    let mut stack: Vec<usize> = Vec::new();
    for index in remaining {
        let (kind, opens) = classify_node(nodes, index).expect("bracket node");
        if opens {
            stack.push(index);
        } else if let Some(position) = stack
            .iter()
            .rposition(|&open| classify_node(nodes, open).map(|(k, _)| k) == Some(kind))
        {
            let opener = stack[position];
            stack.truncate(position);
            mates[index] = Some(opener);
            mates[opener] = Some(index);
            paired[index] = true;
            paired[opener] = true;
        }
    }
    (mates, paired)
}

fn node_depth(nodes: &[SyntaxNode], index: usize) -> usize {
    let mut depth = 0usize;
    let mut seen: HashSet<usize> = HashSet::new();
    let mut current = Some(index);
    while let Some(node_index) = current {
        if node_index >= nodes.len() || !seen.insert(node_index) {
            break;
        }
        depth += 1;
        current = nodes[node_index].parent.map(|parent| parent as usize);
    }
    depth
}

fn cmp_position(a: &Position, b: &Position) -> Ordering {
    (a.line, a.character).cmp(&(b.line, b.character))
}

fn cmp_range(a: &Range, b: &Range) -> Ordering {
    cmp_position(&a.start, &b.start).then_with(|| cmp_position(&a.end, &b.end))
}

fn ranges_overlap(a: &Range, b: &Range) -> bool {
    cmp_position(&a.start, &b.end) == Ordering::Less
        && cmp_position(&b.start, &a.end) == Ordering::Less
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::language_features::Document;
    use openidea_plugin::syntax_decorations::SyntaxDocument;

    fn position(line: u32, character: u32) -> Position {
        Position { line, character }
    }

    fn range(line: u32, start: u32, end: u32) -> Range {
        Range {
            start: position(line, start),
            end: position(line, end),
        }
    }

    fn node(name: &str, line: u32, start: u32, parent: Option<u32>) -> SyntaxNode {
        SyntaxNode {
            name: name.to_owned(),
            range: range(line, start, start + 1),
            parent,
        }
    }

    fn span(name: &str, line: u32, start: u32, end: u32, parent: Option<u32>) -> SyntaxNode {
        SyntaxNode {
            name: name.to_owned(),
            range: range(line, start, end),
            parent,
        }
    }

    fn request(nodes: Vec<SyntaxNode>, ranges: Vec<Range>) -> SyntaxDecorationRequest {
        SyntaxDecorationRequest {
            document: SyntaxDocument {
                path: "/tmp/test.js".into(),
                language: "javascript".into(),
                version: 1,
            },
            ranges,
            nodes,
        }
    }

    fn token(marks: &[SyntaxMark], line: u32, start: u32) -> Option<&str> {
        // The dark-theme colour doubles as the colour key in these assertions.
        marks
            .iter()
            .find(|mark| {
                let s = &mark.range.start;
                let e = &mark.range.end;
                (line > s.line || (line == s.line && start >= s.character))
                    && (line < e.line || (line == e.line && start < e.character))
            })
            .and_then(|mark| mark.foreground.as_ref())
            .map(|foreground| foreground.dark.as_str())
    }

    #[test]
    fn nested_pairs_get_adjacent_colours() {
        let nodes = vec![
            SyntaxNode { name: "program".into(), range: range(0, 0, 7), parent: None },
            SyntaxNode { name: "parenthesized_expression".into(), range: range(0, 0, 7), parent: Some(0) },
            node("(", 0, 0, Some(1)),
            SyntaxNode { name: "parenthesized_expression".into(), range: range(0, 1, 6), parent: Some(1) },
            node("(", 0, 1, Some(3)),
            node(")", 0, 5, Some(3)),
            node(")", 0, 6, Some(1)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 7)]));
        assert_eq!(marks.len(), 4);
        let outer = token(&marks, 0, 0).unwrap();
        assert_eq!(Some(outer), token(&marks, 0, 6));
        let inner = token(&marks, 0, 1).unwrap();
        assert_eq!(Some(inner), token(&marks, 0, 5));
        assert_ne!(outer, inner);
    }

    #[test]
    fn sibling_pairs_get_different_colours_without_confusing_the_stack() {
        let nodes = vec![
            SyntaxNode { name: "tuple".into(), range: range(0, 0, 4), parent: None },
            node("(", 0, 0, Some(0)),
            node(")", 0, 1, Some(0)),
            node("(", 0, 2, Some(0)),
            node(")", 0, 3, Some(0)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 4)]));
        assert_eq!(marks.len(), 4);
        let first = token(&marks, 0, 0).unwrap();
        assert_eq!(Some(first), token(&marks, 0, 1));
        let second = token(&marks, 0, 2).unwrap();
        assert_eq!(Some(second), token(&marks, 0, 3));
        assert_ne!(first, second);
    }

    #[test]
    fn nested_flat_pairs_inside_one_parent_are_distinguished() {
        let nodes = vec![
            SyntaxNode { name: "token_tree".into(), range: range(0, 0, 4), parent: None },
            node("(", 0, 0, Some(0)),
            node("[", 0, 1, Some(0)),
            node("]", 0, 2, Some(0)),
            node(")", 0, 3, Some(0)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 4)]));
        let outer = token(&marks, 0, 0).unwrap();
        let inner = token(&marks, 0, 1).unwrap();
        assert_eq!(Some(outer), token(&marks, 0, 3));
        assert_eq!(Some(inner), token(&marks, 0, 2));
        assert_ne!(outer, inner);
    }

    #[test]
    fn pair_split_across_parents_falls_back_to_document_order() {
        let nodes = vec![
            SyntaxNode { name: "program".into(), range: range(0, 0, 6), parent: None },
            SyntaxNode { name: "open_part".into(), range: range(0, 0, 3), parent: Some(0) },
            SyntaxNode { name: "close_part".into(), range: range(0, 3, 6), parent: Some(0) },
            node("(", 0, 0, Some(1)),
            node(")", 0, 5, Some(2)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 6)]));
        let open = token(&marks, 0, 0).unwrap();
        assert_eq!(Some(open), token(&marks, 0, 5));
    }

    #[test]
    fn brackets_outside_the_requested_ranges_are_not_marked() {
        let nodes = vec![
            SyntaxNode { name: "program".into(), range: range(0, 0, 7), parent: None },
            node("(", 0, 0, Some(0)),
            node(")", 0, 6, Some(0)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 2)]));
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].range, range(0, 0, 1));
    }

    #[test]
    fn non_bracket_nodes_and_duplicates_are_ignored() {
        let nodes = vec![
            SyntaxNode { name: "program".into(), range: range(0, 0, 9), parent: None },
            SyntaxNode { name: "string".into(), range: range(0, 0, 5), parent: Some(0) },
            node("[", 0, 5, Some(0)),
            node("[", 0, 5, Some(0)),
            node("]", 0, 6, Some(0)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 9)]));
        assert_eq!(marks.len(), 2);
        assert!(marks.iter().all(|mark| mark.foreground.is_some()));
        assert!(marks.iter().all(|mark| mark.token.is_empty()));
    }

    #[test]
    fn unmatched_brackets_still_get_a_colour() {
        let nodes = vec![
            SyntaxNode { name: "program".into(), range: range(0, 0, 4), parent: None },
            node("(", 0, 0, Some(0)),
            node("[", 0, 1, Some(0)),
            node(")", 0, 2, Some(0)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 4)]));
        assert_eq!(marks.len(), 3);
        assert!(marks.iter().all(|mark| mark.foreground.is_some()));
    }

    #[test]
    fn palette_offers_twelve_distinct_colours_per_theme() {
        for palette in [
            PaletteId::Classic,
            PaletteId::Pastel,
            PaletteId::Vivid,
            PaletteId::Solarized,
            PaletteId::Contrast,
            PaletteId::Colorblind,
        ] {
            let colors = palette.colors();
            assert_eq!(colors.len(), PALETTE_SIZE);
            let dark: HashSet<&str> = colors.iter().map(|&(dark, _)| dark).collect();
            let light: HashSet<&str> = colors.iter().map(|&(_, light)| light).collect();
            assert_eq!(dark.len(), PALETTE_SIZE, "{} dark colours", palette.key());
            assert_eq!(light.len(), PALETTE_SIZE, "{} light colours", palette.key());
        }
    }

    #[test]
    fn consecutive_lines_spread_the_whole_palette() {
        let mut nodes = vec![span("Program", 0, 0, 1, None)];
        for line in 0..PALETTE_SIZE as u32 {
            nodes.push(node("(", line, 0, Some(0)));
            nodes.push(node(")", line, 1, Some(0)));
        }
        let whole = Range {
            start: position(0, 0),
            end: position(PALETTE_SIZE as u32, 0),
        };
        let marks = rainbow_marks(&request(nodes, vec![whole]));
        assert_eq!(marks.len(), PALETTE_SIZE * 2);
        let colours: HashSet<&str> = marks
            .iter()
            .filter_map(|mark| mark.foreground.as_ref())
            .map(|foreground| foreground.dark.as_str())
            .collect();
        assert_eq!(colours.len(), PALETTE_SIZE);
        for line in 0..PALETTE_SIZE as u32 {
            assert_eq!(token(&marks, line, 0), token(&marks, line, 1));
        }
    }

    #[test]
    fn malformed_parent_links_do_not_panic_or_loop() {
        let nodes = vec![
            SyntaxNode { name: "a".into(), range: range(0, 0, 4), parent: Some(1) },
            SyntaxNode { name: "b".into(), range: range(0, 0, 4), parent: Some(0) },
            node("(", 0, 0, Some(999)),
            node(")", 0, 1, None),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 4)]));
        assert_eq!(marks.len(), 2);
    }

    #[test]
    fn marks_are_capped_at_the_host_limit() {
        let pairs = MAX_MARKS / 2 + 1;
        let width = (pairs * 2) as u32;
        let mut nodes = vec![SyntaxNode {
            name: "flat".into(),
            range: range(0, 0, width),
            parent: None,
        }];
        for index in 0..pairs {
            let column = (index * 2) as u32;
            nodes.push(node("(", 0, column, Some(0)));
            nodes.push(node(")", 0, column + 1, Some(0)));
        }
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, width)]));
        assert_eq!(marks.len(), MAX_MARKS);
    }

    #[test]
    fn python_snapshot_brackets_are_marked() {
        let nodes = vec![
            span("Script", 0, 0, 15, None),
            span("FunctionDefinition", 0, 0, 15, Some(0)),
            span("ParamList", 0, 5, 8, Some(1)),
            span("(", 0, 5, 6, Some(2)),
            span(")", 0, 7, 8, Some(2)),
            span("Body", 0, 8, 15, Some(1)),
            span("ReturnStatement", 1, 4, 14, Some(5)),
            span("ArrayExpression", 1, 11, 14, Some(6)),
            span("[", 1, 11, 12, Some(7)),
            span("]", 1, 13, 14, Some(7)),
        ];
        let whole = Range {
            start: position(0, 0),
            end: position(1, 15),
        };
        let marks = rainbow_marks(&request(nodes, vec![whole]));
        assert_eq!(marks.len(), 4);
        assert_eq!(token(&marks, 0, 5), token(&marks, 0, 7));
        assert_eq!(token(&marks, 1, 11), token(&marks, 1, 13));
    }

    #[test]
    fn css_snapshot_brackets_are_marked() {
        let nodes = vec![
            span("StyleSheet", 0, 0, 23, None),
            span("RuleSet", 0, 0, 23, Some(0)),
            span("Block", 0, 2, 23, Some(1)),
            span("{", 0, 2, 3, Some(2)),
            span("Declaration", 0, 4, 21, Some(2)),
            span("CallExpression", 0, 11, 20, Some(4)),
            span("ArgList", 0, 14, 20, Some(5)),
            span("(", 0, 14, 15, Some(6)),
            span(")", 0, 19, 20, Some(6)),
            span("}", 0, 22, 23, Some(2)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 23)]));
        assert_eq!(marks.len(), 4);
        assert_eq!(token(&marks, 0, 2), token(&marks, 0, 22));
        assert_eq!(token(&marks, 0, 14), token(&marks, 0, 19));
        assert_ne!(token(&marks, 0, 2), token(&marks, 0, 14));
    }

    #[test]
    fn angle_brackets_are_only_marked_in_generic_containers() {
        for generic_parent in [
            "TypeArgList",
            "TypeParamList",
            "TemplateArgumentList",
            "TemplateParameterList",
            "TypeArguments",
            "TypeParameters",
        ] {
            let nodes = vec![
                span("Program", 0, 0, 8, None),
                span(generic_parent, 0, 0, 3, Some(0)),
                span("<", 0, 0, 1, Some(1)),
                span(">", 0, 2, 3, Some(1)),
                span("BinaryExpression", 0, 4, 7, Some(0)),
                span("<", 0, 4, 5, Some(4)),
            ];
            let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 8)]));
            assert_eq!(marks.len(), 2, "generic parent {generic_parent}");
            assert_eq!(token(&marks, 0, 0), token(&marks, 0, 2));
        }
    }

    #[test]
    fn typescript_generics_and_plain_brackets_are_marked() {
        let nodes = vec![
            span("Script", 0, 0, 83, None),
            span("TypeAliasDeclaration", 0, 0, 21, Some(0)),
            span("TypeParamList", 0, 6, 9, Some(1)),
            span("<", 0, 6, 7, Some(2)),
            span(">", 0, 8, 9, Some(2)),
            span("ParameterizedType", 0, 11, 20, Some(1)),
            span("TypeArgList", 0, 17, 20, Some(5)),
            span("<", 0, 17, 18, Some(6)),
            span(">", 0, 19, 20, Some(6)),
            span("FunctionDeclaration", 0, 22, 59, Some(0)),
            span("TypeParamList", 0, 32, 35, Some(9)),
            span("<", 0, 32, 33, Some(10)),
            span(">", 0, 34, 35, Some(10)),
            span("ParamList", 0, 35, 41, Some(9)),
            span("(", 0, 35, 36, Some(13)),
            span(")", 0, 40, 41, Some(13)),
            span("Block", 0, 45, 58, Some(9)),
            span("{", 0, 45, 46, Some(16)),
            span("}", 0, 57, 58, Some(16)),
            span("VariableDeclaration", 0, 60, 83, Some(0)),
            span("BinaryExpression", 0, 69, 83, Some(19)),
            span("BinaryExpression", 0, 69, 74, Some(20)),
            span("CompareOp", 0, 71, 72, Some(21)),
            span("CompareOp", 0, 80, 81, Some(20)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 83)]));
        assert_eq!(marks.len(), 10);
        for (open, close) in [
            (6, 8),
            (17, 19),
            (32, 34),
            (35, 40),
            (45, 57),
        ] {
            assert_eq!(token(&marks, 0, open), token(&marks, 0, close));
        }
    }

    #[test]
    fn html_tag_pairs_share_colour_and_cover_the_whole_tag() {
        let nodes = vec![
            span("Document", 0, 0, 37, None),
            span("Element", 0, 0, 37, Some(0)),
            span("OpenTag", 0, 0, 12, Some(1)),
            span("StartTag", 0, 0, 1, Some(2)),
            span("EndTag", 0, 11, 12, Some(2)),
            span("Element", 0, 12, 26, Some(1)),
            span("OpenTag", 0, 12, 18, Some(5)),
            span("StartTag", 0, 12, 13, Some(6)),
            span("EndTag", 0, 17, 18, Some(6)),
            span("CloseTag", 0, 19, 26, Some(5)),
            span("StartCloseTag", 0, 19, 21, Some(9)),
            span("EndTag", 0, 25, 26, Some(9)),
            span("SelfClosingTag", 0, 26, 31, Some(1)),
            span("StartTag", 0, 26, 27, Some(12)),
            span("EndTag", 0, 29, 31, Some(12)),
            span("CloseTag", 0, 31, 37, Some(1)),
            span("StartCloseTag", 0, 31, 33, Some(15)),
            span("EndTag", 0, 36, 37, Some(15)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 37)]));
        assert_eq!(marks.len(), 5);
        assert!(marks.iter().any(|mark| mark.range == range(0, 0, 12)));
        assert!(marks.iter().any(|mark| mark.range == range(0, 31, 37)));
        assert_eq!(token(&marks, 0, 0), token(&marks, 0, 36));
        assert_eq!(token(&marks, 0, 12), token(&marks, 0, 25));
        assert_ne!(token(&marks, 0, 0), token(&marks, 0, 12));
        assert_eq!(token(&marks, 0, 26), token(&marks, 0, 29));
    }

    #[test]
    fn xml_self_closing_tag_uses_its_own_closer_name() {
        let nodes = vec![
            span("Document", 0, 0, 12, None),
            span("Element", 0, 0, 12, Some(0)),
            span("OpenTag", 0, 0, 3, Some(1)),
            span("StartTag", 0, 0, 1, Some(2)),
            span("EndTag", 0, 2, 3, Some(2)),
            span("Element", 0, 3, 8, Some(1)),
            span("SelfClosingTag", 0, 3, 8, Some(5)),
            span("StartTag", 0, 3, 4, Some(6)),
            span("SelfCloseEndTag", 0, 6, 8, Some(6)),
            span("CloseTag", 0, 8, 12, Some(1)),
            span("StartCloseTag", 0, 8, 10, Some(9)),
            span("EndTag", 0, 11, 12, Some(9)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 12)]));
        assert_eq!(marks.len(), 3);
        assert_eq!(token(&marks, 0, 3), token(&marks, 0, 6));
        assert_eq!(token(&marks, 0, 0), token(&marks, 0, 11));
    }

    #[test]
    fn jsx_tags_fragment_and_escape_braces_are_marked() {
        let nodes = vec![
            span("Script", 0, 0, 25, None),
            span("JSXElement", 0, 0, 25, Some(0)),
            span("JSXFragmentTag", 0, 0, 2, Some(1)),
            span("JSXStartTag", 0, 0, 1, Some(2)),
            span("JSXEndTag", 0, 1, 2, Some(2)),
            span("JSXElement", 0, 2, 16, Some(1)),
            span("JSXSelfClosingTag", 0, 2, 16, Some(5)),
            span("JSXStartTag", 0, 2, 3, Some(6)),
            span("JSXSelfCloseEndTag", 0, 14, 16, Some(6)),
            span("JSXEscape", 0, 16, 16, Some(1)),
            span("{", 0, 16, 17, Some(9)),
            span("}", 0, 17, 18, Some(9)),
            span("JSXCloseTag", 0, 18, 22, Some(1)),
            span("JSXStartCloseTag", 0, 18, 20, Some(12)),
            span("JSXEndTag", 0, 21, 22, Some(12)),
        ];
        let marks = rainbow_marks(&request(nodes, vec![range(0, 0, 25)]));
        assert_eq!(marks.len(), 5);
        assert_eq!(token(&marks, 0, 0), token(&marks, 0, 1));
        assert_eq!(token(&marks, 0, 0), token(&marks, 0, 21));
        assert_eq!(token(&marks, 0, 2), token(&marks, 0, 14));
        assert_eq!(token(&marks, 0, 16), token(&marks, 0, 17));
    }

    #[test]
    fn settings_defaults_and_switches_work() {
        let defaults = Settings::default();
        assert!(!defaults.hover_info);
        assert!(!defaults.depth_hints);
        assert!(defaults.disabled_languages.is_empty());

        let nodes = vec![
            span("Program", 0, 0, 8, None),
            span("TypeArgList", 0, 0, 3, Some(0)),
            node("<", 0, 0, Some(1)),
            node(">", 0, 2, Some(1)),
            node("(", 0, 4, Some(0)),
            node(")", 0, 5, Some(0)),
        ];
        let req = request(nodes, vec![range(0, 0, 8)]);

        assert!(rainbow_marks_with(&req, &Settings { enabled: false, ..Default::default() }).is_empty());

        let angle_off = Settings {
            angle_brackets: false,
            ..Default::default()
        };
        let marks = rainbow_marks_with(&req, &angle_off);
        assert_eq!(marks.len(), 2);
        assert_eq!(token(&marks, 0, 0), None);
        assert_eq!(token(&marks, 0, 4), token(&marks, 0, 5));

        let nodes2 = vec![
            span("Program", 0, 0, 4, None),
            node("(", 0, 0, Some(0)),
            node("[", 0, 1, Some(0)),
            node(")", 0, 2, Some(0)),
        ];
        let req2 = request(nodes2, vec![range(0, 0, 4)]);
        let matched_only = Settings {
            match_only: true,
            ..Default::default()
        };
        let marks2 = rainbow_marks_with(&req2, &matched_only);
        assert_eq!(marks2.len(), 2);
        assert_eq!(token(&marks2, 0, 1), None);
    }

    #[test]
    fn tag_pairs_can_be_disabled_for_delimiter_only_colours() {
        let nodes = vec![
            span("Document", 0, 0, 12, None),
            span("Element", 0, 0, 12, Some(0)),
            span("OpenTag", 0, 0, 3, Some(1)),
            span("StartTag", 0, 0, 1, Some(2)),
            span("EndTag", 0, 2, 3, Some(2)),
            span("CloseTag", 0, 4, 12, Some(1)),
            span("StartCloseTag", 0, 4, 6, Some(5)),
            span("EndTag", 0, 11, 12, Some(5)),
        ];
        let req = request(nodes, vec![range(0, 0, 12)]);
        let settings = Settings {
            tag_pairs: false,
            ..Default::default()
        };
        let marks = rainbow_marks_with(&req, &settings);
        assert_eq!(marks.len(), 4);
        assert_eq!(token(&marks, 0, 0), token(&marks, 0, 2));
        assert_eq!(token(&marks, 0, 4), token(&marks, 0, 11));
        assert_ne!(token(&marks, 0, 0), token(&marks, 0, 4));
    }

    #[test]
    fn depth_mode_colours_by_nesting_level_and_siblings_alike() {
        let nodes = vec![
            span("Program", 0, 0, 8, None),
            span("tuple", 0, 0, 8, Some(0)),
            node("(", 0, 0, Some(1)),
            node(")", 0, 1, Some(1)),
            node("(", 0, 2, Some(1)),
            node(")", 0, 3, Some(1)),
            span("inner", 0, 4, 8, Some(1)),
            node("(", 0, 4, Some(6)),
            node(")", 0, 7, Some(6)),
        ];
        let req = request(nodes, vec![range(0, 0, 8)]);
        let depth = Settings {
            algorithm: Algorithm::Depth,
            ..Default::default()
        };
        let marks = rainbow_marks_with(&req, &depth);
        assert_eq!(token(&marks, 0, 0), token(&marks, 0, 1));
        assert_eq!(token(&marks, 0, 2), token(&marks, 0, 3));
        assert_ne!(token(&marks, 0, 0), token(&marks, 0, 4));

        let line = rainbow_marks_with(&req, &Settings::default());
        assert_ne!(token(&line, 0, 0), token(&line, 0, 2));
    }

    #[test]
    fn palette_setting_changes_the_marks() {
        let nodes = vec![
            span("Program", 0, 0, 2, None),
            node("(", 0, 0, Some(0)),
            node(")", 0, 1, Some(0)),
        ];
        let req = request(nodes, vec![range(0, 0, 2)]);
        let classic = rainbow_marks_with(&req, &Settings::default());
        let pastel = rainbow_marks_with(
            &req,
            &Settings {
                palette: PaletteId::Pastel,
                ..Default::default()
            },
        );
        assert_eq!(token(&classic, 0, 0), Some(CLASSIC_PALETTE[0].0));
        assert_eq!(token(&pastel, 0, 0), Some(PASTEL_PALETTE[0].0));
        assert_ne!(token(&classic, 0, 0), token(&pastel, 0, 0));
    }

    #[test]
    fn setting_keys_parse_to_expected_values() {
        assert_eq!(PaletteId::from_key("pastel"), PaletteId::Pastel);
        assert_eq!(PaletteId::from_key("vivid"), PaletteId::Vivid);
        assert_eq!(PaletteId::from_key("solarized"), PaletteId::Solarized);
        assert_eq!(PaletteId::from_key("contrast"), PaletteId::Contrast);
        assert_eq!(PaletteId::from_key("colorblind"), PaletteId::Colorblind);
        assert_eq!(PaletteId::from_key("unknown"), PaletteId::Classic);
        assert_eq!(PaletteId::Contrast.key(), "contrast");
        assert_eq!(PaletteId::Colorblind.key(), "colorblind");
        assert_eq!(Algorithm::from_key("depth"), Algorithm::Depth);
        assert_eq!(Algorithm::from_key("line"), Algorithm::Line);
        assert_eq!(Algorithm::from_key("unknown"), Algorithm::Line);
    }

    #[test]
    fn disabled_languages_are_matched_case_insensitively_and_suppress_marks() {
        let settings = Settings {
            disabled_languages: "json; yaml , ,".into(),
            ..Default::default()
        };
        assert!(settings.language_disabled("JSON"));
        assert!(settings.language_disabled("yaml"));
        assert!(!settings.language_disabled("javascript"));
        assert!(!settings.language_disabled(""));

        let all = Settings {
            disabled_languages: "*".into(),
            ..Default::default()
        };
        assert!(all.language_disabled("javascript"));

        let nodes = vec![
            span("Program", 0, 0, 2, None),
            node("(", 0, 0, Some(0)),
            node(")", 0, 1, Some(0)),
        ];
        let req = request(nodes, vec![range(0, 0, 2)]);
        let disabled = Settings {
            disabled_languages: "javascript".into(),
            ..Default::default()
        };
        assert!(rainbow_marks_with(&req, &disabled).is_empty());
        let enabled = Settings {
            disabled_languages: "python".into(),
            ..Default::default()
        };
        assert_eq!(rainbow_marks_with(&req, &enabled).len(), 2);
    }

    fn document(text: &str) -> Document {
        Document {
            path: "/tmp/test.js".into(),
            language: "javascript".into(),
            version: 1,
            text: text.into(),
        }
    }

    fn bracket_offsets(text: &str) -> Vec<usize> {
        text.bytes()
            .enumerate()
            .filter_map(|(offset, byte)| {
                matches!(byte, b'(' | b')' | b'[' | b']' | b'{' | b'}').then_some(offset)
            })
            .collect()
    }

    fn syntax_request_for(
        doc: &Document,
        bracket_offsets: &[usize],
    ) -> SyntaxDecorationRequest {
        let end = text::position(&doc.text, doc.text.len());
        let mut nodes = vec![SyntaxNode {
            name: "Program".into(),
            range: Range {
                start: position(0, 0),
                end,
            },
            parent: None,
        }];
        for &offset in bracket_offsets {
            let byte = doc.text.as_bytes()[offset] as char;
            let start = text::position(&doc.text, offset);
            let end = text::position(&doc.text, offset + 1);
            nodes.push(SyntaxNode {
                name: byte.to_string(),
                range: Range { start, end },
                parent: Some(0),
            });
        }
        SyntaxDecorationRequest {
            document: SyntaxDocument {
                path: doc.path.clone(),
                language: doc.language.clone(),
                version: doc.version,
            },
            ranges: vec![Range {
                start: position(0, 0),
                end,
            }],
            nodes,
        }
    }

    fn load_syntax(plugin: &mut RainbowBrackets, doc: &Document) {
        let offsets = bracket_offsets(&doc.text);
        plugin.record_syntax_snapshot(&syntax_request_for(doc, &offsets));
    }

    fn highlight_with_syntax(
        doc: &Document,
        line: u32,
        character: u32,
    ) -> Vec<Highlight> {
        let mut plugin = RainbowBrackets::default();
        load_syntax(&mut plugin, doc);
        plugin.document_highlights_with_settings(
            doc,
            position(line, character),
            &Settings::default(),
        )
    }

    fn hover_with_syntax(doc: &Document, line: u32, character: u32) -> Option<Hover> {
        let mut plugin = RainbowBrackets::default();
        load_syntax(&mut plugin, doc);
        plugin.hover_with_settings(
            doc,
            position(line, character),
            &Settings {
                hover_info: true,
                ..Default::default()
            },
        )
    }

    #[test]
    fn document_highlights_cover_both_brackets_next_to_the_caret() {
        let doc = document("let x = (1 + 2);");
        let marks = highlight_with_syntax(&doc, 0, 8);
        assert_eq!(
            marks,
            vec![
                Highlight {
                    range: range(0, 8, 9),
                    kind: "text".into(),
                },
                Highlight {
                    range: range(0, 14, 15),
                    kind: "text".into(),
                },
            ]
        );
        // The caret directly after the closing bracket finds the same pair.
        assert_eq!(marks, highlight_with_syntax(&doc, 0, 15));
    }

    #[test]
    fn document_highlights_match_nested_and_adjacent_pairs() {
        let doc = document("{([])}");
        for (open, close) in [(0, 5), (1, 4), (2, 3)] {
            let marks = highlight_with_syntax(&doc, 0, open);
            assert_eq!(marks.len(), 2);
            assert_eq!(marks[0].range, range(0, open, open + 1));
            assert_eq!(marks[1].range, range(0, close, close + 1));
        }

        let adjacent = document("()[]");
        let square = highlight_with_syntax(&adjacent, 0, 2);
        assert_eq!(square[0].range, range(0, 2, 3));
        assert_eq!(square[1].range, range(0, 3, 4));
    }

    #[test]
    fn document_highlights_ignore_unmatched_and_mismatched_brackets() {
        let mismatched = document("(]");
        assert!(highlight_with_syntax(&mismatched, 0, 0).is_empty());
        assert!(highlight_with_syntax(&mismatched, 0, 1).is_empty());

        let crossed = document("([)]");
        assert!(highlight_with_syntax(&crossed, 0, 0).is_empty());
        let square = highlight_with_syntax(&crossed, 0, 1);
        assert_eq!(square[0].range, range(0, 1, 2));
        assert_eq!(square[1].range, range(0, 3, 4));
        assert!(highlight_with_syntax(&crossed, 0, 2).is_empty());

        let unclosed = document("f(abc");
        assert!(highlight_with_syntax(&unclosed, 0, 1).is_empty());
        let stray_close = document("abc)");
        assert!(highlight_with_syntax(&stray_close, 0, 3).is_empty());
        assert!(highlight_with_syntax(&stray_close, 0, 4).is_empty());
    }

    #[test]
    fn document_highlights_respect_multiline_positions_and_utf16_columns() {
        let doc = document("let 名 = (\n    [1, 2]\n);");
        let outer = highlight_with_syntax(&doc, 0, 8);
        assert_eq!(outer[0].range, range(0, 8, 9));
        assert_eq!(outer[1].range, range(2, 0, 1));

        let inner = highlight_with_syntax(&doc, 1, 4);
        assert_eq!(inner[0].range, range(1, 4, 5));
        assert_eq!(inner[1].range, range(1, 9, 10));

        let emoji = document("😀(x)");
        let marks = highlight_with_syntax(&emoji, 0, 2);
        assert_eq!(marks[0].range, range(0, 2, 3));
        assert_eq!(marks[1].range, range(0, 4, 5));
        let after_close = highlight_with_syntax(&emoji, 0, 5);
        assert_eq!(after_close[1].range, range(0, 4, 5));
    }

    #[test]
    fn document_highlights_are_empty_away_from_brackets() {
        let doc = document("let x = 1;");
        assert!(highlight_with_syntax(&doc, 0, 4).is_empty());
        assert!(highlight_with_syntax(&doc, 5, 0).is_empty());
    }

    #[test]
    fn hover_on_bracket_describes_pair_and_nesting_depth() {
        let doc = document("let x = ((1 + 2));");

        let outer = hover_with_syntax(&doc, 0, 8).expect("outer bracket hover");
        assert_eq!(outer.range, Some(range(0, 8, 9)));
        assert!(outer.markdown.contains("圆括号"));
        assert!(outer.markdown.contains("匹配括号：`)`，第 1 行第 17 列"));
        assert!(outer.markdown.contains("嵌套层级：1"));

        let inner = hover_with_syntax(&doc, 0, 9).expect("inner bracket hover");
        assert!(inner.markdown.contains("匹配括号：`)`，第 1 行第 16 列"));
        assert!(inner.markdown.contains("嵌套层级：2"));

        let close = hover_with_syntax(&doc, 0, 15).expect("closing bracket hover");
        assert_eq!(close.range, Some(range(0, 15, 16)));
        assert!(close.markdown.contains("匹配括号：`(`，第 1 行第 10 列"));
        assert!(close.markdown.contains("嵌套层级：2"));
    }

    #[test]
    fn hover_reports_unmatched_brackets_and_utf16_columns() {
        let unmatched = document("(]");
        let hover = hover_with_syntax(&unmatched, 0, 0).expect("unmatched hover");
        assert!(hover.markdown.contains("未找到匹配的括号"));
        let stray_close = hover_with_syntax(&unmatched, 0, 1).expect("stray close hover");
        assert!(stray_close.markdown.contains("未找到匹配的括号"));
        assert!(hover_with_syntax(&unmatched, 0, 2).is_none());

        let emoji = document("😀(\n)");
        let hover = hover_with_syntax(&emoji, 0, 2).expect("emoji line hover");
        assert_eq!(hover.range, Some(range(0, 2, 3)));
        assert!(hover.markdown.contains("匹配括号：`)`，第 2 行第 1 列"));
        assert!(hover.markdown.contains("嵌套层级：1"));

        let plain = document("let x = 1;");
        assert!(hover_with_syntax(&plain, 0, 4).is_none());
    }

    #[test]
    fn document_highlights_ignore_brackets_in_string_literals() {
        let doc = document("const value = foo(\")\");");
        let mut plugin = RainbowBrackets::default();
        // Only the call's `(` and `)` are syntax tokens; the `)` inside the
        // string literal is part of a string node and not a delimiter token.
        plugin.record_syntax_snapshot(&syntax_request_for(&doc, &[17, 21]));

        let highlights = plugin.document_highlights_with_settings(
            &doc,
            position(0, 17),
            &Settings::default(),
        );
        assert_eq!(
            highlights,
            vec![
                Highlight {
                    range: range(0, 17, 18),
                    kind: "text".into(),
                },
                Highlight {
                    range: range(0, 21, 22),
                    kind: "text".into(),
                },
            ]
        );
        assert!(plugin
            .document_highlights_with_settings(
                &doc,
                position(0, 19),
                &Settings::default(),
            )
            .is_empty());

        let hover = plugin
            .hover_with_settings(
                &doc,
                position(0, 17),
                &Settings {
                    hover_info: true,
                    ..Default::default()
                },
            )
            .expect("call bracket hover");
        assert!(hover
            .markdown
            .contains("匹配括号：`)`，第 1 行第 22 列"));
        assert!(plugin
            .hover_with_settings(
                &doc,
                position(0, 19),
                &Settings {
                    hover_info: true,
                    ..Default::default()
                },
            )
            .is_none());

        // Without a matching syntax snapshot the features stay disabled rather
        // than falling back to raw text pairing.
        let mut without_syntax = RainbowBrackets::default();
        assert!(without_syntax
            .document_highlights_with_settings(
                &doc,
                position(0, 17),
                &Settings::default(),
            )
            .is_empty());
        assert!(without_syntax
            .hover_with_settings(
                &doc,
                position(0, 17),
                &Settings {
                    hover_info: true,
                    ..Default::default()
                },
            )
            .is_none());
    }

    #[test]
    fn depth_hints_show_after_each_opening_bracket() {
        let doc = document("((x)) [y]");
        let hints = depth_inlay_hints(&doc, range(0, 0, 10));
        let positions: Vec<(Position, &str, InlayKind)> = hints
            .iter()
            .map(|hint| (hint.position, hint.label.as_str(), hint.kind))
            .collect();
        assert_eq!(
            positions,
            vec![
                (position(0, 1), "1", InlayKind::Other),
                (position(0, 2), "2", InlayKind::Other),
                (position(0, 7), "1", InlayKind::Other),
            ]
        );
        assert!(hints.iter().all(|hint| hint.padding_left && hint.padding_right));
        assert!(hints[1]
            .tooltip
            .as_deref()
            .is_some_and(|tooltip| tooltip.contains("嵌套层级：2")));
    }

    #[test]
    fn depth_hints_use_a_strict_stack_and_respect_visible_ranges() {
        let doc = document("([)]{");
        let hints = depth_inlay_hints(&doc, range(0, 0, 6));
        let labels: Vec<&str> = hints.iter().map(|hint| hint.label.as_str()).collect();
        // The stray `)` does not pop `[` or `(`; `]` closes `[`, leaving `(` open,
        // so the final `{` is still nested one level deep.
        assert_eq!(labels, vec!["1", "2", "2"]);

        let reset = document("(x){");
        let reset_hints = depth_inlay_hints(&reset, range(0, 0, 4));
        let labels: Vec<&str> = reset_hints
            .iter()
            .map(|hint| hint.label.as_str())
            .collect();
        assert_eq!(labels, vec!["1", "1"]);

        let clipped = depth_inlay_hints(&doc, range(0, 0, 1));
        assert_eq!(clipped.len(), 1);
        assert_eq!(clipped[0].position, position(0, 1));

        let emoji = document("😀(x)");
        let hints = depth_inlay_hints(&emoji, range(0, 0, 5));
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0].position, position(0, 3));
        assert_eq!(hints[0].label, "1");

        let plain = document("hello");
        assert!(depth_inlay_hints(&plain, range(0, 0, 5)).is_empty());
    }

    #[test]
    fn depth_hints_track_multiline_utf16_positions_and_stop_at_range_end() {
        let doc = document("😀(\r\n  [x]\r\n)");
        let whole = Range {
            start: position(0, 0),
            end: position(3, 0),
        };
        let hints = depth_inlay_hints(&doc, whole);
        assert_eq!(hints.len(), 2);
        assert_eq!(hints[0].position, position(0, 3));
        assert_eq!(hints[0].label, "1");
        assert_eq!(hints[1].position, position(1, 3));
        assert_eq!(hints[1].label, "2");

        let clipped_doc = document("(a) [b]");
        let clipped = depth_inlay_hints(&clipped_doc, range(0, 0, 3));
        assert_eq!(clipped.len(), 1);
        assert_eq!(clipped[0].position, position(0, 1));
    }

    #[test]
    fn bracket_cache_reuses_entries_and_invalidates_by_version() {
        let doc = document("((x))");
        let mut plugin = RainbowBrackets::default();
        plugin.record_syntax_snapshot(&syntax_request_for(&doc, &[0, 1, 3, 4]));
        let outer = plugin.document_highlights_with_settings(
            &doc,
            position(0, 0),
            &Settings::default(),
        );
        assert_eq!(
            outer,
            vec![
                Highlight {
                    range: range(0, 0, 1),
                    kind: "text".into(),
                },
                Highlight {
                    range: range(0, 4, 5),
                    kind: "text".into(),
                },
            ]
        );
        // The cached entry is reused for the same document version.
        assert_eq!(
            plugin.document_highlights_with_settings(
                &doc,
                position(0, 0),
                &Settings::default(),
            ),
            outer
        );

        let changed = Document {
            version: 2,
            text: "(x)".into(),
            ..doc.clone()
        };
        // A stale snapshot for version 1 must not be used for version 2.
        assert!(plugin
            .document_highlights_with_settings(
                &changed,
                position(0, 0),
                &Settings::default(),
            )
            .is_empty());
        plugin.record_syntax_snapshot(&syntax_request_for(&changed, &[0, 2]));
        let next = plugin.document_highlights_with_settings(
            &changed,
            position(0, 0),
            &Settings::default(),
        );
        assert_eq!(
            next,
            vec![
                Highlight {
                    range: range(0, 0, 1),
                    kind: "text".into(),
                },
                Highlight {
                    range: range(0, 2, 3),
                    kind: "text".into(),
                },
            ]
        );
    }
}
