//! How large a card may grow, and the bound that keeps it readable.
//!
//! A folder board skips a note larger than [`MAX_NOTE_BYTES`], so a shared
//! folder cannot make yaran read some huge file as a card. The cards' own
//! per-field caps allow far more (200 messages of 4,000 characters), so a long
//! conversation would one day cross that bound and its card would vanish from
//! the board. Instead every change is checked before it is written: one that
//! would grow a card's note past [`MAX_CARD_BYTES`], a quarter of the reader's
//! bound, is refused out loud, on either store.

use anyhow::{Result, bail};

use super::{Board, markdown};

/// Largest a card may grow, in bytes, as the note yaran writes for it. The
/// document store keeps the same bound, so a board imported into a folder
/// never holds a card the folder cannot read.
pub const MAX_CARD_BYTES: usize = 1024 * 1024;

/// Largest note a folder board reads, in bytes. Well above [`MAX_CARD_BYTES`]:
/// a sync that merges two machines' conversations on one card, each at the
/// limit, still reads back. A bigger file is not a card yaran wrote.
pub const MAX_NOTE_BYTES: u64 = 4 * 1024 * 1024;

/// Refuse a change that grows a card's note past [`MAX_CARD_BYTES`]. Only
/// growth is refused: a card already past it (merged by a sync, or edited by
/// hand) can still be marked done, reassigned or filed.
///
/// # Errors
///
/// Fails, naming the card and what to do instead, when a card would grow past
/// the bound.
pub(crate) fn refuse_growth_past_limit(before: &Board, after: &Board) -> Result<()> {
    for card in &after.cards {
        let old = before.card(&card.id);
        if old == Some(card) {
            continue;
        }
        let size = markdown::render(card).len();
        if size <= MAX_CARD_BYTES || old.is_some_and(|old| markdown::render(old).len() >= size) {
            continue;
        }
        bail!(
            "card {} would grow to {} KiB, past the {} KiB a card can hold, so the change was \
             not saved; resolve it and post a new card to carry the conversation on",
            card.label(),
            size / 1024,
            MAX_CARD_BYTES / 1024
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::human_board::{
        BoardStore, CardId, CardKind, MAX_MESSAGE_CHARS, MAX_THREAD_MESSAGES, NewCard, NewMessage,
    };

    fn at(minute: usize) -> jiff::Timestamp {
        crate::timefmt::utc(2026, 10, 14, 20, 0, 0)
            + jiff::SignedDuration::from_mins(i64::try_from(minute).unwrap())
    }

    /// Post a card on `store`, then reply on it with the widest messages a
    /// card takes (four bytes a character, so the card outgrows its bytes
    /// before its message count) until a reply is refused.
    fn grow_until_refused(store: &BoardStore) -> (CardId, Option<String>) {
        let task = NewCard {
            kind: Some(CardKind::Task),
            title: "long talk".to_string(),
            ..NewCard::default()
        };
        let id = store.update(|b| b.post(&task, at(0))).unwrap().id();
        let message = NewMessage {
            from: "agent".to_string(),
            text: "\u{1f600}".repeat(MAX_MESSAGE_CHARS),
            ..NewMessage::default()
        };
        let refused = (1..=MAX_THREAD_MESSAGES).find_map(|n| {
            store
                .update(|b| b.reply(id.clone(), &message, at(n)))
                .err()
                .map(|err| err.to_string())
        });
        (id, refused)
    }

    #[test]
    fn a_card_is_refused_growth_before_its_note_would_be_too_large_to_read() {
        let card_bytes = u64::try_from(MAX_CARD_BYTES).unwrap();
        assert!(
            card_bytes * 2 < MAX_NOTE_BYTES,
            "a merge of two full sides reads back"
        );
        let home = tempfile::tempdir().unwrap();
        let store = BoardStore::folder(&home.path().join("Board"), home.path(), "G");
        let (id, refused) = grow_until_refused(&store);
        let refused = refused.expect("the card is refused before its thread is full");
        assert!(
            refused.contains("#G-1") && refused.contains("post a new card"),
            "{refused}"
        );
        let size = fs::metadata(store.path().join("G-1.md")).unwrap().len();
        assert!(size <= card_bytes, "{size}");
        let board = store.load().unwrap();
        assert!(board.problems.is_empty(), "{:?}", board.problems);
        assert!(board.card(&id).is_some(), "the card still reads back");
        // Growth is what is refused: the card can still be closed.
        store
            .update(|b| b.resolve(id.clone(), Some("human"), None, at(300)))
            .unwrap();
    }

    #[test]
    fn a_document_board_refuses_the_same_growth() {
        let home = tempfile::tempdir().unwrap();
        let (_, refused) = grow_until_refused(&BoardStore::new(home.path()));
        assert!(refused.is_some_and(|why| why.contains("post a new card")));
    }

    #[test]
    fn a_note_past_the_readers_bound_is_reported_not_read() {
        let home = tempfile::tempdir().unwrap();
        let store = BoardStore::folder(&home.path().join("Board"), home.path(), "G");
        fs::create_dir_all(store.path()).unwrap();
        let huge = format!(
            "---\nkind: task\ntitle: huge\n---\n{}",
            "x".repeat(usize::try_from(MAX_NOTE_BYTES).unwrap())
        );
        fs::write(store.path().join("G-1.md"), huge).unwrap();
        let board = store.load().unwrap();
        assert_eq!(board.cards, Vec::new(), "the huge note is not a card");
        assert_eq!(board.problems.len(), 1, "{:?}", board.problems);
    }
}
