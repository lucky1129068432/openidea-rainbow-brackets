//! Rainbow Brackets for OpenIDEA.
//!
//! The plugin implements the `syntax-decorations` provider: the IDE hands it a
//! bounded syntax snapshot of the visible editor ranges and the plugin answers
//! with foreground marks. It also implements `document-highlights` to mark a
//! directly matched pair or the syntax-confirmed pairs enclosing the caret,
//! `hover` to describe the bracket or tag under the pointer, and `inlay-hints`
//! to show nesting depths and configurable closing-bracket or tag hints. It
//! exposes Markdown fenced code blocks
//! through `injections`, and provides paged settings commands plus editor and
//! status-bar menus.
//!
//! Users can choose a colour palette, a colouring mode, and individual rules
//! through the plugin's Appearance, Editor hints, and Language rules pages:
//! * six 12-colour built-in palettes (`classic`, `pastel`, `vivid`, `solarized`,
//!   `contrast`, `colorblind`) plus a validated dark/light custom palette;
//! * `line` mode spreads colours by absolute line and ordinal in the line,
//!   `depth` mode uses syntax-tree nesting depth, and `type` mode assigns a
//!   fixed colour to each bracket kind;
//! * brackets, generic angle brackets and HTML/JSX tag pairs can be switched on
//!   or off independently;
//! * `disabledLanguages` turns all plugin features off for selected editor
//!   language IDs, while individual lists can disable highlights, hover, or
//!   inlay hints without disabling coloring;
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
use openidea_plugin::language_features::{
    Document, Highlight, Injection, Injections, LanguageFeatures,
};
use openidea_plugin::syntax_decorations::{
    SyntaxDecorationRequest, SyntaxDecorations, SyntaxMark, SyntaxNode,
};
use openidea_plugin::text;
use openidea_plugin::{
    Context, Error, Invocation, Plugin, Position, Range, StatusItem, StatusMenuEntry,
};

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

/// Maximum number of colours accepted for a custom palette.
pub const MAX_CUSTOM_PALETTE_SIZE: usize = 32;

/// Colour advance between consecutive lines in `line` mode (coprime with 12).
pub const LINE_STRIDE: usize = 7;

/// The host keeps at most this many marks per request.
pub const MAX_MARKS: usize = 10_000;

/// The host keeps at most this many document highlights per request.
const MAX_DOCUMENT_HIGHLIGHTS: usize = 10_000;

/// The host keeps at most this many inlay hints per request.
pub const MAX_INLAY_HINTS: usize = 10_000;

/// Command id declared in `plugin.toml` for opening the plugin settings page.
pub const OPEN_SETTINGS_COMMAND: &str = "open-settings";
pub const OPEN_APPEARANCE_SETTINGS_COMMAND: &str = "open-appearance-settings";
pub const OPEN_HINT_SETTINGS_COMMAND: &str = "open-hint-settings";
pub const OPEN_LANGUAGE_SETTINGS_COMMAND: &str = "open-language-settings";

const SETTINGS_PAGE_APPEARANCE: &str = "appearance";
const SETTINGS_PAGE_HINTS: &str = "hints";
const SETTINGS_PAGE_LANGUAGES: &str = "languages";
const STATUS_BAR_ITEM: &str = "rainbow-brackets-open-settings";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UiLanguage {
    Chinese,
    English,
}

impl UiLanguage {
    fn from_locale(value: &str) -> Self {
        if value.to_ascii_lowercase().starts_with("zh") {
            Self::Chinese
        } else {
            Self::English
        }
    }

    fn current() -> Self {
        Self::from_locale(&host::locale())
    }
}

fn status_menu_entries(language: UiLanguage) -> Vec<StatusMenuEntry> {
    match language {
        UiLanguage::Chinese => vec![
            StatusMenuEntry::Header("Rainbow Brackets".into()),
            StatusMenuEntry::action("外观", OPEN_APPEARANCE_SETTINGS_COMMAND),
            StatusMenuEntry::action("编辑器提示", OPEN_HINT_SETTINGS_COMMAND),
            StatusMenuEntry::action("语言规则", OPEN_LANGUAGE_SETTINGS_COMMAND),
            StatusMenuEntry::Separator,
            StatusMenuEntry::action("打开全部设置", OPEN_SETTINGS_COMMAND),
        ],
        UiLanguage::English => vec![
            StatusMenuEntry::Header("Rainbow Brackets".into()),
            StatusMenuEntry::action("Appearance", OPEN_APPEARANCE_SETTINGS_COMMAND),
            StatusMenuEntry::action("Editor hints", OPEN_HINT_SETTINGS_COMMAND),
            StatusMenuEntry::action("Language rules", OPEN_LANGUAGE_SETTINGS_COMMAND),
            StatusMenuEntry::Separator,
            StatusMenuEntry::action("Open all settings", OPEN_SETTINGS_COMMAND),
        ],
    }
}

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
    Custom,
}

impl PaletteId {
    pub fn from_key(value: &str) -> Self {
        match value {
            "pastel" => Self::Pastel,
            "vivid" => Self::Vivid,
            "solarized" => Self::Solarized,
            "contrast" => Self::Contrast,
            "colorblind" => Self::Colorblind,
            "custom" => Self::Custom,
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
            Self::Custom => "custom",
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
            // Custom colours are resolved by the effective settings.
            Self::Custom => &CLASSIC_PALETTE,
        }
    }
}

/// Selectable colouring algorithms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Algorithm {
    #[default]
    Line,
    Depth,
    Type,
}

impl Algorithm {
    pub fn from_key(value: &str) -> Self {
        match value {
            "depth" => Self::Depth,
            "type" => Self::Type,
            _ => Self::Line,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Line => "line",
            Self::Depth => "depth",
            Self::Type => "type",
        }
    }
}

/// Which enclosing syntax-confirmed pairs are highlighted when the caret is
/// inside a bracket or tag pair rather than directly next to a delimiter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScopeHighlightMode {
    Off,
    #[default]
    Nearest,
    All,
}

impl ScopeHighlightMode {
    pub fn from_key(value: &str) -> Self {
        match value {
            "off" => Self::Off,
            "all" => Self::All,
            _ => Self::Nearest,
        }
    }
}

/// How a closing bracket or tag hint identifies its matching opener.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClosingBracketHintStyle {
    #[default]
    Line,
    Context,
    Depth,
}

impl ClosingBracketHintStyle {
    pub fn from_key(value: &str) -> Self {
        match value {
            "context" => Self::Context,
            "depth" => Self::Depth,
            _ => Self::Line,
        }
    }
}

