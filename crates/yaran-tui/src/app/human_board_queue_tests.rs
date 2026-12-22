//! Whose queue a card is in on a board with people: a card for anyone waits
//! under Unassigned, in no person's queue, and nobody is told about it.

use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;
use yaran_core::human_board::{Audience, Blocking, BoardSettings, BoardStore, CardId, CardKind};

use crate::app::human_board::ReplyDone;
use crate::app::human_board::tests::{
    at, latest_status, new_card, other_side_says, team_app, two_sided_app,
};
use crate::app::human_board::{RightTab, cards_for_me};
use crate::app::{App, FocusPane, RightSection};

#[test]
fn a_card_for_anyone_waits_under_unassigned_and_in_no_persons_queue() {
    let app = team_app();
    let titles = |view: Audience<'_>| -> Vec<String> {
        let board = app.human_board.readable().unwrap();
        board
            .cards
            .iter()
            .filter(|card| card.is_in(&view))
            .map(|card| card.title.clone())
            .collect()
    };
    // "Deployed" is news posted for anyone: not a broadcast to every queue.
    assert_eq!(titles(Audience::Person("Alex")), ["Check the release"]);
    assert_eq!(titles(Audience::Person("Sam")), ["Sign the contract"]);
    assert_eq!(titles(Audience::Unassigned), ["Deployed"]);
    assert_eq!(
        titles(Audience::Everyone).len(),
        3,
        "All still shows every card"
    );
}

#[test]
fn only_cards_for_me_are_announced() {
    let mut app = team_app();
    BoardStore::new(&app.engine.paths.root)
        .update(|board| {
            let mut c = new_card(CardKind::Task, None, "For Alex");
            c.assignee = Some("Alex".to_string());
            board.post(&c, at(5))?;
            board.post(&new_card(CardKind::Task, None, "For anyone"), at(6))
        })
        .unwrap();
    let fresh = app.load_human_board_now();
    assert_eq!(fresh.len(), 2);
    let mut settings = app.human_board.settings.clone().expect("board settings");
    let titles = |settings: Option<&BoardSettings>| -> Vec<String> {
        let mine = cards_for_me(fresh.clone(), settings);
        mine.into_iter().map(|card| card.title).collect()
    };
    assert_eq!(
        titles(Some(&settings)),
        ["For Alex"],
        "not the one nobody took"
    );
    // On a board without people the one queue holds the cards nobody took.
    settings.people.clear();
    assert_eq!(titles(Some(&settings)), ["For anyone", "For Alex"]);
    settings.me = None;
    assert_eq!(titles(Some(&settings)).len(), 2, "no me: every card");
    assert_eq!(titles(None).len(), 2, "no settings: every card");
}

#[test]
fn a_reply_on_a_card_nobody_has_taken_is_not_announced_to_a_person() {
    let (mut app, _tab) = two_sided_app("Alex", Blocking::DoesNotHold);
    BoardStore::new(&app.engine.paths.root)
        .update(|board| board.assign(CardId::new("S", 1), None, Some("Sam"), at(1)))
        .unwrap();
    app.load_human_board_now();
    app.after_board_snapshot();
    other_side_says(&mut app, "Sam", "Anyone free for this?", ReplyDone::Keep);
    let status = latest_status(&app);
    assert!(!status.contains("Anyone free"), "{status}");
}

/// The app drawn on a `width` by `height` terminal, row by row.
fn screen_at(app: &mut App, width: u16, height: u16) -> Vec<String> {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    let buffer = terminal.backend().buffer();
    buffer
        .content()
        .chunks(usize::from(width))
        .map(|row| row.iter().map(ratatui::buffer::Cell::symbol).collect())
        .collect()
}

/// The part of a drawn row under `rect`.
fn text_in(rows: &[String], rect: Rect) -> String {
    rows[usize::from(rect.y)]
        .chars()
        .skip(usize::from(rect.x))
        .take(usize::from(rect.width))
        .collect()
}

fn click(app: &mut App, column: u16, row: u16) {
    app.handle_mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column,
        row,
        modifiers: KeyModifiers::NONE,
    });
}

