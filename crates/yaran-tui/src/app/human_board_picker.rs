//! The human board's picker: one list dialog for three questions. Whose queue
//! a task card goes to (the card dialog's Assign), what a card is filed under
//! (`board-card-category` in the palette), and which category the board pane
//! shows alone (`filter-board-by-category`). Leaving it without a choice puts
//! back whatever it was opened over. The pane's other view switch, grouping
//! by category (`toggle-board-category-view`), lives here beside the filter.

use ratatui::prelude::*;
use ratatui::widgets::{ListItem, Paragraph};
use yaran_core::human_board::Card;
use yaran_core::human_board::category::category_matches;
use yaran_core::human_board::same_person;

use super::components::{Hint, PickerList, modal_hint_line};
use super::human_board::{BoardJob, Grouping};
use super::human_board_dialog::PAD;
use super::render::centered_rect_exact;
use super::{Action, App, BoardPickerPrompt, OverlayMouseLayout, PromptState};

/// What the picker is choosing.
#[derive(Clone, Debug)]
pub(crate) enum BoardPick {
    /// The queue this task card goes to.
    Assignee(Box<Card>),
    /// The category this card is filed under.
    Category(Box<Card>),
    /// The category the board pane shows alone.
    Filter,
}

impl BoardPick {
    fn title(&self) -> String {
        match self {
            Self::Assignee(card) => format!("Assign card {}", card.label()),
            Self::Category(card) => format!("File card {} under", card.label()),
            Self::Filter => "Show the board's cards filed under".to_string(),
        }
    }

    /// A row's words. `None` is the Unassigned queue, no category, or every
    /// category.
    fn row_name(&self, choice: Option<&str>) -> String {
        choice.map_or_else(
            || {
                match self {
                    Self::Assignee(_) => "Unassigned",
                    Self::Category(_) => "No category",
                    Self::Filter => "Every category",
                }
                .to_string()
            },
            str::to_string,
        )
    }

    /// The Confirm key's word in the key line.
    fn verb(&self) -> &'static str {
        match self {
            Self::Assignee(_) => "assign",
            Self::Category(_) => "file",
            Self::Filter => "show",
        }
    }

    /// Whether `choice` is what holds now: the card's queue or category, or
    /// the pane's filter (`filter`).
    fn is_current(&self, choice: Option<&str>, filter: Option<&str>) -> bool {
        match self {
            Self::Assignee(card) => match (card.assignee.as_deref(), choice) {
                (Some(now), Some(choice)) => same_person(now, choice),
                (None, None) => true,
                _ => false,
            },
            Self::Category(card) => category_matches(card.category.as_deref(), choice),
            Self::Filter => category_matches(filter, choice),
        }
    }

    /// The note on the row that holds now.
    fn current_note(&self) -> &'static str {
        match self {
            Self::Assignee(_) => "has it now",
            Self::Category(_) => "filed here now",
            Self::Filter => "showing now",
        }
    }
}

/// A queue in a sentence: `Sam's queue`, or `the Unassigned queue`.
pub(crate) fn queue_words(person: Option<&str>) -> String {
    person.map_or_else(
        || "the Unassigned queue".to_string(),
        |person| format!("{person}'s queue"),
    )
}

/// A card's category in a sentence: `filed under Finance`, or `without a
/// category`.
pub(crate) fn filed_words(category: Option<&str>) -> String {
    category.map_or_else(
        || "without a category".to_string(),
        |category| format!("filed under {category}"),
    )
}

/// What the status line says once a card has moved to `person`'s queue.
pub(crate) fn moved_words(label: &str, person: Option<&str>) -> String {
    match person {
        Some(person) => format!(
            "Card {label} is now in {person}'s queue; it shows on their tab and reaches them \
             with the board."
        ),
        None => format!(
            "Card {label} is now in the Unassigned queue; it shows on the Unassigned tab until \
             someone takes it."
        ),
    }
}

