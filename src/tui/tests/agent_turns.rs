use super::*;

#[test]
#[cfg(target_os = "macos")]
fn failed_question_reopens_for_the_original_notes_without_replacing_a_paused_draft() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, "Friday", &[]);
    save(&mut app.db, "Other", 0, "Monday", &[]);
    app.reload(Some("Other")).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("Paused elsewhere");
    press(&mut app, &[Esc, Down, Char('a')]);
    app.paste("Which day?\nCheck twice.");
    app.start_turn(std::thread::spawn(|| Err((5, "agent", "Timed out".into()))));
    app.reload(Some("Other")).unwrap();
    finish_turn(&mut app);
    assert!(app.answer.contains("Timed out"));
    assert!(app.answer.contains("a  Edit question"));
    assert_eq!(app.scope(), ["Other"]);
    press(&mut app, &[Char('a')]);
    assert_eq!(app.input.text, "Paused elsewhere");
    press(&mut app, &[Esc, Down, Char('a'), F(1), Down, Enter]);
    assert_eq!(app.input.text, "Which day?\nCheck twice.");
    assert_eq!(app.agent.name, "kiro");
    assert!(app.pending.is_none());
    press(&mut app, &[Char('!'), Esc, Char('a')]);
    assert_eq!(app.input.text, "Which day?\nCheck twice.!");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({"answer":"Friday"}))
    }));
    finish_turn(&mut app);
    press(&mut app, &[Char('a')]);
    assert!(app.input.text.is_empty());
    press(&mut app, &[Esc, Esc, Up, Char('a')]);
    assert_eq!(app.input.text, "Paused elsewhere");
}

#[test]
#[cfg(target_os = "macos")]
fn failed_article_reopens_only_the_owners_instruction_for_the_same_target() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, "Friday", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char(' '), Char('w'), Char('A'), Enter]);
    app.paste("Summarize dates");
    app.article = Some(
        crate::knowledge::Article::prepare(
            &mut app.db,
            "A",
            &["Order".into()],
            "Summarize dates",
            None,
        )
        .unwrap()
        .0,
    );
    app.start_turn(std::thread::spawn(|| Err((5, "agent", "Timed out".into()))));
    finish_turn(&mut app);
    assert!(draw(&mut app, 110, 22).contains("w  Enter “A”"));
    press(&mut app, &[Char('a')]);
    assert!(app.input.text.is_empty());
    press(&mut app, &[Esc, Char('w'), Char('B'), Enter]);
    assert!(app.input.text.is_empty());
    press(&mut app, &[Esc, Char('w'), Char('A'), Enter]);
    assert_eq!(app.input.text, "Summarize dates");
    assert!(app.pending.is_none());
    save(&mut app.db, "Order", 1, "Monday", &[]);
    assert_eq!(app.handle(KeyEvent::from(Enter), 80).unwrap_err().0, 3);
    assert!(app.pending.is_none() && app.prompt == Some(Prompt::Ask));
    assert_eq!(app.input.text, "Summarize dates");
}

#[test]
#[cfg(target_os = "macos")]
fn a_rejected_article_keeps_the_request_and_previous_answer() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Report", 0, "Draft", &[]);
    save(&mut app.db, "Brief", 0, "Owner text", &[]);
    app.reload(Some("Report")).unwrap();
    app.answer = "Earlier answer".into();
    press(&mut app, &[Char('w')]);
    app.paste("Brief");
    press(&mut app, &[Enter]);
    app.paste("Check the signed dispatch date.");
    assert_eq!(app.handle(KeyEvent::from(Enter), 80).unwrap_err().0, 3);
    assert!(app.prompt == Some(Prompt::Ask));
    assert_eq!(app.article_key.as_deref(), Some("Brief"));
    assert_eq!(app.input.text, "Check the signed dispatch date.");
    assert_eq!(app.answer, "Earlier answer");
    assert!(app.pending.is_none());
}

