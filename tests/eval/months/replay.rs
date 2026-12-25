//! One calendar per client. Reading comparisons branch from the same
//! checkpoint and never feed an answer back into the calendar.
use super::{
    Library, Study, fixture,
    session::{Meter, Session},
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Results {
    groups: BTreeMap<String, (usize, usize)>,
    misses: Vec<String>,
    meters: BTreeMap<String, Meter>,
    wins: usize,
    losses: usize,
    unpaired: usize,
}

impl Results {
    fn record(&mut self, group: &str, id: &str, ok: bool) {
        let totals = self.groups.entry(group.into()).or_default();
        totals.1 += 1;
        if ok {
            totals.0 += 1;
        } else {
            self.misses.push(id.into());
        }
    }

    fn meter(&mut self, name: &str) -> &mut Meter {
        self.meters.entry(name.into()).or_default()
    }

    fn compare(&mut self, study: &Study, db: &Library, agent: Option<&str>, case: &super::Case) {
        let (page, views) = study.views(case);
        let available = page.exists(db);
        let verified = page
            .current(db)
            .then(|| format!("{}@{}", page.page, page.version));
        let labels = ["originals", "wiki", "both"];
        let mut passed = [None; 3];
        let offset = self.groups.get("wiki").map_or(0, |g| g.1) % 3;
        for i in [0, 1, 2].map(|i| (i + offset) % 3) {
            let name = labels[i];
            let id = format!("{}/{name}", case.id);
            let citation = if i == 0 { None } else { verified.as_deref() };
            // If creation failed, keep the originals-only control. A
            // missing article cannot qualify as a matched hybrid trial.
            let ok = if i != 0 && !available {
                println!("{id} blocked by missing page");
                None
            } else {
                let copy = Library(tempfile::tempdir().unwrap());
                db.run(&["backup", copy.0.path().to_str().unwrap()], "");
                println!("Reading {id}");
                Session::default().ask(agent, &copy, &views[i], citation, self.meter(name))
            };
            passed[i] = ok;
            self.record(name, &id, ok == Some(true));
        }
        if let [Some(originals), Some(wiki), Some(both)] = passed {
            self.wins += usize::from(!originals && both);
            self.losses += usize::from(originals && !both);
            println!(
                "{} originals={originals} wiki={wiki} both={both} page_verified={}",
                case.id,
                verified.is_some()
            );
        } else {
            self.unpaired += 1;
            println!("{} incomplete comparison", case.id);
        }
    }
}

pub(super) fn run(study: &Study, agent: Option<&str>) -> Vec<String> {
    let mut db = Library(tempfile::tempdir().unwrap());
    db.run(&["init"], "");
    let mut session = Session::default();
    let mut results = Results::default();
    let last = study
        .cases
        .iter()
        .map(|q| q.month)
        .chain(study.writes.iter().map(|w| w.month))
        .max()
        .unwrap();
    for month in 6..=last {
        fixture::month(&db, month);
        if month == 9 {
            db = super::super::recovered(&db);
        }
        fixture::inspect(&db, month);
        for write in study.writes.iter().filter(|w| w.month == month) {
            let ok = write.write(&db, agent, results.meter("writing"));
            results.record(&write.kind, &write.id, ok);
        }
        for case in study.cases.iter().filter(|c| c.month == month) {
            for source in case.sources().into_iter().filter(|s| !s.starts_with('$')) {
                let (key, rev) = source.rsplit_once('@').unwrap();
                let note = db.run(&["read", key], "");
                assert_eq!(
                    note["revision"],
                    rev.parse::<i64>().unwrap(),
                    "{} requires {source}",
                    case.id
                );
            }
            if case.compare.is_some() {
                results.compare(study, &db, agent, case);
            } else if agent.is_some() {
                let ok = session.ask(agent, &db, case, None, results.meter("chat"));
                results.record(&case.group, &case.id, ok == Some(true));
            }
        }
    }
    if let Some(agent) = agent {
        assert_eq!(
            results.groups.values().map(|g| g.1).sum::<usize>(),
            study.turns()
        );
        for (group, (correct, total)) in results.groups {
            println!("{agent} {group} {correct}/{total}");
        }
        for (group, m) in results.meters {
            m.report(agent, &group);
        }
        println!(
            "{agent} both vs originals gained={} lost={} incomplete={}",
            results.wins, results.losses, results.unpaired
        );
    } else {
        println!(
            "{} chat cases checked for sources. {} scripted writes, {} scripted comparison reads. No model scores.",
            study.cases.len(),
            study.writes.len(),
            results.groups.get("wiki").map_or(0, |g| g.1 * 3)
        );
    }
    results.misses
}

#[test]
fn original_evidence_can_rescue_a_read_without_repairing_the_article() {
    let study = Study::new("masters-exception").unwrap();
    let case = &study.cases[0];
    let page = &study.writes[0];
    let db = Library::new();
    db.save(
        "Archive format meeting",
        "0",
        "WAV. 90 seconds. Siret Vaher approves exceptions.",
    );
    let mut missing = Results::default();
    missing.compare(&study, &db, None, case);
    assert_eq!(
        missing.misses,
        ["masters-exception/wiki", "masters-exception/both"]
    );
    assert_eq!(missing.losses, 0);
    assert_eq!(missing.unpaired, 1);

    let wrong = page.body().replace("Siret Vaher", "Another Name");
    let reply = super::maintenance::scripted(
        &db,
        &["article", "codex", &page.page, "Archive format meeting"],
        &page.prompt(),
        &["Archive format meeting"],
        &wrong,
    );
    assert_eq!(reply["changed"], true);
    let mut scored = Results::default();
    scored.compare(&study, &db, None, case);
    assert_eq!(scored.misses, ["masters-exception/wiki"]);
    assert_eq!(scored.unpaired, 0);
    assert!(!page.current(&db));
    assert_eq!(
        db.run(&["chats"], "")["conversations"],
        serde_json::json!([])
    );
}

#[test]
fn updating_the_walk_leaves_the_volunteer_guide_stale_until_repaired() {
    let study = Study::new("crew-update").unwrap();
    let [walk, crew, walk_update, crew_update] = study.writes.as_slice() else {
        panic!("Expected two creations and two repairs");
    };
    let db = Library::new();
    db.save("Walk route card", "0", "Old route");
    db.save(
        "Walk route card",
        "1",
        "Library, 50 minutes, amber markers.",
    );
    db.save("Exhibition roster", "0", "Mira Laas leads the site.");
    let mut meter = Meter::default();
    assert!(walk.write(&db, None, &mut meter));
    assert!(crew.write(&db, None, &mut meter));
    db.save(
        "Walk route card",
        "2",
        "Fountain, 55 minutes, amber markers.",
    );
    assert!(!walk.current(&db));
    assert!(!crew.current(&db));
    let pending = db.run(&["attention"], "");
    assert_eq!(pending["attention"][1]["review_first"], walk.page);
    assert!(walk_update.write(&db, None, &mut meter));
    assert!(!crew.current(&db));
    assert_eq!(db.run(&["attention"], "")["attention"][0]["key"], crew.page);
    assert!(crew_update.write(&db, None, &mut meter));
    assert_eq!(
        db.run(&["attention"], "")["attention"],
        serde_json::json!([])
    );
    assert_eq!(meter.turns, 0);
}
