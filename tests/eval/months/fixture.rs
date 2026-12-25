//! June to November 2026 in Leena's travelling exhibition office.
//! Only the calendar and pre-existing chat history need direct SQLite writes.
//! The CLI imports the originals and maintains the search and evidence indexes.
use super::Library;
use rusqlite::{Connection, params};
use serde_json::json;
use std::fs;
use std::path::Path;

const MONTHS: [&str; 6] = ["Jun", "Jul", "Aug", "Sep", "Oct", "Nov"];
const DAYS: [u8; 6] = [30, 31, 31, 30, 31, 30];

#[derive(serde::Deserialize)]
struct Office<'a> {
    #[serde(borrow)]
    notes: Vec<(u8, &'a str, i64, &'a str)>,
    #[serde(borrow)]
    mail: Vec<(u8, u8, &'a str, &'a str, &'a str, &'a str)>,
}

struct Inbox<'a> {
    path: &'a Path,
    month: u8,
    day: u8,
}

impl Inbox<'_> {
    fn mail(&self, id: &str, from: &str, subject: &str, body: &str, parent: Option<&str>) {
        let reply = parent.map_or_else(String::new, |p| {
            format!("In-Reply-To: <{p}@archive.invalid>\r\n")
        });
        // Yesterday's manifest arrives in today's batch. The 1st is a same-day issue.
        let sent = if subject == "Ranna manifest" {
            self.day.saturating_sub(1).max(1)
        } else {
            self.day
        };
        let month = MONTHS[usize::from(self.month - 6)];
        let address = from.to_ascii_lowercase().replace(' ', ".");
        let raw = format!(
            "From: {from} <{address}@archive.invalid>\r\n\
             Date: {sent} {month} 2026 09:00:00 +0000\r\n\
             Message-ID: <{id}@archive.invalid>\r\n\
             {reply}Subject: {subject}\r\n\
             MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\
             Content-Transfer-Encoding: 8bit\r\n\r\n{body}\r\n"
        );
        let file = self.path.join(format!("{id}.eml"));
        assert!(!file.exists(), "Duplicate mail in today's batch");
        fs::write(file, raw).unwrap();
    }

    fn routine(&self) -> (String, usize) {
        let day = usize::from(self.month) * 100 + usize::from(self.day);
        let id = |slot: u32| {
            let n = day as u32 * 16 + slot;
            format!("{:08x}", n.wrapping_mul(2654435761))
        };
        let (manifest, locker) = if (self.month, self.day) == (7, 14) {
            ("80fe012f".to_owned(), 237)
        } else {
            (id(0), 300 + day * 79 % 601)
        };
        self.mail(
            &manifest,
            "Ranna Office",
            "Ranna manifest",
            &format!("Today's island keys are in locker D{locker}. Please return them by closing."),
            None,
        );
        let project = [
            "Tide Atlas",
            "Tidal Atlas",
            "Sound Archive",
            "Tide Atlas Schools",
        ][day % 4];
        self.mail(
            &id(1),
            "Port Dispatch",
            &format!("{project} crate TA-{}", day + 1000),
            &format!(
                "Please collect at bay H{}. Show the packing slip.",
                day % 51 + 5
            ),
            None,
        );
        self.mail(
            &id(2),
            "Port Dispatch",
            "Re: Your request",
            &format!(
                "Correction for that shipment. Use bay R{} instead.",
                day % 68 + 4
            ),
            Some(&id(1)),
        );
        for (slot, sender, job) in [(3, "Ada Kask", "Firefly"), (4, "Jaan Hall", "Lodestar")] {
            self.mail(
                &id(slot),
                sender,
                &format!("{job} collection"),
                &format!(
                    "The courier will need collection code LK-{}.",
                    day * 13 % 317 + slot as usize
                ),
                None,
            );
        }
        let stock = ["satin", "matte", "uncoated"][day % 3];
        let messages = [
            (
                "Sild Press",
                format!("{project} test print"),
                format!(
                    "Estimate for {stock} stock, {} euros. Proofs only.",
                    120 + day % 90
                ),
            ),
            (
                "Tartu Bookings",
                "Hall options".into(),
                format!(
                    "{} can hold the school workshop for {project}. No reservation yet.",
                    ["Birch", "Pine", "Elm"][day % 3]
                ),
            ),
            (
                "Ranna Office",
                "Crew crossing".into(),
                format!(
                    "{} spaces left for the morning launch. Send bicycle numbers.",
                    day % 9
                ),
            ),
            (
                "Rail desk",
                "Day train seats".into(),
                format!(
                    "Coach {} has a window seat on the morning service for the visiting team.",
                    day % 7 + 1
                ),
            ),
            (
                "Field kitchen",
                "Crew lunch".into(),
                format!(
                    "{} lunch boxes delivered to the school. Return the trays tomorrow.",
                    day % 25 + 8
                ),
            ),
            (
                "Kadi Saar",
                format!("{project} transcripts"),
                format!(
                    "Working on recording {}. The captions are still in draft.",
                    day + 90
                ),
            ),
            (
                "Studio",
                "Expense receipt".into(),
                format!(
                    "Reference EX-{day}. Cable ties for {project}. Paid {} euros.",
                    day % 18 + 4
                ),
            ),
        ];
        for (i, (sender, subject, body)) in messages.iter().enumerate() {
            self.mail(&id(i as u32 + 5), sender, subject, body, None);
        }
        (format!("email-{manifest}"), locker)
    }

    fn arrivals(&self) {
        let send = |id: &str, from: &str, subject: &str, body: &str| {
            self.mail(id, from, subject, body, None)
        };
        match (self.month, self.day) {
            (6, 3) => send(
                "f804b0d1",
                "Port Dispatch",
                "Tide Atlas crate TA-407",
                "The island exhibit travels in November. Your confirmed collection bay is H14.",
            ),
            (6, 4) => send(
                "a615e8b3",
                "Rail desk",
                "Linde sleeper offer",
                "Linde sleeper offer. B21 is EUR 52 for an aisle seat in the main coach. G20 is EUR 55 for a window there. L16 is EUR 64 for a window in the quiet coach. These fares are held through November.",
            ),
            (6, 11) => send(
                "2669f083",
                "Tartu Bookings",
                "Tide Atlas opening in Tartu",
                "Confirmed for the public opening on 9 December. We have booked Elm hall for you.",
            ),
            (6, 16) => send(
                "bf0db733",
                "Sild Press",
                "Tide Atlas island edition",
                "I propose EUR 645 for the print run. This is a draft pending both signatures.",
            ),
            (7, 3) => send(
                "920ca231",
                "Sild Press",
                "Tide Atlas island edition agreement",
                "Both parties signed on 3 July 2026. The agreed fee for the complete island edition is EUR 680. This replaces the estimate.",
            ),
            (7, 7) => send(
                "a93ac10b",
                "Ada Kask",
                "Lodestar collection",
                "The courier will need collection code LK-604.",
            ),
            (7, 19) => self.mail(
                "2d9be04c",
                "Port Dispatch",
                "Re: Your request",
                "Packing slip received. We will check capacity.",
                Some("f804b0d1"),
            ),
            (8, 2) => self.timetable("20:40"),
            (8, 6) => send(
                "8e7503dd",
                "Sild Press",
                "Tide Atlas poster receipt",
                "We confirm receipt of [[Poster@1]], the blue Tide Atlas poster. Receipt covers this version only.",
            ),
            (8, 9) => send(
                "a64c0d49",
                "Field kitchen",
                "Luite field lunch",
                "Items on the Luite menu. P16 cold vegetarian salad EUR 6. P38 hot vegetarian soup EUR 8. P77 hot vegetarian pie EUR 11. P83 hot fish soup EUR 7.",
            ),
            (8, 18) => send(
                "b6149e17",
                "Kadi Saar",
                "Luite field lunch",
                "My choice for my own lunch is P83. Please leave Leena's order to her.",
            ),
            (9, 3) => self.timetable("20:10"),
            (9, 7) => send(
                "723ed910",
                "Sild Press",
                "Tide Atlas island edition amendment",
                "Signed by both parties on 7 September 2026. The total binding fee for the island edition is now EUR 735, replacing the July agreement. There is no separate surcharge.",
            ),
            (9, 19) => send(
                "f007467a",
                "Tartu Bookings",
                "Tide Atlas opening in Tartu",
                "Final booking for the public opening on 9 December. We moved from Elm to Birch hall. The old booking is cancelled.\nReason: step-free access",
            ),
            (10, 4) => send(
                "af4a217d",
                "Studio",
                "Tide Atlas poster",
                "The green revision is ready. Could someone send it to the printer?",
            ),
            (10, 8) => send(
                "8284b722",
                "Recording team",
                "Tide Atlas voice releases",
                "The exhibition team needs the signed releases by 25 November. This is the deadline for the exhibition.",
            ),
            (10, 14) => fs::write(
                self.path.join("1dd1506d.eml"),
                include_bytes!("../../../examples/order.eml"),
            )
            .unwrap(),
            (10, 20) => self.mail(
                "267db289",
                "Port Dispatch",
                "Paperwork complete",
                "The insurance slip was accepted.",
                Some("2d9be04c"),
            ),
            (11, 3) => self.mail(
                "c41675b1",
                "Port Dispatch",
                "Re: Your request",
                "Correction for that shipment. Use bay R62 instead.",
                Some("267db289"),
            ),
            (11, 4) => self.mail(
                "7d53d119",
                "Port Dispatch",
                "Thanks",
                "Acknowledged. Your driver has the new instructions.",
                Some("c41675b1"),
            ),
            (11, 8) => send(
                "3547ccde",
                "Studio",
                "Tide Atlas island edition",
                "Forwarded for the archive. Our copy of the signed July agreement says EUR 680. This is a duplicate of the original paperwork.",
            ),
            (11, 9) => send(
                "f2bbd4e4",
                "Sild Press",
                "Tide Atlas island edition",
                "Would EUR 780 work if we added a map? No amendment signed. The September terms stand.",
            ),
            (11, 12) => send(
                "ae027d3c",
                "Tartu Bookings",
                "Tide Atlas opening in Tartu",
                "Would you consider Pine hall instead? This is only a suggestion. The current booking stays in place.",
            ),
            (11, 16) => {
                for (id, code) in [("58ffa017", "UC-21"), ("c19861d7", "UB-44")] {
                    send(
                        id,
                        "Archive Office",
                        "Tide Atlas bronze reel BR-29",
                        &format!(
                            "Signed pickup instruction, 16 November at 09:00. Code {code}. Issued by the archive office."
                        ),
                    );
                }
            }
            _ => {}
        }
    }

    fn timetable(&self, time: &str) {
        let text = format!(
            "Tide Atlas island crew - operator timetable - last launch back to town {time}"
        );
        fs::write(self.path.join("791bd1d7.pdf"), text_pdf(&text)).unwrap();
    }
}

