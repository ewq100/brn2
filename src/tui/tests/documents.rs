use super::*;

#[test]
#[cfg(target_os = "macos")]
fn preview_of_an_old_pdf_uses_its_own_bytes_and_leaves_no_copy_after_quit() {
    use crate::notes::{Import, Pdf};
    let (_dir, mut app) = in_library();
    for (n, sign) in ["First", "Newer"].iter().enumerate() {
        let file = Import {
            path: "report.pdf".to_string(),
            original: Some(format!("%PDF-{sign}").into_bytes()),
        };
        app.db
            .save_pdf(
                "Report",
                n as i64,
                format!("Report {sign}"),
                Some(file),
                &[],
                Pdf {
                    attachment: None,
                    pages: if n == 0 { 1 } else { 0 },
                    automatic: false,
                },
            )
            .unwrap();
    }
    app.reload(None).unwrap();
    assert!(!draw(&mut app, 42, 10).contains("p PDF page"));
    press(&mut app, &[Char('p')]);
    assert!(app.prompt.is_none());
    press(&mut app, &[Char('h')]);
    assert!(draw(&mut app, 42, 10).contains("p PDF page"));
    press(&mut app, &[Char('p'), Char('0'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("Enter a page from 1 to 1"));
    assert_eq!(app.input.text, "0");
    press(
        &mut app,
        &[Backspace, Char('2'), Enter, Backspace, Char('x'), Enter],
    );
    assert_eq!(app.input.text, "x");
    assert!(app.prompt.is_some());
    press(&mut app, &[Esc]);
    assert!(app.prompt.is_none());
    let mut preview = PathBuf::new();
    app.preview_pdf(|path| {
        preview = path.to_owned();
        assert_eq!(std::fs::read(path)?, b"%PDF-First");
        std::fs::write(path, "Changes in the viewer")?;
        Ok(())
    })
    .unwrap();
    assert!(preview.is_file());
    let old = app.db.read("Report", Some(1)).unwrap();
    assert_eq!(
        crate::pdf::document(&mut app.db, &old).unwrap(),
        b"%PDF-First"
    );
    drop(app);
    assert!(!preview.exists());
}

#[test]
fn a_new_inbox_capture_cannot_displace_a_question_or_its_evidence() {
    let (dir, mut app) = in_library();
    save(&mut app.db, "Initial", 0, "Question target", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("What changed?");
    let inbox = dir.path().join("Inbox");
    std::fs::create_dir(&inbox).unwrap();
    std::fs::write(inbox.join("Teams - Planning - abc.md"), "New arrival").unwrap();
    let batch = crate::inbox::sync(&mut app.db, &inbox).unwrap();
    app.imported(batch).unwrap();
    assert_eq!(app.scope(), ["Initial"]);
    assert_eq!(app.input.text, "What changed?");
    assert!(draw(&mut app, 95, 24).contains("Library updated"));
    press(&mut app, &[Esc, Char('I')]);
    assert!(draw(&mut app, 95, 24).contains("teams-abc"));
    press(&mut app, &[Esc, Char('R')]);
    assert!(app.keys.iter().any(|k| k == "teams-abc"));
    assert!(!app.inbox_changed);
}

#[test]
#[cfg(target_os = "macos")]
fn view_only_the_recorded_pages_of_an_answer_or_saved_source() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Report", 0, "Original", &[]);
    app.db
        .save_article(
            "Brief",
            0,
            "# Summary\nSee page 99 [[Report@1]]".into(),
            &[("Report", 1)],
            vec![("Report".into(), 2), ("Report".into(), 5)],
            &serde_json::json!({}),
        )
        .unwrap();
    save(&mut app.db, "Report", 1, "Replacement", &[]);
    app.reload(Some("Brief")).unwrap();
    press(&mut app, &[Char('p')]);
    assert!(app.prompt.is_none());
    press(&mut app, &[Char('s')]);
    assert!(draw(&mut app, 100, 24).contains("View inspected page"));
    press(&mut app, &[Char('p')]);
    assert!(app.prompt.is_none());
    assert_eq!(app.next_page(), Some(("Report".into(), 1, 2)));
    assert_eq!(app.next_page(), Some(("Report".into(), 1, 5)));
    assert_eq!(app.next_page(), Some(("Report".into(), 1, 2)));
    press(&mut app, &[Esc]);
    assert_eq!(app.next_page(), None);
    app.pending = Some(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": "See [[Other@5]] page 99",
            "pages": [{"key":"Report","revision":2,"page":3}]
        }))
    }));
    finish_turn(&mut app);
    press(&mut app, &[Char('g')]);
    assert_eq!(app.next_page(), Some(("Report".into(), 2, 3)));
}