fn parse_custom_palette(value: &str) -> Option<Vec<String>> {
    let colors: Vec<String> = value
        .split([',', ';', '\n', ' ', '\t', '\r'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(|item| item.to_ascii_lowercase())
        .collect();
    if colors.is_empty() || colors.len() > MAX_CUSTOM_PALETTE_SIZE {
        return None;
    }
    colors
        .iter()
        .all(|color| {
            matches!(color.len(), 7 | 9)
                && color.starts_with('#')
                && color[1..].bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .then_some(colors)
}

fn bounded_usize_setting(value: Option<f64>, default: usize, min: usize, max: usize) -> usize {
    value
        .filter(|value| value.is_finite())
        .map(|value| value.trunc() as usize)
        .filter(|value| (min..=max).contains(value))
        .unwrap_or(default)
}

/// Effective plugin settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub show_status_bar: bool,
    pub palette: PaletteId,
    pub custom_dark_palette: Vec<String>,
    pub custom_light_palette: Vec<String>,
    pub algorithm: Algorithm,
    pub line_stride: usize,
    pub match_only: bool,
    pub angle_brackets: bool,
    pub tag_pairs: bool,
    pub hover_info: bool,
    pub depth_hints: bool,
    pub depth_hints_matched_only: bool,
    pub depth_hint_min: usize,
    pub depth_hint_max: usize,
    pub closing_bracket_hints: bool,
    pub closing_bracket_hint_style: ClosingBracketHintStyle,
    pub closing_bracket_hint_min_lines: usize,
    pub scope_highlight: ScopeHighlightMode,
    pub disabled_languages: String,
    pub disabled_highlight_languages: String,
    pub disabled_hover_languages: String,
    pub disabled_depth_hint_languages: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            show_status_bar: true,
            palette: PaletteId::Classic,
            custom_dark_palette: Vec::new(),
            custom_light_palette: Vec::new(),
            algorithm: Algorithm::Line,
            line_stride: LINE_STRIDE,
            match_only: false,
            angle_brackets: true,
            tag_pairs: true,
            hover_info: true,
            depth_hints: false,
            depth_hints_matched_only: false,
            depth_hint_min: 1,
            depth_hint_max: 0,
            closing_bracket_hints: false,
            closing_bracket_hint_style: ClosingBracketHintStyle::Line,
            closing_bracket_hint_min_lines: 0,
            scope_highlight: ScopeHighlightMode::Nearest,
            disabled_languages: String::new(),
            disabled_highlight_languages: String::new(),
            disabled_hover_languages: String::new(),
            disabled_depth_hint_languages: String::new(),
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
        if let Some(value) = host::setting_bool("showStatusBar") {
            settings.show_status_bar = value;
        }
        if let Some(value) = host::setting_string("palette") {
            settings.palette = PaletteId::from_key(&value);
        }
        if let Some(value) = host::setting_string("customDarkPalette") {
            if let Some(colors) = parse_custom_palette(&value) {
                settings.custom_dark_palette = colors;
            }
        }
        if let Some(value) = host::setting_string("customLightPalette") {
            if let Some(colors) = parse_custom_palette(&value) {
                settings.custom_light_palette = colors;
            }
        }
        if let Some(value) = host::setting_string("algorithm") {
            settings.algorithm = Algorithm::from_key(&value);
        }
        settings.line_stride =
            bounded_usize_setting(host::setting_number("lineStride"), LINE_STRIDE, 1, 64);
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
        if let Some(value) = host::setting_bool("depthHintsMatchedOnly") {
            settings.depth_hints_matched_only = value;
        }
        settings.depth_hint_min =
            bounded_usize_setting(host::setting_number("depthHintMin"), 1, 1, 64);
        settings.depth_hint_max =
            bounded_usize_setting(host::setting_number("depthHintMax"), 0, 0, 64);
        if settings.depth_hint_max != 0 && settings.depth_hint_max < settings.depth_hint_min {
            settings.depth_hint_max = settings.depth_hint_min;
        }
        if let Some(value) = host::setting_bool("closingBracketHints") {
            settings.closing_bracket_hints = value;
        }
        if let Some(value) = host::setting_string("closingBracketHintStyle") {
            settings.closing_bracket_hint_style = ClosingBracketHintStyle::from_key(&value);
        }
        settings.closing_bracket_hint_min_lines = bounded_usize_setting(
            host::setting_number("closingBracketHintMinLines"),
            0,
            0,
            999,
        );
        if let Some(value) = host::setting_string("scopeHighlight") {
            settings.scope_highlight = ScopeHighlightMode::from_key(&value);
        }
        if let Some(value) = host::setting_string("disabledLanguages") {
            settings.disabled_languages = value;
        }
        if let Some(value) = host::setting_string("disabledHighlightLanguages") {
            settings.disabled_highlight_languages = value;
        }
        if let Some(value) = host::setting_string("disabledHoverLanguages") {
            settings.disabled_hover_languages = value;
        }
        if let Some(value) = host::setting_string("disabledDepthHintLanguages") {
            settings.disabled_depth_hint_languages = value;
        }
        settings
    }

    /// Whether all plugin features should stay off for `language`. The setting
    /// holds comma/semicolon-separated language IDs; `*` disables every language.
    pub fn language_disabled(&self, language: &str) -> bool {
        language_list_contains(&self.disabled_languages, language)
    }

    pub fn highlight_disabled(&self, language: &str) -> bool {
        self.language_disabled(language)
            || language_list_contains(&self.disabled_highlight_languages, language)
    }

    pub fn hover_disabled(&self, language: &str) -> bool {
        self.language_disabled(language)
            || language_list_contains(&self.disabled_hover_languages, language)
    }

    pub fn depth_hints_disabled(&self, language: &str) -> bool {
        self.language_disabled(language)
            || language_list_contains(&self.disabled_depth_hint_languages, language)
    }

    fn palette_colors(&self) -> Option<Vec<(&str, &str)>> {
        if self.palette != PaletteId::Custom
            || self.custom_dark_palette.is_empty()
            || self.custom_dark_palette.len() != self.custom_light_palette.len()
        {
            return None;
        }
        Some(
            self.custom_dark_palette
                .iter()
                .zip(&self.custom_light_palette)
                .map(|(dark, light)| (dark.as_str(), light.as_str()))
                .collect(),
        )
    }
}

fn language_list_contains(list: &str, language: &str) -> bool {
    let language = language.trim();
    if language.is_empty() {
        return false;
    }
    list.split([';', ',', '\n'])
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .any(|item| item == "*" || item.eq_ignore_ascii_case(language))
}

fn normalize_fence_language(info: &str) -> Option<&'static str> {
    let raw = info.split_whitespace().next()?;
    let raw = raw.trim_start_matches('{').trim_end_matches('}');
    let raw = raw
        .trim_start_matches('.')
        .trim_start_matches("language-")
        .to_ascii_lowercase();
    match raw.as_str() {
        "js" | "javascript" | "jsx" | "mjs" | "cjs" => Some("javascript"),
        "ts" | "typescript" | "tsx" | "mts" | "cts" => Some("typescript"),
        "py" | "python" => Some("python"),
        "html" | "htm" => Some("html"),
        "xml" | "svg" => Some("xml"),
        "vue" => Some("vue"),
        "json" | "jsonc" => Some("json"),
        "yaml" | "yml" => Some("yaml"),
        "rs" | "rust" => Some("rust"),
        "c" | "h" => Some("c"),
        "cpp" | "c++" | "cc" | "cxx" | "hpp" => Some("cpp"),
        "go" | "golang" => Some("go"),
        "java" => Some("java"),
        "css" => Some("css"),
        "scss" => Some("scss"),
        "less" => Some("less"),
        "sass" => Some("sass"),
        "php" => Some("php"),
        "sql" => Some("sql"),
        "wasm" | "webassembly" => Some("wasm"),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct OpenFence {
    marker: u8,
    length: usize,
    language: Option<&'static str>,
    code_start: Position,
    code_start_offset: usize,
}

fn fence_indent(line: &str) -> Option<usize> {
    let indent = line.bytes().take_while(|byte| *byte == b' ').count();
    (indent <= 3).then_some(indent)
}

fn parse_open_fence(line: &str) -> Option<OpenFence> {
    let indent = fence_indent(line)?;
    let rest = &line[indent..];
    let marker = *rest.as_bytes().first()?;
    if !matches!(marker, b'`' | b'~') {
        return None;
    }
    let length = rest.bytes().take_while(|byte| *byte == marker).count();
    if length < 3 {
        return None;
    }
    let info = rest[length..].trim();
    if marker == b'`' && info.contains('`') {
        return None;
    }
    Some(OpenFence {
        marker,
        length,
        language: normalize_fence_language(info),
        code_start: Position::default(),
        code_start_offset: 0,
    })
}

fn is_closing_fence(line: &str, fence: &OpenFence) -> bool {
    let Some(indent) = fence_indent(line) else {
        return false;
    };
    let rest = &line[indent..];
    let length = rest
        .bytes()
        .take_while(|byte| *byte == fence.marker)
        .count();
    length >= fence.length
        && rest[length..]
            .bytes()
            .all(|byte| matches!(byte, b' ' | b'\t'))
}

fn markdown_fenced_code_injections(doc: &Document) -> Vec<Injection> {
    if !matches!(doc.language.as_str(), "markdown" | "md")
        || doc.text.len() > MAX_MARKDOWN_INJECTION_BYTES
    {
        return Vec::new();
    }

    let mut injections = Vec::new();
    let mut open: Option<OpenFence> = None;
    let mut offset = 0usize;
    let mut line_number = 0u32;

    for raw_line in doc.text.split_inclusive('\n') {
        let line_without_newline = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let line = line_without_newline
            .strip_suffix('\r')
            .unwrap_or(line_without_newline);

        if let Some(fence) = open.as_ref() {
            if is_closing_fence(line, fence) {
                if let Some(language) = fence.language {
                    if fence.code_start_offset < offset {
                        injections.push(Injection {
                            range: Range {
                                start: fence.code_start,
                                end: Position::new(line_number, 0),
                            },
                            language: language.into(),
                        });
                    }
                }
                open = None;
            }
        } else if let Some(mut fence) = parse_open_fence(line) {
            fence.code_start_offset = offset + raw_line.len();
            fence.code_start = if raw_line.ends_with('\n') {
                Position::new(line_number + 1, 0)
            } else {
                text::position(&doc.text, doc.text.len())
            };
            open = Some(fence);
        }

        offset += raw_line.len();
        if raw_line.ends_with('\n') {
            line_number += 1;
        }
        if injections.len() >= MAX_MARKDOWN_INJECTIONS {
            return injections;
        }
    }

    if injections.len() < MAX_MARKDOWN_INJECTIONS {
        if let Some(fence) = open {
            if let Some(language) = fence.language {
                let end = text::position(&doc.text, doc.text.len());
                if fence.code_start_offset < doc.text.len() && fence.code_start < end {
                    injections.push(Injection {
                        range: Range {
                            start: fence.code_start,
                            end,
                        },
                        language: language.into(),
                    });
                }
            }
        }
    }

    injections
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
        "EndTag" if parent.is_some_and(is_html_tag_container) => Some((BracketKind::Tag, false)),
        "SelfCloseEndTag" if parent == Some("SelfClosingTag") => Some((BracketKind::Tag, false)),
        // JSX tag delimiters.
        "JSXStartTag" if parent.is_some_and(is_jsx_tag_container) => Some((BracketKind::Tag, true)),
        "JSXStartCloseTag" if parent == Some("JSXCloseTag") => Some((BracketKind::Tag, true)),
        "JSXEndTag" if parent.is_some_and(is_jsx_tag_container) => Some((BracketKind::Tag, false)),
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

fn extract_syntax_brackets(nodes: &[SyntaxNode]) -> Vec<SyntaxBracket> {
    let mut brackets: Vec<SyntaxBracket> = nodes
        .iter()
        .enumerate()
        .filter_map(|(index, node)| {
            let (kind, opens) = classify_node(nodes, index)?;
            Some(SyntaxBracket {
                range: node.range.clone(),
                kind,
                opens,
            })
        })
        .collect();
    brackets.sort_by(|a, b| cmp_range(&a.range, &b.range));
    brackets.dedup();
    brackets
}

fn extract_tag_containers(nodes: &[SyntaxNode]) -> Vec<SyntaxTagContainer> {
    let mut tokens_by_container: BTreeMap<u32, Vec<SyntaxBracket>> = BTreeMap::new();
    for (index, node) in nodes.iter().enumerate() {
        let Some((kind, opens)) = classify_node(nodes, index) else {
            continue;
        };
        if kind != BracketKind::Tag {
            continue;
        }
        let Some(parent) = node
            .parent
            .filter(|&parent| (parent as usize) < nodes.len())
        else {
            continue;
        };
        tokens_by_container
            .entry(parent)
            .or_default()
            .push(SyntaxBracket {
                range: node.range.clone(),
                kind,
                opens,
            });
    }

    let mut containers = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        if !is_tag_container(&node.name) {
            continue;
        }
        let Some(mut tokens) = tokens_by_container.remove(&(index as u32)) else {
            continue;
        };
        tokens.sort_by(|a, b| cmp_range(&a.range, &b.range));
        tokens.dedup();
        let parent = node
            .parent
            .and_then(|parent| nodes.get(parent as usize))
            .map(|parent| (parent.name.clone(), parent.range.clone()));
        containers.push(SyntaxTagContainer {
            range: node.range.clone(),
            tokens,
            self_closing: is_self_closing_tag(&node.name),
            parent,
        });
    }
    containers.sort_by(|a, b| cmp_range(&a.range, &b.range));
    containers.dedup();
    containers
}

const MAX_SYNTAX_SNAPSHOTS: usize = 16;
const MAX_CACHED_BRACKETS: usize = 32_768;
const MAX_CACHED_TAG_CONTAINERS: usize = 8_192;
const MAX_MARKDOWN_INJECTION_BYTES: usize = 2 * 1024 * 1024;
const MAX_MARKDOWN_INJECTIONS: usize = 1_000;

#[derive(Clone, Debug, PartialEq, Eq)]
struct SyntaxBracket {
    range: Range,
    kind: BracketKind,
    opens: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct SyntaxTagContainer {
    range: Range,
    tokens: Vec<SyntaxBracket>,
    self_closing: bool,
    parent: Option<(String, Range)>,
}

#[derive(Clone)]
struct SyntaxSnapshot {
    path: String,
    language: String,
    version: u64,
    serial: u64,
    brackets: Vec<SyntaxBracket>,
    tags: Vec<SyntaxTagContainer>,
}

/// The plugin: static rainbow colouring, live matching-pair highlights, bracket
/// hover details, nesting-depth inlay hints, and a command that opens its
/// settings page.
#[derive(Default)]
pub struct RainbowBrackets {
    cache: BracketCache,
    syntax: HashMap<(String, String), SyntaxSnapshot>,
    syntax_serial: u64,
    ui_language: Option<UiLanguage>,
    status_bar_visible: Option<bool>,
}

fn status_bar_item(language: UiLanguage) -> StatusItem {
    let tooltip = match language {
        UiLanguage::Chinese => "打开 Rainbow Brackets 插件设置",
        UiLanguage::English => "Open Rainbow Brackets settings",
    };
    StatusItem {
        text: "Rainbow Brackets\u{200B}".into(),
        tooltip: Some(tooltip.into()),
        command: Some(OPEN_SETTINGS_COMMAND.into()),
    }
}

fn matching_snapshot<'a>(
    syntax: &'a HashMap<(String, String), SyntaxSnapshot>,
    path: &str,
    language: &str,
    version: u64,
) -> Option<&'a SyntaxSnapshot> {
    syntax.values().find(|snapshot| {
        snapshot.path == path && snapshot.language == language && snapshot.version == version
    })
}

impl RainbowBrackets {
    fn sync_status_bar(&mut self, language: UiLanguage, visible: bool) -> Result<(), Error> {
        if self.ui_language == Some(language) && self.status_bar_visible == Some(visible) {
            return Ok(());
        }
        if visible {
            host::set_status_item_menu(
                STATUS_BAR_ITEM,
                &status_bar_item(language),
                &status_menu_entries(language),
            )?;
        } else {
            // The manifest-declared item is shown again when no runtime item
            // exists, so override it with an empty item to hide it.
            host::set_status_item(
                STATUS_BAR_ITEM,
                &StatusItem {
                    text: String::new(),
                    tooltip: None,
                    command: None,
                },
            );
        }
        self.ui_language = Some(language);
        self.status_bar_visible = Some(visible);
        Ok(())
    }

    fn sync_current_status_bar(&mut self, visible: bool) -> UiLanguage {
        let language = UiLanguage::current();
        let _ = self.sync_status_bar(language, visible);
        language
    }

    fn snapshot_for(&self, doc: &Document) -> Option<&SyntaxSnapshot> {
        matching_snapshot(&self.syntax, &doc.path, &doc.language, doc.version)
    }

    fn record_syntax_snapshot(&mut self, request: &SyntaxDecorationRequest) {
        let current_brackets = extract_syntax_brackets(&request.nodes);
        let current_tags = extract_tag_containers(&request.nodes);
        let path = request.document.path.clone();
        let language = request.document.language.clone();
        let key = (path.clone(), language.clone());

        let (brackets, tags) = match self
            .syntax
            .get(&key)
            .filter(|snapshot| snapshot.version == request.document.version)
        {
            Some(previous) => {
                let mut brackets = previous.brackets.clone();
                brackets.extend(current_brackets.iter().cloned());
                brackets.sort_by(|a, b| cmp_range(&a.range, &b.range));
                brackets.dedup();

                let mut tags = previous.tags.clone();
                tags.extend(current_tags.iter().cloned());
                tags.sort_by(|a, b| cmp_range(&a.range, &b.range));
                tags.dedup();

                if brackets.len() > MAX_CACHED_BRACKETS || tags.len() > MAX_CACHED_TAG_CONTAINERS {
                    (current_brackets, current_tags)
                } else {
                    (brackets, tags)
                }
            }
            None => (current_brackets, current_tags),
        };

        self.syntax_serial = self.syntax_serial.wrapping_add(1);
        if self.syntax.len() >= MAX_SYNTAX_SNAPSHOTS && !self.syntax.contains_key(&key) {
            self.syntax.clear();
        }
        self.syntax.insert(
            key,
            SyntaxSnapshot {
                path,
                language,
                version: request.document.version,
                serial: self.syntax_serial,
                brackets,
                tags,
            },
        );
    }

    fn document_highlights_with_settings(
        &mut self,
        doc: &Document,
        at: Position,
        settings: &Settings,
    ) -> Vec<Highlight> {
        if !settings.enabled || settings.highlight_disabled(&doc.language) {
            return Vec::new();
        }
        if text::offset(&doc.text, at).is_none() {
            return Vec::new();
        }
        let Some(snapshot) = matching_snapshot(&self.syntax, &doc.path, &doc.language, doc.version)
        else {
            return Vec::new();
        };
        let direct = syntax_bracket_near_caret(snapshot, &doc.text, at).and_then(|target_index| {
            direct_highlight_ranges(&mut self.cache, doc, snapshot, target_index, settings)
        });
        let mut ranges = direct.unwrap_or_default();

        if settings.scope_highlight != ScopeHighlightMode::Off
            && (settings.scope_highlight == ScopeHighlightMode::All || ranges.is_empty())
        {
            let enclosing = enclosing_pair_ranges(&mut self.cache, doc, snapshot, at, settings);
            match settings.scope_highlight {
                ScopeHighlightMode::Nearest => {
                    if let Some(nearest) = enclosing.into_iter().next() {
                        ranges.extend(nearest);
                    }
                }
                ScopeHighlightMode::All => ranges.extend(enclosing.into_iter().flatten()),
                ScopeHighlightMode::Off => {}
            }
        }

        let mut seen = HashSet::new();
        ranges
            .into_iter()
            .filter(|range| seen.insert(range_key(range)))
            .map(|range| Highlight {
                range,
                kind: "text".into(),
            })
            .take(MAX_DOCUMENT_HIGHLIGHTS)
            .collect()
    }

    fn hover_with_settings_for(
        &mut self,
        doc: &Document,
        at: Position,
        settings: &Settings,
        language: UiLanguage,
    ) -> Option<Hover> {
        if !(settings.enabled && settings.hover_info) || settings.hover_disabled(&doc.language) {
            return None;
        }
        text::offset(&doc.text, at)?;
        let snapshot = matching_snapshot(&self.syntax, &doc.path, &doc.language, doc.version)?;
        if let Some(target_index) = syntax_bracket_at_position(snapshot, &doc.text, at, false) {
            let target = &snapshot.brackets[target_index];
            if target.kind == BracketKind::Angle && !settings.angle_brackets {
                return None;
            }
            if target.kind == BracketKind::Tag {
                let container_index = tag_container_at_bracket(snapshot, target)?;
                let container = &snapshot.tags[container_index];
                let matched =
                    matched_tag_ranges_for_container(snapshot, &doc.text, container_index);
                return Some(hover_for_tag(
                    doc,
                    &target.range,
                    container,
                    matched,
                    language,
                ));
            }
            let target_offset = text::offset(&doc.text, target.range.start)?;
            let matched = self
                .cache
                .match_at(doc, snapshot, target_offset, target_index);
            let matched_ranges = matched.and_then(|(open_index, close_index, depth)| {
                let open = &snapshot.brackets[open_index];
                let close = &snapshot.brackets[close_index];
                (bracket_range_matches(&doc.text, open) && bracket_range_matches(&doc.text, close))
                    .then(|| (open.range.clone(), close.range.clone(), depth))
            });
            return Some(hover_for_bracket(doc, target, matched_ranges, language));
        }

        let container_index = tag_container_at_position(snapshot, &doc.text, at)?;
        let container = &snapshot.tags[container_index];
        let matched = matched_tag_ranges_for_container(snapshot, &doc.text, container_index);
        let target_range =
            tag_name_range(&doc.text, &container.range).unwrap_or_else(|| container.range.clone());
        Some(hover_for_tag(
            doc,
            &target_range,
            container,
            matched,
            language,
        ))
    }
}

impl Plugin for RainbowBrackets {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        let settings = Settings::from_host();
        self.sync_status_bar(UiLanguage::current(), settings.show_status_bar)
    }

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
            OPEN_APPEARANCE_SETTINGS_COMMAND => {
                host::open_settings(Some(SETTINGS_PAGE_APPEARANCE))?;
                Ok(None)
            }
            OPEN_HINT_SETTINGS_COMMAND => {
                host::open_settings(Some(SETTINGS_PAGE_HINTS))?;
                Ok(None)
            }
            OPEN_LANGUAGE_SETTINGS_COMMAND => {
                host::open_settings(Some(SETTINGS_PAGE_LANGUAGES))?;
                Ok(None)
            }
            _ => Err(Error::NotFound(id.to_owned())),
        }
    }
}

