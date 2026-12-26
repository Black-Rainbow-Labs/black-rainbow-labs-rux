//! Markdown, drawn as markdown: what an agent writes in a chat answer.
//!
//! Oblivion `task-3255`. Unluminous draws an answer with `components/markdown_text.rs`, which is built on
//! Unluminous's own text engine (`unluminous_core::markdown` and `layout`), so it could not be copied here.
//! This is a small parser of the markdown agents actually write, and a renderer that lays it out with egui:
//!
//! - headings (`#` to `######`), paragraphs (a single line break in one stays a line break), block quotes
//!   (`>`) and rules (`---`);
//! - bullet lists (`-`, `*`, `+`) and numbered lists (`1.` or `1)`), nested by indentation;
//! - fenced code (three backticks or tildes) in a carved well;
//! - tables (`| a | b |` with a `|---|` line under the header);
//! - inside a line: `**bold**`, `__bold__`, `*italic*`, `_italic_`, `` `code` ``, `~~struck~~`,
//!   `[words](url)` and backslash escapes.
//!
//! Anything else is drawn as the text it is. Raw HTML and pictures are not drawn; a picture shows its alt
//! text.
//!
//! [`Markdown::layout`] lays the source out once and answers its height, so a scrolled list can skip what is
//! out of view, and [`Markdown::show`] paints it. A link is followed with `Context::open_url` and is reported
//! in [`MarkdownOutcome::link`].

use std::ops::Range;
use std::sync::Arc;

use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, Galley, Pos2, Rect, Sense, Stroke, Vec2};

use super::answer::chat_well;
use crate::text::Style;
use crate::Rux;

/// Between two blocks.
const BLOCK_GAP: f32 = 8.0;
/// How far each level of a list is indented, and the room its marker takes.
const LIST_INDENT: f32 = 18.0;
/// The padding inside a code block's well.
const CODE_PAD: Vec2 = Vec2::new(12.0, 10.0);
/// The radius of a code block's well.
const CODE_RADIUS: f32 = 12.0;
/// The padding inside a table cell.
const CELL_PAD: Vec2 = Vec2::new(10.0, 6.0);
/// How far a quote's words are from its bar.
const QUOTE_INDENT: f32 = 14.0;

/// A run of text with one look.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub struck: bool,
    /// Where a link goes.
    pub link: Option<String>,
}

/// One block of a markdown document.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Heading { level: u8, spans: Vec<Span> },
    Paragraph(Vec<Span>),
    /// One item of a list. `depth` is 0 for the outermost list; `marker` is `•` or `3.`.
    Item { depth: usize, marker: String, spans: Vec<Span> },
    Code { language: String, text: String },
    Quote(Vec<Span>),
    Rule,
    Table { header: Vec<Vec<Span>>, rows: Vec<Vec<Vec<Span>>> },
}

/// Read a markdown document into blocks.
///
/// @param source - the markdown text
pub fn parse(source: &str) -> Vec<Block> {
    let lines: Vec<&str> = source.lines().collect();
    let mut blocks = Vec::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        let trimmed = line.trim();
        if trimmed.is_empty() {
            flush_paragraph(&mut paragraph, &mut blocks);
            at += 1;
            continue;
        }
        if let Some(fence) = fence_of(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            at = read_code(&lines, at, fence, &mut blocks);
            continue;
        }
        if let Some(block) = heading_or_rule(trimmed) {
            flush_paragraph(&mut paragraph, &mut blocks);
            blocks.push(block);
            at += 1;
            continue;
        }
        if trimmed.starts_with('|') && lines.get(at + 1).is_some_and(|next| is_table_rule(next.trim())) {
            flush_paragraph(&mut paragraph, &mut blocks);
            at = read_table(&lines, at, &mut blocks);
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix('>') {
            flush_paragraph(&mut paragraph, &mut blocks);
            at = read_quote(&lines, at, rest, &mut blocks);
            continue;
        }
        if let Some((depth, marker, rest)) = list_item(line) {
            flush_paragraph(&mut paragraph, &mut blocks);
            at = read_item(&lines, at, depth, marker, rest, &mut blocks);
            continue;
        }
        paragraph.push(trimmed);
        at += 1;
    }
    flush_paragraph(&mut paragraph, &mut blocks);
    blocks
}

