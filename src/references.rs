//! Shared syntax for owner navigation and the selected agent snapshots.

pub fn in_text(text: &str) -> impl Iterator<Item = (&str, Option<i64>)> {
    text.split("[[").skip(1).filter_map(|tail| {
        let (reference, _) = tail.split_once("]]")?;
        if reference.trim().is_empty() || reference.contains(['\n', '\r', '\0']) {
            return None;
        }
        // Only a final numeric suffix is reserved. Names can include email addresses.
        if let Some((name, suffix)) = reference.rsplit_once('@')
            && !suffix.is_empty()
            && suffix.bytes().all(|b| b.is_ascii_digit())
        {
            let revision = suffix.parse::<i64>().ok()?;
            return (!name.trim().is_empty() && revision > 0).then_some((name, Some(revision)));
        }
        Some((reference, None))
    })
}
