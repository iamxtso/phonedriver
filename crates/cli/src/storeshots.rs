//! Shot names for `store-shots` steps and marks (decisions D471 to D473).

/// A shot's name becomes a file name, so it holds no path.
pub fn shot_name(name: &str) -> Result<(), String> {
    let ok = !name.is_empty()
        && name.len() <= 40
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if ok {
        return Ok(());
    }
    Err(format!(
        "`{name}` is not a name for a shot. Use letters, digits, `-`, `_` and `.`, up to 40 characters."
    ))
}