/// End the paragraph being collected, if there is one.
fn flush_paragraph(paragraph: &mut Vec<&str>, blocks: &mut Vec<Block>) {
    if paragraph.is_empty() {
        return;
    }
    // A single line break inside a paragraph stays a line break, as it does in a GitHub comment, because
    // an agent writes one line under another meaning exactly that.
    blocks.push(Block::Paragraph(inline(&paragraph.join("\n"))));
    paragraph.clear();
}

/// The fence a line opens a code block with: three or more backticks or tildes.
fn fence_of(trimmed: &str) -> Option<&'static str> {
    if trimmed.starts_with("```") {
        Some("```")
    } else if trimmed.starts_with("~~~") {
        Some("~~~")
    } else {
        None
    }
}

/// Read a fenced code block from its opening line. Returns the line after it.
fn read_code(lines: &[&str], start: usize, fence: &str, blocks: &mut Vec<Block>) -> usize {
    let language = lines[start].trim().trim_start_matches(fence).trim().to_owned();
    let mut text = Vec::new();
    let mut at = start + 1;
    while at < lines.len() && !lines[at].trim().starts_with(fence) {
        text.push(lines[at]);
        at += 1;
    }
    blocks.push(Block::Code { language, text: text.join("\n") });
    at + 1
}

/// A heading or a rule, when the line is one.
fn heading_or_rule(trimmed: &str) -> Option<Block> {
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
        let words = trimmed[hashes..].trim().trim_end_matches('#').trim();
        return Some(Block::Heading { level: hashes as u8, spans: inline(words) });
    }
    let solid: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    let first = solid.chars().next()?;
    if solid.len() >= 3 && matches!(first, '-' | '*' | '_') && solid.chars().all(|c| c == first) {
        return Some(Block::Rule);
    }
    None
}