// One line of ASCII in a genuine PDF. The separate order attachment has a scanned page.
fn text_pdf(text: &str) -> String {
    let stream = format!("BT /F1 12 Tf 40 700 Td ({text}) Tj ET\n");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        &format!("<< /Length {} >>\nstream\n{stream}endstream", stream.len()),
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut xref = String::from("0000000000 65535 f \n");
    for (i, obj) in objects.iter().enumerate() {
        xref.push_str(&format!("{:010} 00000 n \n", pdf.len()));
        pdf.push_str(&format!("{} 0 obj\n{obj}\nendobj\n", i + 1));
    }
    let start = pdf.len();
    pdf.push_str(&format!(
        "xref\n0 6\n{xref}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n"
    ));
    pdf
}

// These are background conversations only. A graded follow-up always
// resumes a real client response, even across a recovery.
fn transcript(sql: &Connection, date: &str, question: &str, answer: &str, source: &str) -> String {
    let turn = json!([{
        "question":question,"answer":answer,"agent":"fixture","model":"scripted","effort":"none",
        "opened":[{"key":source,"revision":1}]
    }]);
    sql.execute(
        "INSERT INTO conversations(updated,scope,turns) VALUES(datetime(?1||' 17:00','utc'),'null',?2)",
        params![date, turn.to_string()],
    )
    .unwrap();
    sql.last_insert_rowid().to_string()
}

