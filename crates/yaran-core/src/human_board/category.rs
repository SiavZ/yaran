//! Card categories: what a card is about (`[board] categories`), so a board
//! can be read by subject as well as by person.
//!
//! A category is a label, never a queue: it does not decide whose queue a card
//! is in. It is also left out of a card's summary revision, so filing a card
//! under a category never marks its TL;DR as needing an update.

use anyhow::{Result, bail};
use jiff::Timestamp;

use super::{Board, BoardSettings, Card, CardId, clean_line};

/// Longest category kept; a longer one is cut.
pub const MAX_CATEGORY_CHARS: usize = 40;

/// Words that mean "no category" where a category is expected.
const NO_CATEGORY: &[&str] = &["none", "uncategorized", "uncategorised", "-"];

/// Whether two spellings name the same category: case does not matter, and
/// a dash or an underscore stands for a space (`business-logic` is
/// `Business logic`).
pub fn same_category(a: &str, b: &str) -> bool {
    key(a) == key(b)
}

fn key(value: &str) -> String {
    value
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a card filed under `card` passes a filter for `wanted`, where
/// `None` on either side is "no category".
pub fn category_matches(card: Option<&str>, wanted: Option<&str>) -> bool {
    match (card, wanted) {
        (Some(card), Some(wanted)) => same_category(card, wanted),
        (None, None) => true,
        _ => false,
    }
}

/// `cards` by category, each group in the order the cards came: the
/// configured `categories` first, in their order and spelling, then any other
/// category a card carries, in order of first appearance, then the cards with
/// none (`None`). Empty groups are left out.
pub fn by_category<'a>(
    cards: impl IntoIterator<Item = &'a Card>,
    categories: &[String],
) -> Vec<(Option<String>, Vec<&'a Card>)> {
    let mut groups: Vec<(Option<String>, Vec<&Card>)> = categories
        .iter()
        .map(|category| (Some(category.clone()), Vec::new()))
        .collect();
    let mut none = Vec::new();
    for card in cards {
        let Some(category) = card.category.as_deref() else {
            none.push(card);
            continue;
        };
        let group = groups.iter_mut().find(|(name, _)| {
            name.as_deref()
                .is_some_and(|name| same_category(name, category))
        });
        match group {
            Some((_, group)) => group.push(card),
            None => groups.push((Some(category.to_string()), vec![card])),
        }
    }
    groups.push((None, none));
    groups.retain(|(_, group)| !group.is_empty());
    groups
}

/// `[board] categories` without blanks or repeats, in the configured order
/// and spelling.
pub(super) fn resolve(configured: &[String]) -> Vec<String> {
    let mut categories: Vec<String> = Vec::new();
    for category in configured {
        if let Some(name) = clean_line(category, MAX_CATEGORY_CHARS)
            && !categories.iter().any(|known| same_category(known, &name))
        {
            categories.push(name);
        }
    }
    categories
}

impl BoardSettings {
    /// The category a `--category` value names: `Ok(None)` for no category; a
    /// configured category in its configured spelling; any cleaned name when
    /// no categories are configured. A name that is not one of the configured
    /// categories is refused with the list, so a typo never files a card
    /// under a category no filter finds.
    ///
    /// # Errors
    ///
    /// Fails, naming the configured categories, when the name is not one of
    /// them.
    pub fn category(&self, value: &str) -> Result<Option<String>> {
        let trimmed = value.trim();
        if NO_CATEGORY
            .iter()
            .any(|word| trimmed.eq_ignore_ascii_case(word))
        {
            return Ok(None);
        }
        let Some(name) = clean_line(trimmed, MAX_CATEGORY_CHARS) else {
            bail!("--category needs a category");
        };
        if self.categories.is_empty() {
            return Ok(Some(name));
        }
        match self
            .categories
            .iter()
            .find(|category| same_category(category, &name))
        {
            Some(category) => Ok(Some(category.clone())),
            None => bail!(
                "{name:?} is not a category on this board; use one of {} (or \"none\")",
                self.categories.join(", ")
            ),
        }
    }
}