/// Whether a line is the `|---|:---:|` line under a table's header.
fn is_table_rule(trimmed: &str) -> bool {
    trimmed.contains('-') && trimmed.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// The cells of one table row.
fn cells(trimmed: &str) -> Vec<Vec<Span>> {
    let inner = trimmed.trim_start_matches('|').trim_end_matches('|');
    inner.split('|').map(|cell| inline(cell.trim())).collect()
}

/// Read a table from its header line. Returns the line after it.
fn read_table(lines: &[&str], start: usize, blocks: &mut Vec<Block>) -> usize {
    let header = cells(lines[start].trim());
    let mut rows = Vec::new();
    let mut at = start + 2;
    while at < lines.len() && lines[at].trim().starts_with('|') {
        rows.push(cells(lines[at].trim()));
        at += 1;
    }
    blocks.push(Block::Table { header, rows });
    at
}

/// Read a block quote: this line and every following line that starts with `>`.
fn read_quote(lines: &[&str], start: usize, first: &str, blocks: &mut Vec<Block>) -> usize {
    let mut words = vec![first.trim()];
    let mut at = start + 1;
    while at < lines.len() {
        match lines[at].trim().strip_prefix('>') {
            Some(rest) => words.push(rest.trim()),
            None => break,
        }
        at += 1;
    }
    blocks.push(Block::Quote(inline(&words.join(" "))));
    at
}

/// The depth, marker and words of a list item, when the line is one.
fn list_item(line: &str) -> Option<(usize, String, &str)> {
    let indent = line.chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>();
    let trimmed = line.trim_start();
    let depth = (indent / 2).min(6);
    for bullet in ["- ", "* ", "+ "] {
        if let Some(rest) = trimmed.strip_prefix(bullet) {
            return Some((depth, "•".to_owned(), rest));
        }
    }
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 && digits < 10 {
        let after = &trimmed[digits..];
        if after.starts_with(". ") || after.starts_with(") ") {
            return Some((depth, format!("{}.", &trimmed[..digits]), &after[2..]));
        }
    }
    None
}

/// Read a list item and the indented lines that carry it on. Returns the line after it.
fn read_item(lines: &[&str], start: usize, depth: usize, marker: String, first: &str, blocks: &mut Vec<Block>) -> usize {
    let mut words = vec![first.trim()];
    let mut at = start + 1;
    while at < lines.len() {
        let line = lines[at];
        let carries_on = line.starts_with("  ") && !line.trim().is_empty() && list_item(line).is_none() && fence_of(line.trim()).is_none();
        if !carries_on {
            break;
        }
        words.push(line.trim());
        at += 1;
    }
    blocks.push(Block::Item { depth, marker, spans: inline(&words.join(" ")) });
    at
}

/// Read the inline marks of one block's words into spans.
///
/// @param text - the words of one paragraph, heading, item or cell
pub fn inline(text: &str) -> Vec<Span> {
    let mut reader = Inline { spans: Vec::new(), current: Span::default() };
    let chars: Vec<char> = text.chars().collect();
    let mut at = 0;
    while at < chars.len() {
        at = reader.step(&chars, at);
    }
    reader.flush();
    reader.spans
}

/// The state of [`inline`]: the spans so far and the one being written.
struct Inline {
    spans: Vec<Span>,
    current: Span,
}

impl Inline {
    /// Read whatever starts at `at`. Returns where the next thing starts.
    fn step(&mut self, chars: &[char], at: usize) -> usize {
        let c = chars[at];
        let next = chars.get(at + 1).copied();
        if c == '\\' && next.is_some_and(|n| n.is_ascii_punctuation()) {
            self.current.text.push(next.unwrap_or_default());
            return at + 2;
        }
        if c == '`' {
            if let Some(end) = find(chars, at + 1, &['`']) {
                self.push_styled(chars[at + 1..end].iter().collect(), |span| span.code = true);
                return end + 1;
            }
        }
        if c == '[' {
            if let Some(done) = self.link(chars, at) {
                return done;
            }
        }
        if (c == '*' || c == '_') && next == Some(c) {
            // `__` opens at the start of a word and closes at the end of one, so `__pycache__` is bold and
            // `a__b` is not.
            let marks = c == '*' || if self.current.bold { boundary_after(chars, at + 2) } else { boundary_before(chars, at) };
            if marks {
                self.toggle(|span| &mut span.bold);
                return at + 2;
            }
        }
        if c == '~' && next == Some('~') {
            self.toggle(|span| &mut span.struck);
            return at + 2;
        }
        if (c == '*' || c == '_') && self.opens_or_closes_italic(chars, at) {
            self.toggle(|span| &mut span.italic);
            return at + 1;
        }
        self.current.text.push(c);
        at + 1
    }

    /// `[words](url)` at `at`, or `None` when it is not a link. Returns where the next thing starts.
    fn link(&mut self, chars: &[char], at: usize) -> Option<usize> {
        let close = find(chars, at + 1, &[']'])?;
        if chars.get(close + 1) != Some(&'(') {
            return None;
        }
        let end = find(chars, close + 2, &[')'])?;
        let words: String = chars[at + 1..close].iter().collect();
        let target: String = chars[close + 2..end].iter().collect();
        for mut span in inline(&words) {
            self.flush();
            span.bold |= self.current.bold;
            span.italic |= self.current.italic;
            span.link = Some(target.trim().to_owned());
            self.spans.push(span);
        }
        Some(end + 1)
    }

    /// Whether a single `*` or `_` at `at` starts or ends italic rather than being the character itself.
    fn opens_or_closes_italic(&self, chars: &[char], at: usize) -> bool {
        let before = at.checked_sub(1).map(|b| chars[b]);
        let after = chars.get(at + 1).copied();
        match self.current.italic {
            true => before.is_some_and(|b| !b.is_whitespace()),
            false => {
                let opens = after.is_some_and(|a| !a.is_whitespace());
                // `snake_case_names` and `2*3*4` stay as they are: an underscore inside a word is not a mark.
                let inside_word = before.is_some_and(|b| b.is_alphanumeric());
                opens && !(chars[at] == '_' && inside_word) && find(chars, at + 1, &[chars[at]]).is_some()
            }
        }
    }

    /// Start a new span with one flag turned over.
    fn toggle(&mut self, flag: impl Fn(&mut Span) -> &mut bool) {
        let mut next = Span { link: None, text: String::new(), ..self.current.clone() };
        *flag(&mut next) = !*flag(&mut self.current);
        self.flush();
        self.current = next;
    }

    /// Add one finished span with a flag set, keeping the current look for what follows.
    fn push_styled(&mut self, text: String, set: impl Fn(&mut Span)) {
        self.flush();
        let mut span = Span { text, link: None, ..self.current.clone() };
        set(&mut span);
        self.spans.push(span);
    }

    /// End the span being written, if it has any words.
    fn flush(&mut self) {
        if !self.current.text.is_empty() {
            let look = Span { text: String::new(), link: None, ..self.current.clone() };
            self.spans.push(std::mem::replace(&mut self.current, look));
        }
    }
}

/// The first of `wanted` at or after `from`.
fn find(chars: &[char], from: usize, wanted: &[char]) -> Option<usize> {
    (from..chars.len()).find(|i| wanted.contains(&chars[*i]))
}

/// Whether `at` is past the end of a word: the line's end or a character that is not a letter or digit.
fn boundary_after(chars: &[char], at: usize) -> bool {
    chars.get(at).is_none_or(|c| !c.is_alphanumeric())
}

/// Whether `at` starts a word: the line's start or a character that is not a letter or digit.
fn boundary_before(chars: &[char], at: usize) -> bool {
    at == 0 || !chars[at - 1].is_alphanumeric()
}

/// The plain words of some spans, for an accessibility name.
pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|span| span.text.as_str()).collect()
}

