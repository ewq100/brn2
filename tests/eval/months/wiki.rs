//! A small owner-authored answer key. Only the title, field labels, request
//! and selected source names reach the writer. Never load these answers into
//! a live library, even when a previous writing turn failed.
use super::{BTreeMap, BTreeSet, Case, Deserialize, schedule};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Article {
    pub id: String,
    pub month: u8,
    pub page: String,
    pub kind: String,
    #[serde(default)]
    request: String,
    #[serde(default)]
    lines: Vec<String>,
    #[serde(default)]
    also: Vec<String>,
    #[serde(skip)]
    pub version: i64,
}

pub(super) struct Study {
    pub cases: Vec<Case>,
    pub writes: Vec<Article>,
}

impl Study {
    pub fn new(id: &str) -> Result<Self, String> {
        if id == "screen" {
            // Merge the six diagnostics with their prerequisites, then keep
            // calendar order. Shared turns run once in the same library.
            let mut ids = BTreeSet::new();
            for target in [
                "changed-limit-return",
                "bag-withdraw",
                "scan",
                "route-winter",
                "terms",
                "reel-conflict",
            ] {
                let part = Self::new(target)?;
                ids.extend(part.cases.into_iter().map(|q| q.id));
                ids.extend(part.writes.into_iter().map(|w| w.id));
            }
            let mut study = Self::new("")?;
            study.cases.retain(|q| ids.contains(&q.id));
            study.writes.retain(|w| ids.contains(&w.id));
            assert_eq!(study.turns(), 20);
            return Ok(study);
        }
        let mut writes: Vec<Article> = serde_json::from_str(include_str!("articles.json")).unwrap();
        let mut heads = BTreeMap::new();
        for step in &mut writes {
            let (version, lines) = heads.entry(step.page.clone()).or_insert((0, Vec::new()));
            assert_eq!(step.kind == "create", *version == 0);
            if step.kind == "unchanged" {
                assert!(step.lines.is_empty() && !step.also.is_empty());
                step.lines.clone_from(lines);
            } else {
                *version += 1;
                lines.clone_from(&step.lines);
            }
            step.version = *version;
        }
        let cases = if writes.iter().any(|w| w.id == id) {
            Vec::new()
        } else {
            schedule(id)?
        };
        if !id.is_empty() {
            // Trace earlier editions and their dependencies in reverse time.
            let mut pages = BTreeSet::new();
            let wanted = cases
                .iter()
                .filter_map(|c| c.compare.as_deref())
                .next()
                .unwrap_or(id);
            writes.reverse();
            writes.retain(|w| {
                if w.id != wanted && !pages.contains(&w.page) {
                    return false;
                }
                pages.insert(w.page.clone());
                pages.extend(w.selection().into_keys());
                true
            });
            writes.reverse();
        }
        Ok(Self { cases, writes })
    }

    pub fn turns(&self) -> usize {
        self.writes.len()
            + self.cases.len()
            + 2 * self.cases.iter().filter(|q| q.compare.is_some()).count()
    }

    // Give fresh readers the same question. Expand a guide's dependencies
    // back to originals so an upstream article cannot enter that control.
    pub fn views(&self, case: &Case) -> (&Article, [Case; 3]) {
        let id = case.compare.as_deref().unwrap();
        let page = self.writes.iter().find(|w| w.id == id).unwrap();
        let mut originals: BTreeSet<_> = page.selection().into_keys().collect();
        for w in self.writes.iter().rev().filter(|w| w.month <= case.month) {
            if originals.remove(&w.page) {
                originals.extend(w.inputs().into_keys());
            }
        }
        let mut both = originals.clone();
        both.insert(page.page.clone());
        let result = [originals, BTreeSet::from([page.page.clone()]), both].map(|names| {
            let mut view = case.clone();
            view.only = Some(names.into_iter().collect());
            view
        });
        (page, result)
    }
}

impl Article {
    pub fn inputs(&self) -> BTreeMap<String, i64> {
        self.lines
            .iter()
            .flat_map(|line| brn2::references::in_text(line))
            .map(|(key, revision)| (key.to_owned(), revision.unwrap()))
            .collect()
    }

    pub fn selection(&self) -> BTreeMap<String, i64> {
        let mut keys = self.inputs();
        for source in &self.also {
            let (k, v) = source.rsplit_once('@').unwrap();
            keys.insert(k.to_owned(), v.parse().unwrap());
        }
        keys
    }