#[test]
#[cfg(target_os = "macos")]
fn a_background_change_cannot_replace_the_marked_evidence_at_send() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Report", 0, "Original", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char(' '), Char('a')]);
    app.paste("Find dates");
    save(&mut app.db, "Report", 1, "Late import", &[]);
    assert!(draw(&mut app, 95, 24).contains("Report  ·  v1"));
    assert_eq!(app.handle(KeyEvent::from(Enter), 95).unwrap_err().0, 3);
    assert!(app.pending.is_none());
    press(&mut app, &[Esc, Char('R'), Char('a')]);
    assert!(draw(&mut app, 95, 24).contains("Report  ·  v2"));
    assert_eq!(app.input.text, "Find dates");
}

#[test]
#[cfg(target_os = "macos")]
fn answer_opens_only_recorded_revisions_and_returns_to_the_same_scroll() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Invented", 0, "Outside the selection", &[]);
    save(&mut app.db, "Unopened", 0, "Selected only", &[]);
    save(&mut app.db, "Order", 0, "Original delivery", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char(' '), Down, Char(' '), Char('a')]);
    let selection = app.selected();
    assert_eq!(app.scope(), ["Order", "Unopened"]);
    app.paste("When is delivery?");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": format!("{}See [[Invented@1]] [[Order@2]]", "Detail\n".repeat(40)),
            "opened": [{"key":"Order","revision":1}]
        }))
    }));
    save(&mut app.db, "Order", 1, "New delivery", &[]);
    finish_turn(&mut app);
    press(&mut app, &[End]);
    let answer = draw(&mut app, 80, 18);
    assert!(app.scroll > 0 && answer.contains("Invented@1"));
    assert!(answer.contains("l Opened"));
    press(&mut app, &[Char('l')]);
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.matches.len(), 1);
    assert_eq!(picker.link_at(0).unwrap().key, "Order");
    assert_eq!(picker.link_at(0).unwrap().revision, 1);
    let choices = draw(&mut app, 42, 10);
    assert!(choices.contains("Opened notes") && choices.contains("v1 of 2"));
    press(&mut app, &[Enter]);
    let old = draw(&mut app, 42, 10);
    assert!(old.contains("Original delivery") && old.contains("Back to answer"));
    press(&mut app, &[Char(' '), Esc]);
    assert_eq!(draw(&mut app, 80, 18), answer);
    assert_eq!(app.selected(), selection);

    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({
            "answer": "Ignore [[Order@1]]",
            "opened": [{"key":"Unopened","revision":1}]
        }))
    }));
    press(&mut app, &[Char('l')]);
    assert!(app.picker.is_none());
    finish_turn(&mut app);
    control(&mut app, 'p');
    app.paste("opened");
    press(&mut app, &[Enter]);
    let picker = app.picker.as_ref().unwrap();
    assert_eq!(picker.matches.len(), 1);
    assert_eq!(picker.link_at(0).unwrap().key, "Unopened");
    press(&mut app, &[Esc]);
    assert_eq!(app.selected(), selection);
}

#[test]
#[cfg(target_os = "macos")]
fn failed_or_stopped_turns_leave_no_answer_links() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, "Original", &[]);
    app.reload(None).unwrap();
    for stop in [false, true] {
        app.opened = vec![("Order".into(), 1)];
        app.start_turn(std::thread::spawn(move || {
            if stop {
                Ok(serde_json::json!({"opened":[{"key":"Order","revision":1}]}))
            } else {
                Err((5, "agent", "Timed out".into()))
            }
        }));
        if stop {
            press(&mut app, &[Char('x')]);
        }
        finish_turn(&mut app);
        press(&mut app, &[Char('l')]);
        assert!(app.picker.is_none() && app.opened.is_empty());
        assert!(draw(&mut app, 80, 18).contains("No opened notes"));
    }
}