/// What the status line says once a card's category has changed.
pub(crate) fn refiled_words(label: &str, category: Option<&str>) -> String {
    match category {
        Some(category) => {
            format!("Card {label} is now filed under {category}; its row on the board says so.")
        }
        None => format!("Card {label} is no longer filed under a category."),
    }
}

impl App {
    /// The card dialog's Assign: open the picker of queues over the dialog.
    /// Leaving the picker without a choice brings the dialog back as it was.
    pub(crate) fn assign_board_card_from_dialog(&mut self) {
        let PromptState::HumanBoardCard { card, .. } = &self.prompt else {
            return;
        };
        if !self.board_card_assignable(card) {
            self.set_info(
                "Only an open task can be handed to someone else's queue; news, validations and \
                 confirmations stay with whoever they were posted for.",
            );
            return;
        }
        let card = card.clone();
        let mut choices: Vec<Option<String>> = self
            .human_board
            .settings
            .as_ref()
            .map_or_default(|settings| settings.people.iter().cloned().map(Some).collect());
        choices.push(None);
        self.open_board_picker(BoardPick::Assignee(card), choices);
    }

    /// `board-card-category`: open the picker of categories for the board's
    /// selected card.
    pub(crate) fn open_board_category_picker(&mut self) {
        let Some(categories) = self.board_categories() else {
            return;
        };
        let Some(card) = self.human_board.selected_card().cloned() else {
            self.set_info("Select a card on the board first; its category is what this changes.");
            return;
        };
        if !card.is_open() {
            self.set_info(format!(
                "Card {} is done; reopen it to change its category.",
                card.label()
            ));
            return;
        }
        let mut choices: Vec<Option<String>> = categories.into_iter().map(Some).collect();
        choices.push(None);
        self.open_board_picker(BoardPick::Category(Box::new(card)), choices);
    }

    /// `filter-board-by-category`: open the picker of categories the board
    /// pane can show alone.
    pub(crate) fn open_board_filter_picker(&mut self) {
        let Some(categories) = self.board_categories() else {
            return;
        };
        let choices = std::iter::once(None)
            .chain(categories.into_iter().map(Some))
            .collect();
        self.open_board_picker(BoardPick::Filter, choices);
    }

    /// The board's configured categories, or `None` after saying why there
    /// is nothing to pick from.
    fn board_categories(&mut self) -> Option<Vec<String>> {
        if self.board_hidden_said() {
            return None;
        }
        let categories = self
            .human_board
            .settings
            .as_ref()
            .map_or_default(|settings| settings.categories.clone());
        if categories.is_empty() {
            self.set_info(
                "This board has no categories; list them under [board] categories in \
                 config.toml to file cards and filter the board by them.",
            );
            return None;
        }
        Some(categories)
    }

    /// Open the picker over whatever is on screen, on the first row that is
    /// not what holds now (for the filter, on the row that does).
    fn open_board_picker(&mut self, pick: BoardPick, choices: Vec<Option<String>>) {
        let filter = self.human_board.category.as_deref();
        let selected = if matches!(pick, BoardPick::Filter) {
            choices
                .iter()
                .position(|choice| pick.is_current(choice.as_deref(), filter))
        } else {
            choices
                .iter()
                .position(|choice| !pick.is_current(choice.as_deref(), filter))
        }
        .unwrap_or(0);
        let back = std::mem::replace(&mut self.prompt, PromptState::None);
        self.prompt = PromptState::BoardPicker(BoardPickerPrompt {
            pick,
            choices,
            selected,
            back: Box::new(back),
        });
        self.mark_frame_dirty();
    }

