use anyhow::{bail, Result};

pub fn recorded_ref(name: &str) -> String {
    format!("refs/merge-memory/{name}")
}

pub fn pending_ref(name: &str) -> String {
    format!("refs/merge-memory/pending/{name}")
}

/// A single ref path component: `[A-Za-z0-9][A-Za-z0-9._+-]*`, except `pending`.
pub fn validate_name(name: &str) -> Result<()> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        bail!("invalid name");
    };
    if !first.is_ascii_alphanumeric() {
        bail!("invalid name: {name}");
    }
    if !name
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '+' | '-'))
    {
        bail!("invalid name: {name}");
    }
    if name == "pending" {
        bail!("invalid name: pending");
    }
    Ok(())
}

/// Tabs, newlines, and color sequences become a space so one field stays one line.
pub fn sanitize(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let bytes = raw.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == 0x1b {
            if index + 1 < bytes.len() && bytes[index + 1] == b'[' {
                index += 2;
                while index < bytes.len() && !(0x40..0x7f).contains(&bytes[index]) {
                    index += 1;
                }
                if index < bytes.len() {
                    index += 1;
                }
            } else {
                index += 1;
            }
            out.push(' ');
            continue;
        }
        let ch = raw[index..].chars().next().unwrap();
        index += ch.len_utf8();
        if ch == '\t' || ch == '\n' || ch == '\r' {
            out.push(' ');
        } else {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests;