/// The plain words of a whole document, block by block on lines of their own.
pub fn plain_document(blocks: &[Block]) -> String {
    let lines: Vec<String> = blocks
        .iter()
        .map(|block| match block {
            Block::Heading { spans, .. } | Block::Paragraph(spans) | Block::Quote(spans) => plain(spans),
            Block::Item { marker, spans, .. } => format!("{marker} {}", plain(spans)),
            Block::Code { text, .. } => text.clone(),
            Block::Rule => String::new(),
            Block::Table { header, rows } => std::iter::once(header).chain(rows.iter()).map(|row| row.iter().map(|cell| plain(cell)).collect::<Vec<_>>().join(" | ")).collect::<Vec<_>>().join("\n"),
        })
        .collect();
    lines.join("\n")
}

/// What happened to some markdown this frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MarkdownOutcome {
    /// The height it took.
    pub height: f32,
    /// A link that was pressed. It has already been opened.
    pub link: Option<String>,
}

/// A galley and where its links are, by character.
struct Text {
    galley: Arc<Galley>,
    at: Vec2,
    links: Vec<(Range<usize>, String)>,
}

/// One thing a document is drawn as, placed relative to the document's top left.
enum Piece {
    Text(Text),
    /// A carved well behind a code block.
    Well(Rect),
    /// A quote's bar, or a table's hairline.
    Line { from: Vec2, to: Vec2, width: f32, colour: Color32 },
}

/// A laid out document: what to draw and how tall it is.
pub struct Laid {
    pieces: Vec<Piece>,
    pub height: f32,
    words: String,
}

/// Markdown drawn as markdown.
pub struct Markdown<'a> {
    source: &'a str,
    style: Style,
    colour: Option<Color32>,
    code_colour: Option<Color32>,
    salt: Option<egui::Id>,
}

impl<'a> Markdown<'a> {
    /// Markdown in the chat's prose style.
    pub fn new(source: &'a str) -> Self {
        Self { source, style: Style::PROSE, colour: None, code_colour: None, salt: None }
    }

