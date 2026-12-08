//! Shared validation helpers for domain value objects.

/// Returns whether text is non-empty, trimmed, and free of control characters.
pub(crate) fn is_valid_non_empty_trimmed_text(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.chars().any(char::is_control)
}
