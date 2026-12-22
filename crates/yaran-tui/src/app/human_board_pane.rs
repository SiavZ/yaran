//! The parts of the human board pane that fold to the column's width: the tab
//! strip over the right column, and the rows a card takes in the list.
//!
//! The right column is a share of the terminal, so on a small screen it is a
//! dozen or two columns wide. Nothing here is dropped for want of width while
//! there is a row to put it on: tabs wrap onto further rows, and a card whose
//! title would be cut to a few letters wraps, with whose it is and its age
//! under it.

use ratatui::prelude::*;
use yaran_core::human_board::{
    Audience, Board, BoardSettings, Card, CardId, Priority, compact_age,
};

use super::components::ellipsis::ellipsize_spans;
use super::components::wrap_lines::display_width;
use super::components::wrap_styled_lines;
use super::human_board::{
    BoardRow, DONE_HEADING, Grouping, NO_CATEGORY_HEADING, RightTab, fit_width,
};
use super::{App, FocusPane};

/// The dot a board tab or row wears: red for a card waiting on a person,
/// green for something unread from another side.
const BOARD_DOT: &str = "\u{25cf}";
/// The title width a card keeps before its row shows the card's category, and
/// before a longer title wraps.
const TITLE_FLOOR: usize = 16;
/// The most rows a card's title wraps onto in a narrow column.
const TITLE_ROWS: usize = 2;

impl App {
    /// The right column's tab strip while the board is on: one tab per queue
    /// with how many of its cards wait on a person, then Changes with how many
    /// files changed. Tabs that do not fit beside each other wrap onto further
    /// rows, up to half of `area`; past that the strip scrolls to the current
    /// tab and marks the rows it leaves out. Publishes each drawn tab's rect
    /// for clicks; tabs on a row are separated by a divider cell with a space
    /// either side, so a click cannot land on the neighbour. Returns what is
    /// left of `area` under the strip.
    pub(super) fn render_right_tabs(&mut self, frame: &mut Frame<'_>, area: Rect) -> Rect {
        let tabs = self.right_column_tabs();

        // Where each tab goes: its row in the strip, its rect on the first one.
        let room = area.width.saturating_sub(1);
        let mut placed: Vec<(u16, Rect, Line<'static>)> = Vec::with_capacity(tabs.len());
        let (mut row, mut x, mut current_row) = (0u16, 0u16, 0u16);
        for tab in &tabs {
            let line = self.right_tab_line(tab, usize::from(room));
            let width = u16::try_from(line.width()).unwrap_or(u16::MAX).min(room);
            if x > 0 {
                x = x.saturating_add(3);
                if x.saturating_add(width) > room {
                    row += 1;
                    x = 0;
                }
            }
            if self.human_board.tab.as_ref() == Some(tab) {
                current_row = row;
            }
            placed.push((row, Rect::new(area.x + 1 + x, area.y, width, 1), line));
            x = x.saturating_add(width);
        }

        let rows = row + 1;
        let shown = rows.min((area.height / 2).max(1));
        let first = (current_row + 1).saturating_sub(shown);
        let [strip, body] =
            Layout::vertical([Constraint::Length(shown), Constraint::Min(1)]).areas(area);
        let buf = frame.buffer_mut();
        for position in strip.positions() {
            buf[position]
                .set_symbol(" ")
                .set_style(Style::default().bg(self.theme.app_bg));
        }
        for ((row, mut rect, line), tab) in placed.into_iter().zip(tabs) {
            if !(first..first + shown).contains(&row) {
                continue;
            }
            rect.y += row - first;
            if rect.x > area.x + 1 {
                buf[(rect.x - 2, rect.y)]
                    .set_symbol("\u{2502}")
                    .set_style(Style::default().fg(self.theme.border_normal));
            }
            line.render(rect, buf);
            self.mouse_layout.right_tabs.push((rect, tab));
        }
        // In the strip's own left margin, which no tab ever covers.
        let quiet = Style::default().fg(self.theme.hint_dim_desc_fg);
        if first > 0 {
            buf[(strip.x, strip.y)]
                .set_symbol("\u{2026}")
                .set_style(quiet);
        }
        if first + shown < rows {
            buf[(strip.x, strip.bottom() - 1)]
                .set_symbol("\u{2026}")
                .set_style(quiet);
        }
        body
    }

    /// One tab of the strip: its name, its count and its dots. A name wider
    /// than `room` is cut, never the count after it.
    fn right_tab_line(&self, tab: &RightTab, room: usize) -> Line<'static> {
        let attention = Style::default().fg(self.theme.session_attention);
        let quiet = Style::default().fg(self.theme.hint_dim_desc_fg);
        let changed_files = self.engine.unstaged_files.len() + self.engine.staged_files.len();
        let count = match (tab.audience(), self.human_board.readable()) {
            (Some(view), Some(board)) => {
                let waiting = board.waiting_count_in(&view);
                let news = board.news_count_in(&view);
                if waiting > 0 {
                    Some((waiting, attention))
                } else {
                    (news > 0).then_some((news, quiet))
                }
            }
            (Some(_), None) => None,
            (None, _) => (changed_files > 0).then_some((changed_files, quiet)),
        };
        // A red dot: a card here holds its poster up until a person answers.
        // A green one: something from another side nobody here has read.
        let (waits, unread) = tab
            .audience()
            .map_or((false, false), |view| self.board_queue_marks(&view));
        let mut marks = Vec::new();
        if let Some((count, style)) = count {
            marks.push(Span::styled(format!(" {count}"), style));
        }
        if waits || unread {
            marks.push(Span::raw(" "));
        }
        if waits {
            marks.push(Span::styled(BOARD_DOT, self.theme.diff_remove));
        }
        if unread {
            marks.push(Span::styled(BOARD_DOT, self.theme.diff_add));
        }

        let people = self
            .human_board
            .settings
            .as_ref()
            .map_or(&[][..], |settings| settings.people.as_slice());
        let marks_width: usize = marks.iter().map(Span::width).sum();
        let label = fit_width(&tab.label(people), room.saturating_sub(marks_width));
        let label_style = if self.human_board.tab.as_ref() == Some(tab) {
            self.theme
                .title_style((self.focus == FocusPane::Files).into())
                .add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
        } else {
            Style::default().fg(self.theme.title_normal)
        };
        marks.insert(0, Span::styled(label, label_style));
        Line::from(marks)
    }

