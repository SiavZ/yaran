//! The human board's picker: filing a card under a category from the
//! palette, filtering the board pane by category, the category view, and the
//! words they say.

use crossterm::event::KeyCode;
use yaran_core::human_board::{BoardStore, CardId};

use crate::app::PromptState;
use crate::app::human_board::tests::{at, board_app, key, latest_status, sample_board, screen};
use crate::app::human_board::{BoardRow, Grouping};

#[test]
fn the_palette_files_the_selected_card_under_a_category() {
    let mut app = board_app(Some(sample_board()));
    let card = app
        .human_board
        .selected_card()
        .expect("a selected card")
        .clone();
    app.execute_command("board-card-category").unwrap();
    let PromptState::BoardPicker(picker) = &app.prompt else {
        panic!("the picker opens: {:?}", app.prompt);
    };
    assert_eq!(picker.choices.first(), Some(&Some("Technical".to_string())));
    assert_eq!(picker.choices.last(), Some(&None), "no category comes last");
    let text = screen(&mut app);
    assert!(
        text.contains(&format!("File card {} under", card.label())),
        "{text}"
    );
    assert!(text.contains("No category  (filed here now)"), "{text}");

    // Technical, Security, Business logic, Finance.
    for _ in 0..3 {
        app.handle_key(key(KeyCode::Down)).unwrap();
    }
    app.handle_key(key(KeyCode::Enter)).unwrap();
    app.finish_board_job();
    assert!(matches!(app.prompt, PromptState::None));
    let board = BoardStore::new(&app.engine.paths.root).load().unwrap();
    assert_eq!(
        board.card(&card.id).unwrap().category.as_deref(),
        Some("Finance")
    );
    assert!(
        latest_status(&app).contains("is now filed under Finance"),
        "{}",
        latest_status(&app)
    );

    // Picking what holds already changes nothing and says so.
    app.load_human_board_now();
    app.execute_command("board-card-category").unwrap();
    if let PromptState::BoardPicker(picker) = &mut app.prompt {
        picker.selected = 3;
    }
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert!(matches!(app.prompt, PromptState::BoardPicker(_)));
    assert!(
        latest_status(&app).contains("is already filed under Finance"),
        "{}",
        latest_status(&app)
    );
    app.handle_key(key(KeyCode::Esc)).unwrap();
    assert!(matches!(app.prompt, PromptState::None), "back to nothing");
}

#[test]
fn the_category_filter_narrows_the_rows_and_the_title() {
    let mut board = sample_board();
    board
        .set_category(CardId::plain(3), Some("Finance"), at(6))
        .unwrap();
    let mut app = board_app(Some(board));
    app.execute_command("filter-board-by-category").unwrap();
    let PromptState::BoardPicker(picker) = &app.prompt else {
        panic!("the picker opens: {:?}", app.prompt);
    };
    assert_eq!(picker.choices[0], None, "every category comes first");
    assert_eq!(picker.selected, 0, "it starts on what the board shows");
    assert!(screen(&mut app).contains("Every category  (showing now)"));

    for _ in 0..4 {
        app.handle_key(key(KeyCode::Down)).unwrap();
    }
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert!(matches!(app.prompt, PromptState::None));
    assert_eq!(app.human_board.category.as_deref(), Some("Finance"));
    assert_eq!(
        app.human_board.selected_card().map(|card| card.id.clone()),
        Some(CardId::plain(3)),
        "the selection moves to a card that is shown"
    );
    let text = screen(&mut app);
    assert!(text.contains("Pick the launch date"), "{text}");
    assert!(!text.contains("Merge the auth fix?"), "{text}");
    assert!(
        text.contains("Tasks for Human \u{b7} Finance 1 waiting"),
        "{text}"
    );
    assert!(
        latest_status(&app).contains("the tab counts still count every card"),
        "{}",
        latest_status(&app)
    );

    app.human_board.set_category(Some("Legal".to_string()));
    let text = screen(&mut app);
    assert!(
        text.contains("Nothing here is filed under Legal."),
        "{text}"
    );

    app.execute_command("filter-board-by-category").unwrap();
    if let PromptState::BoardPicker(picker) = &mut app.prompt {
        picker.selected = 0;
    }
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert_eq!(app.human_board.category, None);
    assert!(screen(&mut app).contains("Merge the auth fix?"));
}