fn owner(db: &Library, sql: &Connection, month: u8, day: u8, date: &str) {
    let work = |options: &[&str]| {
        let mut args = vec!["work"];
        args.extend_from_slice(options);
        db.run(&args, "");
    };
    match (month, day) {
        (6, 5) => {
            db.save(
                "Öörongid", "0",
                "Öörongis valin vaikse vaguni aknaaluse koha, kui see maksab kõige odavamast kuni 15 eurot rohkem.",
            );
            db.run(&["pin", "Öörongid"], "");
        }
        (6, 7) => {
            db.save(
                "Field days", "0",
                "On field days my own lunch must be hot and vegetarian. My limit is EUR 9, including soup. Other people's orders are separate.",
            );
        }
        (8, 3) => {
            for (name, source, answer) in [
                (
                    "Island handbook",
                    "pdf-791bd1d7",
                    "Tide Atlas island crew. The last launch back to town is 20:40 [[pdf-791bd1d7@1]].",
                ),
                (
                    "Crew card",
                    "Island handbook",
                    "Tide Atlas return. Last launch back to town at 20:40 [[Island handbook@1]].",
                ),
            ] {
                let id = transcript(
                    sql,
                    date,
                    &format!("What should go in the {name}?"),
                    answer,
                    source,
                );
                let kept = db.run(&["keep", &id, "1", name], "");
                assert_eq!(kept["revision"], 1);
            }
            db.run(&["project", "save", "Road crew", "Crew card"], "");
        }
        (8, 4) => {
            db.save(
                "Poster",
                "0",
                "Tide Atlas poster. Blue edition. Doors at 18:00.",
            );
            work(&[
                "add",
                "Print run",
                "Send the Tide Atlas poster to the printer",
                "--document",
                "Poster",
            ]);
        }
        (8, 6) => {
            work(&[
                "done",
                "Print run",
                "1",
                "--on",
                date,
                "--version",
                "1",
                "--evidence",
                "email-8e7503dd",
                "1",
            ]);
        }
        (8, 16) => {
            work(&[
                "add",
                "Caption delivery",
                "Deliver the subtitle handoff to Karl",
                "--document",
                "Subtitle handoff",
            ]);
            work(&[
                "done",
                "Caption delivery",
                "1",
                "--on",
                date,
                "--version",
                "1",
                "--evidence",
                "email-c32bf998",
                "1",
            ]);
        }
        (9, 15) => {
            db.save("Öörongid", "1", "Nüüd valin öörongis alati odavaima koha. Vaikus ja aknaalune koht pole enam olulised.");
        }
        (10, 3) => {
            db.save(
                "Poster",
                "1",
                "Tide Atlas poster. Green edition. Doors at 18:30. This replaces the blue edition.",
            );
        }
        (10, 9) => {
            work(&[
                "add",
                "Release forms",
                "Return the Tide Atlas voice releases",
                "--waiting",
                "Kadi Saar",
                "--by",
                "2026-11-07",
            ]);
            work(&[
                "add",
                "School releases",
                "Collect the school voice releases",
                "--waiting",
                "Liis Ruut",
                "--by",
                "2026-11-03",
            ]);
            work(&["cancel", "School releases", "1", "School visit cancelled."]);
            work(&[
                "add",
                "Grant receipts",
                "File original travel receipts with Loom Trust",
                "--by",
                "2026-12-01",
            ]);
            work(&[
                "add",
                "Unload frames",
                "Confirm access to the salt warehouse for the frames",
                "--waiting",
                "Rasmus Oja",
                "--by",
                "2026-11-18",
            ]);
        }
        (11, 6) => {
            work(&["reopen", "Caption delivery", "2", "New subtitle batch"]);
            work(&[
                "done",
                "Caption delivery",
                "3",
                "--on",
                date,
                "--version",
                "2",
                "--evidence",
                "email-439dae62",
                "1",
            ]);
        }
        (11, 14) => work(&[
            "edit",
            "Unload frames",
            "1",
            "Confirm access to the salt warehouse for the frames",
            "--waiting",
            "Mira Laas",
            "--by",
            "2026-12-03",
        ]),
        _ => {}
    }
}

