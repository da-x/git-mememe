/// A blob git will not merge as text.
pub fn is_binary(bytes: &[u8]) -> bool {
    bytes.contains(&0)
}

/// True when a line in `bytes` opens a conflict hunk.
pub fn has_conflict_markers(bytes: &[u8]) -> bool {
    bytes.split(|byte| *byte == b'\n').any(|line| {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        line.starts_with(b"<<<<<<<")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_and_binary() {
        assert!(has_conflict_markers(b"<<<<<<< HEAD\n"));
        assert!(has_conflict_markers(b"keep\n<<<<<<< ours\r\n"));
        assert!(!has_conflict_markers(b"not <<<<<<< in the middle\n"));
        assert!(is_binary(b"a\0b"));
        assert!(!is_binary(b"text\n"));
    }
}
