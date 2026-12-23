//! Keep MIME bytes out of search and agent context. Export attachments from the original.
use crate::Failure;
use mail_parser::{Message, MessageParser, MessagePart};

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

// Preserve existing outer attachment numbers. Append the attachments of
// forwarded messages in document order, without copying private bodies.
fn attachments<'a>(mail: &'a Message<'_>) -> impl Iterator<Item = MessagePart<'a>> {
    mail.messages().flat_map(|message| message.attachments())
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
    let outer = mail.attachments().len();
    for (index, part) in attachments(&mail).enumerate() {
        let name = part.attachment_name().unwrap_or("(unnamed)");
        let (_, problems) = part.decoded_checked();
        incomplete |= !problems.is_empty();
        let label = if index < outer {
            ""
        } else {
            " (inside forwarded email)"
        };
        lines.push(format!("Attachment {}: {name}{label}", index + 1));
    }
    if incomplete {
        lines.push("Email extraction incomplete. Check the saved original.".into());
    }
    Ok(lines.join("\n"))
}

pub fn pdf_numbers(raw: &[u8]) -> Result<Vec<usize>, Failure> {
    let mail = parse(raw)?;
    Ok(attachments(&mail)
        .enumerate()
        .filter_map(|(i, part)| {
            let by_name = part
                .attachment_name()
                .is_some_and(|s| s.to_ascii_lowercase().ends_with(".pdf"));
            // Some mail clients use a generic filename and MIME type for a
            // download. Only sniff binary parts, never text mentioning a PDF.
            let application = part
                .content_type()
                .filter(|t| t.ctype().eq_ignore_ascii_case("application"));
            let subtype = application.and_then(|t| t.subtype()).unwrap_or_default();
            let is_pdf = by_name
                || subtype.eq_ignore_ascii_case("pdf")
                || (subtype.eq_ignore_ascii_case("octet-stream")
                    && part.decoded_checked().0.starts_with(b"%PDF-"));
            is_pdf.then_some(i + 1)
        })
        .collect())
}

pub fn attachment(raw: &[u8], number: usize) -> Result<Vec<u8>, Failure> {
    let mail = parse(raw)?;
    let part = number
        .checked_sub(1)
        .and_then(|i| attachments(&mail).nth(i))
        .ok_or((4, "missing", "Attachment does not exist.".into()))?;
    let (bytes, problems) = part.decoded_checked();
    if !problems.is_empty() || !part.flags().is_empty() {
        return Err((
            2,
            "input",
            "Incomplete attachment. Export the original email to inspect it.".into(),
        ));
    }
    Ok(bytes.into_owned())
}