    /// The screen rows one row of the board takes in a list `width` columns
    /// wide: one for a heading, one or more for a card.
    pub(super) fn board_row_lines(
        &self,
        board: &Board,
        row: &BoardRow,
        width: usize,
        now: jiff::Timestamp,
    ) -> Vec<Line<'static>> {
        match row {
            BoardRow::Heading { kind, count } => {
                let (label, tone) = match kind {
                    Some(kind) if kind.waits_on_human() => {
                        (kind.heading(), self.theme.session_attention)
                    }
                    Some(kind) => (kind.heading(), self.theme.help_section_header_fg),
                    None => (DONE_HEADING, self.theme.hint_dim_desc_fg),
                };
                vec![self.board_heading_line(label, tone, *count, width)]
            }
            BoardRow::CategoryHeading { category, count } => {
                let label = category.as_deref().unwrap_or(NO_CATEGORY_HEADING);
                let tone = self.theme.help_section_header_fg;
                vec![self.board_heading_line(label, tone, *count, width)]
            }
            BoardRow::Card { id, .. } => self.board_card_lines(board, id, width, now),
        }
    }

    /// A group heading of the board: its words, then its count in `tone`.
    fn board_heading_line(
        &self,
        label: &str,
        tone: Color,
        count: usize,
        width: usize,
    ) -> Line<'static> {
        let count = format!(" {count}");
        Line::from(vec![
            Span::styled(
                fit_width(
                    &format!(" {label}"),
                    width.saturating_sub(display_width(&count)),
                ),
                Style::default()
                    .fg(self.theme.help_section_header_fg)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(count, Style::default().fg(tone)),
        ])
    }

    /// A card in the list. One row, unless that would cut its title to less
    /// than [`TITLE_FLOOR`] columns: then the title wraps onto up to
    /// [`TITLE_ROWS`] rows, and whose the card is and its age close the last
    /// of them, or a row of their own when it has no room.
    fn board_card_lines(
        &self,
        board: &Board,
        id: &CardId,
        width: usize,
        now: jiff::Timestamp,
    ) -> Vec<Line<'static>> {
        let Some(card) = board.card(id) else {
            return Vec::new();
        };
        let dim = Style::default().fg(self.theme.hint_dim_desc_fg);
        let marker = self.board_card_marker(card);
        let indent = marker.width();
        let (reference_style, title_style) = if card.is_open() {
            (
                Style::default().fg(self.theme.branch_fg),
                Style::default().fg(self.theme.text_fg),
            )
        } else {
            (dim, dim)
        };
        let reference = match &card.ticket {
            Some(ticket) => format!("{ticket} "),
            None => format!("#{} ", card.id),
        };
        // How long since it was resolved for a done card, since it last
        // changed for an open one.
        let age = compact_age(card.resolved_at.unwrap_or(card.updated_at), now);
        // The age, a space and the dot.
        let age_width = display_width(&age) + 2;
        // Beside people's queues, the every-card view names whose each card is.
        let show_assignee = self.human_board.view() == Audience::Everyone
            && self
                .human_board
                .settings
                .as_ref()
                .is_some_and(BoardSettings::has_people);
        let who = card.assignee.as_deref().filter(|_| show_assignee);
        let who = who.map_or_default(|person| {
            let room = width.saturating_sub(age_width + 1);
            format!("{} ", fit_width(person, room))
        });

        let mut about = display_width(&who) + age_width;
        let title_room =
            |about: usize| width.saturating_sub(indent + display_width(&reference) + about + 1);
        // The category gives way before the title is cut short. The category
        // view names each card's kind there instead.
        let tag = match self.human_board.grouping {
            Grouping::Kind => card.category.as_deref(),
            Grouping::Category => Some(card.kind.as_str()),
        };
        let tag = tag
            .map(|tag| format!("{tag} "))
            .filter(|tag| title_room(about + display_width(tag)) >= TITLE_FLOOR)
            .unwrap_or_default();
        about += display_width(&tag);

        let room = title_room(about);
        let mut lines = if room < TITLE_FLOOR && display_width(&card.title) > room {
            let text = Line::from(vec![
                Span::styled(reference, reference_style),
                Span::styled(card.title.clone(), title_style),
            ]);
            wrap_to_rows(&text, width.saturating_sub(indent).max(1), TITLE_ROWS)
        } else {
            let title = fit_width(&card.title, room);
            vec![Line::from(vec![
                Span::styled(reference, reference_style),
                Span::styled(title, title_style),
            ])]
        };
        for (index, line) in lines.iter_mut().enumerate() {
            let lead = if index == 0 {
                marker.clone()
            } else {
                Span::raw(" ".repeat(indent))
            };
            line.spans.insert(0, lead);
        }

        if lines.last().map_or(0, Line::width) + 1 + about > width {
            lines.push(Line::default());
        }
        if let Some(last) = lines.last_mut() {
            let gap = width.saturating_sub(last.width() + about);
            last.spans.extend([
                Span::raw(" ".repeat(gap)),
                Span::styled(tag, dim),
                Span::styled(who, Style::default().fg(self.theme.hint_desc_fg)),
                Span::styled(age, dim),
                Span::raw(" "),
                self.board_card_dot(card),
            ]);
        }
        lines
    }

    /// What a card's row opens with. An open card wears its priority (nothing
    /// for the ordinary queue); a done card wears its tick instead.
    fn board_card_marker(&self, card: &Card) -> Span<'static> {
        let (marker, tone) = if card.is_open() {
            let tone = match card.priority {
                Priority::Critical => self.theme.status_error_fg,
                Priority::High => self.theme.warning_fg,
                Priority::Normal | Priority::Low => self.theme.hint_dim_desc_fg,
            };
            (card.priority.marker(), tone)
        } else {
            (" \u{2713}", self.theme.hint_dim_desc_fg)
        };
        Span::styled(format!("{marker} "), Style::default().fg(tone))
    }

    /// The card's own dot, at the right edge: red while it holds its poster
    /// up, green while it holds something unread.
    fn board_card_dot(&self, card: &Card) -> Span<'static> {
        if self.board_card_waits(card) {
            Span::styled(BOARD_DOT, self.theme.diff_remove)
        } else if self.board_card_unread(card) {
            Span::styled(BOARD_DOT, self.theme.diff_add)
        } else {
            Span::raw(" ")
        }
    }
}

/// `text` wrapped to `width`, cut with an ellipsis after `rows` rows.
fn wrap_to_rows(text: &Line<'_>, width: usize, rows: usize) -> Vec<Line<'static>> {
    let mut lines = wrap_styled_lines(std::slice::from_ref(text), width);
    if lines.len() > rows {
        lines.truncate(rows);
        if let Some(last) = lines.last_mut() {
            let mut spans = std::mem::take(&mut last.spans);
            let style = spans.last().map_or_default(|span| span.style);
            spans.push(Span::styled("\u{2026}", style));
            last.spans = ellipsize_spans(spans, u16::try_from(width).unwrap_or(u16::MAX));
        }
    }
    lines
}