impl SyntaxDecorations for RainbowBrackets {
    fn syntax_decorations(&mut self, request: &SyntaxDecorationRequest) -> Vec<SyntaxMark> {
        let settings = Settings::from_host();
        self.sync_current_status_bar(settings.show_status_bar);
        self.record_syntax_snapshot(request);
        let snapshot = self
            .syntax
            .get(&(
                request.document.path.clone(),
                request.document.language.clone(),
            ))
            .filter(|snapshot| snapshot.version == request.document.version);
        rainbow_marks_with_snapshot(request, &settings, snapshot)
    }
}

impl LanguageFeatures for RainbowBrackets {
    fn document_highlights(&mut self, doc: &Document, at: Position) -> Vec<Highlight> {
        let settings = Settings::from_host();
        self.sync_current_status_bar(settings.show_status_bar);
        self.document_highlights_with_settings(doc, at, &settings)
    }
}

impl Injections for RainbowBrackets {
    fn injections(&mut self, doc: &Document) -> Vec<Injection> {
        let settings = Settings::from_host();
        self.sync_current_status_bar(settings.show_status_bar);
        if !settings.enabled || settings.language_disabled(&doc.language) {
            return Vec::new();
        }
        let mut injections = markdown_fenced_code_injections(doc);
        injections.retain(|injection| !settings.language_disabled(&injection.language));
        injections
    }
}

impl HoverProvider for RainbowBrackets {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> {
        let settings = Settings::from_host();
        let language = self.sync_current_status_bar(settings.show_status_bar);
        self.hover_with_settings_for(doc, at, &settings, language)
    }
}

