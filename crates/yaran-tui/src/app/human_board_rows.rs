//! Board rows keep kind and category headings outside the selectable card slots.

use std::collections::BTreeMap;

use yaran_core::human_board::{Audience, Board, Card, CardId, CardKind};

use super::{BoardRow, RECENT_DONE};

/// The cards `view` shows as rows, and the selectable card ids in the same
/// order. Open cards come grouped by kind, then category; the
/// most recently resolved follow under "Done".
pub(crate) fn board_rows(board: &Board, view: &Audience<'_>) -> (Vec<BoardRow>, Vec<CardId>) {
    let open = board.open_cards_in(view);
    let done = board.recently_resolved_in(view, RECENT_DONE);
    let mut rows = Vec::new();
    let mut slots = Vec::new();
    for kind in CardKind::ALL {
        let cards: Vec<&Card> = open.iter().copied().filter(|c| c.kind == kind).collect();
        if cards.is_empty() {
            continue;
        }
        rows.push(BoardRow::Heading {
            kind: Some(kind),
            count: cards.len(),
        });
        let mut categories = BTreeMap::new();
        for card in cards {
            let category = card.category_name();
            let key = (
                category.is_none(),
                category.as_deref().unwrap_or_default().to_lowercase(),
            );
            categories
                .entry(key)
                .or_insert_with(|| (category, Vec::new()))
                .1
                .push(card);
        }
        let show_categories = categories.keys().any(|(unnamed, _)| !unnamed);
        for (category, cards) in categories.into_values() {
            if show_categories {
                rows.push(BoardRow::Category {
                    name: category.unwrap_or_else(|| "Uncategorized".to_string()),
                    count: cards.len(),
                });
            }
            for card in cards {
                rows.push(BoardRow::Card {
                    id: card.id.clone(),
                    slot: slots.len(),
                });
                slots.push(card.id.clone());
            }
        }
    }
    if !done.is_empty() {
        rows.push(BoardRow::Heading {
            kind: None,
            count: done.len(),
        });
        for card in done {
            rows.push(BoardRow::Card {
                id: card.id.clone(),
                slot: slots.len(),
            });
            slots.push(card.id.clone());
        }
    }
    (rows, slots)
}