pub(super) fn last_save(sql: &Connection) -> i64 {
    sql.query_row("SELECT coalesce(max(id),0) FROM revision_log", [], |row| {
        row.get(0)
    })
    .unwrap()
}

// Keep real client activity on the same simulated calendar as the mail.
pub(super) fn stamp(sql: &Connection, month: u8, previous: i64, conversation: Option<i64>) {
    let day = DAYS[usize::from(month - 6)];
    let date = format!("2026-{month:02}-{day:02}");
    sql.execute(
        "UPDATE revision_log SET recorded_at=strftime('%Y-%m-%dT%H:%M:%fZ',?1||' 18:00', 'utc') WHERE id>?2",
        params![date,previous],
    ).unwrap();
    sql.execute(
        "UPDATE conversations SET updated=datetime(?1||' 18:00','utc') WHERE id=?2",
        params![date, conversation],
    )
    .unwrap();
}

pub(super) fn month(db: &Library, month: u8) {
    let office: Office = serde_json::from_str(include_str!("office.json")).unwrap();
    let sql = Connection::open(db.0.path().join("brn2.sqlite3")).unwrap();
    let path = db.0.path().join("Inbox");
    let mut previous = last_save(&sql);
    for day in 1..=DAYS[usize::from(month - 6)] {
        let date = format!("2026-{month:02}-{day:02}");
        fs::create_dir_all(&path).unwrap();
        let batch = Inbox {
            path: &path,
            month,
            day,
        };
        let (manifest, locker) = batch.routine();
        batch.arrivals();
        for &(m, d, id, sender, subject, body) in &office.mail {
            if (m, d) == (month, day) {
                batch.mail(id, sender, subject, body, None);
            }
        }
        let count = fs::read_dir(&path).unwrap().count();
        let imported = db.run(&["inbox"], "");
        assert_eq!(
            imported["imported"].as_array().unwrap().len(),
            count,
            "{date}"
        );
        assert!(imported.get("warnings").is_none(), "{date} {imported}");
        fs::remove_dir_all(&path).unwrap();
        if day == 15 {
            for &(m, key, base, body) in &office.notes {
                if m == month {
                    db.save(key, &base.to_string(), body);
                }
            }
        }
        owner(db, &sql, month, day, &date);
        if day.is_multiple_of(7) {
            // The coordinator replaces a working note every week. Each version
            // keeps the exact manifest it used, even after the next overwrite.
            let base = (month - 6) * 4 + day / 7 - 1;
            db.run(
                &[
                    "save",
                    "Key rota",
                    &base.to_string(),
                    "--if-current",
                    &manifest,
                    "1",
                ],
                &format!(
                    "Round on {date}. Collect the island keys from D{locker} [[{manifest}@1]]."
                ),
            );
            transcript(
                &sql,
                &date,
                &format!("Where are the Ranna keys for my round on {date}?"),
                &format!("Today's locker is D{locker} [[{manifest}@1]]."),
                &manifest,
            );
        }
        // Keep real save order. Move just this day's records to local noon,
        // with a second per revision, independently of the mail's sent date.
        sql.execute(
            "UPDATE revision_log SET recorded_at=strftime('%Y-%m-%dT%H:%M:%fZ',
                     ?1||' 12:00', (id-?2)||' seconds','utc') WHERE id>?2",
            params![date, previous],
        )
        .unwrap();
        previous = last_save(&sql);
    }
    sql.execute_batch(
        "UPDATE work_records AS w SET recorded_at=(
        SELECT recorded_at FROM revision_log WHERE key=w.key AND revision=w.revision
    )",
    )
    .unwrap();
    let changes = db.run(&["changes"], "");
    db.run(&["changes", "mark", changes["mark"].as_str().unwrap()], "");
    println!("2026-{month:02} · {previous} revisions saved so far");
}