    /// The picker's choice: move the card, file it, or filter the pane.
    pub(crate) fn pick_from_board_picker(&mut self) {
        let PromptState::BoardPicker(picker) = &self.prompt else {
            return;
        };
        let Some(choice) = picker.choices.get(picker.selected).cloned() else {
            return;
        };
        let already = picker
            .pick
            .is_current(choice.as_deref(), self.human_board.category.as_deref());
        let job = match &picker.pick {
            BoardPick::Assignee(card) => {
                if already {
                    self.set_info(format!(
                        "Card {} is already in {}; pick another queue, or leave the picker to \
                         keep it there.",
                        card.label(),
                        queue_words(choice.as_deref())
                    ));
                    return;
                }
                BoardJob::Assign {
                    id: card.id.clone(),
                    label: card.label(),
                    person: choice,
                    by: self
                        .human_board
                        .settings
                        .as_ref()
                        .and_then(|settings| settings.me.clone()),
                }
            }
            BoardPick::Category(card) => {
                if already {
                    self.set_info(format!(
                        "Card {} is already {}; pick another category, or leave the picker to \
                         keep it.",
                        card.label(),
                        filed_words(choice.as_deref())
                    ));
                    return;
                }
                BoardJob::Category {
                    id: card.id.clone(),
                    label: card.label(),
                    category: choice,
                }
            }
            BoardPick::Filter => {
                self.prompt = PromptState::None;
                self.filter_board(choice);
                return;
            }
        };
        if self.dispatch_board_job(job) {
            self.prompt = PromptState::None;
        }
    }

    /// Show only `category` on the board pane (`None`: every category), and
    /// say so: the change lands on a small title, and the tab counts it
    /// leaves alone could otherwise read as wrong.
    fn filter_board(&mut self, category: Option<String>) {
        let already = category_matches(self.human_board.category.as_deref(), category.as_deref());
        let palette = self.bindings.label_for(Action::OpenPalette);
        let words = match (&category, already) {
            (Some(category), false) => format!(
                "The board now shows only the cards filed under {category}; the tab counts still \
                 count every card in each queue. Run filter-board-by-category from the palette \
                 ({palette}) and pick Every category to see them all again."
            ),
            (Some(category), true) => format!(
                "The board already shows only the cards filed under {category}; nothing changed."
            ),
            (None, false) => "The board shows the cards of every category again.".to_string(),
            (None, true) => {
                "The board already shows the cards of every category; nothing changed.".to_string()
            }
        };
        self.human_board.set_category(category);
        self.set_info(words);
        self.mark_frame_dirty();
    }

    /// Whether the board is hidden, after saying so.
    fn board_hidden_said(&mut self) -> bool {
        if self.engine.config.ui.human_board {
            return false;
        }
        let palette = self.bindings.label_for(Action::OpenPalette);
        self.set_info(format!(
            "The human board is hidden; run toggle-human-board from the palette ({palette}) to \
             show it first."
        ));
        true
    }

    /// `toggle-board-category-view`: group the board pane's open cards under a
    /// heading per category, or per kind again. Said out loud, because the
    /// rows only reshuffle and the kind moves to where the category was.
    pub(crate) fn toggle_board_category_view(&mut self) {
        if self.board_hidden_said() {
            return;
        }
        let palette = self.bindings.label_for(Action::OpenPalette);
        let words = match self.human_board.grouping {
            Grouping::Kind => {
                self.human_board.set_grouping(Grouping::Category);
                format!(
                    "The board now groups its open cards by category, with the cards of no \
                     category last, and each card names its kind. Run toggle-board-category-view \
                     from the palette ({palette}) to group them by kind again."
                )
            }
            Grouping::Category => {
                self.human_board.set_grouping(Grouping::Kind);
                "The board groups its open cards by kind again, and each card names its category."
                    .to_string()
            }
        };
        self.set_info(words);
        self.mark_frame_dirty();
    }

    /// Leave the picker without a choice: what it was opened over comes back.
    pub(crate) fn leave_board_picker(&mut self) {
        let prompt = std::mem::replace(&mut self.prompt, PromptState::None);
        if let PromptState::BoardPicker(picker) = prompt {
            self.prompt = *picker.back;
        } else {
            self.prompt = prompt;
        }
        self.mark_frame_dirty();
    }

