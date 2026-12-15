//! Rainbow Brackets for OpenIDEA.
//!
//! The plugin implements the `syntax-decorations` provider: the IDE hands it a
//! bounded syntax snapshot of the visible editor ranges ([`SyntaxDecorationRequest`])
//! and the plugin answers with foreground marks from its own 12-colour palette
//! (with separate dark and light theme colours).
//!
//! Pairing works on the syntax tree:
//! * every bracket token (`(`, `)`, `[`, `]`, `{`, `}`), generic angle token
//!   (`<`, `>`), and tag-delimiter token (`<`, `>`, `</`, `/>`) is grouped with
//!   the other delimiter tokens that share its parent syntax node;
//! * inside a group, a stack matches openers and closers and gives a matched pair
//!   one colour;
//! * tokens that could not be paired within one parent are paired in document
//!   order as a fallback (some grammars place an opening and a closing token under
//!   different parent nodes).
//!
//! Colours cycle through a 12-colour palette. Pairs are ordered by the line of
//! their first delimiter; within one line each new pair advances by one colour,
//! and each line starts seven colours after the previous one. This keeps
//! neighbouring pairs on a line different and spreads colours across lines
//! without depending on the document offset of the visible viewport.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashSet};

use openidea_plugin::syntax_decorations::{
    SyntaxDecorationRequest, SyntaxDecorations, SyntaxMark, SyntaxNode,
};
use openidea_plugin::{Error, Invocation, Plugin, Position, Range};

