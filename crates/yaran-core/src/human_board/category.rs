//! Safe category labels and their persistence across board storage formats.

use super::{Card, MAX_TITLE_CHARS, clean_line};

impl Card {
    /// The one-line category for display, including cards read from legacy JSON.
    pub fn category_name(&self) -> Option<String> {
        self.category
            .as_deref()
            .and_then(|category| clean_line(category, MAX_TITLE_CHARS))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::human_board::{
        Board, BoardStore, CardKind, NewCard, NewMessage,
        markdown::{parse, render},
    };

    fn at(minute: i8) -> jiff::Timestamp {
        crate::timefmt::utc(2026, 10, 14, 20, minute, 0)
    }

    fn sample() -> Card {
        let mut board = Board::default();
        board
            .post(
                &NewCard {
                    kind: Some(CardKind::Validate),
                    title: "Check signup".to_string(),
                    ..NewCard::default()
                },
                at(0),
            )
            .unwrap();
        board.cards.remove(0)
    }

    #[test]
    fn a_category_survives_note_and_json_round_trips() {
        let note = render(&sample()).replacen(
            "kind: validate\n",
            "kind: validate\ncategory: \"Payouts: tax and accounting\"\n",
            1,
        );
        let card = parse(&note, "1", at(0)).unwrap().unwrap();
        let json = serde_json::to_value(&card).unwrap();
        assert_eq!(json["category"], "Payouts: tax and accounting");
        assert_eq!(parse(&render(&card), "1", at(0)).unwrap(), Some(card));
        assert!(
            serde_json::to_value(sample())
                .unwrap()
                .get("category")
                .is_none()
        );
    }

    #[test]
    fn category_names_clean_untrusted_note_and_json_text() {
        let note = render(&sample()).replacen(
            "kind: validate\n",
            "kind: validate\ncategory: \"  Security\\u001b[31m  checks\\t \"\n",
            1,
        );
        let card = parse(&note, "1", at(0)).unwrap().unwrap();
        assert_eq!(card.category.as_deref(), Some("Security\\x1b[31m checks"));
        let mut json = serde_json::to_value(sample()).unwrap();
        json["category"] = "  Security\u{1b}[31m  checks\t ".into();
        let mut card: Card = serde_json::from_value(json).unwrap();
        assert_eq!(
            card.category_name().as_deref(),
            Some("Security\\x1b[31m checks")
        );
        card.category = Some(" \t ".to_string());
        assert_eq!(card.category_name(), None);
    }

    #[test]
    fn editing_a_categorized_card_keeps_its_category() {
        let home = tempfile::tempdir().unwrap();
        let store = BoardStore::folder(&home.path().join("board"), home.path(), "G");
        let posted = NewCard {
            kind: Some(CardKind::Task),
            title: "Check the account".to_string(),
            ticket: Some("4812".to_string()),
            ..NewCard::default()
        };
        let id = store.update(|b| b.post(&posted, at(0))).unwrap().id();
        let path = store.path().join(format!("{id}.md"));
        let note = fs::read_to_string(&path).unwrap().replacen(
            "kind: task\n",
            "kind: task\ncategory: 'Payouts: tax and accounting'\n",
            1,
        );
        fs::write(&path, note).unwrap();
        store.update(|b| b.post(&posted, at(1))).unwrap();
        store
            .update(|b| {
                b.reply(
                    &id,
                    &NewMessage {
                        from: "human".to_string(),
                        text: "Checked".to_string(),
                        ..NewMessage::default()
                    },
                    at(2),
                )
            })
            .unwrap();
        store
            .update(|b| b.assign(&id, Some("Sam"), Some("Alex"), at(3)))
            .unwrap();
        store
            .update(|b| b.resolve(&id, Some("Sam"), None, at(4)))
            .unwrap();
        let board = store.load().unwrap();
        assert_eq!(
            board.card(&id).unwrap().category.as_deref(),
            Some("Payouts: tax and accounting")
        );
        assert!(
            fs::read_to_string(path)
                .unwrap()
                .contains("category: \"Payouts: tax and accounting\"\n")
        );
    }
}
