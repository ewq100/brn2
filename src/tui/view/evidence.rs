//! Sources, writing history and the evidence shown before a check or an update.
use super::*;
use similar::{ChangeTag, DiffTag, TextDiff};

pub(super) fn writing_details(note: &crate::notes::Note, lines: &mut Text<'static>, full: bool) {
    use serde_json::Value;
    let value = |v: &Value| label(v.as_str().unwrap_or("?"));
    let build = |version: &str, revision: Option<&str>| {
        let mut text = label(version);
        if full && let Some(id) = revision.filter(|r| *r != "unknown") {
            text.push_str(&format!("  ·  {}", label(id)));
        }
        text
    };
    let short = |v: &Value| value(v).chars().take(12).collect::<String>();
    let model = |p: &Value| {
        let agent = value(&p["agent"]);
        let model = value(&p["model"]);
        let effort = value(&p["effort"]);
        format!("{agent}  ·  {model}  ·  {effort} effort")
    };
    let edited = |p: &Value| {
        if p["edited_by_owner"] == true {
            "  ·  edited by you"
        } else {
            ""
        }
    };
    let version = |p: &Value, key: &str, revision: &str| {
        let app = build(&value(&p[key]), p[revision].as_str());
        let id = short(&p["instructions_version"]);
        format!("BRN {app}  ·  Instructions {id}")
    };

    if let Some(change) = &note.change {
        let action = if change.undo { "Undone" } else { "Applied" };
        let app = build(&change.app_version, change.build_revision.as_deref());
        lines.push_line(format!("{action} by you  ·  BRN {app}").fg(LILAC).bold());
        if let Some(writer) = &change.writer {
            lines.push_line(format!("Suggested by {}{}", model(writer), edited(writer)).fg(MUTED));
            if writer["instructions_version"].is_string() {
                let v = version(writer, "app_version", "build_revision");
                lines.push_line(format!("Suggested in {v}").fg(MUTED));
            }
        }
        if !change.reason.trim().is_empty() {
            lines.extend(Text::raw(body(&change.reason)).fg(INK));
        }
        if !change.opened.is_empty() {
            let opened = change
                .opened
                .iter()
                .map(|s| format!("{}@{}", label(&s.key), s.revision))
                .collect::<Vec<_>>()
                .join("  ·  ");
            lines.push_line(format!("Opened for this edit  ·  {opened}").fg(MUTED));
        }
        if note.provenance.is_none() {
            return;
        }
    }
    let Some(p) = &note.provenance else {
        lines.push_line("Writing details unavailable for this older article.".fg(MUTED));
        return;
    };
    if p["origin"] == "passage" {
        if note.comparison.is_some() {
            lines.push_line(
                format!("Quoted change retained from v{}", p["previous_revision"]).fg(MUTED),
            );
        }
        return;
    }
    let app = build(&value(&p["app_version"]), p["build_revision"].as_str());
    if p["origin"] == "owner_review" {
        lines.push_line(format!("Reviewed by you  ·  BRN {app}").fg(LILAC).bold());
        lines.push_line(
            format!(
                "Wording kept from v{}  ·  Citations updated locally",
                p["previous_revision"]
            )
            .fg(MUTED),
        );
        return;
    }
    if let Some(parts) = p["parts"].as_array() {
        for entry in parts {
            let unit = if entry["unit"] == "page" {
                "PDF text pages"
            } else {
                "parts"
            };
            lines.push_line(
                format!(
                    "{}  ·  Read {unit} {} of {}",
                    value(&entry["key"]),
                    entry["read"],
                    entry["total"]
                )
                .fg(MUTED),
            );
        }
    }
    if p["origin"] == "conversation" {
        let suffix = edited(p);
        lines.push_line(
            format!("Kept from chat  ·  BRN {app}{suffix}")
                .fg(LILAC)
                .bold(),
        );
        lines.push_line(model(p));
        if p["answer_app_version"].is_string() {
            let v = version(p, "answer_app_version", "answer_build_revision");
            lines.push_line(format!("Answer in {v}").fg(MUTED));
        }
        return;
    }
    let skill = &p["skill"];
    let instructions = &p["instructions"];
    let route = value(&p["route"]);
    let rev = &p["written_revision"];
    let skill_id = short(&skill["version"]);
    let id = short(&p["instructions_version"]);
    lines.push_line(format!("Written by {}", model(p)).fg(LILAC).bold());
    lines.push_line(format!("BRN {app}  ·  {route}  ·  written for v{rev}").fg(MUTED));
    lines.push_line(format!("Article skill {skill_id}  ·  Instructions {id}").fg(MUTED));
    if full {
        lines.push_line("");
        lines.push_line("Writing skill".fg(SKY).bold());
        lines.extend(Text::raw(body(skill["text"].as_str().unwrap_or_default())));
        lines.push_line("");
        lines.push_line("Agent instructions".fg(SKY).bold());
        if let Some(client) = instructions["client"].as_object() {
            for text in client.values() {
                lines.push_line(value(text));
            }
        }
        lines.extend(Text::raw(body(
            instructions["evidence"].as_str().unwrap_or_default(),
        )));
        lines.push_line("");
        lines.push_line("Available tools".fg(SKY).bold());
        for tool in instructions["tools"].as_array().into_iter().flatten() {
            lines.push_line(format!(
                "{}  ·  {}",
                value(&tool["name"]),
                value(&tool["description"])
            ));
        }
    }
}