impl Board {
    /// File a card under `category`, or under none with `None`. `Ok(false)`
    /// when it already was; an unknown id is an error.
    ///
    /// # Errors
    ///
    /// Fails when no card has the id.
    pub fn set_category(
        &mut self,
        id: impl Into<CardId>,
        category: Option<&str>,
        now: Timestamp,
    ) -> Result<bool> {
        let category = category.and_then(|category| clean_line(category, MAX_CATEGORY_CHARS));
        let card = self.card_mut(id)?;
        if card.category == category {
            return Ok(false);
        }
        card.category = category;
        card.updated_at = now;
        Ok(true)
    }
}

/// `yaran board category <id> <category|none>`. The category may be several
/// words without quotes (`Business logic`).
pub(super) fn run(
    args: &[String],
    settings: &BoardSettings,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    let [query, words @ ..] = args else {
        // backtick-ok: the yaran board command's own error, printed to its terminal.
        bail!("`yaran board category` needs a card id and a category (or \"none\")");
    };
    if words.is_empty() {
        // backtick-ok: the yaran board command's own error, printed to its terminal.
        bail!("`yaran board category` needs a category after the card id (or \"none\")");
    }
    let category = settings.category(&words.join(" "))?;
    let (id, changed) = settings.store.update(|board| {
        let id = board.find(query)?;
        let changed = board.set_category(&id, category.as_deref(), Timestamp::now())?;
        Ok((id, changed))
    })?;
    match (category, changed) {
        (Some(category), true) => writeln!(out, "#{id} is now filed under {category}")?,
        (Some(category), false) => writeln!(out, "#{id} was already filed under {category}")?,
        (None, true) => writeln!(out, "#{id} now has no category")?,
        (None, false) => writeln!(out, "#{id} already had no category")?,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::BoardConfig;
    use crate::human_board::{CardKind, NewCard};

    fn settings(dir: &std::path::Path, categories: &[&str]) -> BoardSettings {
        let config = BoardConfig {
            categories: categories.iter().map(ToString::to_string).collect(),
            ..BoardConfig::default()
        };
        BoardSettings::from_config(&config, dir)
    }

    fn run_words(settings: &BoardSettings, words: &[&str]) -> Result<String> {
        let args: Vec<String> = words.iter().map(ToString::to_string).collect();
        let mut out = Vec::new();
        super::super::cli::run_with(&args, settings, &mut "".as_bytes(), &mut out)?;
        Ok(String::from_utf8(out).unwrap())
    }

    #[test]
    fn spellings_of_one_category_match() {
        assert!(same_category("Business logic", "business-logic"));
        assert!(same_category("Business logic", " BUSINESS_logic "));
        assert!(!same_category("Business", "Business logic"));
        assert!(category_matches(None, None));
        assert!(!category_matches(Some("Finance"), None));
        assert!(!category_matches(None, Some("Finance")));
        assert!(category_matches(Some("Finance"), Some("finance")));
    }

    #[test]
    fn cards_group_by_category_configured_ones_first_and_none_last() {
        let mut board = Board::default();
        let now = Timestamp::UNIX_EPOCH;
        for (title, category) in [
            ("a", Some("finance")),
            ("b", None),
            ("c", Some("Hiring")),
            ("d", Some("Technical")),
            ("e", Some("hiring")),
        ] {
            let card = NewCard {
                kind: Some(CardKind::Task),
                title: title.to_string(),
                category: category.map(ToString::to_string),
                ..NewCard::default()
            };
            board.post(&card, now).unwrap();
        }
        let configured = ["Technical", "Finance", "Legal"].map(String::from);
        let grouped = by_category(&board.cards, &configured);
        let groups: Vec<(Option<&str>, Vec<&str>)> = grouped
            .iter()
            .map(|(name, cards)| {
                let titles = cards.iter().map(|card| card.title.as_str()).collect();
                (name.as_deref(), titles)
            })
            .collect();
        assert_eq!(
            groups,
            [
                (Some("Technical"), vec!["d"]),
                (Some("Finance"), vec!["a"]),
                (Some("Hiring"), vec!["c", "e"]),
                (None, vec!["b"]),
            ]
        );
    }

    #[test]
    fn configured_categories_are_deduplicated_and_names_are_checked_against_them() {
        let dir = tempfile::tempdir().unwrap();
        let board = settings(
            dir.path(),
            &["Technical", " technical ", "", "Business logic"],
        );
        assert_eq!(board.categories, ["Technical", "Business logic"]);
        assert_eq!(
            board.category("business_logic").unwrap().as_deref(),
            Some("Business logic")
        );
        assert_eq!(board.category("None").unwrap(), None);
        let err = board.category("Finanse").unwrap_err();
        assert!(
            format!("{err}").contains("Technical, Business logic"),
            "{err}"
        );

        let open = settings(dir.path(), &[]);
        assert_eq!(
            open.category(" Hiring ").unwrap().as_deref(),
            Some("Hiring")
        );
    }

    #[test]
    fn the_default_config_offers_the_usual_categories() {
        let dir = tempfile::tempdir().unwrap();
        let board = BoardSettings::from_config(&BoardConfig::default(), dir.path());
        assert_eq!(board.categories, crate::config::DEFAULT_BOARD_CATEGORIES);
        assert!(board.category("finance").is_ok());
    }

    #[test]
    fn posting_and_filing_a_card_set_its_category() {
        let dir = tempfile::tempdir().unwrap();
        let board = settings(dir.path(), &["Technical", "Finance"]);
        assert_eq!(
            run_words(
                &board,
                &[
                    "post",
                    "--kind",
                    "task",
                    "--category",
                    "finance",
                    "Pay",
                    "the",
                    "invoice"
                ]
            )
            .unwrap(),
            "posted #1 (task)\n"
        );
        let card = board.store.load().unwrap().card(1).unwrap().clone();
        assert_eq!(card.category.as_deref(), Some("Finance"));

        assert_eq!(
            run_words(&board, &["category", "1", "technical"]).unwrap(),
            "#1 is now filed under Technical\n"
        );
        assert_eq!(
            run_words(&board, &["category", "1", "Technical"]).unwrap(),
            "#1 was already filed under Technical\n"
        );
        assert_eq!(
            run_words(&board, &["category", "1", "none"]).unwrap(),
            "#1 now has no category\n"
        );
        assert!(run_words(&board, &["category", "1", "Legal"]).is_err());
        assert!(run_words(&board, &["category", "1"]).is_err());
        assert!(
            run_words(
                &board,
                &["post", "--kind", "task", "--category", "Legal", "x"]
            )
            .is_err()
        );
    }

    #[test]
    fn posting_again_keeps_the_category_unless_a_new_one_is_given() {
        let mut board = Board::default();
        let now = Timestamp::UNIX_EPOCH;
        let card = |category: Option<&str>| NewCard {
            kind: Some(CardKind::Task),
            ticket: Some("ENG-1".to_string()),
            title: "Rotate the key".to_string(),
            category: category.map(ToString::to_string),
            ..NewCard::default()
        };
        board.post(&card(Some("Security")), now).unwrap();
        board.post(&card(None), now).unwrap();
        assert_eq!(board.card(1).unwrap().category.as_deref(), Some("Security"));
        board.post(&card(Some("Operations")), now).unwrap();
        assert_eq!(
            board.card(1).unwrap().category.as_deref(),
            Some("Operations")
        );

        assert!(!board.set_category(1, Some("Operations"), now).unwrap());
        assert!(board.set_category(1, None, now).unwrap());
        assert_eq!(board.card(1).unwrap().category, None);
        assert!(board.set_category(99, None, now).is_err());
    }
}
