//! Whose queue a card is in on a board with people: a card for anyone waits
//! under Unassigned, in no person's queue, and nobody is told about it.

use yaran_core::human_board::{Audience, Blocking, BoardSettings, BoardStore, CardId, CardKind};

use crate::app::human_board::ReplyDone;
use crate::app::human_board::cards_for_me;
use crate::app::human_board::tests::{
    at, latest_status, new_card, other_side_says, team_app, two_sided_app,
};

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