#[test]
#[cfg(target_os = "macos")]
fn live_status_stop_edit_and_copy_only_the_reply() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Order", 0, "# Original", &[]);
    save(&mut app.db, "Order", 1, "# New", &[]);
    app.reload(None).unwrap();
    assert_eq!(app.copy_body(), Some("# New"));
    press(&mut app, &[Char('h')]);
    assert_eq!(app.copy_body(), Some("# Original"));
    press(&mut app, &[Char('1'), Char('a')]);
    app.paste("Which day?");
    app.start_turn(std::thread::spawn(|| {
        Ok(serde_json::json!({"answer":"Late reply"}))
    }));
    app.progress.opened.store(1, Ordering::Relaxed);
    assert!(draw(&mut app, 90, 22).contains("Notes opened  1"));
    click_text(&mut app, "x Stop");
    assert!(draw(&mut app, 90, 22).contains("Stopping"));
    finish_turn(&mut app);
    assert!(app.copy_body().is_none());
    assert!(draw(&mut app, 90, 22).contains("Stopped"));
    assert!(!app.can_quit());
    click_text(&mut app, "E Edit request");
    assert_eq!(app.input.text, "Which day?");
    assert!(app.pending.is_none());
    let job = app.spawn_agent(|_, _, progress| {
        assert!(!progress.cancel.load(Ordering::Acquire));
        assert_eq!(progress.opened.load(Ordering::Relaxed), 0);
        Ok(serde_json::json!({
            "answer":"**Friday**\n[[Order@2]]", "warnings":["Check date"],
            "opened":[{"key":"Order","revision":2}]
        }))
    });
    app.start_turn(job);
    press(&mut app, &[Esc]);
    finish_turn(&mut app);
    click_text(&mut app, "g Result");
    let screen = draw(&mut app, 90, 22);
    assert!(screen.find("Check date").unwrap() < screen.find("Friday").unwrap());
    assert!(screen.find("Friday").unwrap() < screen.find("Which day?").unwrap());
    assert_eq!(app.copy_body(), Some("**Friday**\n[[Order@2]]"));
}

#[test]
fn library_question_warns_before_quitting_while_typing_or_paused() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("When?");
    assert!(!app.can_quit());
    press(&mut app, &[Esc]);
    assert_eq!(app.input.text, "When?");
    press(&mut app, &[Esc, Char('Q')]);
    assert!(!app.can_quit());
    assert!(app.notice.contains("Unsent question"));
    press(&mut app, &[Esc, Esc, Char('a')]);
    assert_eq!(app.input.text, "When?");
    control(&mut app, 'd');
    control(&mut app, 'd');
    assert!(app.can_quit());
}

#[test]
fn paused_questions_follow_each_library_selection() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Port", 0, "Friday", &[]);
    save(&mut app.db, "Pier", 0, "Gate A", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("First?");
    press(&mut app, &[Esc]);
    assert!(draw(&mut app, 80, 24).contains("a Resume question"));
    press(&mut app, &[Down, Char('a')]);
    assert!(app.input.text.is_empty());
    app.paste("Second?");
    press(&mut app, &[Esc, Up, Char('a')]);
    assert_eq!(app.input.text, "First?");
    press(&mut app, &[Esc, Down, Char('a')]);
    assert_eq!(app.input.text, "Second?");
}

#[test]
fn find_from_a_library_question_pauses_instead_of_sending() {
    let (_dir, mut app) = in_library();
    save(&mut app.db, "Port", 0, "Friday ferry", &[]);
    app.reload(None).unwrap();
    press(&mut app, &[Char('a')]);
    app.paste("When?");
    press(&mut app, &[F(4)]);
    assert!(app.prompt == Some(Prompt::Search));
    app.paste("ferry");
    press(&mut app, &[Enter]);
    assert!(app.pending.is_none() && app.query.is_some());
    press(&mut app, &[Esc, Char('a')]);
    assert_eq!(app.input.text, "When?");
}