pub(super) fn agent_panel(app: &App, mode: Prompt, lines: &mut Text<'static>) -> String {
    let agent = &app.agent;
    let Some((key, note)) = app.visible_article() else {
        return "Article unavailable".to_owned();
    };
    let title = format!("{}  ·  v{}", label(key), note.revision);
    #[cfg(target_os = "macos")]
    if app.confirmation.is_some() {
        return format!("Keep wording  /  {title}");
    }
    if mode == Prompt::Details {
        writing_details(note, lines, true);
        return format!("Writing details  /  {title}");
    }
    if !app.notice.is_empty() {
        lines.push_line(label(&app.notice).fg(GOLD).bold());
        lines.push_line("");
    }
    let writer = format!(
        "{}  ·  {}  ·  {} effort",
        agent.name, agent.model, agent.effort
    )
    .fg(LILAC)
    .bold();
    if mode == Prompt::Refresh {
        let keys = &app.source_choice;
        let excluded = note
            .later_replies
            .iter()
            .filter(|r| !keys.contains_key(&r.key))
            .count();
        if excluded > 0 {
            lines
                .push_line(format!("{}  ·  Excluded from preview", reply_count(excluded)).fg(GOLD));
        }
        let count = keys.len();
        lines.push_line(
            format!(
                "{} gets this article + {count} source{}",
                agent.name,
                if count == 1 { "" } else { "s" }
            )
            .fg(SKY)
            .bold(),
        );
        if !app.original_sources() {
            let old = note
                .inputs
                .iter()
                .map(|i| &i.key)
                .collect::<std::collections::BTreeSet<_>>();
            for (key, rev) in keys.iter().filter(|(k, _)| !old.contains(k)) {
                lines.push_line(format!("+ {}@{rev}", label(key)).fg(MINT));
            }
            for old in note.inputs.iter().filter(|i| !keys.contains_key(&i.key)) {
                lines.push_line(format!("− {}@{}  ·  removed", label(&old.key), old.used).fg(GOLD));
            }
        }
        for input in &note.inputs {
            let Some(&current) = keys.get(&input.key) else {
                continue;
            };
            let mut line = format!("{}@{current}", label(&input.key));
            if input.used != current {
                line.push_str(&format!("  ·  was v{}", input.used));
            } else if input.stale {
                line.push_str("  ·  review this source first");
            }
            lines.push_line(line.fg(if input.stale { GOLD } else { INK }));
        }
        lines.push_line("Review the proposal before saving.".fg(INK));
        if note.inputs.iter().any(|i| !keys.contains_key(&i.key)) {
            lines.push_line("Removed notes stay in the library.".fg(MUTED));
        }
        lines.push_line(writer);
        return format!("Update article  /  {title}");
    }
    if !note.later_replies.is_empty() {
        lines.push_line(
            format!(
                "{} outside this check",
                reply_count(note.later_replies.len())
            )
            .fg(GOLD),
        );
    }
    lines.push_line(writer);
    let (heading, sources) = if app.check.trace {
        ("Including originals", &app.check.chain)
    } else {
        ("Direct sources", &note.inputs)
    };
    lines.push_line(
        format!("{heading} · {} · Read only", sources.len())
            .fg(SKY)
            .bold(),
    );
    lines.push_line("Sends the article and gives access to these versions.".fg(INK));
    for input in sources {
        let mut line = format!("{}@{}", label(&input.key), input.used);
        if !input.pages.is_empty() {
            line.push_str(&format!("  ·  PDF pages {:?}", input.pages));
        }
        if input.used != input.current {
            line.push_str(&format!("  ·  now v{}", input.current));
        } else if input.stale {
            line.push_str("  ·  underlying evidence changed");
        }
        lines.push_line(line.fg(if input.stale { GOLD } else { INK }));
    }
    lines.push_line("");
    writing_details(note, lines, false);
    format!("Check facts  /  {title}")
}

pub(super) fn reply_count(count: usize) -> String {
    if count == 1 {
        "Later reply".into()
    } else {
        format!("{count} later replies")
    }
}

pub(super) fn saved_at(note: &crate::notes::Note) -> Line<'static> {
    let text = match &note.saved_local {
        Some(at) => format!("Saved in BRN {at} · local time"),
        None => "Save time unknown".into(),
    };
    Line::from(text.fg(MUTED))
}

#[cfg(target_os = "macos")]
pub(in crate::tui) fn confirmation(
    db: &crate::Notes,
    note: &crate::notes::Note,
    change: &crate::knowledge::Update,
) -> Result<Text<'static>, crate::Failure> {
    let mut lines = Text::default();
    lines.push_line("Check that the wording still holds.".fg(GOLD).bold());
    for input in note.inputs.iter().filter(|i| i.used != i.current) {
        source_change(db, input, &mut lines)?;
    }
    lines.push_line("Citation changes".fg(LILAC).bold());
    diff_lines(
        &mut lines,
        &body(&change.previous),
        &body(&change.body),
        true,
    );
    Ok(lines)
}

