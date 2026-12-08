use std::cmp::Ordering;

/// Result of applying an ordered collection update.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OrderedUpdateOutcome {
    Appended,
    ReplacedLatest,
    InsertedHistorical,
    ReplacedHistorical,
}

/// Failure returned by generic ordered-vector operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum OrderedCollectionError {
    OutOfOrder,
    NonIncreasingOrder,
}

/// Replaces a collection only after validating all items are strictly ordered.
pub(super) fn replace_all<T>(
    current: &mut Vec<T>,
    incoming: Vec<T>,
    compare: impl Fn(&T, &T) -> Option<Ordering>,
) -> Result<(), OrderedCollectionError> {
    let mut previous: Option<&T> = None;
    for item in &incoming {
        if let Some(previous_item) = previous {
            if compare(previous_item, item) != Some(Ordering::Less) {
                return Err(OrderedCollectionError::NonIncreasingOrder);
            }
        }
        previous = Some(item);
    }
    *current = incoming;
    Ok(())
}

/// Appends a newer item or replaces the latest item at an equal key.
pub(super) fn update_latest<T>(
    items: &mut Vec<T>,
    item: T,
    compare: impl Fn(&T, &T) -> Option<Ordering>,
) -> Result<OrderedUpdateOutcome, OrderedCollectionError> {
    let Some(latest) = items.last() else {
        items.push(item);
        return Ok(OrderedUpdateOutcome::Appended);
    };

    match compare(&item, latest).ok_or(OrderedCollectionError::NonIncreasingOrder)? {
        Ordering::Greater => {
            items.push(item);
            Ok(OrderedUpdateOutcome::Appended)
        }
        Ordering::Equal => {
            let latest_index = items.len() - 1;
            items[latest_index] = item;
            Ok(OrderedUpdateOutcome::ReplacedLatest)
        }
        Ordering::Less => Err(OrderedCollectionError::OutOfOrder),
    }
}

/// Inserts or replaces an item at any key while preserving strict ordering.
pub(super) fn update_historical<T>(
    items: &mut Vec<T>,
    item: T,
    compare: impl Fn(&T, &T) -> Option<Ordering>,
) -> Result<OrderedUpdateOutcome, OrderedCollectionError> {
    let Some(latest) = items.last() else {
        items.push(item);
        return Ok(OrderedUpdateOutcome::Appended);
    };

    match compare(&item, latest).ok_or(OrderedCollectionError::NonIncreasingOrder)? {
        Ordering::Greater => {
            items.push(item);
            return Ok(OrderedUpdateOutcome::Appended);
        }
        Ordering::Equal => {
            let latest_index = items.len() - 1;
            items[latest_index] = item;
            return Ok(OrderedUpdateOutcome::ReplacedLatest);
        }
        Ordering::Less => {}
    }

    let mut low = 0;
    let mut high = items.len();
    while low < high {
        let middle = low + (high - low) / 2;
        match compare(&items[middle], &item).ok_or(OrderedCollectionError::NonIncreasingOrder)? {
            Ordering::Less => low = middle + 1,
            Ordering::Greater => high = middle,
            Ordering::Equal => {
                items[middle] = item;
                return Ok(OrderedUpdateOutcome::ReplacedHistorical);
            }
        }
    }

    items.insert(low, item);
    Ok(OrderedUpdateOutcome::InsertedHistorical)
}
