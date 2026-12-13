use candela_domain::{
    instrument::InstrumentId,
    watchlist::{
        Watchlist, WatchlistError, WatchlistId, WatchlistIdError, WatchlistName, WatchlistNameError,
    },
};

fn instrument(value: &str) -> InstrumentId {
    InstrumentId::new(value).unwrap()
}

fn watchlist() -> Watchlist {
    Watchlist::new(
        WatchlistId::new("watchlist:primary").unwrap(),
        WatchlistName::new("Favorites").unwrap(),
    )
}

fn instrument_ids(list: &Watchlist) -> Vec<&str> {
    list.instruments()
        .iter()
        .map(InstrumentId::as_str)
        .collect()
}

#[test]
fn watchlist_id_rejects_empty_surrounding_and_control_whitespace() {
    assert_eq!(WatchlistId::new(""), Err(WatchlistIdError));
    assert_eq!(WatchlistId::new(" watchlist"), Err(WatchlistIdError));
    assert_eq!(
        WatchlistId::new("watchlist\nprimary"),
        Err(WatchlistIdError)
    );
}

#[test]
fn watchlist_name_preserves_internal_spaces_and_rejects_invalid_text() {
    let name = WatchlistName::new("US Equities - Core").unwrap();

    assert_eq!(name.as_str(), "US Equities - Core");
    assert_eq!(WatchlistName::new(""), Err(WatchlistNameError));
    assert_eq!(WatchlistName::new(" Favorites"), Err(WatchlistNameError));
    assert_eq!(
        WatchlistName::new("Favorites\nCore"),
        Err(WatchlistNameError)
    );
}

#[test]
fn watchlist_add_preserves_insertion_order() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    list.add(instrument("asset:two")).unwrap();

    assert_eq!(instrument_ids(&list), vec!["asset:one", "asset:two"]);
}

#[test]
fn watchlist_rejects_duplicate_instrument_without_mutating_order() {
    let mut list = watchlist();
    let first = instrument("asset:one");
    list.add(first.clone()).unwrap();
    list.add(instrument("asset:two")).unwrap();

    assert_eq!(list.add(first), Err(WatchlistError::DuplicateInstrument));
    assert_eq!(instrument_ids(&list), vec!["asset:one", "asset:two"]);
}

#[test]
fn watchlist_remove_returns_member_and_preserves_remaining_order() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    list.add(instrument("asset:two")).unwrap();
    list.add(instrument("asset:three")).unwrap();

    assert_eq!(
        list.remove(&instrument("asset:two")).unwrap().as_str(),
        "asset:two"
    );
    assert_eq!(instrument_ids(&list), vec!["asset:one", "asset:three"]);
    assert!(list.remove(&instrument("asset:missing")).is_none());
}

#[test]
fn watchlist_move_uses_final_zero_based_position() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    list.add(instrument("asset:two")).unwrap();
    list.add(instrument("asset:three")).unwrap();

    list.move_instrument(&instrument("asset:one"), 2).unwrap();

    assert_eq!(
        instrument_ids(&list),
        vec!["asset:two", "asset:three", "asset:one"]
    );
}

#[test]
fn watchlist_move_rejects_missing_members_and_out_of_range_positions() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    list.add(instrument("asset:two")).unwrap();

    assert_eq!(
        list.move_instrument(&instrument("asset:missing"), 0),
        Err(WatchlistError::InstrumentNotFound)
    );
    assert_eq!(
        list.move_instrument(&instrument("asset:one"), 2),
        Err(WatchlistError::InvalidPosition)
    );
    assert_eq!(instrument_ids(&list), vec!["asset:one", "asset:two"]);
}

#[test]
fn watchlist_reorder_accepts_an_exact_permutation() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    list.add(instrument("asset:two")).unwrap();
    list.add(instrument("asset:three")).unwrap();

    list.reorder(vec![
        instrument("asset:three"),
        instrument("asset:one"),
        instrument("asset:two"),
    ])
    .unwrap();

    assert_eq!(
        instrument_ids(&list),
        vec!["asset:three", "asset:one", "asset:two"]
    );
}

#[test]
fn watchlist_reorder_rejects_duplicates_and_changed_members_atomically() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    list.add(instrument("asset:two")).unwrap();
    let original = list.instruments().to_vec();

    assert_eq!(
        list.reorder(vec![instrument("asset:one"), instrument("asset:one")]),
        Err(WatchlistError::InvalidReorder)
    );
    assert_eq!(list.instruments(), original.as_slice());

    assert_eq!(
        list.reorder(vec![instrument("asset:one"), instrument("asset:three")]),
        Err(WatchlistError::InvalidReorder)
    );
    assert_eq!(list.instruments(), original.as_slice());
}

#[test]
fn empty_watchlist_can_be_reordered_to_an_empty_sequence() {
    let mut list = watchlist();

    assert!(list.reorder(Vec::new()).is_ok());
    assert!(list.instruments().is_empty());
}

#[test]
fn watchlist_rename_preserves_stable_identity_and_membership() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    let original_id = list.id().clone();

    list.rename(WatchlistName::new("Core Markets").unwrap());

    assert_eq!(list.id(), &original_id);
    assert_eq!(list.name().as_str(), "Core Markets");
    assert_eq!(instrument_ids(&list), vec!["asset:one"]);
}

#[test]
fn watchlist_reorder_rejects_a_different_member_count() {
    let mut list = watchlist();
    list.add(instrument("asset:one")).unwrap();
    list.add(instrument("asset:two")).unwrap();
    let original = list.instruments().to_vec();

    assert_eq!(
        list.reorder(vec![instrument("asset:one")]),
        Err(WatchlistError::InvalidReorder)
    );
    assert_eq!(list.instruments(), original.as_slice());
}