    /// The style of a paragraph; headings, code and lists are worked out from it.
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// The ink of a paragraph, when it is not the theme's `i700`.
    pub fn colour(mut self, colour: Color32) -> Self {
        self.colour = Some(colour);
        self
    }

    /// The ink of code inside a line, drawn with nothing behind it. When not given, code is in the chat's sky
    /// on its well. Unluminous's own chat sets it in the strongest ink (Sable `task-3790`).
    pub fn code_colour(mut self, colour: Color32) -> Self {
        self.code_colour = Some(colour);
        self
    }

    /// A name for the document's press area, when two documents can be in the same place.
    pub fn id_salt(mut self, salt: impl std::hash::Hash + std::fmt::Debug) -> Self {
        self.salt = Some(egui::Id::new(salt));
        self
    }

    /// Lay the document out at `width`, without drawing it.
    ///
    /// @param rux - for the painter and the theme
    /// @param width - the width it wraps at
    pub fn layout(&self, rux: &Rux<'_>, width: f32) -> Laid {
        let blocks = parse(self.source);
        let ink = self.colour.unwrap_or(rux.theme().ink.i700);
        let mut writer = Writer { rux, base: self.style, ink, code: self.code_colour, width: width.max(40.0), pieces: Vec::new(), y: 0.0 };
        for (index, block) in blocks.iter().enumerate() {
            if index > 0 {
                writer.y += match block {
                    Block::Heading { .. } => BLOCK_GAP + 6.0,
                    Block::Item { .. } if matches!(blocks[index - 1], Block::Item { .. }) => 3.0,
                    _ => BLOCK_GAP,
                };
            }
            writer.block(block);
        }
        Laid { pieces: writer.pieces, height: writer.y, words: plain_document(&blocks) }
    }

    /// How tall the document is at `width`.
    pub fn height(&self, rux: &Rux<'_>, width: f32) -> f32 {
        self.layout(rux, width).height
    }

    /// Draw the document from the top of `rect`, at its width.
    pub fn show(self, rux: &mut Rux<'_>, rect: Rect) -> MarkdownOutcome {
        let laid = self.layout(rux, rect.width());
        let salt = self.salt.unwrap_or_else(|| egui::Id::new(("rux-markdown", rect.min.x.to_bits(), rect.min.y.to_bits())));
        paint(rux, rect.min, &laid, salt)
    }
}

/// Paint a laid out document with its top left at `origin`, and follow a link that was pressed.
///
/// @param laid - what [`Markdown::layout`] answered
/// @param salt - the id of the document's press area
pub fn paint(rux: &mut Rux<'_>, origin: Pos2, laid: &Laid, salt: egui::Id) -> MarkdownOutcome {
    let area = Rect::from_min_size(origin, Vec2::new(laid.pieces.iter().map(piece_right).fold(0.0, f32::max), laid.height));
    let response = rux.ui.interact(area, rux.ui.id().with(salt), Sense::click());
    let words = laid.words.clone();
    response.widget_info(move || egui::WidgetInfo::labeled(egui::WidgetType::Label, true, words.clone()));
    let pointer = rux.pointer();
    let mut outcome = MarkdownOutcome { height: laid.height, link: None };
    for piece in &laid.pieces {
        match piece {
            Piece::Well(rect) => chat_well(rux, rect.translate(origin.to_vec2()), CODE_RADIUS),
            Piece::Line { from, to, width, colour } => {
                rux.ui.painter().line_segment([origin + *from, origin + *to], Stroke::new(*width, *colour));
            }
            Piece::Text(text) => {
                let at = origin + text.at;
                let link = pointer.and_then(|p| link_at(text, at, p));
                if link.is_some() {
                    rux.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    if response.clicked() {
                        outcome.link = link.clone();
                    }
                }
                rux.ui.painter().galley(at, text.galley.clone(), Color32::PLACEHOLDER);
            }
        }
    }
    if let Some(link) = &outcome.link {
        rux.ctx().open_url(egui::OpenUrl::new_tab(link));
    }
    outcome
}