    /// The picker: one row per choice, the one that holds now marked.
    pub(super) fn render_board_picker_prompt(&mut self, frame: &mut Frame<'_>) {
        let PromptState::BoardPicker(picker) = &self.prompt else {
            return;
        };
        let pick = picker.pick.clone();
        let choices = picker.choices.clone();
        let selected = picker.selected;
        let filter = self.human_board.category.clone();
        let me = self
            .human_board
            .settings
            .as_ref()
            .and_then(|settings| settings.me.clone());
        self.render_dim_overlay(frame);
        let width = 64.min(frame.area().width.max(1));
        let height = u16::try_from(choices.len().max(1) + 5)
            .unwrap_or(u16::MAX)
            .min(frame.area().height.max(1));
        let area = centered_rect_exact(width, height, frame.area());
        self.clear_overlay_area(frame, area);
        let move_up = self.bindings.label_for(Action::MoveUp);
        let move_down = self.bindings.label_for(Action::MoveDown);
        let confirm = self.bindings.label_for(Action::Confirm);
        let close = self.bindings.label_for(Action::CloseOverlay);
        let hints = modal_hint_line(
            &self.theme,
            &[
                Hint::key(move_down, "down"),
                Hint::key(move_up, "up"),
                Hint::key(confirm, pick.verb()),
                Hint::key(close, "back").pinned(),
            ],
            width.saturating_sub(2 + 2 * PAD),
        );
        let title = pick.title();
        let block = self.themed_overlay_block(&title);
        let inner = block.inner(area);
        block.render(area, frame.buffer_mut());
        let content = Rect::new(
            inner.x + PAD,
            inner.y + 1,
            inner.width.saturating_sub(2 * PAD),
            inner.height.saturating_sub(1),
        );
        let items: Vec<ListItem<'static>> = choices
            .iter()
            .map(|choice| {
                let choice = choice.as_deref();
                let mut notes = Vec::new();
                if pick.is_current(choice, filter.as_deref()) {
                    notes.push(pick.current_note());
                }
                if matches!(pick, BoardPick::Assignee(_))
                    && choice
                        .zip(me.as_deref())
                        .is_some_and(|(c, me)| same_person(c, me))
                {
                    notes.push("you");
                }
                let note = if notes.is_empty() {
                    String::new()
                } else {
                    format!("  ({})", notes.join(", "))
                };
                ListItem::new(Line::from(vec![
                    Span::styled(
                        pick.row_name(choice),
                        Style::default().fg(self.theme.text_fg),
                    ),
                    Span::styled(note, Style::default().fg(self.theme.hint_desc_fg)),
                ]))
            })
            .collect();
        // The rows above a blank line and the key line, reaching the right
        // border so the scroll indicator sits right beside them.
        let list_area = Rect::new(
            content.x,
            content.y,
            inner.right().saturating_sub(content.x),
            content.height.saturating_sub(2),
        );
        let list = PickerList::new(items, Some(selected), "Nothing to pick from.")
            // The dialog's own right border carries the scroll indicator.
            .indicator_frame(area)
            .render(frame, list_area, &self.theme);
        let mut hint_spans = hints.spans;
        if let Some(first) = hint_spans.first_mut() {
            first.content = first.content.trim_start().to_string().into();
        }
        Paragraph::new(Line::from(hint_spans)).render(
            Rect::new(content.x, list_area.bottom() + 1, content.width, 1),
            frame.buffer_mut(),
        );
        self.overlay_layout.active = OverlayMouseLayout::BoardPicker {
            list: list.list,
            items: list.items,
            offset: list.offset,
        };
    }
}

#[cfg(test)]
#[path = "human_board_picker_tests.rs"]
mod tests;
