#[cfg(debug_assertions)]
use crate::src_code::span::FileId;
use crate::{
    SYNTAX_STYLE_ANSI,
    error::Severity,
    highlight::{
        TokenHighlight as _,
        style::{Color, Style, StyleWrapper as _},
        write_highlight,
    },
    lex::token::TokenKind,
    src_code::{
        code::{LineContentSpans, SourceCode},
        map::SourceMap,
        span::{RelSpan, Span, usize_to_uspan, uspan_to_usize},
    },
};
use std::{
    collections::VecDeque,
    fmt::{self, Write},
    range::Range,
};

const LINE_PRELUDE_STYLE: Style = Style::new().foreground(Color::BrightBlue).bold(true);

/// WIP
pub mod helpers {
    use super::*;

    struct Indented<'buf> {
        buf: &'buf mut (dyn 'buf + fmt::Write),
        on_newline: bool,
        max_linenum_width: usize,
        /// Memory across lines
        style: Style,
        unfinished_ansi: String,
    }

    impl<'buf> Indented<'buf> {
        fn wrap<'slot, 'fmt>(
            f: &'fmt mut fmt::Formatter<'_>,
            slot: &'slot mut Option<Self>,
            max_linenum_width: usize,
        ) -> fmt::Formatter<'slot>
        where
            'fmt: 'buf + 'slot,
        {
            fmt::FormattingOptions::new()
                .alternate(f.alternate()) // <- the only option that's important in this situation
                .create_formatter(slot.insert(Self {
                    buf: f,
                    on_newline: true,
                    max_linenum_width,
                    style: Style::new(),
                    unfinished_ansi: String::new(),
                }))
        }

        fn write_prelude(&mut self) -> fmt::Result {
            let max_linenum_width = self.max_linenum_width;
            write!(
                self.buf,
                "{}{:>max_linenum_width$} |{}{}  ",
                LINE_PRELUDE_STYLE.begin(),
                "",
                LINE_PRELUDE_STYLE.end(),
                self.style.begin(),
            )
        }
    }

    impl Write for Indented<'_> {
        fn write_str(&mut self, s: &str) -> fmt::Result {
            for line in s.split_inclusive('\n') {
                if self.on_newline {
                    self.write_prelude()?;
                    self.unfinished_ansi.clear();
                }
                self.on_newline = line.ends_with('\n');
                self.buf.write_str(line)?;
                self.unfinished_ansi.push_str(
                    line.find(|c| !matches!(c, '\x1b' | '[' | '0'..='9' | ';' | 'm'))
                        .map_or(line, |len| &line[..len]),
                );
            }
            Ok(())
        }

        fn write_char(&mut self, c: char) -> fmt::Result {
            if self.on_newline {
                self.write_prelude()?;
                self.unfinished_ansi.clear();
            }
            self.on_newline = c == '\n';
            self.buf.write_char(c)?;

            if c == '\x1b' {
                self.unfinished_ansi.clear();
                self.unfinished_ansi.push(c);
            } else if !self.unfinished_ansi.is_empty() {
                if matches!(c, '\x1b' | '[' | '0'..='9' | ';' | 'm') {
                    self.unfinished_ansi.push(c);
                    if c == 'm' {
                        if let Ok(style) = self.unfinished_ansi.parse::<Style>() {
                            self.style |= style;
                        }
                        self.unfinished_ansi.clear();
                    }
                } else {
                    self.unfinished_ansi.clear();
                }
            }
            Ok(())
        }
    }
}
// use helpers::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MessageStyle {
    pub style: Style,
    pub underline: char,
}

impl Severity {
    const INFO_STYLE: MessageStyle = MessageStyle {
        style: Style::new().foreground(Color::BrightBlue).bold(true),
        underline: '-',
    };

    const SUGGESTION_STYLE: MessageStyle = MessageStyle {
        style: Style::new().foreground(Color::BrightGreen).bold(true),
        underline: '+',
    };