/// The rightmost point a piece reaches, so the press area covers the document.
fn piece_right(piece: &Piece) -> f32 {
    match piece {
        Piece::Text(text) => text.at.x + text.galley.size().x,
        Piece::Well(rect) => rect.right(),
        Piece::Line { from, to, .. } => from.x.max(to.x),
    }
}

/// The link under `pointer` in a galley drawn at `at`.
fn link_at(text: &Text, at: Pos2, pointer: Pos2) -> Option<String> {
    if text.links.is_empty() || !Rect::from_min_size(at, text.galley.size()).contains(pointer) {
        return None;
    }
    let cursor = text.galley.cursor_from_pos(pointer - at);
    let index = cursor.index.0;
    text.links.iter().find(|(range, _)| range.contains(&index)).map(|(_, target)| target.clone())
}

/// Lays blocks out top to bottom, keeping where it has got to.
struct Writer<'r, 'a> {
    rux: &'r Rux<'a>,
    base: Style,
    ink: Color32,
    /// The ink of code inside a line, when it has no well behind it.
    code: Option<Color32>,
    width: f32,
    pieces: Vec<Piece>,
    y: f32,
}

impl Writer<'_, '_> {
    /// Lay one block out under the last one.
    fn block(&mut self, block: &Block) {
        let theme = self.rux.theme();
        match block {
            Block::Heading { level, spans } => {
                let size = match level {
                    1 => self.base.size + 5.0,
                    2 => self.base.size + 3.0,
                    3 => self.base.size + 1.0,
                    _ => self.base.size,
                };
                let style = self.base.at(size).semibold().leading(1.35);
                self.text_at(spans, style, theme.ink.i900, 0.0);
            }
            Block::Paragraph(spans) => self.text_at(spans, self.base, self.ink, 0.0),
            Block::Item { depth, marker, spans } => self.item(*depth, marker, spans),
            Block::Quote(spans) => {
                let top = self.y;
                self.text_at(spans, self.base, theme.ink.i500, QUOTE_INDENT);
                self.pieces.push(Piece::Line { from: Vec2::new(2.0, top + 2.0), to: Vec2::new(2.0, self.y - 2.0), width: 3.0, colour: theme.ink.i300 });
            }
            Block::Rule => {
                self.y += 4.0;
                self.pieces.push(Piece::Line { from: Vec2::new(0.0, self.y), to: Vec2::new(self.width, self.y), width: 1.0, colour: theme.interaction.hairline });
                self.y += 4.0;
            }
            Block::Code { text, .. } => self.code(text),
            Block::Table { header, rows } => self.table(header, rows),
        }
    }

    /// Lay spans out as wrapped text `indent` points in from the left.
    fn text_at(&mut self, spans: &[Span], style: Style, ink: Color32, indent: f32) {
        let text = self.galley(spans, style, ink, self.width - indent);
        let height = text.galley.size().y;
        self.pieces.push(Piece::Text(Text { at: Vec2::new(indent, self.y), ..text }));
        self.y += height;
    }

    /// A list item: its marker in the gutter of its depth, and its words beside it.
    fn item(&mut self, depth: usize, marker: &str, spans: &[Span]) {
        let theme = self.rux.theme();
        let indent = LIST_INDENT * (depth as f32 + 1.0);
        let marker_style = if marker == "•" { self.base } else { self.base.medium() };
        let mark = crate::text::layout(self.rux.painter(), marker_style, marker, theme.ink.i400);
        let mark_x = (indent - 6.0 - mark.size().x).max(LIST_INDENT * depth as f32);
        self.pieces.push(Piece::Text(Text { galley: mark, at: Vec2::new(mark_x, self.y), links: Vec::new() }));
        self.text_at(spans, self.base, self.ink, indent);
    }