#[test]
fn the_category_commands_say_why_when_they_cannot_open() {
    let mut app = board_app(Some(sample_board()));
    app.human_board.selected = Some(CardId::plain(5));
    app.execute_command("board-card-category").unwrap();
    assert!(matches!(app.prompt, PromptState::None));
    assert!(
        latest_status(&app).contains("is done; reopen it"),
        "{}",
        latest_status(&app)
    );

    app.human_board
        .settings
        .as_mut()
        .expect("settings")
        .categories
        .clear();
    app.execute_command("filter-board-by-category").unwrap();
    assert!(matches!(app.prompt, PromptState::None));
    assert!(
        latest_status(&app).contains("list them under [board] categories"),
        "{}",
        latest_status(&app)
    );

    app.engine.config.ui.human_board = false;
    app.execute_command("filter-board-by-category").unwrap();
    assert!(
        latest_status(&app).contains("The human board is hidden"),
        "{}",
        latest_status(&app)
    );
}

#[test]
fn the_board_s_words_name_the_unassigned_queue_and_no_category() {
    use crate::app::human_board_picker::{filed_words, moved_words, queue_words};
    assert_eq!(
        moved_words("#4", None),
        "Card #4 is now in the Unassigned queue; it shows on the Unassigned tab until someone \
         takes it."
    );
    assert_eq!(queue_words(Some("Sam")), "Sam's queue");
    assert_eq!(filed_words(None), "without a category");
}

#[test]
fn the_category_view_groups_open_cards_by_category_and_names_each_kind() {
    let mut board = sample_board();
    board
        .set_category(CardId::plain(3), Some("Finance"), at(6))
        .unwrap();
    board
        .set_category(CardId::plain(4), Some("Technical"), at(6))
        .unwrap();
    let mut app = board_app(Some(board));
    app.execute_command("toggle-board-category-view").unwrap();
    assert_eq!(app.human_board.grouping, Grouping::Category);
    assert!(
        latest_status(&app).contains("groups its open cards by category"),
        "{}",
        latest_status(&app)
    );

    let (rows, slots) = app.human_board.rows(app.human_board.readable().unwrap());
    let headings: Vec<Option<&str>> = rows
        .iter()
        .filter_map(|row| match row {
            BoardRow::CategoryHeading { category, .. } => Some(category.as_deref()),
            BoardRow::Heading { .. } | BoardRow::Card { .. } => None,
        })
        .collect();
    // The configured order (Technical before Finance), then no category.
    assert_eq!(headings, [Some("Technical"), Some("Finance"), None]);
    // Board order within a group; the resolved card stays under Done.
    assert_eq!(slots, [4, 3, 2, 1, 5]);
    let text = screen(&mut app);
    assert!(text.contains(" Technical 1"), "{text}");
    assert!(text.contains(" No category 2"), "{text}");
    assert!(text.contains(" Done 1"), "{text}");
    assert!(text.contains("confirm"), "the row names its kind: {text}");

    app.execute_command("toggle-board-category-view").unwrap();
    assert_eq!(app.human_board.grouping, Grouping::Kind);
    assert!(latest_status(&app).contains("by kind again"));
    assert!(screen(&mut app).contains("Tasks for you"));

    app.engine.config.ui.human_board = false;
    app.execute_command("toggle-board-category-view").unwrap();
    assert_eq!(
        app.human_board.grouping,
        Grouping::Kind,
        "a hidden board stays as it was"
    );
    assert!(latest_status(&app).contains("board is hidden"));
}
