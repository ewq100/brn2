//! Shared syntax for owner navigation and the selected agent snapshots.

use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Eq, PartialEq)]
pub struct Source {
    pub key: String,
    pub revision: i64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Quote {
    pub text: String,
    pub versions: Vec<Source>,
}

impl Quote {
    pub fn key(&self) -> Option<&str> {
        match self.versions.as_slice() {
            [from, to]
                if from.key == to.key && from.revision > 0 && from.revision < to.revision =>
            {
                Some(&from.key)
            }
            _ => None,
        }
    }

    // Keep an old endpoint only while the wording cites it alongside a
    // real dependency on the same source. Only that dependency can go stale.
    pub fn historical_citations<'a>(
        &'a self,
        body: &str,
        inputs: &[(&str, i64)],
    ) -> Vec<(&'a str, i64)> {
        let Some(key) = self
            .key()
            .filter(|k| inputs.iter().any(|(name, _)| name == k))
        else {
            return vec![];
        };
        self.versions
            .iter()
            .map(|s| (key, s.revision))
            .filter(|pair| {
                !inputs.contains(pair) && in_text(body).any(|(k, r)| k == key && r == Some(pair.1))
            })
            .collect()
    }
}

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
