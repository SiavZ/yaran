//! File a board card under a category from the browser, checked against
//! `[board] categories` exactly as `yaran board category` checks it.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use jiff::Timestamp;
use serde::Deserialize;

use super::{BoardInputs, ChangeAnswer, Refusal, blocking, find, inputs, refusal};
use crate::server::AppState;

#[derive(Deserialize)]
pub(super) struct CategoryBody {
    /// One of `[board] categories`; absent, or "none", for no category.
    #[serde(default)]
    category: Option<String>,
}

pub(super) async fn set_category(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<CategoryBody>,
) -> Response {
    let inputs = match inputs(&state).await {
        Ok(inputs) => inputs,
        Err(refusal) => return refusal.into_response(),
    };
    blocking(move || set_with(&inputs, &id, body.category.as_deref())).await
}

fn set_with(
    inputs: &BoardInputs,
    query: &str,
    category: Option<&str>,
) -> Result<ChangeAnswer, Refusal> {
    let settings = &inputs.settings;
    let category = settings
        .category(category.unwrap_or("none"))
        .map_err(|e| refusal(StatusCode::BAD_REQUEST, &e))?;
    let card = settings
        .store
        .load()
        .and_then(|board| find(&board, query))
        .map_err(|e| refusal(StatusCode::NOT_FOUND, &e))?;
    let changed = settings
        .store
        .update(|board| board.set_category(&card, category.as_deref(), Timestamp::now()))
        .map_err(|e| refusal(StatusCode::INTERNAL_SERVER_ERROR, &e))?;
    Ok(ChangeAnswer { changed })
}

#[cfg(test)]
mod tests {
    use super::*;
    use yaran_core::{
        config::BoardConfig,
        human_board::{BoardSettings, CardKind, NewCard},
    };

    #[test]
    fn a_category_is_checked_against_the_configured_ones_and_can_be_cleared() {
        let tmp = yaran_core::test_scratch::ScratchDir::new();
        let inputs = BoardInputs {
            settings: BoardSettings::from_config(&BoardConfig::default(), tmp.path()),
            reply_template: String::new(),
            running_agents: Vec::new(),
            exe: None,
        };
        let store = &inputs.settings.store;
        store
            .update(|board| {
                let card = NewCard {
                    kind: Some(CardKind::Task),
                    title: "Pay the invoice".into(),
                    ..Default::default()
                };
                board.post(&card, Timestamp::now()).map(|_| ())
            })
            .unwrap();
        let category = |store: &yaran_core::human_board::BoardStore| {
            store.load().unwrap().card(1).unwrap().category.clone()
        };

        assert!(
            set_with(&inputs, "1", Some("business-logic"))
                .unwrap()
                .changed
        );
        assert_eq!(category(store).as_deref(), Some("Business logic"));
        assert!(
            !set_with(&inputs, "1", Some("Business logic"))
                .unwrap()
                .changed
        );

        let refused = set_with(&inputs, "1", Some("Gardening")).unwrap_err();
        assert_eq!(refused.0, StatusCode::BAD_REQUEST);
        assert!(refused.1.contains("Technical"), "{}", refused.1);
        assert_eq!(
            set_with(&inputs, "9", Some("Finance")).unwrap_err().0,
            StatusCode::NOT_FOUND
        );

        assert!(set_with(&inputs, "1", None).unwrap().changed);
        assert_eq!(category(store), None);
    }
}
