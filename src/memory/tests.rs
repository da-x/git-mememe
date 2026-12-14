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
fn sanitize_flattens_one_line() {
    assert_eq!(sanitize("a\tb\nc\x1b[31mred"), "a b c red");
}