fn source_change(
    db: &crate::Notes,
    input: &crate::notes::Input,
    lines: &mut Text<'static>,
) -> Result<(), crate::Failure> {
    lines.push_line(
        format!(
            "{}   v{} → v{}",
            label(&input.key),
            input.used,
            input.current
        )
        .fg(MINT)
        .bold(),
    );
    let old = body(&db.text_at(&input.key, input.used)?);
    let new = body(&db.text_at(&input.key, input.current)?);
    if old == new {
        lines.push_line("No visible text changes.".fg(MUTED));
    } else {
        diff_lines(lines, &old, &new, true);
    }
    lines.push_line("");
    Ok(())
}

pub(in crate::tui) fn sources(app: &mut App) -> Text<'static> {
    let mut lines = Text::default();
    let Some(note) = &app.note else {
        return lines;
    };
    lines.push_line(saved_at(note));
    for issue in &note.citation_issues {
        lines.push_line(label(issue).fg(GOLD));
    }
    if !note.later_replies.is_empty() {
        lines.push_line(
            format!(
                "{}  ·  Outside saved sources",
                reply_count(note.later_replies.len())
            )
            .fg(GOLD),
        );
    }
    if note.is_article || note.change.is_some() {
        writing_details(note, &mut lines, false);
        lines.push_line("");
    }
    if let Some(file) = &note.file {
        lines.push_line(label(file).fg(MUTED));
    }
    if let Some(change) = &note.comparison {
        lines.push_line("Quoted change".fg(LILAC).bold());
        lines.extend(Text::raw(body(change.text.trim())));
        lines.push_line("");
    }
    if note.inputs.is_empty() && note.file.is_none() {
        lines.push_line("No linked sources.".fg(MUTED));
    }
    #[cfg(target_os = "macos")]
    if note.inputs.iter().any(|i| !i.pages.is_empty()) {
        lines.push_line("v  View inspected page · press again for next".fg(SKY));
    }
    let indirect = note.newer_sources.iter().filter(|i| {
        !note
            .inputs
            .iter()
            .any(|direct| direct.key == i.key && direct.used == i.used)
    });
    for input in note.inputs.iter().chain(indirect) {
        let key = label(&input.key);
        if !app.full_sources && !input.pages.is_empty() {
            lines.push_line(
                format!(
                    "Viewed {key}  ·  v{}  ·  pages {:?}",
                    input.used, input.pages
                )
                .fg(SKY),
            );
        }
        if input.stale && input.used == input.current {
            lines.push_line(
                format!("Evidence behind {key} changed. Review {key} before reusing it.").fg(GOLD),
            );
        }
        if !app.full_sources && input.used == input.current {
            continue;
        }
        let read = |rev| app.db.text_at(&input.key, rev).map(|s| body(&s));
        if app.full_sources {
            for (caption, rev, color) in
                [("Used", input.used, GOLD), ("Current", input.current, MINT)]
            {
                if input.used == input.current && caption == "Used" {
                    continue;
                }
                lines.push_line(format!("{caption}   {key}  ·  v{rev}").fg(color).bold());
                if rev == input.used && !input.pages.is_empty() {
                    let pages = input
                        .pages
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(", ");
                    lines.push_line(format!("Inspected pages  {pages}").fg(LILAC));
                }
                match read(rev) {
                    Ok(text) => lines.extend(Text::raw(text)),
                    Err(e) => lines.push_line(crate::Failure::from(e).2.fg(GOLD)),
                }
                lines.push_line("");
            }
            continue;
        }
        if let Err((_, _, message)) = source_change(&app.db, input, &mut lines) {
            lines.push_line(message.fg(GOLD));
        }
    }
    lines
}

pub(super) fn diff_lines(lines: &mut Text<'static>, old: &str, new: &str, context: bool) {
    let diff = TextDiff::configure()
        .timeout(std::time::Duration::from_millis(100))
        .diff_lines(old, new);
    for group in diff.grouped_ops(usize::from(context)) {
        let Some(first) = group.iter().find(|op| op.tag() != DiffTag::Equal) else {
            continue;
        };
        let at = if first.tag() == DiffTag::Delete {
            format!("  Previous line {}", first.old_range().start + 1)
        } else {
            format!("  Line {}", first.new_range().start + 1)
        };
        if context || !lines.lines.is_empty() {
            lines.push_line(at.fg(MUTED));
        }
        for change in group.iter().flat_map(|op| diff.iter_changes(op)) {
            let (prefix, color) = match change.tag() {
                ChangeTag::Delete => ("−", ROSE),
                ChangeTag::Insert => ("+", MINT),
                ChangeTag::Equal => (" ", MUTED),
            };
            lines
                .push_line(format!("{prefix} {}", change.value().trim_end_matches('\n')).fg(color));
        }
    }
}