    /// A fenced code block in a carved well, wrapped at the well's width.
    fn code(&mut self, text: &str) {
        let theme = self.rux.theme();
        let style = Style::mono((self.base.size - 1.0).max(9.0)).leading(1.5);
        let mut job = LayoutJob::single_section(text.to_owned(), style.format(theme.ink.i700));
        job.wrap = TextWrapping { max_width: self.width - CODE_PAD.x * 2.0, break_anywhere: true, ..Default::default() };
        let galley = self.rux.painter().layout_job(job);
        let well = Rect::from_min_size(Pos2::new(0.0, self.y), Vec2::new(self.width, galley.size().y + CODE_PAD.y * 2.0));
        self.pieces.push(Piece::Well(well));
        self.pieces.push(Piece::Text(Text { galley, at: Vec2::new(CODE_PAD.x, self.y + CODE_PAD.y), links: Vec::new() }));
        self.y = well.bottom();
    }

    /// A table: the header in the strong ink, a hairline under every row, columns shared out by what
    /// their widest cell wants.
    fn table(&mut self, header: &[Vec<Span>], rows: &[Vec<Vec<Span>>]) {
        let theme = self.rux.theme();
        let columns = std::iter::once(header).chain(rows.iter().map(Vec::as_slice)).map(<[Vec<Span>]>::len).max().unwrap_or(0);
        if columns == 0 {
            return;
        }
        let widths = self.column_widths(header, rows, columns);
        let head_style = self.base.semibold();
        self.row(header, &widths, head_style, theme.ink.i900);
        for row in rows {
            self.pieces.push(Piece::Line { from: Vec2::new(0.0, self.y), to: Vec2::new(widths.iter().sum(), self.y), width: 1.0, colour: theme.interaction.hairline });
            self.row(row, &widths, self.base, self.ink);
        }
    }

    /// How wide each column is: what its widest cell wants, shrunk together when the table is too wide.
    fn column_widths(&self, header: &[Vec<Span>], rows: &[Vec<Vec<Span>>], columns: usize) -> Vec<f32> {
        let mut wants = vec![0.0f32; columns];
        for row in std::iter::once(header).chain(rows.iter().map(Vec::as_slice)) {
            for (index, cell) in row.iter().enumerate() {
                let width = crate::text::measure(self.rux.painter(), self.base.semibold(), &plain(cell)).x + CELL_PAD.x * 2.0;
                wants[index] = wants[index].max(width.min(self.width));
            }
        }
        let total: f32 = wants.iter().sum();
        if total > self.width {
            let scale = self.width / total;
            wants.iter_mut().for_each(|w| *w *= scale);
        }
        wants
    }

    /// One table row, each cell wrapped to its column.
    fn row(&mut self, cells: &[Vec<Span>], widths: &[f32], style: Style, ink: Color32) {
        let mut x = 0.0;
        let mut tallest = 0.0f32;
        for (index, width) in widths.iter().enumerate() {
            let empty = Vec::new();
            let cell = cells.get(index).unwrap_or(&empty);
            let text = self.galley(cell, style, ink, width - CELL_PAD.x * 2.0);
            tallest = tallest.max(text.galley.size().y);
            self.pieces.push(Piece::Text(Text { at: Vec2::new(x + CELL_PAD.x, self.y + CELL_PAD.y), ..text }));
            x += width;
        }
        self.y += tallest + CELL_PAD.y * 2.0;
    }

