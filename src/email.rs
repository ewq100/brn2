//! Keep MIME bytes out of search and agent context. Export attachments from the original.
use crate::Failure;
use mail_parser::{Message, MessageParser};

fn parse(raw: &[u8]) -> Result<Message<'_>, Failure> {
    MessageParser::new()
        .parse(raw)
        .filter(|m| m.from().is_some() && (m.date().is_some() || m.message_id().is_some()))
        .ok_or((
            2,
            "input",
            "Expected an EML with a sender and date or message ID.".into(),
        ))
}

pub fn render(raw: &[u8]) -> Result<String, Failure> {
    let mail = parse(raw)?;
    let mut lines = vec![format!(
        "Subject: {}",
        mail.subject().unwrap_or("(no subject)")
    )];
    for sender in mail.from().into_iter().flat_map(|from| from.mailboxes()) {
        let address = sender.address().unwrap_or_default();
        lines.push(match sender.name() {
            Some(name) => format!("From: {name} <{address}>"),
            None => format!("From: {address}"),
        });
    }
    if let Some(date) = mail.date() {
        lines.push(format!("Date: {}", date.to_rfc3339()));
    }
    lines.push(String::new());
    lines.extend(mail.text_bodies().map(|text| text.into_owned()));
    let mut incomplete = mail.parts().any(|part| !part.flags().is_empty())
        || mail
            .text_body()
            .any(|part| part.text_checked().is_some_and(|(_, p)| !p.is_empty()));
    for (index, part) in mail.attachments().enumerate() {
        let name = part.attachment_name().unwrap_or("(unnamed)");
        let (bytes, problems) = part.decoded_checked();
        incomplete |= !problems.is_empty() || bytes.is_empty();
        lines.push(format!("Attachment {}: {name}", index + 1));
    }
    if incomplete {
        lines.push("Email extraction incomplete. Check the saved original.".into());
    }
    Ok(lines.join("\n"))
}

pub fn attachment(raw: &[u8], number: usize) -> Result<Vec<u8>, Failure> {
    let mail = parse(raw)?;
    let part = mail.attachments().nth(number - 1).ok_or((
        4,
        "missing",
        "Attachment does not exist.".into(),
    ))?;
    let (bytes, problems) = part.decoded_checked();
    if !problems.is_empty() || !part.flags().is_empty() || bytes.is_empty() {
        return Err((
            2,
            "input",
            "Incomplete attachment. Export the original email to inspect it.".into(),
        ));
    }
    Ok(bytes.into_owned())
}