#[test]
fn on_a_small_screen_every_tab_wraps_into_view_and_can_be_clicked() {
    for (width, height) in [(120, 24), (80, 24), (60, 20)] {
        let mut app = team_app();
        let tabs = app.right_column_tabs();
        for tab in tabs.clone() {
            let rows = screen_at(&mut app, width, height);
            let placed = app.mouse_layout.right_tabs.clone();
            let drawn: Vec<RightTab> = placed.iter().map(|(_, tab)| tab.clone()).collect();
            assert_eq!(drawn, tabs, "at {width}x{height}:\n{}", rows.join("\n"));
            let labels: Vec<String> = placed.iter().map(|(at, _)| text_in(&rows, *at)).collect();
            assert_eq!(
                labels,
                ["Sam 1", "Alex 1", "Unassigned 1", "All 2", "Changes"],
                "at {width}x{height}"
            );
            let (at, _) = placed.iter().find(|(_, drawn)| *drawn == tab).unwrap();
            click(&mut app, at.x, at.y);
            assert_eq!(app.human_board.tab, Some(tab), "at {width}x{height}");
        }
    }
}

#[test]
fn a_long_strip_leaves_half_the_column_and_keeps_the_current_tab_in_view() {
    let mut app = team_app();
    app.engine.config.board.people = (0..20).map(|n| format!("Person{n:02}")).collect();
    app.human_board.settings = None;
    for tab in app.right_column_tabs() {
        app.show_right_tab(tab.clone());
        let rows = screen_at(&mut app, 80, 24);
        let column = app.mouse_layout.right;
        let placed = &app.mouse_layout.right_tabs;
        assert!(
            placed.iter().any(|(_, drawn)| *drawn == tab),
            "{tab:?} is off screen:\n{}",
            rows.join("\n")
        );
        assert!(
            placed
                .iter()
                .all(|(at, _)| at.y < column.y + column.height / 2),
            "the strip took more than half:\n{}",
            rows.join("\n")
        );
        let left_margin: String = rows
            .iter()
            .filter_map(|row| row.chars().nth(usize::from(column.x)))
            .collect();
        assert!(left_margin.contains('\u{2026}'), "{left_margin:?}");
    }
}

#[test]
fn a_narrow_column_wraps_a_card_and_names_its_title_and_its_person() {
    let mut app = team_app();
    app.show_right_tab(RightTab::Queue(None));
    let rows = screen_at(&mut app, 80, 24);
    let list = app.mouse_layout.board_list.unwrap();
    let slots = app.mouse_layout.board_row_to_slot.clone();
    let slot_of = |words: &str| -> usize {
        let line = (list.y..list.bottom())
            .position(|y| text_in(&rows, Rect { y, ..list }).contains(words))
            .unwrap_or_else(|| panic!("no {words:?}:\n{}", rows.join("\n")));
        slots[line].expect("a card's row")
    };
    let sams = slot_of("#1 Sign the");
    assert_eq!(slot_of("contract"), sams, "the title's second row");
    assert_eq!(slot_of("Sam "), sams, "whose it is, on the same card");
    assert_ne!(slot_of("Alex "), sams);

    // Any row of a card selects that card.
    let bottom_row = slots.iter().rposition(|slot| *slot == Some(sams)).unwrap();
    click(
        &mut app,
        list.x,
        list.y + u16::try_from(bottom_row).unwrap(),
    );
    assert_eq!(app.human_board.selected, Some(CardId::plain(1)));
}

#[test]
fn a_wrapped_card_is_whole_on_screen_while_it_is_selected() {
    let mut app = team_app();
    BoardStore::new(&app.engine.paths.root)
        .update(|board| {
            for n in 0..12 {
                let title = format!("Choose the launch date for page {n}");
                board.post(&new_card(CardKind::Task, None, &title), at(n))?;
            }
            Ok(())
        })
        .unwrap();
    app.load_human_board_now();
    app.show_right_tab(RightTab::Queue(None));
    app.focus = FocusPane::Files;
    app.right_section = RightSection::Board;
    for step in 0..15 {
        screen_at(&mut app, 80, 24);
        let list = app.mouse_layout.board_list.unwrap();
        let slots = &app.mouse_layout.board_row_to_slot;
        let board = app.human_board.readable().unwrap();
        let selected = app.human_board.selected_slot_in(board);
        let drawn = slots.iter().filter(|slot| **slot == selected).count();
        assert!(slots.len() <= usize::from(list.height));
        // Its age closes a card, so a card cut off at the bottom has fewer rows.
        let title = &app.human_board.selected_card().unwrap().title;
        let whole = if title == "Deployed" { 1 } else { 3 };
        assert_eq!(drawn, whole, "step {step}, {title}: {slots:?}");
        app.human_board.move_selection(1);
    }
}

#[test]
fn a_narrow_title_keeps_the_persons_name() {
    let mut app = team_app();
    let rows = screen_at(&mut app, 60, 20);
    assert!(
        rows.iter().any(|row| row.contains("\u{256d} Alex (1) ")),
        "{}",
        rows.join("\n")
    );
}