#[test]
#[cfg(target_os = "macos")]
#[ignore = "requires Poppler pdftotext and pdftoppm on PATH"]
fn preview_reopens_the_pinned_scan_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Notes::open(dir.path()).unwrap();
    let file = dir.path().join("message.eml");
    std::fs::write(&file, include_bytes!("../../../examples/order.eml")).unwrap();
    crate::inbox::import(&mut db, "Order", &file).unwrap();
    let key = "Order-pdf-1";
    let pdf = db.read(key, None).unwrap();
    let first = crate::pdf::render(&mut db, &pdf, 1, &Default::default()).unwrap();
    let expected = crate::pdf::render(&mut db, &pdf, 2, &Default::default()).unwrap();
    db.save_article(
        "Brief",
        0,
        "# Gate\nSee [[Order-pdf-1@1]]".into(),
        &[(key, 1)],
        vec![(key.into(), 2)],
        &serde_json::json!({}),
    )
    .unwrap();
    std::fs::remove_file(file).unwrap();

    let check = |app: &mut App, expected: &[u8], caption: &str| {
        let start = Instant::now();
        while !app.preview.ready() {
            assert!(start.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut image = PathBuf::new();
        let notice = app
            .preview
            .finish(|path| {
                image = path.to_path_buf();
                assert_eq!(std::fs::read(path)?, expected);
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert!(notice.contains(caption), "{notice}");
        assert!(image.is_file());
        image
    };

    let mut app = library(dir.path());
    app.reload(Some(key)).unwrap();
    press(&mut app, &[Char('p'), Char('3'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("Enter a page from 1 to 2"));
    save(&mut db, key, 1, "Changed", &[]);
    drop(db);
    press(&mut app, &[Backspace, Char('2'), Enter]);
    let current = check(&mut app, &expected, "v1 · page 2 · p");
    drop(app);
    assert!(!current.exists());

    let mut app = library(dir.path());
    app.reload(Some(key)).unwrap();
    press(&mut app, &[Char('h'), Char('p'), Char('2'), Enter, Esc]);
    let history = check(&mut app, &expected, "v1 · page 2 · p");
    app.reload(Some("Brief")).unwrap();
    let selection = app.selected();
    press(&mut app, &[Char('l'), Enter]);
    assert!(draw(&mut app, 42, 10).contains("p PDF page"));
    control(&mut app, 'p');
    app.paste("PDF page");
    assert!(draw(&mut app, 80, 20).contains("Open PDF page in Preview"));
    press(&mut app, &[Enter]);
    assert!(draw(&mut app, 42, 10).contains("PDF page  ·  1–2"));
    press(&mut app, &[Char('1'), Enter, Esc]);
    let linked = check(&mut app, &first, "v1 · page 1 · p");
    assert_eq!(app.selected(), selection);
    assert!(app.preview.answer.is_empty());
    press(&mut app, &[Char('s'), Char('v')]);
    let evidence = check(&mut app, &expected, "v1 · page 2 · v  Next inspected page");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": "See the scan",
            "opened": [{"key":"Order-pdf-1","revision":1}],
            "pages": [{"key":"Order-pdf-1","revision":1,"page":2}]
        }))
    }));
    finish_turn(&mut app);
    press(
        &mut app,
        &[Char('l'), Enter, Char('p'), Char('1'), Enter, Esc],
    );
    let page = check(&mut app, &first, "v1 · page 1 · p");
    assert!(app.page == Page::Answer);
    press(&mut app, &[Char('v')]);
    let inspected = check(&mut app, &expected, "v1 · page 2 · v  Next inspected page");
    drop(app);
    assert!(!history.exists() && !linked.exists() && !evidence.exists());
    assert!(!page.exists() && !inspected.exists());
}
