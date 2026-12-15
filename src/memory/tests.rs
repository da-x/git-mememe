use super::*;

#[test]
fn names() {
    for name in ["fix-5-4", "A", "a.b_c+d", "n9", "a/b", "fix/5.4"] {
        validate_name(name).unwrap();
    }
    for name in
        ["", "../x", "a/", "/a", "a//b", "has space", ".hidden", "pending", "pending/x", "-x"]
    {
        assert!(validate_name(name).is_err(), "{name}");
    }
}

#[test]
fn target_comes_from_the_merge_subject() {
    let subject = "Merge branch 'feature' into release-5.7";
    assert_eq!(merge_target(subject).unwrap(), "release-5.7");
    assert_eq!(merge_target("Merge branch 'into-x' into main").unwrap(), "main");
    assert!(merge_target("Merge branch 'feature'").is_err());
    assert!(merge_target("Merge branch 'feature' into ").is_err());
    assert_eq!(resolve_name("fix-5-4", None).unwrap(), "fix-5-4");
    assert_eq!(resolve_name("team/@TARGET@", Some(subject)).unwrap(), "team/release-5.7");
    assert!(resolve_name("team/@TARGET@", None)
        .unwrap_err()
        .to_string()
        .contains("no merge in progress"));
    let missing = resolve_name("team/@TARGET@", Some("Merge branch 'feature'")).unwrap_err();
    assert!(missing
        .to_string()
        .contains("merge subject has no target: Merge branch 'feature'"));
    assert!(resolve_name("team/@TARGET@", Some("Merge branch 'a' into has space")).is_err());
    assert!(resolve_name("@TARGET@", Some("Merge branch 'a' into pending")).is_err());
}

#[test]
fn prefix_matches_a_component_boundary() {
    assert!(matches_prefix("team", "team"));
    assert!(matches_prefix("team/fix-5-4", "team"));
    assert!(!matches_prefix("teamwork", "team"));
    assert!(!matches_prefix("other", "team"));
    assert_eq!(rewrite_prefix("team", "team", "release"), "release");
    assert_eq!(rewrite_prefix("team/fix-5-4", "team", "release"), "release/fix-5-4");
}

#[test]
fn sanitize_flattens_one_line() {
    assert_eq!(sanitize("a\tb\nc\x1b[31mred"), "a b c red");
}
