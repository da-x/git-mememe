use super::*;

fn line(sha: &str, subject: &str) -> CommitLine {
    CommitLine {
        sha: sha.to_string(),
        created: "2026-12-14 14:05:45".to_string(),
        subject: subject.to_string(),
    }
}

fn model(recorded: bool, pending: bool) -> ViewModel {
    ViewModel {
        name: "fix-5-4".to_string(),
        recorded: recorded.then(|| Recorded {
            unresolved: line("abcdef123456", "UNRESOLVED MERGE"),
            resolution: line("123456abcdef", "RESOLUTION"),
            paths: vec![
                PathChange {
                    path: "src/foo.c".to_string(),
                    kind: Kind::Conflict,
                    plus: 4,
                    minus: 6,
                },
                PathChange { path: "src/bar.c".to_string(), kind: Kind::Extra, plus: 1, minus: 0 },
            ],
        }),
        pending: pending.then(|| line("999999999999", "UNRESOLVED MERGE")),
    }
}

#[test]
fn style_bytes() {
    assert_eq!(paint(true, Style::new().cyan().bold(), "fix"), "\u{1b}[36;1mfix\u{1b}[0m");
    assert_eq!(
        paint(true, Style::new().green().bold(), "recorded"),
        "\u{1b}[32;1mrecorded\u{1b}[0m"
    );
    assert_eq!(
        paint(true, Style::new().yellow().bold(), "pending"),
        "\u{1b}[33;1mpending\u{1b}[0m"
    );
    assert_eq!(
        paint(true, Style::new().color(AnsiColors::Magenta), "abcdef123456"),
        "\u{1b}[35mabcdef123456\u{1b}[0m"
    );
    assert_eq!(
        paint(true, Style::new().fg::<DustyGray>(), "unresolved"),
        "\u{1b}[38;5;246munresolved\u{1b}[0m"
    );
    assert_eq!(paint(false, Style::new().cyan().bold(), "fix"), "fix");
}

#[test]
fn recorded_view_is_colored() {
    let text = render(&model(true, false), true);
    assert!(text.contains("\u{1b}[36;1mfix-5-4\u{1b}[0m"));
    assert!(text.contains("\u{1b}[32;1mrecorded\u{1b}[0m"));
    assert!(!text.contains("pending"));
    assert!(text.contains("\u{1b}[35mabcdef123456\u{1b}[0m"));
    assert!(text.contains("\u{1b}[35m123456abcdef\u{1b}[0m"));
    assert!(text.contains("\u{1b}[38;5;246munresolved\u{1b}[0m"));
    assert!(text.contains("\u{1b}[38;5;246mresolution\u{1b}[0m"));
    assert!(text.contains("\u{1b}[38;5;246m2026-12-14 14:05:45\u{1b}[0m"));
    assert!(text.contains("\u{1b}[2mUNRESOLVED MERGE\u{1b}[0m"));
    assert!(text.contains("\u{1b}[31msrc/foo.c\u{1b}[0m"));
    assert!(text.contains("\u{1b}[32msrc/bar.c\u{1b}[0m"));
    assert!(text.contains("\u{1b}[32m+4\u{1b}[0m"));
    assert!(text.contains("\u{1b}[31m-6\u{1b}[0m"));
    assert!(text.contains(" conflict\n") || text.contains("  conflict\n"));
    assert!(text.contains("extra\n"));
    let visible = strip(&text);
    let lines: Vec<&str> = visible.lines().collect();
    let unresolved = lines.iter().find(|line| line.starts_with("unresolved")).unwrap();
    let resolution = lines.iter().find(|line| line.starts_with("resolution")).unwrap();
    assert!(unresolved[12..].starts_with("abcdef123456"));
    assert!(resolution[12..].starts_with("123456abcdef"));
}

#[test]
fn pending_only_skips_final() {
    let text = render(&model(false, true), true);
    assert!(text.contains("\u{1b}[33;1mpending\u{1b}[0m"));
    assert!(!text.contains("recorded"));
    assert!(!text.contains("final"));
    assert!(text.contains("\u{1b}[35m999999999999\u{1b}[0m"));
}

#[test]
fn recorded_and_pending() {
    let text = render(&model(true, true), true);
    assert!(text.contains("\u{1b}[32;1mrecorded\u{1b}[0m"));
    assert!(text.contains("\u{1b}[33;1mpending\u{1b}[0m"));
    assert!(text.contains("\u{1b}[38;5;246mpending\u{1b}[0m"));
    assert!(text.contains("\u{1b}[35m999999999999\u{1b}[0m"));
}

#[test]
fn list_columns_line_up() {
    let text = render_list(
        &[
            ListRow {
                name: "fix".to_string(),
                sha: "abcdef123456".to_string(),
                created: "2026-12-14 14:05:45".to_string(),
                recorded: true,
                pending: false,
            },
            ListRow {
                name: "longer".to_string(),
                sha: "123456abcdef".to_string(),
                created: "2026-12-14 15:06:07".to_string(),
                recorded: false,
                pending: true,
            },
        ],
        true,
    );
    assert!(text.contains("\u{1b}[35mabcdef123456\u{1b}[0m"));
    assert!(text.contains("\u{1b}[36;1mfix\u{1b}[0m"));
    assert!(text.contains("\u{1b}[36;1mlonger\u{1b}[0m"));
    let lines: Vec<String> = text.lines().map(strip).collect();
    let recorded_at = lines[0].find("recorded").unwrap();
    let pending_at = lines[1].find("pending").unwrap();
    assert_eq!(recorded_at, pending_at);
}

#[test]
fn plain_output_has_no_color() {
    let detail = render(&model(true, true), false);
    let list = render_list(
        &[ListRow {
            name: "fix-5-4".to_string(),
            sha: "abcdef123456".to_string(),
            created: "2026-12-14 14:05:45".to_string(),
            recorded: true,
            pending: true,
        }],
        false,
    );
    assert!(!detail.contains('\u{1b}'));
    assert!(detail.contains("fix-5-4"));
    assert!(detail.contains("recorded"));
    assert!(detail.contains("pending"));
    assert!(!list.contains('\u{1b}'));
    assert!(list.contains("abcdef123456"));
    assert!(list.contains("recorded"));
}

fn strip(text: &str) -> String {
    let mut out = String::new();
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == 0x1b && index + 1 < bytes.len() && bytes[index + 1] == b'[' {
            index += 2;
            while index < bytes.len() && !(0x40..0x7f).contains(&bytes[index]) {
                index += 1;
            }
            index += 1;
            continue;
        }
        out.push(bytes[index] as char);
        index += 1;
    }
    out
}