    const WARNING_STYLE: MessageStyle = MessageStyle {
        style: Style::new().foreground(Color::Yellow).bold(true),
        underline: '~',
    };

    const ERROR_STYLE: MessageStyle = MessageStyle {
        style: Style::new().foreground(Color::BrightRed).bold(true),
        underline: '^',
    };

    pub const fn style(self) -> MessageStyle {
        match self {
            Self::Info => Self::INFO_STYLE,
            Self::Suggestion => Self::SUGGESTION_STYLE,
            Self::Warning => Self::WARNING_STYLE,
            Self::Error => Self::ERROR_STYLE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum CodeDelta<T> {
    #[default]
    None,
    Remove,
    Insert(T),
    Replace(T),
}

impl<T> CodeDelta<T> {
    const INSERT_STYLE: MessageStyle = MessageStyle {
        style: Style::new().foreground(Color::BrightGreen).bold(true),
        underline: '+',
    };

    const REMOVE_STYLE: MessageStyle = MessageStyle {
        style: Style::new().foreground(Color::BrightRed).bold(true),
        underline: '~',
    };
}

#[derive(Debug, Clone, PartialEq)]
pub struct CodeRef<T> {
    pub kind: Severity,
    pub span: Span,
    pub msg: T,
}

impl<T> CodeRef<T> {
    pub const fn new(kind: Severity, span: Span, msg: T) -> Self {
        Self { kind, span, msg }
    }
}

pub trait CodeReference {
    fn kind(&self) -> &Severity;
    fn span(&self) -> &Span;
    fn msg(&self) -> &dyn std::fmt::Display;
}

impl<T: ?Sized + CodeReference> CodeReference for &T {
    fn kind(&self) -> &Severity {
        (*self).kind()
    }

    fn span(&self) -> &Span {
        (*self).span()
    }

    fn msg(&self) -> &dyn std::fmt::Display {
        (*self).msg()
    }
}

impl<T: ?Sized + CodeReference> CodeReference for Box<T> {
    fn kind(&self) -> &Severity {
        (**self).kind()
    }

    fn span(&self) -> &Span {
        (**self).span()
    }

    fn msg(&self) -> &dyn std::fmt::Display {
        (**self).msg()
    }
}

impl<T: std::fmt::Display> CodeReference for CodeRef<T> {
    fn kind(&self) -> &Severity {
        &self.kind
    }

    fn span(&self) -> &Span {
        &self.span
    }

    fn msg(&self) -> &dyn std::fmt::Display {
        &self.msg
    }
}

pub fn render_code_refs<I>(
    source: &SourceMap,
    refs: I,
    f: &mut std::fmt::Formatter<'_>,
) -> std::fmt::Result
where
    I: IntoIterator<Item: CodeReference>,
{
    CodeRefs::new(source, refs).render(f)
}

struct CodeRefsQueue<T> {
    deferred: VecDeque<T>,
    upcoming: VecDeque<T>,
}

struct CodeRefs<'src, T> {
    source: &'src SourceMap,
    q: CodeRefsQueue<T>,
}

impl<'src, T: CodeReference> CodeRefs<'src, T> {
    fn new<I>(source: &'src SourceMap, refs: I) -> Self
    where
        I: IntoIterator<Item = T>,
    {
        let mut refs = Vec::from_iter(refs);

        refs.sort_unstable_by(|a, b| {
            a.span()
                .partial_cmp(b.span()) // returns None if there is overlap
                .unwrap_or_else(|| {
                    // overlap case: we want to maximize the number of spans packed into one group,
                    // since that should (I think) minimize the overall number of groups without exceeding sorting-algorithm complexity.
                    //
                    // look, this is literally the set cover problem, ok?
                    // I don't want the compiler chugging along for 20 minutes just to minimize the number of separate underline groups.

                    // where there is overlap, order by earliest end, then earliest start.
                    // by preferring the earliest end first, there's a greater chance of fitting more non-overlapping spans after.
                    //
                    // since spans that end earlier are ordered earlier, any spans that could fill the gap would have already come first.
                    // so, if two spans have the same end, prefer to order the one that starts earlier ahead of the one that starts later.
                    // that way, the larger one can fill the gap.
                    //
                    // if everything else is equal, order the most important message first.
                    // note: `a.kind` and `b.kind` are swapped, since they should be in *descending* order of importance
                    let x = (a.span().end, a.span().start, b.kind());
                    let y = (b.span().end, b.span().start, a.kind());
                    x.cmp(&y)
                })
        });

        Self {
            source,
            q: CodeRefsQueue {
                deferred: VecDeque::from(refs),
                upcoming: VecDeque::new(),
            },
        }
    }

    fn render(&mut self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut has_prev = false;
        while !(self.q.deferred.is_empty() && self.q.upcoming.is_empty()) {
            std::mem::swap(&mut self.q.upcoming, &mut self.q.deferred);
            while let Some(mut group) = CodeRefsGroup::new(self) {
                if has_prev {
                    writeln!(f)?;
                    writeln!(f)?;
                } else {
                    has_prev = true;
                }
                group.render(f)?;
            }
        }
        Ok(())
    }
}

// TODO: change to use tokens so we can get highlighting
struct CodeRefsGroup<'src, 'outer, T> {
    q: &'outer mut CodeRefsQueue<T>,
    prev_span: Option<Span>,
    #[cfg(debug_assertions)]
    file: FileId,
    curr_file: &'src SourceCode,
    lines: std::iter::Enumerate<std::iter::Chain<LineContentSpans<'src>, std::iter::Once<RelSpan>>>,
}

impl<'src, 'outer, T: CodeReference> CodeRefsGroup<'src, 'outer, T> {
    fn new(outer: &'outer mut CodeRefs<'src, T>) -> Option<Self> {
        if let Some(first) = outer.q.upcoming.front() {
            let file = first.span().file;
            let curr_file = &outer.source[file];
            Some(Self {
                q: &mut outer.q,
                prev_span: None,
                lines: curr_file
                    .line_content_spans()
                    .chain(std::iter::once(RelSpan({
                        let len = usize_to_uspan(curr_file.content().len());
                        Range {
                            start: len,
                            end: len,
                        }
                    })))
                    .enumerate(),
                #[cfg(debug_assertions)]
                file,
                curr_file,
            })
        } else {
            None
        }
    }

    fn peek(&mut self) -> Option<&T> {
        while let Some(item) = self.q.upcoming.front().filter(|item| {
            self.prev_span
                .is_none_or(|prev| prev.file != item.span().file)
        }) {
            if self.prev_span.is_some_and(|prev| {
                // note: multiline should only defer if there was a previous span!
                item.span().start < prev.end || self.curr_file[item.span().rel].contains('\n')
            }) {
                self.q.deferred.push_back(
                    self.q
                        .upcoming
                        .pop_front()
                        .expect("guarded by loop condition"),
                );
            } else {
                return Some(item);
            }
        }
        None
    }

    fn next(&mut self) -> Option<T> {
        while let Some(item) = self.q.upcoming.pop_front_if(|item| {
            self.prev_span
                .is_none_or(|prev| prev.file != item.span().file)
        }) {
            if self.prev_span.is_some_and(|prev| {
                // note: multiline should only defer if there was a previous span!
                item.span().start < prev.end || self.curr_file[item.span().rel].contains('\n')
            }) {
                self.q.deferred.push_back(item);
            } else {
                return Some(item);
            }
        }
        None
    }

    fn fmt_source_line(
        &mut self,
        line_span: RelSpan,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        // the first and last tokens might contain a newline
        let mut syns = self
            .curr_file
            .highlight_tokens()
            .filter_map(|(x, y)| y.map(|y| (x, y)))
            .peekable();
        let mut span_tokens = self
            .curr_file
            .tokens()
            .lines(self.curr_file)
            .overlapping(line_span)
            .map(|(span, kind)| {
                let lex = &self.curr_file[span];
                while syns.next_if(|((x, _), _)| x.end <= span.start).is_some() {}
                let syn = syns.next_if(|((x, _), _)| x.overlaps(span)).map(|(_, x)| x);
                (lex, kind, syn)
            })
            .collect::<VecDeque<_>>();
        // remove trailing whitespace
        let trailing_whitespace = span_tokens
            .iter()
            .rev()
            .take_while(|&(_, kind, _)| matches!(kind, TokenKind::WSpace))
            .count();
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "trailing_whitespace is a subset of line_tokens"
        )]
        span_tokens.truncate(span_tokens.len() - trailing_whitespace);
        let first = span_tokens.pop_front();
        let last = span_tokens.pop_back();
        let line_tokens = first
            .into_iter()
            .map(|(lex, kind, syn)|{
                #[expect(
                    clippy::string_slice,
                    reason = "rfind should return a valid index"
                )]
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "`i` is the position of this character, so adding that char's length is at most the length of `lex`"
                )]
                let lex = lex.rfind('\n').map_or(lex, |i| &lex[i + '\n'.len_utf8()..]);
                (lex, kind, syn)
            })
            .chain(span_tokens)
            .chain(last.into_iter().map(|(lex, kind, syn)| {
                #[expect(
                    clippy::string_slice,
                    reason = "find should return a valid index"
                )]
                let lex = lex.find('\n').map_or(lex, |i| &lex[..i]).trim_suffix('\r');
                (lex, kind, syn)
            }))
            .filter(|(lex, _, _)| !lex.is_empty())
            .inspect(|(lex, _, _)| {
                debug_assert!(
                    !lex.contains(['\n', '\r']),
                    "should have no linebreaks\n token: {lex:?}"
                );
            })
            .map(|(lex, kind, syn)| syn.map_or_else(|| (lex, kind).get_syntax(), |syn| (lex, syn)));
        write_highlight(line_tokens, f, &*SYNTAX_STYLE_ANSI.read())
    }

    fn render(&mut self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let max_linenum = self.curr_file.line_lens().len();
        let max_linenum_width = max_linenum.to_string().len();
        write!(
            f,
            "{}{:>max_linenum_width$} |  ",
            LINE_PRELUDE_STYLE.begin(),
            ""
        )?;
        let mut curr_line = None;
        let mut msg_acc: Vec<T> = Vec::new();
        while let Some(item) = self.next() {
            let prev_end = self.prev_span.map_or(0, |prev| {
                debug_assert_eq!(
                    prev.file,
                    item.span().file,
                    "different files should be handled in different loops"
                );
                prev.end
            });

            debug_assert!(
                prev_end <= item.span().start,
                "non-overlapping previous element should end before the next one starts\n prev: {:?}\n curr: {:?}",
                self.prev_span
                    .expect("item.span.start can't be less than 0, so prev must have been Some"),
                item.span(),
            );

            let mut sep = RelSpan(Range {
                start: prev_end,
                end: item.span().start,
            });

            let mut skipped_lines = self.curr_file[sep].matches('\n');
            if skipped_lines.next().is_some() || self.prev_span.is_none() {
                // at least one line skipped
                if skipped_lines.next().is_some() {
                    // at least two lines skipped
                    // multiple: skip lines with "..."
                    for _ in self.curr_file[sep]
                        .matches('\n')
                        .skip(self.prev_span.is_some().into())
                    {
                        _ = self
                            .lines
                            .next()
                            .expect("should have at least as many lines as newline characters");
                    }
                    if self.prev_span.is_some() {
                        writeln!(
                            f,
                            "\n{}{:^max_linenum_width$}",
                            LINE_PRELUDE_STYLE.begin(),
                            "..."
                        )?;
                    }
                } else {
                    // one: print the next line
                }
                if let Some(last_linebreak) = self.curr_file[sep].rfind('\n') {
                    // truncate to start of line
                    #[expect(
                        clippy::arithmetic_side_effects,
                        reason = "by finding the position of a character, it is guaranteed that position + the character's lenth will fit in usize"
                    )]
                    (sep.0.start += usize_to_uspan(last_linebreak + '\n'.len_utf8()));
                }
                let (i, line_span) = self.lines.next().unwrap_or_else(|| {
                    panic!(
                        "error exceeds document linecount\
                        \n document: 0..{}\
                        \n error: {sep:?}",
                        self.curr_file.len()
                    )
                });
                curr_line = Some(line_span);
                debug_assert_eq!(
                    i,
                    self.curr_file
                        .line_index(line_span.start)
                        .map(uspan_to_usize)
                        .expect("line_span should be a valid span in curr_file"),
                    "lines should accurately count the line number"
                );
                debug_assert_eq!(
                    i,
                    self.curr_file
                        .line_index(item.span().start)
                        .map(uspan_to_usize)
                        .expect("item should be a valid span in curr_file"),
                    "incorrect line number for item"
                );
                // print the linenumber
                write!(
                    f,
                    "\n{}{:>max_linenum_width$} |{}  ",
                    LINE_PRELUDE_STYLE.begin(),
                    i.strict_add(1),
                    LINE_PRELUDE_STYLE.end(),
                )?;
                self.fmt_source_line(line_span, f)?;
                write!(
                    f,
                    "\n{}{:>max_linenum_width$} |{}  ",
                    LINE_PRELUDE_STYLE.begin(),
                    "",
                    LINE_PRELUDE_STYLE.end(),
                )?;
            } else {
                // none: still on the same line
            }

            let curr_line = curr_line.expect("should have updated line at least once by now");
            let msg_style = item.kind().style();
            self.prev_span = Some(*item.span());

            write!(f, "{:>1$}", "", self.curr_file[sep].chars().count())?;
            std::fmt::Display::fmt(&msg_style.style.begin(), f)?;
            let underline = msg_style.underline;
            #[cfg(debug_assertions)]
            debug_assert_eq!(item.span().file, self.file, "should be from the same file");
            for _ in self.curr_file[item.span().rel].chars() {
                // TODO: multiline
                f.write_char(underline)?;
            }
            // final marking on this line
            if self
                .peek()
                .is_none_or(|next| next.span().start >= curr_line.end)
            {
                write!(f, " {}", item.msg())?;
                while let Some(item) = msg_acc.pop() {
                    let mut tail = true;
                    for _ in 0..2 {
                        write!(
                            f,
                            "\n{}{:>max_linenum_width$} |  ",
                            LINE_PRELUDE_STYLE.begin(),
                            ""
                        )?;
                        let mut prev = curr_line.start;
                        for (item, use_bar) in msg_acc
                            .iter()
                            .map(|x| (x, true))
                            .chain(std::iter::once_with(|| (&item, std::mem::take(&mut tail))))
                        {
                            let span = item.span();
                            let pos = span.start;
                            debug_assert!(pos >= prev, "should visit spans in order");
                            #[expect(
                                clippy::arithmetic_side_effects,
                                reason = "`pos >= prev` implies `pos - prev` will never underflow"
                            )]
                            let offset = uspan_to_usize(pos - prev);
                            debug_assert!(!span.is_empty(), "span should be non-empty");
                            #[expect(
                                clippy::arithmetic_side_effects,
                                reason = "pos + 1 is at most span.end"
                            )]
                            (prev = pos + 1); // +1 for the `|`
                            write!(f, "{:>offset$}", "")?;
                            if use_bar {
                                f.write_char('|')?;
                            } else {
                                std::fmt::Display::fmt(item.msg(), f)?;
                            }
                        }
                    }
                }
            } else {
                msg_acc.push(item);
            }
            std::fmt::Display::fmt(&msg_style.style.end(), f)?;
        }
        write!(
            f,
            "\n{}{:>max_linenum_width$} |\x1b[0m",
            LINE_PRELUDE_STYLE.begin(),
            ""
        )
    }
}
