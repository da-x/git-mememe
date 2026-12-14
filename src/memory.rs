use anyhow::{bail, Result};

const TARGET: &str = "@TARGET@";

pub fn recorded_ref(name: &str) -> String {
    format!("refs/merge-memory/{name}")
}

pub fn pending_ref(name: &str) -> String {
    format!("refs/merge-memory/pending/{name}")
}

/// One or more ref components separated by `/`.
/// Each component is `[A-Za-z0-9][A-Za-z0-9._+-]*`.
/// `pending` and `pending/...` are reserved for the snapshot namespace.
pub fn validate_name(name: &str) -> Result<()> {
    if name.is_empty() {
        bail!("invalid name");
    }
    if name == "pending" || name.starts_with("pending/") {
        bail!("invalid name: {name}");
    }
    if name.split('/').any(|component| !valid_component(component)) {
        bail!("invalid name: {name}");
    }
    Ok(())
}

/// Replace `@TARGET@` from the pending merge subject, then validate the name.
/// `subject` is the first line of `MERGE_MSG`, when that file exists.
pub fn resolve_name(name: &str, subject: Option<&str>) -> Result<String> {
    let resolved = if name.contains(TARGET) {
        let Some(subject) = subject else {
            bail!("no merge in progress");
        };
        name.replace(TARGET, &merge_target(subject)?)
    } else {
        name.to_string()
    };
    validate_name(&resolved)?;
    Ok(resolved)
}

/// `<target>` from `^Merge .* into (?<target>.*)$`, using the last ` into `.
fn merge_target(subject: &str) -> Result<String> {
    let Some(rest) = subject.strip_prefix("Merge ") else {
        bail!("merge subject has no target: {subject}");
    };
    let Some((_, target)) = rest.rsplit_once(" into ") else {
        bail!("merge subject has no target: {subject}");
    };
    if target.is_empty() {
        bail!("merge subject has no target: {subject}");
    }
    Ok(target.to_string())
}

fn valid_component(component: &str) -> bool {
    let mut chars = component.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_alphanumeric()
        && component
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '+' | '-'))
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