/// Dark-theme and light-theme colour for each palette entry.
pub const PALETTE: [(&str, &str); 12] = [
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

/// Number of colours in [`PALETTE`].
pub const PALETTE_SIZE: usize = PALETTE.len();

/// Colour advance between consecutive lines (coprime with [`PALETTE_SIZE`]).
pub const LINE_STRIDE: usize = 7;

/// The host keeps at most this many marks per request (`MAX_SYNTAX_MARKS`).
pub const MAX_MARKS: usize = 10_000;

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

/// The plugin. It has no commands; its only contribution is the
/// `syntax-decorations` provider registered below.
#[derive(Default)]
pub struct RainbowBrackets;

impl Plugin for RainbowBrackets {
    fn run_command(
        &mut self,
        id: &str,
        _ctx: &Invocation,
        _arg: Option<&str>,
    ) -> Result<Option<String>, Error> {
        Err(Error::NotFound(id.to_owned()))
    }
}

impl SyntaxDecorations for RainbowBrackets {
    fn syntax_decorations(&mut self, request: &SyntaxDecorationRequest) -> Vec<SyntaxMark> {
        rainbow_marks(request)
    }
}

openidea_plugin::register_plugin!(RainbowBrackets, syntax_decorations);

/// Builds the marks for one request. Exposed for tests and reuse.
pub fn rainbow_marks(request: &SyntaxDecorationRequest) -> Vec<SyntaxMark> {
    let nodes = &request.nodes;
    let count = nodes.len();
    if count == 0 || request.ranges.is_empty() {
        return Vec::new();
    }

    let brackets: Vec<usize> = (0..count)
        .filter(|&index| classify_node(nodes, index).is_some())
        .collect();
    if brackets.is_empty() {
        return Vec::new();
    }

    let mut mates: Vec<Option<usize>> = vec![None; count];
    let mut paired = vec![false; count];

    // Bracket tokens that share a parent node, e.g. the "(" and ")" of one
    // `parenthesized_expression` or `arguments` node.
    let mut groups: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
    let mut remaining: Vec<usize> = Vec::new();
    for &index in &brackets {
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

    let mut ordered = brackets;
    ordered.sort_by(|&a, &b| cmp_range(&nodes[a].range, &nodes[b].range));

    // Give each pair (or lone unmatched delimiter) one colour. Units are
    // ordered by their first delimiter; each line advances by one colour per
    // unit and starts `LINE_STRIDE` colours after the previous line, so
    // neighbouring pairs differ and the palette is spread across the file.
    let mut colours: Vec<Option<usize>> = vec![None; count];
    let mut line_ordinals: BTreeMap<u32, usize> = BTreeMap::new();
    for &index in &ordered {
        if colours[index].is_some() {
            continue;
        }
        let line = nodes[index].range.start.line;
        let ordinal = line_ordinals.entry(line).or_insert(0);
        let colour = ((line as usize).wrapping_mul(LINE_STRIDE))
            .wrapping_add(*ordinal)
            % PALETTE_SIZE;
        *ordinal += 1;
        colours[index] = Some(colour);
        if let Some(mate) = mates[index] {
            colours[mate] = Some(colour);
        }
    }

    let mut seen: HashSet<(u32, u32, u32, u32)> = HashSet::new();
    let mut marks: Vec<SyntaxMark> = Vec::new();
    for index in ordered {
        if marks.len() >= MAX_MARKS {
            break;
        }
        let range = &nodes[index].range;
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
        let colour = colours[index].unwrap_or(0);
        let (dark, light) = PALETTE[colour % PALETTE_SIZE];
        marks.push(SyntaxMark::colored(range.clone(), dark, light));
    }
    marks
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
            .find(|mark| mark.range.start.line == line && mark.range.start.character == start)
            .and_then(|mark| mark.foreground.as_ref())
            .map(|foreground| foreground.dark.as_str())
    }

    #[test]
    fn nested_pairs_get_adjacent_colours() {
        // 0: program (root)
        // 1: outer parenthesized_expression ( line 0, cols 0..7 )
        // 2,6: outer "(" ")" -> parent 1
        // 3: inner parenthesized_expression ( cols 1..6 ) -> parent 1
        // 4,5: inner "(" ")" -> parent 3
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
        // One syntax node with two flat "()" pairs as direct children.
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
        // "(" lives under node 1, ")" under sibling node 2.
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
            node("[", 0, 5, Some(0)), // duplicate range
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
        assert!(PALETTE_SIZE > 5);
        let dark: HashSet<&str> = PALETTE.iter().map(|&(dark, _)| dark).collect();
        let light: HashSet<&str> = PALETTE.iter().map(|&(_, light)| light).collect();
        assert_eq!(dark.len(), PALETTE_SIZE);
        assert_eq!(light.len(), PALETTE_SIZE);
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
        // 5001 sibling pairs = 10002 bracket tokens > MAX_MARKS.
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
        // Script(FunctionDefinition(ParamList("(", ")" ), Body(ReturnStatement(ArrayExpression("[", "]")))))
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
        // StyleSheet(RuleSet(Block("{", Declaration(CallExpression(ArgList("(", ")"))), "}")))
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
        // Script(TypeAliasDeclaration(TypeParamList("<", ">")), ParameterizedType(TypeArgList("<", ">")),
        //        FunctionDeclaration(TypeParamList("<", ">"), ParamList("(", ")"), Block("{", "}")),
        //        VariableDeclaration(BinaryExpression(CompareOp, CompareOp)))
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
    fn html_tag_delimiters_pair_within_each_tag() {
        // Document(Element(OpenTag(StartTag, EndTag),
        //                  Element(OpenTag(StartTag,EndTag), CloseTag(StartCloseTag,EndTag)),
        //                  Element(SelfClosingTag(StartTag,EndTag)),
        //                  CloseTag(StartCloseTag,EndTag)))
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
        assert_eq!(marks.len(), 10);
        for (open, close) in [(0, 11), (12, 17), (19, 25), (26, 29), (31, 36)] {
            assert_eq!(token(&marks, 0, open), token(&marks, 0, close));
        }
        assert_ne!(token(&marks, 0, 0), token(&marks, 0, 12));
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
        assert_eq!(marks.len(), 6);
        assert_eq!(token(&marks, 0, 3), token(&marks, 0, 6));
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
        assert_eq!(marks.len(), 8);
        assert_eq!(token(&marks, 0, 0), token(&marks, 0, 1));
        assert_eq!(token(&marks, 0, 2), token(&marks, 0, 14));
        assert_eq!(token(&marks, 0, 18), token(&marks, 0, 21));
    }
}
