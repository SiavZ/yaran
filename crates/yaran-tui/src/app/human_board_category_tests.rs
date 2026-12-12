//! Category grouping, row activation, and keyboard navigation in the real pane.

use super::*;

#[test]
fn category_groups_keep_card_order_and_headings_are_not_selectable() {
    let mut board = Board::default();
    for (minute, category, priority) in [
        (0, Some("Security"), Priority::Normal),
        (1, Some("Technical"), Priority::Normal),
        (2, Some("security"), Priority::Critical),
        (3, Some(" \t"), Priority::Normal),
        (4, None, Priority::Normal),
        (5, Some("Operations"), Priority::Normal),
    ] {
        let mut posted = new_card(CardKind::Task, None, "Check this ticket");
        posted.priority = Some(priority);
        board.post(&posted, at(minute)).unwrap();
        board.cards.last_mut().unwrap().category = category.map(str::to_string);
    }
    let (rows, slots) = board_rows(&board, &Audience::Everyone);
    let categories: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            BoardRow::Category { name, count } => Some((name.as_str(), *count)),
            _ => None,
        })
        .collect();
    assert_eq!(
        categories,
        [
            ("Operations", 1),
            ("security", 2),
            ("Technical", 1),
            ("Uncategorized", 2)
        ]
    );
    assert_eq!(
        slots,
        [6, 3, 1, 2, 5, 4],
        "priority then newest within each category"
    );

    let mut app = board_app(Some(board));
    app.focus = FocusPane::Files;
    app.right_section = RightSection::Board;
    let text = screen(&mut app);
    for heading in [
        "Operations 1",
        "security 2",
        "Technical 1",
        "Uncategorized 2",
    ] {
        assert!(text.contains(heading), "missing {heading}: {text}");
    }
    assert_eq!(app.human_board.selected, Some(CardId::plain(6)));
    let list = app.mouse_layout.board_list.unwrap();
    let headings: Vec<_> = app
        .mouse_layout
        .board_row_to_slot
        .iter()
        .enumerate()
        .filter_map(|(row, slot)| slot.is_none().then_some(row))
        .collect();
    for row in headings {
        app.handle_mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: list.x + 2,
            row: list.y + u16::try_from(row).unwrap(),
            modifiers: KeyModifiers::NONE,
        });
        assert_eq!(
            app.human_board.selected,
            Some(CardId::plain(6)),
            "heading is not a card"
        );
    }
    app.handle_key(key(KeyCode::Down)).unwrap();
    assert_eq!(app.human_board.selected, Some(CardId::plain(3)));
    app.handle_key(key(KeyCode::Enter)).unwrap();
    assert!(matches!(&app.prompt, PromptState::HumanBoardCard { card, .. } if card.id == 3));
}