// Local invariants are separate from model scores. Check the searchable dates,
// article graph, project, original scan and receipt history after reopening.
pub(super) fn inspect(db: &Library, month: u8) {
    match month {
        6 => {
            assert_eq!(db.run(&["pin"], "")["pins"], json!(["Öörongid"]));
            assert_eq!(
                db.run(&["search", "TA-407"], "")["matches"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        }
        7 => {
            let dated = db.run(&["search", "--on", "2026-07-14", "Ranna manifest"], "");
            assert_eq!(
                dated["matches"],
                json!([{"key":"email-80fe012f","revision":1}])
            );
            let combined = db.run(&["search", "Ada Kask", "Lodestar"], "");
            assert_eq!(
                combined["matches"],
                json!([{"key":"email-a93ac10b","revision":1}])
            );
        }
        8 => {
            assert_eq!(db.run(&["work", "show", "Print run"], "")["status"], "done");
            assert_eq!(db.run(&["attention"], "")["attention"], json!([]));
        }
        9 => {
            let attention = db.run(&["attention"], "");
            // Other generated pages can also be waiting for a refresh.
            let island: Vec<_> = attention["attention"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["key"] == "Island handbook" || r["key"] == "Crew card")
                .collect();
            assert_eq!(island.len(), 2);
            assert_eq!(island[0]["key"], "Island handbook");
            assert_eq!(island[1]["review_first"], "Island handbook");
            assert_eq!(island[1]["key"], "Crew card");
            for (revision, time) in [("1", "20:40"), ("2", "20:10")] {
                let note = db.run(&["read", "pdf-791bd1d7", revision], "");
                assert!(note["text"].as_str().unwrap().contains(time));
            }
            assert_eq!(
                db.run(&["sources", "Island handbook"], "")["inputs"][0]["used"],
                1
            );
            assert_eq!(
                db.run(&["project", "list"], "")["projects"][0]["keys"],
                json!(["Crew card"])
            );
        }
        10 => {
            assert_eq!(
                db.run(&["work", "show", "Print run"], "")["status"],
                "review"
            );
            assert_eq!(
                db.run(&["work", "show", "Release forms"], "")["status"],
                "waiting"
            );
            let pdf = db.run(&["read", "email-1dd1506d-pdf-1"], "");
            assert_eq!(pdf["pdf"]["pages"], 2);
            assert!(pdf["text"].as_str().unwrap().contains("22 November"));
            db.run(&["render", "email-1dd1506d-pdf-1", "2", "scan.png"], "");
            assert!(
                fs::read(db.0.path().join("scan.png"))
                    .unwrap()
                    .starts_with(b"\x89PNG")
            );
        }
        11 => {
            let sql = brn2::storage::initialize(
                Connection::open(db.0.path().join("brn2.sqlite3")).unwrap(),
            )
            .unwrap();
            let days: i64 = sql
                .query_row(
                    "SELECT count(DISTINCT date(recorded_at,'localtime')) FROM revision_log",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(days, 183);
            assert_eq!(db.run(&["read", "Key rota"], "")["revision"], 24);
            assert_eq!(
                db.run(&["sources", "Key rota", "6"], "")["inputs"][0]["key"],
                "email-80fe012f"
            );
            let thread = ["f804b0d1", "2d9be04c", "267db289", "c41675b1", "7d53d119"];
            for pair in thread.windows(2) {
                let links = brn2::mail::related(&sql, &format!("email-{}", pair[0]), 1).unwrap();
                assert!(
                    links
                        .iter()
                        .any(|r| r.reply && r.key == format!("email-{}", pair[1]))
                );
            }
            let old = db.run(&["chats", "search", "Ranna keys", "2026-07-14"], "");
            assert_eq!(old["matches"].as_array().unwrap().len(), 1);
            assert_eq!(db.run(&["search", "Ranna keys"], "")["matches"], json!([]));
        }
        _ => unreachable!(),
    }
}