    /// Lay spans out as one wrapped galley, with each span's look and where its links are.
    fn galley(&self, spans: &[Span], style: Style, ink: Color32, width: f32) -> Text {
        let theme = self.rux.theme();
        let mut job = LayoutJob::default();
        let mut links = Vec::new();
        let mut chars = 0;
        for span in spans {
            let mut format = match (span.code, span.bold) {
                (true, _) => Style::mono((style.size - 1.0).max(9.0)).format(self.code.unwrap_or(theme.chat.sky)),
                (false, true) => style.semibold().format(theme.ink.i900),
                (false, false) => style.format(ink),
            };
            format.line_height = style.line_height.map(|m| m * style.size);
            format.italics = span.italic;
            if span.code && self.code.is_none() {
                format.background = theme.chat.well;
            }
            if span.struck {
                format.strikethrough = Stroke::new(1.0, ink);
            }
            if let Some(target) = &span.link {
                format.color = theme.accent.blue;
                format.underline = Stroke::new(1.0, theme.accent.blue.gamma_multiply(0.6));
                let count = span.text.chars().count();
                links.push((chars..chars + count, target.clone()));
            }
            chars += span.text.chars().count();
            job.append(&span.text, 0.0, format);
        }
        job.wrap = TextWrapping::from_wrap_mode_and_width(egui::TextWrapMode::Wrap, width.max(20.0));
        Text { galley: self.rux.painter().layout_job(job), at: Vec2::ZERO, links }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(spans: &[Span]) -> Vec<(&str, bool, bool, bool)> {
        spans.iter().map(|s| (s.text.as_str(), s.bold, s.italic, s.code)).collect()
    }

    #[test]
    fn bold_italic_and_code_inside_a_line() {
        let spans = inline("I created **Dev Nightly** with `C:\\jason\\dev` and *no* logs");
        assert_eq!(words(&spans), vec![("I created ", false, false, false), ("Dev Nightly", true, false, false), (" with ", false, false, false), ("C:\\jason\\dev", false, false, true), (" and ", false, false, false), ("no", false, true, false), (" logs", false, false, false)]);
    }

    #[test]
    fn an_underscore_inside_a_word_is_not_a_mark() {
        let spans = inline("leave out __pycache__ and node_modules_cache");
        assert_eq!(plain(&spans), "leave out __pycache__ and node_modules_cache".replace("__pycache__", "pycache"));
        let spans = inline("the snake_case_name stays");
        assert_eq!(words(&spans), vec![("the snake_case_name stays", false, false, false)]);
    }

    #[test]
    fn a_link_keeps_its_target() {
        let spans = inline("see [the guide](https://example.com/a) now");
        assert_eq!(spans[1].text, "the guide");
        assert_eq!(spans[1].link.as_deref(), Some("https://example.com/a"));
        assert_eq!(spans[2].text, " now");
    }

    #[test]
    fn blocks_are_read_in_order() {
        let source = "# Plan\n\nI created the plan **Dev Nightly**.\n\n- **Backs up:** `C:\\jason\\dev`\n- **Leaves out:**\n  - Build output: `target`\n  - Tool caches\n1. first\n2) second\n\n```\ncargo build\n```\n\n> a quote\n\n---\n\n| Drive | Free |\n|---|---:|\n| F: | 5.7 TB |\n";
        let blocks = parse(source);
        assert!(matches!(&blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(&blocks[1], Block::Paragraph(_)));
        assert!(matches!(&blocks[2], Block::Item { depth: 0, marker, .. } if marker == "•"));
        assert!(matches!(&blocks[4], Block::Item { depth: 1, .. }));
        assert!(matches!(&blocks[6], Block::Item { marker, .. } if marker == "1."));
        assert!(matches!(&blocks[7], Block::Item { marker, .. } if marker == "2."));
        assert!(matches!(&blocks[8], Block::Code { text, .. } if text == "cargo build"));
        assert!(matches!(&blocks[9], Block::Quote(_)));
        assert!(matches!(&blocks[10], Block::Rule));
        assert!(matches!(&blocks[11], Block::Table { rows, .. } if rows.len() == 1));
        assert_eq!(blocks.len(), 12);
    }

    #[test]
    fn an_unclosed_fence_takes_the_rest() {
        let blocks = parse("text\n```rust\nfn main() {}\n");
        assert!(matches!(&blocks[1], Block::Code { language, text } if language == "rust" && text == "fn main() {}"));
    }

    #[test]
    fn plain_words_drop_the_marks() {
        assert_eq!(plain_document(&parse("I created **Dev Nightly**.\n\n- `a`")), "I created Dev Nightly.\n• a");
    }
}