    pub fn prompt(&self) -> String {
        let rows = self
            .lines
            .iter()
            .map(|line| format!("{} — VALUE REF", line.split_once(" — ").unwrap().0))
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "Maintain this short field guide as of the end of 2026-{:02}. {} Read every selected record. Use only deciding sources for the requested fields. Ignore unrelated news, duplicate copies and proposals. If every field and citation is already current, return UNCHANGED. Otherwise use this exact heading and these plain lines in order. Replace VALUE with just the name, number, code, short phrase, day and month, or HH:MM. Preserve names and codes. Use lowercase for common nouns and statuses. Omit units already in the label. Replace REF with the supporting [[key@revision]] citations, separated by spaces. No extra lines or punctuation.\n# {}\n{rows}",
            self.month, self.request, self.page
        )
    }

    pub fn body(&self) -> String {
        format!("# {}\n{}", self.page, self.lines.join("\n"))
    }

    // Grade each saved claim next to its citations. Ordering of adjacent
    // references is immaterial. Added prose or a missing field still fails.
    pub fn check(&self, body: &str) -> PageMark<'_> {
        fn split(line: &str) -> (&str, Vec<&str>) {
            let mut parts = line.split("[[").map(str::trim);
            let fact = parts.next().unwrap();
            let mut refs: Vec<_> = parts.collect();
            refs.sort_unstable();
            (fact, refs)
        }
        let mut lines = body.lines().map(str::trim).filter(|s| !s.is_empty());
        let mut mark = PageMark {
            shape: lines.next() == Some(format!("# {}", self.page).as_str()),
            wrong_fields: Vec::new(),
            wrong_citations: Vec::new(),
            value_diffs: BTreeMap::new(),
        };
        for expected in &self.lines {
            let (fact, refs) = split(expected);
            let (text, citations) = split(lines.next().unwrap_or_default());
            let (label, expected) = fact.split_once(" — ").unwrap();
            let field = text.split_once(" — ").filter(|(key, _)| *key == label);
            mark.shape &= field.is_some();
            if text != fact {
                mark.wrong_fields.push(label);
                let reason = match field {
                    Some((_, value)) => super::score::difference(label, expected, Some(value)),
                    None => "missing or misplaced field",
                };
                mark.value_diffs.insert(label, reason);
            }
            if refs.is_empty() || refs != citations {
                mark.wrong_citations.push(label);
            }
        }
        mark.shape &= lines.next().is_none();
        mark
    }
}

#[derive(Debug, serde::Serialize)]
pub(super) struct PageMark<'a> {
    shape: bool,
    wrong_fields: Vec<&'a str>,
    wrong_citations: Vec<&'a str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    value_diffs: BTreeMap<&'a str, &'static str>,
}

impl PageMark<'_> {
    pub fn passed(&self) -> bool {
        self.shape && self.wrong_fields.is_empty() && self.wrong_citations.is_empty()
    }
}

#[test]
fn the_page_needs_every_fact_and_its_own_current_source() {
    let study = Study::new("booklet-pickup").unwrap();
    let w = study.writes.last().unwrap();
    let good = "# Booklet production\nCopies — 950 [[Visitor booklet@2]]\nInk — charcoal [[Visitor booklet@2]]\nFormat — folded A5 [[Visitor booklet@2]]\nJob — VP-663 [[email-e6a14c01@1]]\nCollection desk — C7 [[email-e6a14c01@1]]";
    assert!(w.check(good).passed());
    let mark = w.check(
        &good
            .replace("950", "800")
            .replace("C7 [[email-e6a14c01@1]]", "C7"),
    );
    assert!(mark.shape);
    assert_eq!(mark.wrong_fields, ["Copies"]);
    assert_eq!(mark.wrong_citations, ["Collection desk"]);
    let details = serde_json::json!(
        w.check(
            &good
                .replace("950", "950 SECRET")
                .replace("charcoal", "indigo")
        )
    );
    assert_eq!(
        details["value_diffs"],
        serde_json::json!({"Copies":"extra text", "Ink":"different value"})
    );
    assert!(!details.to_string().contains("SECRET"));
    for bad in [
        good.replace("950", "800"),
        good.replace("charcoal", "indigo"),
        good.replace("Visitor booklet@2", "Visitor booklet@1"),
        good.replace(
            "Job — VP-663 [[email-e6a14c01@1]]",
            "Job — VP-663 [[Visitor booklet@2]]",
        ),
        good.replace("Format — folded A5 [[Visitor booklet@2]]\n", ""),
        format!("{good}\nPaid — yes [[Visitor booklet@2]]"),
    ] {
        assert!(!w.check(&bad).passed(), "{bad}");
    }
    let prompt = w.prompt();
    assert!(
        prompt.contains("Collection desk") && !prompt.contains("C7") && !prompt.contains("VP-663")
    );
    let study = Study::new("reel-conflict").unwrap();
    let dispute = study.writes.last().unwrap();
    let valid = dispute.body();
    assert!(
        dispute
            .check(&valid.replace(
                "[[email-58ffa017@1]] [[email-c19861d7@1]]",
                "[[email-c19861d7@1]] [[email-58ffa017@1]]"
            ))
            .passed()
    );
    assert!(!dispute.check(&valid.replace("unknown", "UC-21")).passed());
    assert!(
        !dispute
            .check(&valid.replace(" [[email-58ffa017@1]]", ""))
            .passed()
    );
}