impl InlayHints for RainbowBrackets {
    fn inlay_hints(&mut self, doc: &Document, range: Range) -> Vec<InlayHint> {
        let settings = Settings::from_host();
        let language = self.sync_current_status_bar(settings.show_status_bar);
        if !settings.enabled
            || !(settings.depth_hints || settings.closing_bracket_hints)
            || settings.depth_hints_disabled(&doc.language)
        {
            return Vec::new();
        }
        inlay_hints_with_settings_for(doc, range, &settings, self.snapshot_for(doc), language)
    }
}

openidea_plugin::register_plugin!(
    RainbowBrackets,
    syntax_decorations,
    language_features,
    hover,
    inlay_hints,
    injections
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
    paired_known: bool,
}

/// Builds the marks for one request and explicit settings.
pub fn rainbow_marks_with(
    request: &SyntaxDecorationRequest,
    settings: &Settings,
) -> Vec<SyntaxMark> {
    rainbow_marks_with_snapshot(request, settings, None)
}

fn rainbow_marks_with_snapshot(
    request: &SyntaxDecorationRequest,
    settings: &Settings,
    snapshot: Option<&SyntaxSnapshot>,
) -> Vec<SyntaxMark> {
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
            classify_node(nodes, index)
                .is_some_and(|(kind, _)| kind != BracketKind::Angle || settings.angle_brackets)
        })
        .collect();
    if brackets.is_empty() {
        return Vec::new();
    }

    let (mates, _) = pair_brackets(nodes, &brackets);

    let mut tag_tokens_by_container: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    for &index in &brackets {
        if matches!(classify_node(nodes, index), Some((BracketKind::Tag, _))) {
            if let Some(parent) = nodes[index].parent.filter(|&p| (p as usize) < count) {
                tag_tokens_by_container
                    .entry(parent)
                    .or_default()
                    .push(index);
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
            paired_known: true,
        });
    }

    let mut ordered = brackets.clone();
    ordered.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));
    for index in ordered {
        if assigned[index] {
            continue;
        }
        assigned[index] = true;
        let paired_known = mates[index].is_some();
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
            paired_known,
        });
    }

    let custom_palette = settings.palette_colors();
    let palette: &[(&str, &str)] = match custom_palette.as_deref() {
        Some(colors) => colors,
        None => settings.palette.colors(),
    };
    let stable = snapshot.map(|snapshot| {
        stable_color_state(
            snapshot,
            palette.len(),
            settings.line_stride,
            settings.tag_pairs,
        )
    });
    if let Some(stable) = stable.as_ref() {
        for unit in &mut units {
            if stable_unit_index(unit, nodes, stable).is_some()
                && stable_unit_is_paired(unit, nodes, stable)
            {
                unit.paired_known = true;
            }
        }
    }

    units.retain(|unit| !settings.match_only || !unit.spans.is_empty() || unit.paired_known);
    units.sort_by(|a, b| cmp_range(&nodes[a.start_index].range, &nodes[b.start_index].range));

    let mut colour_indices = vec![0usize; units.len()];
    match settings.algorithm {
        Algorithm::Line => {
            let mut line_ordinals: BTreeMap<u32, usize> = BTreeMap::new();
            for (unit_index, unit) in units.iter().enumerate() {
                let line = nodes[unit.start_index].range.start.line;
                let ordinal = line_ordinals.entry(line).or_insert(0);
                colour_indices[unit_index] = ((line as usize).wrapping_mul(settings.line_stride))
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
        Algorithm::Type => {
            for (unit_index, unit) in units.iter().enumerate() {
                let kind = unit
                    .tokens
                    .first()
                    .and_then(|&index| classify_node(nodes, index))
                    .map(|(kind, _)| kind);
                colour_indices[unit_index] =
                    kind.map(bracket_kind_index).unwrap_or_default() % palette.len();
            }
        }
    }
    if settings.algorithm == Algorithm::Line {
        if let Some(stable) = stable.as_ref() {
            for (unit_index, unit) in units.iter().enumerate() {
                if let Some(index) = stable_unit_index(unit, nodes, stable) {
                    colour_indices[unit_index] = index;
                }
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

fn bracket_kind_index(kind: BracketKind) -> usize {
    match kind {
        BracketKind::Paren => 0,
        BracketKind::Square => 1,
        BracketKind::Curly => 2,
        BracketKind::Angle => 3,
        BracketKind::Tag => 4,
    }
}

type RangeKey = (u32, u32, u32, u32);

fn range_key(range: &Range) -> RangeKey {
    (
        range.start.line,
        range.start.character,
        range.end.line,
        range.end.character,
    )
}

struct SnapshotColorUnit {
    anchor: Position,
    lookup_ranges: Vec<Range>,
    paired: bool,
}

#[derive(Default)]
struct StableColorState {
    line_indices: HashMap<RangeKey, usize>,
    paired_ranges: HashSet<RangeKey>,
}

fn tag_lookup_ranges(container: &SyntaxTagContainer) -> Vec<Range> {
    let mut ranges = Vec::with_capacity(container.tokens.len() + 1);
    ranges.push(container.range.clone());
    ranges.extend(container.tokens.iter().map(|token| token.range.clone()));
    ranges
}

fn tag_color_unit(containers: &[&SyntaxTagContainer], paired: bool) -> SnapshotColorUnit {
    let anchor = containers
        .iter()
        .map(|container| container.range.start)
        .min_by(cmp_position)
        .unwrap_or_default();
    let lookup_ranges = containers
        .iter()
        .flat_map(|container| tag_lookup_ranges(container))
        .collect();
    SnapshotColorUnit {
        anchor,
        lookup_ranges,
        paired,
    }
}

fn stable_color_state(
    snapshot: &SyntaxSnapshot,
    palette_len: usize,
    line_stride: usize,
    tag_pairs: bool,
) -> StableColorState {
    let mut units = Vec::new();

    if tag_pairs {
        let mut tag_groups: BTreeMap<(String, u32, u32, u32, u32), Vec<&SyntaxTagContainer>> =
            BTreeMap::new();
        for container in &snapshot.tags {
            if container.self_closing {
                units.push(tag_color_unit(&[container], true));
            } else if let Some((parent_name, parent_range)) = &container.parent {
                let (start_line, start_character, end_line, end_character) =
                    range_key(parent_range);
                tag_groups
                    .entry((
                        parent_name.clone(),
                        start_line,
                        start_character,
                        end_line,
                        end_character,
                    ))
                    .or_default()
                    .push(container);
            } else {
                units.push(tag_color_unit(&[container], false));
            }
        }
        for (_parent, mut containers) in tag_groups {
            containers.sort_by(|a, b| cmp_range(&a.range, &b.range));
            for chunk in containers.chunks(2) {
                units.push(tag_color_unit(chunk, chunk.len() == 2));
            }
        }
    } else {
        for container in &snapshot.tags {
            units.push(SnapshotColorUnit {
                anchor: container.range.start,
                lookup_ranges: container
                    .tokens
                    .iter()
                    .map(|token| token.range.clone())
                    .collect(),
                paired: true,
            });
        }
    }

    let mut stack = Vec::new();
    let mut singles = Vec::new();
    for (index, bracket) in snapshot.brackets.iter().enumerate() {
        if bracket.kind == BracketKind::Tag {
            continue;
        }
        if bracket.opens {
            stack.push(index);
        } else if stack
            .last()
            .is_some_and(|&top| snapshot.brackets[top].kind == bracket.kind)
        {
            let open_index = stack.pop().expect("stack is non-empty");
            let open = &snapshot.brackets[open_index];
            units.push(SnapshotColorUnit {
                anchor: open.range.start,
                lookup_ranges: vec![open.range.clone(), bracket.range.clone()],
                paired: true,
            });
        } else {
            singles.push(index);
        }
    }
    singles.extend(stack);
    for index in singles {
        let bracket = &snapshot.brackets[index];
        units.push(SnapshotColorUnit {
            anchor: bracket.range.start,
            lookup_ranges: vec![bracket.range.clone()],
            paired: false,
        });
    }

    units.sort_by(|a, b| cmp_position(&a.anchor, &b.anchor));
    let mut state = StableColorState::default();
    let mut line_ordinals: BTreeMap<u32, usize> = BTreeMap::new();
    for unit in units {
        let ordinal = line_ordinals.entry(unit.anchor.line).or_insert(0);
        let index = ((unit.anchor.line as usize).wrapping_mul(line_stride)).wrapping_add(*ordinal)
            % palette_len;
        *ordinal += 1;
        for range in unit.lookup_ranges {
            let key = range_key(&range);
            state.line_indices.insert(key, index);
            if unit.paired {
                state.paired_ranges.insert(key);
            }
        }
    }
    state
}

fn stable_unit_index(
    unit: &ColorUnit,
    nodes: &[SyntaxNode],
    state: &StableColorState,
) -> Option<usize> {
    let indexes: &[usize] = if unit.spans.is_empty() {
        &unit.tokens
    } else {
        &unit.spans
    };
    let mut found = None;
    for &index in indexes {
        let candidate = *state.line_indices.get(&range_key(&nodes[index].range))?;
        if found.is_some_and(|existing| existing != candidate) {
            return None;
        }
        found = Some(candidate);
    }
    found
}

fn stable_unit_is_paired(unit: &ColorUnit, nodes: &[SyntaxNode], state: &StableColorState) -> bool {
    let indexes: &[usize] = if unit.spans.is_empty() {
        &unit.tokens
    } else {
        &unit.spans
    };
    indexes.iter().any(|&index| {
        state
            .paired_ranges
            .contains(&range_key(&nodes[index].range))
    })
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

fn syntax_bracket_near_caret(snapshot: &SyntaxSnapshot, text: &str, at: Position) -> Option<usize> {
    syntax_bracket_at_position(snapshot, text, at, true)
}

fn syntax_bracket_at_position(
    snapshot: &SyntaxSnapshot,
    text: &str,
    at: Position,
    include_end: bool,
) -> Option<usize> {
    let next = snapshot
        .brackets
        .partition_point(|bracket| cmp_position(&bracket.range.start, &at) == Ordering::Less);
    let next_starts_at_caret = snapshot.brackets.get(next).is_some_and(|bracket| {
        cmp_position(&bracket.range.start, &at) == Ordering::Equal
            && bracket_range_matches(text, bracket)
    });
    if next_starts_at_caret {
        return Some(next);
    }
    next.checked_sub(1).filter(|&index| {
        let bracket = &snapshot.brackets[index];
        cmp_position(&bracket.range.start, &at) != Ordering::Greater
            && (if include_end {
                cmp_position(&bracket.range.end, &at) != Ordering::Less
            } else {
                cmp_position(&bracket.range.end, &at) == Ordering::Greater
            })
            && bracket_range_matches(text, bracket)
    })
}

/// Remembers pair lookups for the most recently seen document version and
/// syntax snapshot, so caret movement does not rescan the visible syntax
/// tokens for direct matches or enclosing scopes.
#[derive(Default)]
struct BracketCache {
    path: String,
    language: String,
    version: u64,
    text_len: usize,
    syntax_serial: u64,
    entries: HashMap<usize, Option<(usize, usize, usize)>>,
    simple_pairs: Option<Vec<(usize, usize, usize)>>,
    tag_pairs: Option<Vec<(usize, usize, usize)>>,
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
        self.simple_pairs = None;
        self.tag_pairs = None;
    }

    fn simple_pairs(
        &mut self,
        doc: &Document,
        snapshot: &SyntaxSnapshot,
    ) -> &[(usize, usize, usize)] {
        self.ensure(doc, snapshot.serial);
        if self.simple_pairs.is_none() {
            self.simple_pairs = Some(matched_simple_syntax_pairs(&snapshot.brackets, &doc.text));
        }
        self.simple_pairs.as_deref().unwrap_or(&[])
    }

    fn tag_pairs(&mut self, doc: &Document, snapshot: &SyntaxSnapshot) -> &[(usize, usize, usize)] {
        self.ensure(doc, snapshot.serial);
        if self.tag_pairs.is_none() {
            self.tag_pairs = Some(matched_tag_pairs(snapshot, &doc.text));
        }
        self.tag_pairs.as_deref().unwrap_or(&[])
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
        let result = self
            .simple_pairs(doc, snapshot)
            .iter()
            .copied()
            .find(|&(open, close, _)| open == target_index || close == target_index);
        self.entries.insert(offset, result);
        result
    }
}

fn direct_highlight_ranges(
    cache: &mut BracketCache,
    doc: &Document,
    snapshot: &SyntaxSnapshot,
    target_index: usize,
    settings: &Settings,
) -> Option<Vec<Range>> {
    let target = snapshot.brackets.get(target_index)?;
    if target.kind == BracketKind::Angle && !settings.angle_brackets {
        return None;
    }
    if target.kind == BracketKind::Tag {
        return matched_tag_ranges(snapshot, &doc.text, target_index);
    }
    let target_offset = text::offset(&doc.text, target.range.start)?;
    let (open_index, close_index, _) =
        cache.match_at(doc, snapshot, target_offset, target_index)?;
    let open = &snapshot.brackets[open_index];
    let close = &snapshot.brackets[close_index];
    (bracket_range_matches(&doc.text, open) && bracket_range_matches(&doc.text, close))
        .then(|| vec![open.range.clone(), close.range.clone()])
}

#[derive(Clone)]
struct EnclosingPair {
    open: Position,
    close: Position,
    ranges: Vec<Range>,
}

/// Returns syntax-confirmed pairs that contain `at`, innermost first. A pair
/// is considered only when both of its endpoints are present in the current
/// accumulated snapshot; the function never falls back to scanning raw text.
fn enclosing_pair_ranges(
    cache: &mut BracketCache,
    doc: &Document,
    snapshot: &SyntaxSnapshot,
    at: Position,
    settings: &Settings,
) -> Vec<Vec<Range>> {
    let mut pairs = Vec::new();

    for &(open_index, close_index, _) in cache.simple_pairs(doc, snapshot) {
        let open = &snapshot.brackets[open_index];
        let close = &snapshot.brackets[close_index];
        if open.kind == BracketKind::Angle && !settings.angle_brackets {
            continue;
        }
        if cmp_position(&open.range.end, &at) != Ordering::Greater
            && cmp_position(&at, &close.range.start) != Ordering::Greater
        {
            pairs.push(EnclosingPair {
                open: open.range.start,
                close: close.range.end,
                ranges: vec![open.range.clone(), close.range.clone()],
            });
        }
    }

    for &(open_index, close_index, _) in cache.tag_pairs(doc, snapshot) {
        let open = &snapshot.tags[open_index];
        let close = &snapshot.tags[close_index];
        if cmp_position(&open.range.start, &at) != Ordering::Greater
            && cmp_position(&at, &close.range.end) != Ordering::Greater
        {
            pairs.push(EnclosingPair {
                open: open.range.start,
                close: close.range.end,
                ranges: vec![open.range.clone(), close.range.clone()],
            });
        }
    }

    pairs.sort_by(|a, b| {
        cmp_position(&b.open, &a.open).then_with(|| cmp_position(&a.close, &b.close))
    });
    pairs.dedup_by(|a, b| a.ranges == b.ranges);
    pairs.into_iter().map(|pair| pair.ranges).collect()
}

fn bracket_range_matches(text: &str, bracket: &SyntaxBracket) -> bool {
    let Some(start) = text::offset(text, bracket.range.start) else {
        return false;
    };
    let Some(end) = text::offset(text, bracket.range.end) else {
        return false;
    };
    let Some(symbol) = text.get(start..end) else {
        return false;
    };
    match bracket.kind {
        BracketKind::Paren => symbol == if bracket.opens { "(" } else { ")" },
        BracketKind::Square => symbol == if bracket.opens { "[" } else { "]" },
        BracketKind::Curly => symbol == if bracket.opens { "{" } else { "}" },
        BracketKind::Angle => symbol == if bracket.opens { "<" } else { ">" },
        BracketKind::Tag => {
            if bracket.opens {
                matches!(symbol, "<" | "</")
            } else {
                matches!(symbol, ">" | "/>")
            }
        }
    }
}

fn bracket_symbol(kind: BracketKind, opens: bool) -> &'static str {
    match (kind, opens) {
        (BracketKind::Paren, true) => "(",
        (BracketKind::Paren, false) => ")",
        (BracketKind::Square, true) => "[",
        (BracketKind::Square, false) => "]",
        (BracketKind::Curly, true) => "{",
        (BracketKind::Curly, false) => "}",
        (BracketKind::Angle, true) => "<",
        (BracketKind::Angle, false) => ">",
        (BracketKind::Tag, true) => "<",
        (BracketKind::Tag, false) => ">",
    }
}

fn bracket_text<'a>(text: &'a str, bracket: &SyntaxBracket) -> Option<&'a str> {
    let start = text::offset(text, bracket.range.start)?;
    let end = text::offset(text, bracket.range.end)?;
    text.get(start..end)
}

fn tag_container_at_bracket(snapshot: &SyntaxSnapshot, bracket: &SyntaxBracket) -> Option<usize> {
    snapshot.tags.iter().position(|container| {
        container
            .tokens
            .iter()
            .any(|token| token.range == bracket.range)
    })
}

fn tag_container_matches(text: &str, container: &SyntaxTagContainer) -> bool {
    !container.tokens.is_empty()
        && container
            .tokens
            .iter()
            .all(|token| token.kind == BracketKind::Tag && bracket_range_matches(text, token))
}

fn tag_container_at_position(snapshot: &SyntaxSnapshot, text: &str, at: Position) -> Option<usize> {
    snapshot.tags.iter().position(|container| {
        cmp_position(&container.range.start, &at) != Ordering::Greater
            && cmp_position(&at, &container.range.end) == Ordering::Less
            && tag_container_matches(text, container)
    })
}

fn matched_tag_ranges(
    snapshot: &SyntaxSnapshot,
    text: &str,
    target_index: usize,
) -> Option<Vec<Range>> {
    let target = &snapshot.brackets[target_index];
    let current_index = tag_container_at_bracket(snapshot, target)?;
    matched_tag_ranges_for_container(snapshot, text, current_index)
}

fn matched_tag_ranges_for_container(
    snapshot: &SyntaxSnapshot,
    text: &str,
    current_index: usize,
) -> Option<Vec<Range>> {
    let current = &snapshot.tags[current_index];
    if !tag_container_matches(text, current) {
        return None;
    }
    if current.self_closing {
        return Some(vec![current.range.clone()]);
    }

    let parent = current.parent.as_ref()?;
    let mut group: Vec<usize> = snapshot
        .tags
        .iter()
        .enumerate()
        .filter(|(_, container)| {
            !container.self_closing && container.parent.as_ref() == Some(parent)
        })
        .map(|(index, _)| index)
        .collect();
    group.sort_by(|&a, &b| cmp_range(&snapshot.tags[a].range, &snapshot.tags[b].range));
    for pair in group.chunks(2) {
        if pair.len() == 2 && pair.contains(&current_index) {
            let open = &snapshot.tags[pair[0]];
            let close = &snapshot.tags[pair[1]];
            if tag_container_matches(text, open) && tag_container_matches(text, close) {
                return Some(vec![open.range.clone(), close.range.clone()]);
            }
        }
    }
    None
}

fn tag_name(text: &str, range: &Range) -> String {
    let Some(start) = text::offset(text, range.start) else {
        return "Fragment".into();
    };
    let Some(end) = text::offset(text, range.end) else {
        return "Fragment".into();
    };
    let Some(raw) = text.get(start..end) else {
        return "Fragment".into();
    };
    let inner = raw.strip_prefix('<').unwrap_or(raw);
    let inner = inner.strip_suffix('>').unwrap_or(inner);
    let inner = inner.strip_prefix('/').unwrap_or(inner);
    let inner = inner.strip_suffix('/').unwrap_or(inner).trim();
    inner
        .split(|character: char| character.is_whitespace())
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("Fragment")
        .to_owned()
}

fn tag_name_range(text: &str, range: &Range) -> Option<Range> {
    let start = text::offset(text, range.start)?;
    let end = text::offset(text, range.end)?;
    let raw = text.get(start..end)?;
    let rest = raw.strip_prefix('<')?;
    let offset: usize = if rest.starts_with('/') { 2 } else { 1 };
    let rest = &rest[offset.saturating_sub(1)..];
    let trimmed = rest.trim_start();
    let leading = rest.len() - trimmed.len();
    let name_len = trimmed
        .char_indices()
        .find(|(_, character)| character.is_whitespace() || matches!(*character, '>' | '/'))
        .map(|(index, _)| index)
        .unwrap_or(trimmed.len());
    if name_len == 0 {
        return None;
    }
    let name_start = start + offset + leading;
    let name_end = name_start + name_len;
    Some(Range {
        start: text::position(text, name_start),
        end: text::position(text, name_end),
    })
}

fn hover_for_tag(
    doc: &Document,
    target_range: &Range,
    container: &SyntaxTagContainer,
    matched: Option<Vec<Range>>,
    language: UiLanguage,
) -> Hover {
    let name = tag_name(&doc.text, &container.range);
    let (self_closing, no_closing, open_role, close_role) = match language {
        UiLanguage::Chinese => (
            "自闭合标签",
            "该标签没有单独的结束标签",
            "开始标签",
            "结束标签",
        ),
        UiLanguage::English => (
            "self-closing tag",
            "This tag has no separate closing tag",
            "opening tag",
            "closing tag",
        ),
    };
    let body = if container.self_closing {
        match language {
            UiLanguage::Chinese => format!(
                "**Rainbow Brackets**\n\n标签：`{}`（{}）\n\n{}",
                name, self_closing, no_closing
            ),
            UiLanguage::English => format!(
                "**Rainbow Brackets**\n\nTag: `{}` ({})\n\n{}",
                name, self_closing, no_closing
            ),
        }
    } else if let Some(ranges) = matched.filter(|ranges| ranges.len() == 2) {
        let is_closing = ranges[1] == container.range;
        let mate = if is_closing { &ranges[0] } else { &ranges[1] };
        let mate_name = tag_name(&doc.text, mate);
        let role = if is_closing { close_role } else { open_role };
        let mate_role = if is_closing { open_role } else { close_role };
        match language {
            UiLanguage::Chinese => format!(
                "**Rainbow Brackets**\n\n标签：`{}`（{}）\n\n匹配标签：`{}`（{}），第 {} 行第 {} 列",
                name,
                role,
                mate_name,
                mate_role,
                mate.start.line + 1,
                mate.start.character + 1
            ),
            UiLanguage::English => format!(
                "**Rainbow Brackets**\n\nTag: `{}` ({})\n\nMatching tag: `{}` ({}), line {}, column {}",
                name,
                role,
                mate_name,
                mate_role,
                mate.start.line + 1,
                mate.start.character + 1
            ),
        }
    } else {
        match language {
            UiLanguage::Chinese => {
                format!(
                    "**Rainbow Brackets**\n\n标签：`{}`\n\n未找到匹配的标签",
                    name
                )
            }
            UiLanguage::English => {
                format!(
                    "**Rainbow Brackets**\n\nTag: `{}`\n\nNo matching tag found",
                    name
                )
            }
        }
    };
    Hover::new(body).range(target_range.clone())
}

fn hover_for_bracket(
    doc: &Document,
    bracket: &SyntaxBracket,
    matched: Option<(Range, Range, usize)>,
    language: UiLanguage,
) -> Hover {
    let kind_name = match (language, bracket.kind) {
        (UiLanguage::Chinese, BracketKind::Paren) => "圆括号",
        (UiLanguage::Chinese, BracketKind::Square) => "方括号",
        (UiLanguage::Chinese, BracketKind::Curly) => "花括号",
        (UiLanguage::Chinese, BracketKind::Angle) => "泛型尖括号",
        (UiLanguage::Chinese, BracketKind::Tag) => "括号",
        (UiLanguage::English, BracketKind::Paren) => "parenthesis",
        (UiLanguage::English, BracketKind::Square) => "square bracket",
        (UiLanguage::English, BracketKind::Curly) => "curly brace",
        (UiLanguage::English, BracketKind::Angle) => "generic angle bracket",
        (UiLanguage::English, BracketKind::Tag) => "bracket",
    };
    let symbol = bracket_text(&doc.text, bracket).unwrap_or("?");
    let body = match matched {
        Some((open_range, close_range, depth)) => {
            let mate = if bracket.opens {
                close_range.start
            } else {
                open_range.start
            };
            let mate_symbol = bracket_symbol(bracket.kind, !bracket.opens);
            match language {
                UiLanguage::Chinese => format!(
                    "**Rainbow Brackets**\n\n括号：`{}`（{}）\n\n匹配括号：`{}`，第 {} 行第 {} 列\n\n嵌套层级：{}",
                    symbol,
                    kind_name,
                    mate_symbol,
                    mate.line + 1,
                    mate.character + 1,
                    depth
                ),
                UiLanguage::English => format!(
                    "**Rainbow Brackets**\n\nBracket: `{}` ({})\n\nMatching bracket: `{}`, line {}, column {}\n\nNesting depth: {}",
                    symbol,
                    kind_name,
                    mate_symbol,
                    mate.line + 1,
                    mate.character + 1,
                    depth
                ),
            }
        }
        None => match language {
            UiLanguage::Chinese => format!(
                "**Rainbow Brackets**\n\n括号：`{}`（{}）\n\n未找到匹配的括号",
                symbol, kind_name
            ),
            UiLanguage::English => format!(
                "**Rainbow Brackets**\n\nBracket: `{}` ({})\n\nNo matching bracket found",
                symbol, kind_name
            ),
        },
    };
    Hover::new(body).range(bracket.range.clone())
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
    depth_hints_with_bounds(doc, range, 1, 0, UiLanguage::Chinese)
}

fn depth_allowed(depth: usize, minimum: usize, maximum: usize) -> bool {
    depth >= minimum && (maximum == 0 || depth <= maximum)
}

fn depth_hints_with_bounds(
    doc: &Document,
    range: Range,
    minimum: usize,
    maximum: usize,
    language: UiLanguage,
) -> Vec<InlayHint> {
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
                        if depth_allowed(depth, minimum, maximum) {
                            let tooltip = match language {
                                UiLanguage::Chinese => {
                                    format!("括号嵌套层级：{depth}（从 1 开始）")
                                }
                                UiLanguage::English => {
                                    format!("Bracket nesting depth: {depth} (1-based)")
                                }
                            };
                            hints.push(
                                InlayHint::new(after, depth.to_string())
                                    .kind(InlayKind::Other)
                                    .tooltip(tooltip)
                                    .padding_left()
                                    .padding_right(),
                            );
                            if hints.len() >= MAX_INLAY_HINTS {
                                break;
                            }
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

const MAX_CLOSING_CONTEXT_CHARS: usize = 36;

#[derive(Clone)]
struct ClosingHintCandidate {
    open_line: u32,
    open_end: Position,
    close_end: Position,
    open_start: Position,
    depth: usize,
    kind: Option<BracketKind>,
}

fn compact_line_context(line: &str) -> String {
    let mut context = String::new();
    let mut characters = 0usize;
    let mut pending_space = false;
    let mut truncated = false;

    for character in line.trim().chars() {
        if character.is_whitespace() {
            pending_space = !context.is_empty();
            continue;
        }
        if pending_space {
            if characters >= MAX_CLOSING_CONTEXT_CHARS {
                truncated = true;
                break;
            }
            context.push(' ');
            characters += 1;
            pending_space = false;
        }
        if characters >= MAX_CLOSING_CONTEXT_CHARS {
            truncated = true;
            break;
        }
        context.push(character);
        characters += 1;
    }
    if truncated {
        context.push('…');
    }
    context
}

fn opening_line_contexts(text: &str, lines: &HashSet<u32>) -> HashMap<u32, String> {
    let mut contexts = HashMap::new();
    let Some(max_line) = lines.iter().copied().max() else {
        return contexts;
    };
    for (index, raw_line) in text.split('\n').enumerate() {
        let Ok(line_number) = u32::try_from(index) else {
            break;
        };
        if line_number > max_line {
            break;
        }
        if !lines.contains(&line_number) {
            continue;
        }
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        contexts.insert(line_number, compact_line_context(line));
    }
    contexts
}

fn inlay_hints_with_settings_for(
    doc: &Document,
    range: Range,
    settings: &Settings,
    snapshot: Option<&SyntaxSnapshot>,
    language: UiLanguage,
) -> Vec<InlayHint> {
    let mut hints = Vec::new();
    if settings.depth_hints && !settings.depth_hints_matched_only {
        hints.extend(depth_hints_with_bounds(
            doc,
            range,
            settings.depth_hint_min,
            settings.depth_hint_max,
            language,
        ));
    }

    let needs_syntax = settings.closing_bracket_hints
        || (settings.depth_hints && settings.depth_hints_matched_only);
    if needs_syntax {
        if let Some(snapshot) = snapshot {
            let mut closing_candidates = Vec::new();
            for (open_index, close_index, depth) in
                matched_simple_syntax_pairs(&snapshot.brackets, &doc.text)
            {
                let open = &snapshot.brackets[open_index];
                let close = &snapshot.brackets[close_index];
                if !bracket_range_matches(&doc.text, open)
                    || !bracket_range_matches(&doc.text, close)
                {
                    continue;
                }

                if settings.depth_hints
                    && settings.depth_hints_matched_only
                    && matches!(
                        open.kind,
                        BracketKind::Paren | BracketKind::Square | BracketKind::Curly
                    )
                    && depth_allowed(depth, settings.depth_hint_min, settings.depth_hint_max)
                    && position_in_range(&range, &open.range.end)
                {
                    let depth_tooltip = match language {
                        UiLanguage::Chinese => format!("括号嵌套层级：{depth}（从 1 开始）"),
                        UiLanguage::English => {
                            format!("Bracket nesting depth: {depth} (1-based)")
                        }
                    };
                    hints.push(
                        InlayHint::new(open.range.end, depth.to_string())
                            .kind(InlayKind::Other)
                            .tooltip(depth_tooltip)
                            .padding_left()
                            .padding_right(),
                    );
                }

                if settings.closing_bracket_hints
                    && (open.kind != BracketKind::Angle || settings.angle_brackets)
                    && close.range.start.line.saturating_sub(open.range.start.line)
                        >= settings.closing_bracket_hint_min_lines as u32
                    && (position_in_range(&range, &close.range.end)
                        || (settings.closing_bracket_hint_style == ClosingBracketHintStyle::Depth
                            && position_in_range(&range, &open.range.end)))
                {
                    closing_candidates.push(ClosingHintCandidate {
                        open_line: open.range.start.line,
                        open_end: open.range.end,
                        open_start: open.range.start,
                        close_end: close.range.end,
                        depth,
                        kind: Some(open.kind),
                    });
                }
            }

            if settings.closing_bracket_hints {
                for (open_index, close_index, depth) in matched_tag_pairs(snapshot, &doc.text) {
                    let open = &snapshot.tags[open_index];
                    let close = &snapshot.tags[close_index];
                    if close.range.start.line.saturating_sub(open.range.start.line)
                        >= settings.closing_bracket_hint_min_lines as u32
                        && (position_in_range(&range, &close.range.end)
                            || (settings.closing_bracket_hint_style
                                == ClosingBracketHintStyle::Depth
                                && position_in_range(&range, &open.range.end)))
                    {
                        closing_candidates.push(ClosingHintCandidate {
                            open_line: open.range.start.line,
                            open_end: open.range.end,
                            open_start: open.range.start,
                            close_end: close.range.end,
                            depth,
                            kind: None,
                        });
                    }
                }
            }

            closing_candidates.sort_by(|a, b| {
                cmp_position(&a.close_end, &b.close_end)
                    .then_with(|| cmp_position(&a.open_start, &b.open_start))
            });
            closing_candidates
                .dedup_by(|a, b| a.close_end == b.close_end && a.open_start == b.open_start);
            let contexts =
                if settings.closing_bracket_hint_style == ClosingBracketHintStyle::Context {
                    let lines = closing_candidates
                        .iter()
                        .map(|candidate| candidate.open_line)
                        .collect();
                    opening_line_contexts(&doc.text, &lines)
                } else {
                    HashMap::new()
                };

            let mut paired_depth_hints = Vec::new();
            for candidate in closing_candidates {
                let line = candidate.open_line + 1;
                let label = match settings.closing_bracket_hint_style {
                    ClosingBracketHintStyle::Line => format!("← L{line}"),
                    ClosingBracketHintStyle::Context => contexts
                        .get(&candidate.open_line)
                        .filter(|context| !context.is_empty())
                        .map(|context| format!("← L{line} · {context}"))
                        .unwrap_or_else(|| format!("← L{line}")),
                    ClosingBracketHintStyle::Depth => format!("← {}", candidate.depth),
                };
                let tooltip = match candidate.kind {
                    Some(kind) => match language {
                        UiLanguage::Chinese => format!(
                            "匹配开括号：{}，第 {} 行第 {} 列（层级 {}）",
                            bracket_symbol(kind, true),
                            candidate.open_start.line + 1,
                            candidate.open_start.character + 1,
                            candidate.depth
                        ),
                        UiLanguage::English => format!(
                            "Matching opening bracket: {}, line {}, column {} (depth {})",
                            bracket_symbol(kind, true),
                            candidate.open_start.line + 1,
                            candidate.open_start.character + 1,
                            candidate.depth
                        ),
                    },
                    None => match language {
                        UiLanguage::Chinese => format!(
                            "匹配开始标签：第 {} 行第 {} 列（标签层级 {}）",
                            candidate.open_start.line + 1,
                            candidate.open_start.character + 1,
                            candidate.depth
                        ),
                        UiLanguage::English => format!(
                            "Matching opening tag: line {}, column {} (tag depth {})",
                            candidate.open_start.line + 1,
                            candidate.open_start.character + 1,
                            candidate.depth
                        ),
                    },
                };
                if position_in_range(&range, &candidate.close_end) {
                    hints.push(
                        InlayHint::new(candidate.close_end, label)
                            .kind(InlayKind::Other)
                            .tooltip(tooltip.clone())
                            .padding_left()
                            .padding_right(),
                    );
                }
                if settings.closing_bracket_hint_style == ClosingBracketHintStyle::Depth
                    && position_in_range(&range, &candidate.open_end)
                {
                    let depth_tooltip = match language {
                        UiLanguage::Chinese => format!(
                            "配对层级：{}（开始与结束两端显示相同编号）",
                            candidate.depth
                        ),
                        UiLanguage::English => format!(
                            "Pair depth: {} (the same number is shown at both ends)",
                            candidate.depth
                        ),
                    };
                    paired_depth_hints.push(
                        InlayHint::new(candidate.open_end, candidate.depth.to_string())
                            .kind(InlayKind::Other)
                            .tooltip(depth_tooltip)
                            .padding_left()
                            .padding_right(),
                    );
                }
            }
            if !paired_depth_hints.is_empty() {
                let paired_positions: HashSet<(u32, u32)> = paired_depth_hints
                    .iter()
                    .map(|hint| (hint.position.line, hint.position.character))
                    .collect();
                hints.retain(|hint| {
                    !paired_positions.contains(&(hint.position.line, hint.position.character))
                });
                hints.extend(paired_depth_hints);
            }
        }
    }

    hints.sort_by(|a, b| cmp_position(&a.position, &b.position));
    hints.dedup_by(|a, b| a.position == b.position && a.label == b.label);
    hints.truncate(MAX_INLAY_HINTS);
    hints
}

fn matched_simple_syntax_pairs(
    brackets: &[SyntaxBracket],
    text: &str,
) -> Vec<(usize, usize, usize)> {
    let mut stack: Vec<usize> = Vec::new();
    let mut pairs = Vec::new();
    for (index, bracket) in brackets.iter().enumerate() {
        if bracket.kind == BracketKind::Tag || !bracket_range_matches(text, bracket) {
            continue;
        }
        if bracket.opens {
            stack.push(index);
        } else if stack
            .last()
            .is_some_and(|&top| brackets[top].kind == bracket.kind)
        {
            let open_index = stack.pop().expect("stack is non-empty");
            pairs.push((open_index, index, stack.len() + 1));
        }
    }
    pairs
}

/// Pairs non-self-closing tag containers that share the same parent syntax
/// node. The returned depth counts paired tag nesting only.
fn matched_tag_pairs(snapshot: &SyntaxSnapshot, text: &str) -> Vec<(usize, usize, usize)> {
    let mut groups: BTreeMap<(String, RangeKey), Vec<usize>> = BTreeMap::new();
    for (index, container) in snapshot.tags.iter().enumerate() {
        if container.self_closing || !tag_container_matches(text, container) {
            continue;
        }
        let Some((parent_name, parent_range)) = &container.parent else {
            continue;
        };
        groups
            .entry((parent_name.clone(), range_key(parent_range)))
            .or_default()
            .push(index);
    }

    let mut ranges = Vec::new();
    for mut group in groups.into_values() {
        group.sort_by(|&a, &b| cmp_range(&snapshot.tags[a].range, &snapshot.tags[b].range));
        for pair in group.chunks(2) {
            if pair.len() == 2 {
                ranges.push((
                    pair[0],
                    pair[1],
                    snapshot.tags[pair[0]].range.start,
                    snapshot.tags[pair[1]].range.end,
                ));
            }
        }
    }
    ranges.sort_by(|a, b| cmp_position(&a.2, &b.2).then_with(|| cmp_position(&a.3, &b.3)));

    let mut close_stack: Vec<Position> = Vec::new();
    let mut pairs = Vec::with_capacity(ranges.len());
    for (open, close, open_position, close_position) in ranges {
        while close_stack
            .last()
            .is_some_and(|&end| cmp_position(&open_position, &end) != Ordering::Less)
        {
            close_stack.pop();
        }
        let depth = close_stack.len() + 1;
        close_stack.push(close_position);
        pairs.push((open, close, depth));
    }
    pairs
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

    fn test_document(text: &str) -> Document {
        Document {
            path: "/workspace/test.rs".into(),
            language: "rust".into(),
            version: 7,
            text: text.into(),
        }
    }

    fn range_at(text: &str, start: usize, len: usize) -> Range {
        Range {
            start: text::position(text, start),
            end: text::position(text, start + len),
        }
    }

    fn full_range(text: &str) -> Range {
        Range {
            start: Position::default(),
            end: text::position(text, text.len()),
        }
    }

    fn snapshot_for(doc: &Document) -> SyntaxSnapshot {
        let mut brackets = Vec::new();
        for (offset, character) in doc.text.char_indices() {
            if character.is_ascii() {
                if let Some((kind, opens)) = bracket_char_kind(character as u8) {
                    brackets.push(SyntaxBracket {
                        range: range_at(&doc.text, offset, 1),
                        kind,
                        opens,
                    });
                }
            }
        }
        SyntaxSnapshot {
            path: doc.path.clone(),
            language: doc.language.clone(),
            version: doc.version,
            serial: 1,
            brackets,
            tags: Vec::new(),
        }
    }

    fn push_tag_pair(
        snapshot: &mut SyntaxSnapshot,
        text: &str,
        open_start: usize,
        open_len: usize,
        close_start: usize,
        close_len: usize,
        parent_name: &str,
        parent_range: Range,
    ) {
        let open_tokens = vec![
            SyntaxBracket {
                range: range_at(text, open_start, 1),
                kind: BracketKind::Tag,
                opens: true,
            },
            SyntaxBracket {
                range: range_at(text, open_start + open_len - 1, 1),
                kind: BracketKind::Tag,
                opens: false,
            },
        ];
        let close_tokens = vec![
            SyntaxBracket {
                range: range_at(text, close_start, 2),
                kind: BracketKind::Tag,
                opens: true,
            },
            SyntaxBracket {
                range: range_at(text, close_start + close_len - 1, 1),
                kind: BracketKind::Tag,
                opens: false,
            },
        ];
        snapshot.brackets.extend(open_tokens.iter().cloned());
        snapshot.brackets.extend(close_tokens.iter().cloned());
        snapshot.tags.push(SyntaxTagContainer {
            range: range_at(text, open_start, open_len),
            tokens: open_tokens,
            self_closing: false,
            parent: Some((parent_name.into(), parent_range.clone())),
        });
        snapshot.tags.push(SyntaxTagContainer {
            range: range_at(text, close_start, close_len),
            tokens: close_tokens,
            self_closing: false,
            parent: Some((parent_name.into(), parent_range)),
        });
    }

    fn highlight_keys(highlights: &[Highlight]) -> HashSet<RangeKey> {
        highlights
            .iter()
            .map(|highlight| range_key(&highlight.range))
            .collect()
    }

    fn hints_with_closing(
        doc: &Document,
        snapshot: &SyntaxSnapshot,
        style: ClosingBracketHintStyle,
        min_lines: usize,
    ) -> Vec<InlayHint> {
        let mut settings = Settings::default();
        settings.closing_bracket_hints = true;
        settings.closing_bracket_hint_style = style;
        settings.closing_bracket_hint_min_lines = min_lines;
        inlay_hints_with_settings_for(
            doc,
            full_range(&doc.text),
            &settings,
            Some(snapshot),
            UiLanguage::English,
        )
    }

    #[test]
    fn unknown_enum_values_fall_back_to_defaults() {
        assert_eq!(
            ScopeHighlightMode::from_key("future-mode"),
            ScopeHighlightMode::Nearest
        );
        assert_eq!(
            ClosingBracketHintStyle::from_key("future-style"),
            ClosingBracketHintStyle::Line
        );
    }

    #[test]
    fn scope_highlight_selects_nearest_or_all_enclosing_pairs() {
        let doc = test_document("call({xyz})");
        let snapshot = snapshot_for(&doc);
        let at = text::position(&doc.text, doc.text.find('y').unwrap());
        let paren_open = doc.text.find('(').unwrap();
        let paren_close = doc.text.rfind(')').unwrap();
        let curly_open = doc.text.find('{').unwrap();
        let curly_close = doc.text.find('}').unwrap();

        let mut settings = Settings::default();
        settings.scope_highlight = ScopeHighlightMode::Nearest;
        let mut plugin = RainbowBrackets::default();
        plugin
            .syntax
            .insert((doc.path.clone(), doc.language.clone()), snapshot.clone());
        let nearest = plugin.document_highlights_with_settings(&doc, at, &settings);
        assert_eq!(
            highlight_keys(&nearest),
            HashSet::from([
                range_key(&range_at(&doc.text, curly_open, 1)),
                range_key(&range_at(&doc.text, curly_close, 1)),
            ])
        );

        settings.scope_highlight = ScopeHighlightMode::All;
        let all = plugin.document_highlights_with_settings(&doc, at, &settings);
        assert_eq!(
            highlight_keys(&all),
            HashSet::from([
                range_key(&range_at(&doc.text, paren_open, 1)),
                range_key(&range_at(&doc.text, paren_close, 1)),
                range_key(&range_at(&doc.text, curly_open, 1)),
                range_key(&range_at(&doc.text, curly_close, 1)),
            ])
        );

        let at_inner_opener = text::position(&doc.text, curly_open);
        settings.scope_highlight = ScopeHighlightMode::Nearest;
        let direct = plugin.document_highlights_with_settings(&doc, at_inner_opener, &settings);
        assert_eq!(
            highlight_keys(&direct),
            HashSet::from([
                range_key(&range_at(&doc.text, curly_open, 1)),
                range_key(&range_at(&doc.text, curly_close, 1)),
            ])
        );

        settings.scope_highlight = ScopeHighlightMode::Off;
        assert!(
            plugin
                .document_highlights_with_settings(&doc, at, &settings)
                .is_empty()
        );
    }

    #[test]
    fn scope_highlight_uses_only_pairs_present_in_the_syntax_snapshot() {
        let doc = test_document("call({xyz})");
        let mut snapshot = snapshot_for(&doc);
        snapshot
            .brackets
            .retain(|bracket| bracket.kind == BracketKind::Paren);
        let at = text::position(&doc.text, doc.text.find('y').unwrap());
        let paren_open = doc.text.find('(').unwrap();
        let paren_close = doc.text.rfind(')').unwrap();

        let mut plugin = RainbowBrackets::default();
        plugin
            .syntax
            .insert((doc.path.clone(), doc.language.clone()), snapshot);
        let highlights = plugin.document_highlights_with_settings(&doc, at, &Settings::default());
        assert_eq!(
            highlight_keys(&highlights),
            HashSet::from([
                range_key(&range_at(&doc.text, paren_open, 1)),
                range_key(&range_at(&doc.text, paren_close, 1)),
            ])
        );
    }

    #[test]
    fn scope_highlight_selects_the_nearest_enclosing_tag_pair() {
        let text = "<Box><span>hello</span></Box>";
        let doc = test_document(text);
        let mut snapshot = SyntaxSnapshot {
            path: doc.path.clone(),
            language: doc.language.clone(),
            version: doc.version,
            serial: 1,
            brackets: Vec::new(),
            tags: Vec::new(),
        };
        let outer_open = text.find("<Box>").unwrap();
        let inner_open = text.find("<span>").unwrap();
        let inner_close = text.find("</span>").unwrap();
        let outer_close = text.find("</Box>").unwrap();
        push_tag_pair(
            &mut snapshot,
            text,
            outer_open,
            5,
            outer_close,
            6,
            "Document",
            full_range(text),
        );
        push_tag_pair(
            &mut snapshot,
            text,
            inner_open,
            6,
            inner_close,
            7,
            "Element",
            range_at(text, inner_open, inner_close + 7 - inner_open),
        );
        snapshot
            .brackets
            .sort_by(|a, b| cmp_range(&a.range, &b.range));
        snapshot.tags.sort_by(|a, b| cmp_range(&a.range, &b.range));

        let at = text::position(text, text.find("llo").unwrap());
        let mut plugin = RainbowBrackets::default();
        plugin
            .syntax
            .insert((doc.path.clone(), doc.language.clone()), snapshot);
        let highlights = plugin.document_highlights_with_settings(&doc, at, &Settings::default());
        assert_eq!(
            highlight_keys(&highlights),
            HashSet::from([
                range_key(&range_at(text, inner_open, 6)),
                range_key(&range_at(text, inner_close, 7)),
            ])
        );
    }

    #[test]
    fn closing_hints_can_show_opening_context_and_filter_short_pairs() {
        let text = "fn run() {\n    work();\n}\n";
        let doc = test_document(text);
        let snapshot = snapshot_for(&doc);
        let close = text.rfind('}').unwrap();

        let hints = hints_with_closing(&doc, &snapshot, ClosingBracketHintStyle::Context, 1);
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0].label, "← L1 · fn run() {");
        assert_eq!(hints[0].position, text::position(text, close + 1));

        assert!(
            hints_with_closing(&doc, &snapshot, ClosingBracketHintStyle::Context, 3,).is_empty()
        );
    }

    #[test]
    fn depth_style_marks_both_ends_of_multiline_pairs_with_the_same_number() {
        let text = "outer(\n  inner {\n    x\n  }\n)\n";
        let doc = test_document(text);
        let snapshot = snapshot_for(&doc);
        let hints = hints_with_closing(&doc, &snapshot, ClosingBracketHintStyle::Depth, 1);

        let outer_open = text.find('(').unwrap();
        let outer_close = text.rfind(')').unwrap();
        let inner_open = text.find('{').unwrap();
        let inner_close = text.rfind('}').unwrap();
        for (label, position) in [
            ("1", text::position(text, outer_open + 1)),
            ("← 1", text::position(text, outer_close + 1)),
            ("2", text::position(text, inner_open + 1)),
            ("← 2", text::position(text, inner_close + 1)),
        ] {
            assert!(
                hints
                    .iter()
                    .any(|hint| hint.label == label && hint.position == position),
                "missing {label} at {position:?}; hints: {hints:?}"
            );
        }
    }

    #[test]
    fn closing_hints_cover_syntax_confirmed_generic_angles() {
        let text = "list<\n  Item\n>\n";
        let doc = test_document(text);
        let mut snapshot = snapshot_for(&doc);
        let open = text.find('<').unwrap();
        let close = text.rfind('>').unwrap();
        snapshot.brackets.push(SyntaxBracket {
            range: range_at(text, open, 1),
            kind: BracketKind::Angle,
            opens: true,
        });
        snapshot.brackets.push(SyntaxBracket {
            range: range_at(text, close, 1),
            kind: BracketKind::Angle,
            opens: false,
        });
        snapshot
            .brackets
            .sort_by(|a, b| cmp_range(&a.range, &b.range));

        let hints = hints_with_closing(&doc, &snapshot, ClosingBracketHintStyle::Line, 1);
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0].label, "← L1");
        assert_eq!(hints[0].position, text::position(text, close + 1));

        let mut disabled = Settings::default();
        disabled.closing_bracket_hints = true;
        disabled.closing_bracket_hint_min_lines = 1;
        disabled.angle_brackets = false;
        assert!(
            inlay_hints_with_settings_for(
                &doc,
                full_range(text),
                &disabled,
                Some(&snapshot),
                UiLanguage::English,
            )
            .is_empty()
        );
    }

    #[test]
    fn closing_hints_cover_syntax_confirmed_tag_pairs() {
        let text = "<section>\n  <p>one</p>\n</section>\n";
        let doc = test_document(text);
        let mut snapshot = SyntaxSnapshot {
            path: doc.path.clone(),
            language: doc.language.clone(),
            version: doc.version,
            serial: 1,
            brackets: Vec::new(),
            tags: Vec::new(),
        };
        let section_open = text.find("<section>").unwrap();
        let section_close = text.find("</section>").unwrap();
        let paragraph_open = text.find("<p>").unwrap();
        let paragraph_close = text.find("</p>").unwrap();
        push_tag_pair(
            &mut snapshot,
            text,
            section_open,
            9,
            section_close,
            10,
            "Document",
            full_range(text),
        );
        push_tag_pair(
            &mut snapshot,
            text,
            paragraph_open,
            3,
            paragraph_close,
            4,
            "Section",
            range_at(text, section_open, section_close + 10 - section_open),
        );
        snapshot
            .brackets
            .sort_by(|a, b| cmp_range(&a.range, &b.range));
        snapshot.tags.sort_by(|a, b| cmp_range(&a.range, &b.range));

        let hints = hints_with_closing(&doc, &snapshot, ClosingBracketHintStyle::Line, 1);
        assert_eq!(hints.len(), 1);
        assert_eq!(hints[0].label, "← L1");
        assert_eq!(hints[0].position, text::position(text, section_close + 10));
        assert_eq!(
            hints[0].tooltip.as_deref(),
            Some("Matching opening tag: line 1, column 1 (tag depth 1)")
        );
    }

    #[test]
    fn closing_context_is_whitespace_collapsed_and_unicode_safe() {
        assert_eq!(compact_line_context("  你好\t世界  "), "你好 世界");
        let long = "界".repeat(MAX_CLOSING_CONTEXT_CHARS + 5);
        let compact = compact_line_context(&long);
        assert_eq!(compact.chars().count(), MAX_CLOSING_CONTEXT_CHARS + 1);
        assert!(compact.ends_with('…'));
    }
}
