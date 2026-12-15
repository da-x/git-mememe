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

/// True when `left` and `right` differ only by the labels on conflict-marker lines.
pub fn same_conflict_text(left: &[u8], right: &[u8]) -> bool {
    normalize_conflict_labels(left) == normalize_conflict_labels(right)
}

fn normalize_conflict_labels(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let newline = line.ends_with(&[b'\n']);
        let mut core = if newline { &line[..line.len() - 1] } else { line };
        let cr = core.ends_with(&[b'\r']);
        if cr {
            core = &core[..core.len() - 1];
        }
        if let Some(keyword) = marker_keyword(core) {
            out.extend_from_slice(keyword);
        } else {
            out.extend_from_slice(core);
        }
        if cr {
            out.push(b'\r');
        }
        if newline {
            out.push(b'\n');
        }
    }
    out
}

/// A whole line `||||||| <hex object id>` becomes `|||||||`. Other lines stay.
pub fn neutralize_base_markers(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let newline = line.ends_with(&[b'\n']);
        let mut core = if newline { &line[..line.len() - 1] } else { line };
        let cr = core.ends_with(&[b'\r']);
        if cr {
            core = &core[..core.len() - 1];
        }
        if is_base_marker_hash(core) {
            out.extend_from_slice(b"|||||||");
        } else {
            out.extend_from_slice(core);
        }
        if cr {
            out.push(b'\r');
        }
        if newline {
            out.push(b'\n');
        }
    }
    out
}

fn is_base_marker_hash(line: &[u8]) -> bool {
    let Some(id) = line.strip_prefix(b"||||||| ") else {
        return false;
    };
    !id.is_empty() && id.iter().all(|byte| byte.is_ascii_hexdigit())
}

fn marker_keyword(line: &[u8]) -> Option<&'static [u8]> {
    for prefix in [b"<<<<<<< ".as_slice(), b">>>>>>> ".as_slice(), b"||||||| ".as_slice()] {
        if line.starts_with(prefix) {
            return Some(&prefix[..prefix.len() - 1]);
        }
    }
    None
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

    #[test]
    fn marker_labels_are_ignored() {
        let left = b"<<<<<<< HEAD\nours\n||||||| abc\nbase\n=======\ntheirs\n>>>>>>> main\n";
        let right = b"<<<<<<< other\nours\n||||||| def\nbase\n=======\ntheirs\n>>>>>>> side\n";
        assert!(same_conflict_text(left, right));
        let edited = b"<<<<<<< other\nours\n||||||| def\nbase\n=======\nEDITED\n>>>>>>> side\n";
        assert!(!same_conflict_text(left, edited));
    }

    #[test]
    fn base_marker_hash_becomes_a_bare_marker() {
        let input = b"<<<<<<< HEAD\nours\n||||||| abcdef\nbase\n=======\n>>>>>>> side\n||||||| merged common ancestors\n||||||| ABCDEF\r\nkeep ||||||| abc\n||||||| \n";
        let text = String::from_utf8(neutralize_base_markers(input)).unwrap();
        assert!(text.contains("<<<<<<< HEAD\n"));
        assert!(text.contains(">>>>>>> side\n"));
        assert!(text.contains("||||||| merged common ancestors\n"));
        assert!(text.contains("keep ||||||| abc\n"));
        assert!(text.contains("||||||| \n"));
        assert!(text.contains("|||||||\r\n"));
        assert!(!text.contains("abcdef"));
        assert!(!text.contains("ABCDEF"));
    }
}