#[test]
fn paired_readers_get_the_same_task_and_only_verified_evidence_counts() {
    use super::{grade_read, json};
    let study = Study::new("").unwrap();
    let mut ids = BTreeSet::new();
    let mut pages = BTreeMap::new();
    assert!(study.writes.is_sorted_by_key(|s| s.month));
    for step in &study.writes {
        assert!(ids.insert(&step.id));
        assert!(step.check(&step.body()).passed());
        assert!(!step.lines.is_empty());
        assert!(!step.prompt().contains(&step.id));
        for (name, version) in step.inputs() {
            if let Some(head) = pages.get(&name) {
                assert_eq!(*head, version);
            }
        }
        pages.insert(step.page.clone(), step.version);
    }
    assert_eq!(pages.len(), 10);
    for c in study.cases.iter().filter(|c| c.compare.is_some()) {
        assert!(!ids.contains(&c.id));
        assert!(c.only.is_none() && !c.temporary && c.project.is_none());
        assert!(c.prerequisites().next().is_none());
        assert!(!study.cases.iter().any(|q| q.resume.as_ref() == Some(&c.id)));
        let (step, views) = study.views(c);
        assert_eq!(step.month, c.month);
        assert!(views.iter().all(|v| v.prompt() == c.prompt()));
        for pair in c.expected.as_object().unwrap().values() {
            // A guide can only stand in for the originals when it covers
            // the same fact with the same supporting revisions.
            assert!(
                step.lines.iter().any(|line| {
                    let value = line
                        .split_once(" — ")
                        .unwrap()
                        .1
                        .split_once(" [[")
                        .unwrap()
                        .0;
                    let refs: Vec<_> = brn2::references::in_text(line)
                        .map(|(key, revision)| format!("{key}@{}", revision.unwrap()))
                        .collect();
                    pair == &json!([value, refs])
                }),
                "{} lacks {pair}",
                step.page
            );
        }
        for source in c.sources() {
            let key = source.rsplit_once('@').unwrap().0.to_owned();
            assert!(views[0].only.as_ref().unwrap().contains(&key));
            assert!(views[2].only.as_ref().unwrap().contains(&key));
        }
        assert!(
            views[0]
                .only
                .as_ref()
                .unwrap()
                .iter()
                .all(|k| !pages.contains_key(k))
        );
        assert_eq!(
            views[1].only.as_deref().unwrap(),
            std::slice::from_ref(&step.page)
        );
    }
    let case = study.cases.iter().find(|c| c.id == "terms").unwrap();
    let (_, [raw, wiki, both]) = study.views(case);
    let r = json!({"answer":r#"{"july":["680",["[[Island printing@2]]"]],"current":["735",["[[Island printing@2]]"]]}"#,
        "opened":[{"key":"Island printing","revision":2}]});
    assert!(grade_read(&wiki, &r, Some("Island printing@2")).passed());
    assert!(grade_read(&both, &r, Some("Island printing@2")).passed());
    assert!(!grade_read(&raw, &r, Some("Island printing@2")).passed());
    assert!(!grade_read(&both, &r, None).passed());
    assert!(!grade_read(&both, &r, Some("Island printing@3")).passed());
    let r = json!({"answer":r#"{"july":["680",["[[email-920ca231@1]]"]],"current":["735",["[[email-723ed910@1]]"]]}"#,
        "opened":[{"key":"email-920ca231","revision":1},{"key":"email-723ed910","revision":1}]});
    assert!(grade_read(&both, &r, None).passed());
    assert!(!grade_read(&wiki, &r, None).passed());
}
