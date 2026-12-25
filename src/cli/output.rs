use std::fmt::Write;

use verdigram::{Entity, Mark, Pin, Verdict};

pub(crate) fn verdict_line(verdict: &Verdict) -> String {
    let mut line = String::new();
    match verdict {
        Verdict::Accepted(accepted) => {
            line.push_str("{\"ok\":true,\"text\":");
            push_string(&mut line, accepted.text());
            push_entities(&mut line, accepted.entities());
            push_marks(&mut line, accepted.marks());
        }
        Verdict::Refused(refused) => {
            line.push_str("{\"ok\":false,\"error_code\":");
            line.push_str(&refused.error_code().to_string());
            line.push_str(",\"description\":");
            push_string(&mut line, refused.description());
            push_marks(&mut line, refused.marks());
        }
    }
    line.push('}');
    line
}

pub(crate) fn pin_line(pin: &Pin) -> String {
    let mut line = String::new();
    for (key, value) in [
        ("bot_api_version", pin.bot_api_version),
        ("bot_api_commit", pin.bot_api_commit),
        ("tdlib_version", pin.tdlib_version),
        ("tdlib_commit", pin.tdlib_commit),
    ] {
        line.push(if line.is_empty() { '{' } else { ',' });
        push_string(&mut line, key);
        line.push(':');
        push_string(&mut line, value);
    }
    line.push('}');
    line
}

/// Appends each entity as the server writes it
/// (telegram-bot-api/Client.cpp, Client::JsonEntity::store()).
fn push_entities(line: &mut String, entities: &[Entity]) {
    line.push_str(",\"entities\":[");
    for (index, entity) in entities.iter().enumerate() {
        if index > 0 {
            line.push(',');
        }
        // Writing to a `String` cannot fail.
        let _ = write!(
            line,
            "{{\"offset\":{},\"length\":{},\"type\":",
            entity.offset(),
            entity.length()
        );
        push_string(line, entity.kind().as_str());
        if let Some(url) = entity.url() {
            line.push_str(",\"url\":");
            push_string(line, url);
        }
        if let Some(user_id) = entity.user_id() {
            // The server writes the whole user it knows, and a verdict holds
            // the user's ID alone.
            let _ = write!(line, ",\"user\":{{\"id\":{user_id}}}");
        }
        if let Some(language) = entity.language() {
            line.push_str(",\"language\":");
            push_string(line, language);
        }
        if let Some(custom_emoji_id) = entity.custom_emoji_id() {
            line.push_str(",\"custom_emoji_id\":");
            push_string(line, custom_emoji_id);
        }
        if let Some(unix_time) = entity.unix_time() {
            let _ = write!(line, ",\"unix_time\":{unix_time}");
        }
        if let Some(date_time_format) = entity.date_time_format() {
            line.push_str(",\"date_time_format\":");
            push_string(line, date_time_format);
        }
        line.push('}');
    }
    line.push(']');
}

fn push_marks(line: &mut String, marks: &[Mark]) {
    line.push_str(",\"marks\":[");
    for (index, mark) in marks.iter().enumerate() {
        if index > 0 {
            line.push(',');
        }
        line.push_str("{\"kind\":");
        push_string(line, mark.kind().as_str());
        line.push_str(",\"depends_on\":");
        push_string(line, mark.depends_on().as_str());
        // A mark's scope is always the whole field, which the line writes
        // as null.
        line.push_str(",\"entities\":null}");
    }
    line.push(']');
}

/// Appends `text` as a JSON string, each character past ASCII a `\u` escape,
/// as the server writes a string (tdutils/td/utils/JsonBuilder.cpp,
/// operator<<(StringBuilder &sb, const JsonString &val)).
fn push_string(line: &mut String, text: &str) {
    line.push('"');
    for c in text.chars() {
        match c {
            '"' => line.push_str("\\\""),
            '\\' => line.push_str("\\\\"),
            '\u{8}' => line.push_str("\\b"),
            '\u{c}' => line.push_str("\\f"),
            '\n' => line.push_str("\\n"),
            '\r' => line.push_str("\\r"),
            '\t' => line.push_str("\\t"),
            '\0'..='\u{1f}' | '\u{80}'.. => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    // Writing to a `String` cannot fail.
                    let _ = write!(line, "\\u{unit:04x}");
                }
            }
            _ => line.push(c),
        }
    }
    line.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_string_escapes_each_control_character_as_the_server_does() {
        // TDLib turns each of these into a space or drops it, and each
        // description a check gives is ASCII text, so no verdict holds one.
        for (case, text, expected) in [
            ("a null", "\0", "\"\\u0000\""),
            ("a start of heading", "\u{1}", "\"\\u0001\""),
            ("a backspace", "\u{8}", "\"\\b\""),
            ("a tab", "\t", "\"\\t\""),
            ("a form feed", "\u{c}", "\"\\f\""),
            ("a carriage return", "\r", "\"\\r\""),
            ("a unit separator", "\u{1f}", "\"\\u001f\""),
        ] {
            let mut line = String::new();
            push_string(&mut line, text);
            assert_eq!(line, expected, "{case}");
        }
    }
}
