use std::path::Path;
use std::process::{Command, Output};

struct Repo {
    dir: tempfile::TempDir,
}

struct Saved {
    repo: Repo,
    feature: String,
}

impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repo { dir };
        repo.must(&["init", "-b", "main"]);
        repo.must(&["config", "user.email", "tester@example.com"]);
        repo.must(&["config", "user.name", "Tester"]);
        repo.must(&["config", "commit.gpgsign", "false"]);
        repo.must(&["config", "core.autocrlf", "false"]);
        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn git(&self, args: &[&str]) -> Output {
        Command::new("git")
            .current_dir(self.path())
            .args(args)
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester@example.com")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester@example.com")
            .output()
            .unwrap()
    }

    fn must(&self, args: &[&str]) -> String {
        let out = self.git(args);
        assert!(
            out.status.success(),
            "git {args:?}\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn must_bytes(&self, args: &[&str]) -> Vec<u8> {
        let out = self.git(args);
        assert!(out.status.success(), "git {args:?}\n{}", String::from_utf8_lossy(&out.stderr));
        out.stdout
    }

    fn write(&self, path: &str, body: &str) {
        self.write_bytes(path, body.as_bytes());
    }

    fn write_bytes(&self, path: &str, body: &[u8]) {
        let full = self.path().join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(full, body).unwrap();
    }

    fn read(&self, path: &str) -> Vec<u8> {
        std::fs::read(self.path().join(path)).unwrap()
    }

    fn commit_all(&self, msg: &str) {
        self.must(&["add", "-A"]);
        self.must(&["commit", "-m", msg]);
    }

    fn head(&self) -> String {
        self.must(&["rev-parse", "HEAD"])
    }

    fn stages(&self) -> String {
        String::from_utf8_lossy(&self.git(&["ls-files", "--stage"]).stdout).into_owned()
    }

    fn unmerged(&self, path: &str) -> bool {
        let out = self.git(&["ls-files", "-u", "--", path]);
        !out.stdout.is_empty()
    }

    fn write_merge_msg(&self, body: &str) {
        let git_dir = self.must(&["rev-parse", "--absolute-git-dir"]);
        std::fs::write(Path::new(&git_dir).join("MERGE_MSG"), body).unwrap();
    }

    fn ref_sha(&self, name: &str) -> Option<String> {
        let out = self.git(&["rev-parse", "--verify", "--quiet", name]);
        if out.status.success() {
            Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            None
        }
    }

    fn merge(&self, branch: &str, style: &str) -> bool {
        let setting = format!("merge.conflictStyle={style}");
        let out = self.git(&["-c", &setting, "merge", "--no-edit", branch]);
        !out.status.success()
    }

    fn mememe(&self, args: &[&str]) -> Output {
        self.mememe_at(args, &[])
    }

    fn mememe_at(&self, args: &[&str], date: &[(&str, &str)]) -> Output {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_git-mememe"));
        cmd.current_dir(self.path())
            .args(args)
            .env("GIT_AUTHOR_NAME", "Tester")
            .env("GIT_AUTHOR_EMAIL", "tester@example.com")
            .env("GIT_COMMITTER_NAME", "Tester")
            .env("GIT_COMMITTER_EMAIL", "tester@example.com");
        for (key, value) in date {
            cmd.env(key, value);
        }
        cmd.output().unwrap()
    }
}

fn assert_ok(out: &Output) {
    assert!(
        out.status.success(),
        "exit {:?}\nstdout:\n{}\nstderr:\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn assert_fail(out: &Output) {
    assert!(
        !out.status.success(),
        "expected failure\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn deleted_by_us_merge(repo: &Repo) {
    repo.write("foo.c", "line1\nbase\nline3\n");
    repo.write("keep.txt", "base\n");
    repo.write("bar.c", "bar\n");
    repo.commit_all("base");
    repo.must(&["branch", "feature"]);
    repo.write("foo.c", "line1\nMAIN\nline3\n");
    repo.write("keep.txt", "theirs\n");
    repo.commit_all("main-side");
    repo.must(&["checkout", "feature"]);
    repo.must(&["rm", "keep.txt"]);
    repo.write("foo.c", "line1\nFEATURE\nline3\n");
    repo.commit_all("feature-side");
    assert!(repo.merge("main", "diff3"), "expected a conflict");
}

fn diverged(repo: &Repo) {
    repo.write("foo.c", "line1\nkeep\nline3\n");
    repo.write("bar.c", "bar\n");
    repo.write("up.txt", "up-v1\n");
    repo.commit_all("base");
    repo.must(&["branch", "feature"]);
    repo.write("foo.c", "line1\nMAIN\nline3\n");
    repo.commit_all("main-side");
    repo.must(&["checkout", "feature"]);
    repo.write("foo.c", "line1\nFEATURE\nline3\n");
    repo.commit_all("feature-side");
}

fn finish_merge(repo: &Repo) {
    repo.must(&["add", "-u"]);
    repo.must(&["commit", "--no-edit"]);
}

fn saved(style: &str) -> Saved {
    let repo = Repo::new();
    diverged(&repo);
    let feature = repo.head();
    assert!(repo.merge("main", style), "expected a conflict");
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    Saved { repo, feature }
}

fn replay(saved: &Saved, style: &str) {
    saved.repo.must(&["reset", "--hard", &saved.feature]);
    assert!(saved.repo.merge("main", style), "expected a conflict");
}

#[test]
fn snapshot_outside_a_repo() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_git-mememe"))
        .current_dir(dir.path())
        .args(["snapshot", "fix-5-4"])
        .output()
        .unwrap();
    assert_fail(&out);
    assert!(stderr(&out).contains("not a git repository"));
}

#[test]
fn snapshot_clean_repo() {
    let repo = Repo::new();
    repo.write("foo.c", "ok\n");
    repo.commit_all("base");
    assert_fail(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn snapshot_when_conflicts_are_already_staged() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.must(&["add", "foo.c"]);
    assert_fail(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
}

#[test]
fn snapshot_diff3_keeps_index_and_markers() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let head = repo.head();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    let stages = repo.stages();
    let disk = repo.read("foo.c");
    assert!(disk.windows(7).any(|w| w == b"|||||||"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_eq!(repo.head(), head);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
    assert_eq!(repo.stages(), stages);
    let blob = repo.must_bytes(&["cat-file", "blob", "refs/merge-memory/pending/fix-5-4:foo.c"]);
    assert_eq!(blob, disk);
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    assert_eq!(repo.must(&["log", "-1", "--format=%P", &pending]), format!("{head} {merge_head}"));
    let message = repo.must(&["log", "-1", "--format=%B", &pending]);
    assert!(message.contains("Name: fix-5-4"));
    assert!(message.contains(&format!("Ours: {head}")));
    assert!(message.contains(&format!("Theirs: {merge_head}")));
    assert!(repo.must(&["show", "--format=", &pending]).contains("<<<<<<<"));
}

#[test]
fn snapshot_merge_style_stores_on_disk_markers() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "merge"));
    let disk = repo.read("foo.c");
    assert!(!disk.windows(7).any(|w| w == b"|||||||"));
    assert!(disk.windows(7).any(|w| w == b"<<<<<<<"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let blob = repo.must_bytes(&["cat-file", "blob", "refs/merge-memory/pending/fix-5-4:foo.c"]);
    assert_eq!(blob, disk);
}

#[test]
fn snapshot_omits_a_file_deleted_by_us() {
    let repo = Repo::new();
    deleted_by_us_merge(&repo);
    let status = repo.must(&["status", "--porcelain"]);
    assert!(status.contains("DU keep.txt"), "{status}");
    let disk = repo.read("keep.txt");
    assert_eq!(disk, b"theirs\n");
    let stages = repo.stages();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    let foo = repo.read("foo.c");
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let listed = repo.must(&["ls-tree", "-r", "--name-only", "refs/merge-memory/pending/fix-5-4"]);
    assert!(!listed.lines().any(|line| line == "keep.txt"), "{listed}");
    assert!(listed.lines().any(|line| line == "foo.c"), "{listed}");
    assert_eq!(
        repo.must_bytes(&["cat-file", "blob", "refs/merge-memory/pending/fix-5-4:foo.c"]),
        foo
    );
    assert_eq!(repo.read("keep.txt"), disk);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn record_keeps_a_file_added_back_after_deleted_by_us() {
    let repo = Repo::new();
    deleted_by_us_merge(&repo);
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.must(&["add", "foo.c", "keep.txt"]);
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    let out = repo.mememe(&["show", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("keep.txt"), "{text}");
    assert!(text.contains("theirs"), "{text}");
    let fix = repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    assert!(repo
        .must(&["ls-tree", "-r", "--name-only", &format!("{fix}^1")])
        .lines()
        .all(|line| line != "keep.txt"));
    assert!(repo
        .must(&["ls-tree", "-r", "--name-only", &fix])
        .lines()
        .any(|line| line == "keep.txt"));
}

#[test]
fn record_omits_a_deleted_by_us_file_that_stays_deleted() {
    let repo = Repo::new();
    deleted_by_us_merge(&repo);
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.must(&["add", "foo.c"]);
    repo.must(&["rm", "keep.txt"]);
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    let fix = repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    for rev in [format!("{fix}^1"), fix] {
        let listed = repo.must(&["ls-tree", "-r", "--name-only", &rev]);
        assert!(listed.lines().all(|line| line != "keep.txt"), "{listed}");
    }
    let out = repo.mememe(&["show", "fix-5-4"]);
    assert_ok(&out);
    assert!(!stdout(&out).contains("keep.txt"));
}

#[test]
fn snapshot_two_files_in_a_subdirectory() {
    let repo = Repo::new();
    repo.write("sub/a.txt", "base-a\n");
    repo.write("sub/b.txt", "base-b\n");
    repo.commit_all("base");
    repo.must(&["branch", "feature"]);
    repo.write("sub/a.txt", "main-a\n");
    repo.write("sub/b.txt", "main-b\n");
    repo.commit_all("main-side");
    repo.must(&["checkout", "feature"]);
    repo.write("sub/a.txt", "feature-a\n");
    repo.write("sub/b.txt", "feature-b\n");
    repo.commit_all("feature-side");
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    for path in ["sub/a.txt", "sub/b.txt"] {
        let spec = format!("refs/merge-memory/pending/fix-5-4:{path}");
        assert_eq!(repo.must_bytes(&["cat-file", "blob", &spec]), repo.read(path));
    }
}

#[test]
fn snapshot_rejects_bad_names() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    for name in ["../x", "a/", "/a", "a//b", "has space", "pending", "pending/x", ".hidden"] {
        assert_fail(&repo.mememe(&["snapshot", name]));
    }
    assert_fail(&repo.mememe(&["snapshot", ""]));
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
}

#[test]
fn second_snapshot_without_force_keeps_the_pending_ref() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"), "expected a conflict");
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let head = repo.head();
    let stages = repo.stages();
    let out = repo.mememe(&["snapshot", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("snapshot exists: fix-5-4"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
    assert_eq!(repo.head(), head);
    assert_eq!(repo.stages(), stages);
}

#[test]
fn snapshot_force_replaces_pending_and_leaves_recorded() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let head = saved.repo.head();
    let merge_head = saved.repo.must(&["rev-parse", "MERGE_HEAD"]);
    let out = saved.repo.mememe(&["snapshot", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("snapshot exists: fix-5-4"));
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert_ok(&saved.repo.mememe_at(
        &["snapshot", "--force", "fix-5-4"],
        &[
            ("GIT_AUTHOR_DATE", "2001-01-01T00:00:00"),
            ("GIT_COMMITTER_DATE", "2001-01-01T00:00:00"),
        ],
    ));
    let replaced = saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    assert_ne!(replaced, pending);
    assert_ne!(replaced, recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    assert_eq!(
        saved.repo.must(&["log", "-1", "--format=%P", &replaced]),
        format!("{head} {merge_head}")
    );
}

#[test]
fn second_snapshot_replaces_pending_and_leaves_recorded() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe_at(
        &["snapshot", "fix-5-4"],
        &[
            ("GIT_AUTHOR_DATE", "2001-01-01T00:00:00"),
            ("GIT_COMMITTER_DATE", "2001-01-01T00:00:00"),
        ],
    ));
    let pending = saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    assert_ne!(pending, recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
}

#[test]
fn snapshot_of_another_name_does_not_replace_pending() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    assert_ok(&repo.mememe_at(
        &["snapshot", "other"],
        &[
            ("GIT_AUTHOR_DATE", "2001-01-01T00:00:00"),
            ("GIT_COMMITTER_DATE", "2001-01-01T00:00:00"),
        ],
    ));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/pending/other").is_some());
}

#[test]
fn record_without_a_snapshot() {
    let repo = Repo::new();
    repo.write("foo.c", "ok\n");
    repo.commit_all("base");
    assert_fail(&repo.mememe(&["record", "fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

fn pending_after_merge() -> Repo {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    repo
}

fn staged_resolution() -> Repo {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"), "expected a conflict");
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    repo.must(&["add", "-u"]);
    repo
}

#[test]
fn record_rejects_unstaged_edit() {
    let repo = pending_after_merge();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    repo.write("bar.c", "dirty\n");
    assert_fail(&repo.mememe(&["record", "fix-5-4"]));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_rejects_staged_edit() {
    let repo = pending_after_merge();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    repo.write("bar.c", "staged\n");
    repo.must(&["add", "bar.c"]);
    assert_fail(&repo.mememe(&["record", "fix-5-4"]));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_rejects_untracked_file() {
    let repo = pending_after_merge();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    repo.write("junk", "x\n");
    assert_fail(&repo.mememe(&["record", "fix-5-4"]));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_clean_merge_points_at_head_tree() {
    let repo = pending_after_merge();
    let head = repo.head();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    assert_eq!(repo.head(), head);
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    let link = repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    assert_eq!(
        repo.must(&["rev-parse", &format!("{link}^{{tree}}")]),
        repo.must(&["rev-parse", "HEAD^{tree}"])
    );
    assert_eq!(repo.must(&["log", "-1", "--format=%P", &link]), pending);
    let shown = repo.must(&["show", "--format=", &link]);
    assert!(shown.contains("RESOLVED"));
    assert!(!shown.contains("diff --cc"));
}

#[test]
fn record_includes_a_fixup_commit() {
    let repo = pending_after_merge();
    repo.write("fixup.txt", "fix\n");
    repo.commit_all("fixup");
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    let out = repo.mememe(&["list", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("fixup.txt"));
    assert!(text.contains("extra"));
}

#[test]
fn record_one_name_leaves_the_other_pending() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "a"]));
    assert_ok(&repo.mememe(&["snapshot", "b"]));
    let pending_b = repo.ref_sha("refs/merge-memory/pending/b").unwrap();
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "a"]));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/b").unwrap(), pending_b);
    assert!(repo.ref_sha("refs/merge-memory/pending/a").is_none());
}

#[test]
fn record_staged_keeps_the_merge_in_progress() {
    let repo = staged_resolution();
    let head = repo.head();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let stages = repo.stages();
    let foo = repo.read("foo.c");
    let bar = repo.read("bar.c");
    let tree = repo.must(&["write-tree"]);
    assert_ok(&repo.mememe(&["record", "--staged", "fix-5-4"]));
    assert_eq!(repo.head(), head);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.read("foo.c"), foo);
    assert_eq!(repo.read("bar.c"), bar);
    assert_eq!(repo.must(&["write-tree"]), tree);
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    let link = repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    assert_eq!(repo.must(&["log", "-1", "--format=%s", &link]), "RESOLUTION");
    assert_eq!(repo.must(&["rev-parse", &format!("{link}^{{tree}}")]), tree);
    assert_eq!(repo.must(&["log", "-1", "--format=%P", &link]), pending);
}

#[test]
fn record_staged_apply_replays_the_index() {
    let repo = staged_resolution();
    assert_ok(&repo.mememe(&["record", "--staged", "fix-5-4"]));
    repo.must(&["merge", "--abort"]);
    assert!(repo.merge("main", "diff3"), "expected a conflict");
    let out = repo.mememe(&["apply", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("foo.c applied"));
    assert!(text.contains("bar.c applied"));
    assert_eq!(repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert_eq!(repo.read("bar.c"), b"bar-fixed\n");
}

#[test]
fn record_staged_rejects_unmerged_paths() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"), "expected a conflict");
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let head = repo.head();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    let stages = repo.stages();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = repo.mememe(&["record", "--staged", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("unmerged paths"));
    assert_eq!(repo.head(), head);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_staged_rejects_unstaged_edit() {
    let repo = staged_resolution();
    let head = repo.head();
    let stages = repo.stages();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    repo.write("bar.c", "dirty\n");
    let out = repo.mememe(&["record", "--staged", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("unstaged changes"));
    assert_eq!(repo.head(), head);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_staged_rejects_untracked_file() {
    let repo = staged_resolution();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    repo.write("junk", "x\n");
    let out = repo.mememe(&["record", "--staged", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("untracked files"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_staged_rejects_a_committed_merge() {
    let repo = pending_after_merge();
    let head = repo.head();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = repo.mememe(&["record", "--staged", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("no merge in progress"));
    assert_eq!(repo.head(), head);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_staged_without_a_snapshot() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"), "expected a conflict");
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.must(&["add", "-u"]);
    let head = repo.head();
    let out = repo.mememe(&["record", "--staged", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("no snapshot"));
    assert_eq!(repo.head(), head);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn record_rejects_resolved_but_uncommitted() {
    let repo = staged_resolution();
    let head = repo.head();
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = repo.mememe(&["record", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("worktree is not clean"));
    assert_eq!(repo.head(), head);
    assert!(repo.git(&["rev-parse", "--verify", "--quiet", "MERGE_HEAD"]).status.success());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn second_record_replaces_the_ref() {
    let saved = saved("diff3");
    let link1 = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "fix-5-4"]));
    let head = saved.repo.head();
    let merge_head = saved.repo.must(&["rev-parse", "MERGE_HEAD"]);
    saved.repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    saved.repo.write("bar.c", "bar-fixed\n");
    finish_merge(&saved.repo);
    assert_ok(&saved.repo.mememe_at(
        &["record", "fix-5-4"],
        &[
            ("GIT_AUTHOR_DATE", "2002-02-02T00:00:00"),
            ("GIT_COMMITTER_DATE", "2002-02-02T00:00:00"),
        ],
    ));
    let link2 = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    assert_ne!(link1, link2);
    let unresolved = saved.repo.must(&["rev-parse", &format!("{link2}^1")]);
    assert_eq!(
        saved.repo.must(&["log", "-1", "--format=%P", &unresolved]),
        format!("{head} {merge_head}")
    );
    assert_eq!(saved.repo.must(&["log", "-1", "--format=%P", &link2]), unresolved);
    let out = saved.repo.mememe(&["list", "fix-5-4"]);
    assert_ok(&out);
    assert!(!stdout(&out).contains("older"));
}

#[test]
fn apply_unknown_name_leaves_the_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let disk = repo.read("foo.c");
    let stages = repo.stages();
    assert_fail(&repo.mememe(&["apply", "fix-5-4"]));
    assert_eq!(repo.read("foo.c"), disk);
    assert_eq!(repo.stages(), stages);
}

#[test]
fn apply_pending_only_leaves_stages() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let stages = repo.stages();
    let out = repo.mememe(&["apply", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("not recorded"));
    assert_eq!(repo.stages(), stages);
}

#[test]
fn apply_without_a_merge() {
    let saved = saved("diff3");
    saved.repo.must(&["reset", "--hard", &saved.feature]);
    let out = saved.repo.mememe(&["apply", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("no merge in progress; pass --force to apply anyway"));
}

#[test]
fn apply_force_during_a_merge() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let out = saved.repo.mememe(&["apply", "--force", "fix-5-4"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("foo.c applied"));
    assert!(stdout(&out).contains("bar.c applied"));
    assert_eq!(saved.repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
    assert!(saved.repo.ref_sha("MERGE_HEAD").is_some());
}

#[test]
fn apply_force_during_a_rebase() {
    let saved = saved("diff3");
    let snapshot =
        saved
            .repo
            .must_bytes(&["cat-file", "blob", "refs/merge-memory/fix-5-4^1:foo.c"]);
    saved.repo.must(&["checkout", "-B", "topic", &saved.feature]);
    let rebase = saved.repo.git(&["-c", "merge.conflictStyle=diff3", "rebase", "main"]);
    assert!(!rebase.status.success(), "expected a rebase conflict");
    let git_dir = saved.repo.must(&["rev-parse", "--absolute-git-dir"]);
    let rebase_dir = Path::new(&git_dir).join("rebase-merge");
    assert!(rebase_dir.is_dir());
    let disk = saved.repo.read("foo.c");
    let stages = saved.repo.stages();
    let refused = saved.repo.mememe(&["apply", "fix-5-4"]);
    assert_fail(&refused);
    assert!(stderr(&refused).contains("no merge in progress; pass --force to apply anyway"));
    assert_eq!(saved.repo.read("foo.c"), disk);
    assert_eq!(saved.repo.stages(), stages);
    assert!(rebase_dir.is_dir());
    saved.repo.write_bytes("foo.c", &snapshot);
    let out = saved.repo.mememe(&["apply", "--force", "fix-5-4"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("foo.c applied"));
    assert!(stdout(&out).contains("bar.c applied"));
    assert_eq!(saved.repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
    assert!(!saved.repo.unmerged("foo.c"));
    assert!(!saved.repo.unmerged("bar.c"));
    let staged = saved.repo.must(&["diff", "--cached", "--name-only"]);
    assert!(staged.contains("foo.c"));
    assert!(staged.contains("bar.c"));
    assert!(rebase_dir.is_dir());
}

#[test]
fn apply_limits_to_a_path_after_double_dash() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let foo = saved.repo.read("foo.c");
    assert!(saved.repo.unmerged("foo.c"));
    let out = saved.repo.mememe(&["apply", "fix-5-4", "--", "bar.c"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "bar.c applied\n");
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
    assert_eq!(saved.repo.read("foo.c"), foo);
    assert!(saved.repo.unmerged("foo.c"));
    assert!(!saved.repo.unmerged("bar.c"));
}

#[test]
fn apply_one_path_leaves_the_other_file() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let bar = saved.repo.read("bar.c");
    let out = saved.repo.mememe(&["apply", "fix-5-4", "--", "foo.c"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "foo.c applied\n");
    assert_eq!(saved.repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert_eq!(saved.repo.read("bar.c"), bar);
    assert!(!saved.repo.unmerged("foo.c"));
}

#[test]
fn apply_two_paths_replays_both() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let out = saved.repo.mememe(&["apply", "fix-5-4", "--", "foo.c", "bar.c"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("foo.c applied"), "{text}");
    assert!(text.contains("bar.c applied"), "{text}");
    assert_eq!(saved.repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
}

#[test]
fn apply_pathspec_that_matches_nothing() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let foo = saved.repo.read("foo.c");
    let bar = saved.repo.read("bar.c");
    let stages = saved.repo.stages();
    let out = saved.repo.mememe(&["apply", "fix-5-4", "--", "missing.c"]);
    assert_ok(&out);
    assert!(stdout(&out).is_empty());
    assert_eq!(saved.repo.read("foo.c"), foo);
    assert_eq!(saved.repo.read("bar.c"), bar);
    assert_eq!(saved.repo.stages(), stages);
}

#[test]
fn apply_glob_pathspec_selects_a_subset() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let foo = saved.repo.read("foo.c");
    let out = saved.repo.mememe(&["apply", "fix-5-4", "--", ":(glob)b*"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "bar.c applied\n");
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
    assert_eq!(saved.repo.read("foo.c"), foo);
    assert!(saved.repo.unmerged("foo.c"));
}

#[test]
fn apply_path_without_double_dash_is_rejected() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let foo = saved.repo.read("foo.c");
    let stages = saved.repo.stages();
    let out = saved.repo.mememe(&["apply", "fix-5-4", "foo.c"]);
    assert_fail(&out);
    assert_eq!(saved.repo.read("foo.c"), foo);
    assert_eq!(saved.repo.stages(), stages);
}

#[test]
fn apply_force_with_a_path_during_a_merge() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let foo = saved.repo.read("foo.c");
    let out = saved.repo.mememe(&["apply", "--force", "fix-5-4", "--", "bar.c"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "bar.c applied\n");
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
    assert_eq!(saved.repo.read("foo.c"), foo);
    assert!(saved.repo.unmerged("foo.c"));
    assert!(saved.repo.ref_sha("MERGE_HEAD").is_some());
}

#[test]
fn apply_replays_resolution_and_extra_edit() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    saved.repo.must(&["checkout", "main"]);
    saved.repo.write("up.txt", "up-v2\n");
    saved.repo.commit_all("upstream");
    saved.repo.must(&["checkout", "feature"]);
    saved.repo.must(&["reset", "--hard", &saved.feature]);
    assert!(saved.repo.merge("main", "diff3"));
    let out = saved.repo.mememe(&["apply", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("foo.c applied"));
    assert!(text.contains("bar.c applied"));
    assert_eq!(saved.repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
    assert_eq!(saved.repo.read("up.txt"), b"up-v2\n");
    assert!(!saved.repo.unmerged("foo.c"));
    assert!(!saved.repo.unmerged("bar.c"));
    assert!(!saved.repo.unmerged("up.txt"));
    let staged = saved.repo.must(&["diff", "--cached", "--name-only"]);
    assert!(staged.contains("foo.c"));
    assert!(staged.contains("bar.c"));
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
}

#[test]
fn apply_ignores_conflict_marker_labels() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    let foo = relabel_markers(&saved.repo.read("foo.c"));
    assert_ne!(foo, saved.repo.read("foo.c"));
    saved.repo.write_bytes("foo.c", &foo);
    let out = saved.repo.mememe(&["apply", "fix-5-4"]);
    assert_ok(&out);
    assert!(stdout(&out).contains("foo.c applied"));
    assert_eq!(saved.repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert!(!saved.repo.unmerged("foo.c"));
}

fn relabel_markers(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let newline = line.ends_with(&[b'\n']);
        let core = if newline { &line[..line.len() - 1] } else { line };
        if core.starts_with(b"||||||| ") {
            out.extend_from_slice(b"||||||| deadbeef");
        } else if core.starts_with(b">>>>>>> ") {
            out.extend_from_slice(b">>>>>>> other-branch");
        } else {
            out.extend_from_slice(core);
        }
        if newline {
            out.push(b'\n');
        }
    }
    out
}

#[test]
fn apply_diff3_memory_onto_merge_style() {
    let saved = saved("diff3");
    replay(&saved, "merge");
    let out = saved.repo.mememe(&["apply", "fix-5-4"]);
    assert_eq!(saved.repo.read("bar.c"), b"bar-fixed\n");
    assert!(!saved.repo.unmerged("bar.c"));
    let foo = saved.repo.read("foo.c");
    if out.status.success() {
        assert_eq!(foo, b"line1\nRESOLVED\nline3\n");
        assert!(!saved.repo.unmerged("foo.c"));
    } else {
        assert!(saved.repo.unmerged("foo.c"));
        assert!(stdout(&out).contains("foo.c conflict"));
        assert!(stdout(&out).contains("bar.c applied"));
    }
}

#[test]
fn apply_leaves_a_path_the_new_upstream_also_edited() {
    let saved = saved("diff3");
    saved.repo.must(&["checkout", "main"]);
    saved.repo.write("bar.c", "bar-upstream\n");
    saved.repo.commit_all("bar-moved");
    saved.repo.must(&["checkout", "feature"]);
    saved.repo.must(&["reset", "--hard", &saved.feature]);
    saved.repo.write("bar.c", "bar-feature\n");
    saved.repo.commit_all("bar-on-feature");
    assert!(saved.repo.merge("main", "diff3"));
    let out = saved.repo.mememe(&["apply", "fix-5-4"]);
    assert_fail(&out);
    assert!(stdout(&out).contains("foo.c applied"));
    assert!(stdout(&out).contains("bar.c conflict"));
    assert_eq!(saved.repo.read("foo.c"), b"line1\nRESOLVED\nline3\n");
    assert!(!saved.repo.unmerged("foo.c"));
    assert!(saved.repo.unmerged("bar.c"));
}

#[test]
fn apply_keeps_lines_inserted_above_the_hunk() {
    let saved = saved("diff3");
    saved.repo.must(&["checkout", "main"]);
    saved.repo.write("foo.c", "HEADER\nline1\nMAIN\nline3\n");
    saved.repo.commit_all("header");
    saved.repo.must(&["checkout", "feature"]);
    saved.repo.must(&["reset", "--hard", &saved.feature]);
    assert!(saved.repo.merge("main", "diff3"));
    let out = saved.repo.mememe(&["apply", "fix-5-4"]);
    assert_ok(&out);
    assert_eq!(saved.repo.read("foo.c"), b"HEADER\nline1\nRESOLVED\nline3\n");
    assert!(!saved.repo.unmerged("foo.c"));
}

#[test]
fn apply_creates_a_file_the_resolution_added() {
    let repo = Repo::new();
    diverged(&repo);
    let feature = repo.head();
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("added.txt", "new\n");
    repo.must(&["add", "added.txt"]);
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    repo.must(&["reset", "--hard", &feature]);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["apply", "fix-5-4"]));
    assert_eq!(repo.read("added.txt"), b"new\n");
    assert!(!repo.unmerged("added.txt"));
    assert!(repo.must(&["ls-files", "added.txt"]).contains("added.txt"));
}

#[test]
fn apply_deletes_a_file_the_resolution_removed() {
    let repo = Repo::new();
    repo.write("foo.c", "line1\nkeep\nline3\n");
    repo.write("gone.txt", "bye\n");
    repo.write("bar.c", "bar\n");
    repo.commit_all("base");
    repo.must(&["branch", "feature"]);
    repo.write("foo.c", "line1\nMAIN\nline3\n");
    repo.commit_all("main-side");
    repo.must(&["checkout", "feature"]);
    repo.write("foo.c", "line1\nFEATURE\nline3\n");
    repo.commit_all("feature-side");
    let feature = repo.head();
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.must(&["rm", "gone.txt"]);
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    repo.must(&["reset", "--hard", &feature]);
    assert!(repo.merge("main", "diff3"));
    assert!(repo.path().join("gone.txt").exists());
    assert_ok(&repo.mememe(&["apply", "fix-5-4"]));
    assert!(!repo.path().join("gone.txt").exists());
    assert!(repo.must(&["ls-files", "gone.txt"]).is_empty());
}

#[test]
fn apply_reports_binary_and_still_applies_text() {
    let repo = Repo::new();
    repo.write("note.txt", "keep\n");
    repo.write_bytes("bin.dat", b"a\0ours-base");
    repo.commit_all("base");
    repo.must(&["branch", "feature"]);
    repo.write("note.txt", "main-note\n");
    repo.write_bytes("bin.dat", b"a\0main");
    repo.commit_all("main-side");
    repo.must(&["checkout", "feature"]);
    repo.write("note.txt", "feature-note\n");
    repo.write_bytes("bin.dat", b"a\0feature");
    repo.commit_all("feature-side");
    let feature = repo.head();
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    repo.write("note.txt", "fixed note\n");
    repo.write_bytes("bin.dat", b"a\0resolved");
    repo.must(&["add", "note.txt", "bin.dat"]);
    repo.must(&["commit", "--no-edit"]);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    repo.must(&["reset", "--hard", &feature]);
    assert!(repo.merge("main", "diff3"));
    let out = repo.mememe(&["apply", "fix-5-4"]);
    assert_fail(&out);
    let text = stdout(&out);
    assert!(text.contains("note.txt applied"));
    assert!(text.contains("bin.dat binary"));
    assert_eq!(repo.read("note.txt"), b"fixed note\n");
    assert!(!repo.unmerged("note.txt"));
    assert!(repo.unmerged("bin.dat"));
}

#[test]
fn list_shows_committer_time_in_the_local_zone() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"), "expected a conflict");
    assert_ok(&repo.mememe_at(
        &["snapshot", "fix-5-4"],
        &[
            ("GIT_AUTHOR_DATE", "2001-01-01T03:04:05+00:00"),
            ("GIT_COMMITTER_DATE", "2001-01-01T03:04:05+00:00"),
        ],
    ));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe_at(
        &["record", "fix-5-4"],
        &[
            ("GIT_AUTHOR_DATE", "2002-02-02T05:06:07+00:00"),
            ("GIT_COMMITTER_DATE", "2002-02-02T05:06:07+00:00"),
        ],
    ));
    let detail = repo.mememe_at(&["list", "fix-5-4"], &[("TZ", "UTC")]);
    assert_ok(&detail);
    let text = stdout(&detail);
    assert!(text.contains("2001-01-01 03:04:05"));
    assert!(text.contains("2002-02-02 05:06:07"));
    let list = repo.mememe_at(&["list"], &[("TZ", "UTC")]);
    assert_ok(&list);
    assert!(stdout(&list).contains("2002-02-02 05:06:07"));
}

#[test]
fn list_with_nothing_saved() {
    let repo = Repo::new();
    repo.write("foo.c", "ok\n");
    repo.commit_all("base");
    let out = repo.mememe(&["list"]);
    assert_fail(&out);
    assert_eq!(stdout(&out), "no mememes\n");
}

#[test]
fn list_unknown_name() {
    let repo = Repo::new();
    repo.write("foo.c", "ok\n");
    repo.commit_all("base");
    let out = repo.mememe(&["list", "fix-5-4"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("no such mememe: fix-5-4"));
}

#[test]
fn list_pending_only() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let short = &pending[..12];
    let out = repo.mememe(&["list", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("fix-5-4"));
    assert!(text.contains("pending"));
    assert!(text.contains(short));
    assert!(!text.contains("final"));
    assert!(!text.contains("recorded"));
}

#[test]
fn list_recorded_colors_conflict_and_extra() {
    let saved = saved("diff3");
    let out = saved.repo.mememe(&["list", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("fix-5-4"));
    assert!(text.contains("recorded"));
    assert!(text.contains("unresolved"));
    assert!(text.contains("resolution"));
    assert!(text.contains("foo.c"));
    assert!(text.contains("bar.c"));
    assert!(text.contains("conflict"));
    assert!(text.contains("extra"));
}

#[test]
fn list_recorded_plus_a_new_pending_snapshot() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = saved.repo.mememe(&["list", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("recorded"));
    assert!(text.contains("pending"));
    assert!(text.contains(&pending[..12]));
}

#[test]
fn list_lists_names_in_columns() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["snapshot", "longer-name"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    let out = repo.mememe(&["list"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(!text.contains('\u{1b}'));
    assert!(text.contains("fix-5-4"));
    assert!(text.contains("longer-name"));
    assert!(text.contains("recorded"));
    assert!(text.contains("pending"));
    let lines: Vec<String> = text.lines().map(strip_ansi).collect();
    let recorded_at = lines
        .iter()
        .find(|line| line.contains("fix-5-4"))
        .unwrap()
        .find("recorded")
        .unwrap();
    let pending_at = lines
        .iter()
        .find(|line| line.contains("longer-name"))
        .unwrap()
        .find("pending")
        .unwrap();
    assert_eq!(recorded_at, pending_at);
}

#[test]
fn delete_removes_a_recorded_name_and_leaves_another() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["snapshot", "other"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    let recorded = repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let other = repo.ref_sha("refs/merge-memory/pending/other").unwrap();
    let head = repo.head();
    let out = repo.mememe(&["delete", "fix-5-4"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "deleted fix-5-4\n");
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/other").unwrap(), other);
    assert_eq!(repo.head(), head);
    assert_eq!(repo.must(&["cat-file", "-t", &recorded]), "commit");
}

#[test]
fn delete_removes_a_pending_snapshot() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let out = repo.mememe(&["delete", "fix-5-4"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "deleted fix-5-4\n");
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn delete_removes_recorded_and_pending_together() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "--force", "fix-5-4"]));
    assert!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").is_some());
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_some());
    let out = saved.repo.mememe(&["delete", "fix-5-4"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "deleted fix-5-4\n");
    assert!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
}

#[test]
fn delete_unknown_or_invalid_name_leaves_the_ref() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let missing = saved.repo.mememe(&["delete", "missing"]);
    assert_fail(&missing);
    assert!(stderr(&missing).contains("no such mememe: missing"));
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    for name in ["pending", "../x"] {
        assert_fail(&saved.repo.mememe(&["delete", name]));
        assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    }
}

#[test]
fn delete_one_name_leaves_a_sibling() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    assert_ok(&repo.mememe(&["snapshot", "team/b"]));
    let sibling = repo.ref_sha("refs/merge-memory/pending/team/b").unwrap();
    let out = repo.mememe(&["delete", "team/a"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "deleted team/a\n");
    assert!(repo.ref_sha("refs/merge-memory/pending/team/a").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/b").unwrap(), sibling);
}

#[test]
fn delete_prefix_removes_matches_and_leaves_the_rest() {
    let repo = Repo::new();
    diverged(&repo);
    let feature = repo.head();
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    assert_ok(&repo.mememe(&["snapshot", "team/b"]));
    assert_ok(&repo.mememe(&["snapshot", "other"]));
    assert_ok(&repo.mememe(&["snapshot", "teamwork"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "team/a"]));
    let recorded = repo.ref_sha("refs/merge-memory/team/a").unwrap();
    let other = repo.ref_sha("refs/merge-memory/pending/other").unwrap();
    let teamwork = repo.ref_sha("refs/merge-memory/pending/teamwork").unwrap();
    repo.must(&["reset", "--hard", &feature]);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "--force", "team/a"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/a").is_some());
    let out = repo.mememe(&["delete", "--prefix", "team"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "deleted team/a\ndeleted team/b\n");
    assert!(repo.ref_sha("refs/merge-memory/team/a").is_none());
    assert!(repo.ref_sha("refs/merge-memory/pending/team/a").is_none());
    assert!(repo.ref_sha("refs/merge-memory/pending/team/b").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/other").unwrap(), other);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/teamwork").unwrap(), teamwork);
    assert_eq!(repo.must(&["cat-file", "-t", &recorded]), "commit");
}

#[test]
fn delete_prefix_with_no_match_leaves_every_ref() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let missing = saved.repo.mememe(&["delete", "--prefix", "missing"]);
    assert_fail(&missing);
    assert!(stderr(&missing).contains("no such mememe: missing"));
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    for name in ["pending", "../x"] {
        assert_fail(&saved.repo.mememe(&["delete", "--prefix", name]));
        assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    }
}

#[test]
fn delete_prefix_during_a_merge_leaves_the_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let disk = repo.read("foo.c");
    let stages = repo.stages();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    assert_ok(&repo.mememe(&["snapshot", "team/b"]));
    assert_ok(&repo.mememe(&["delete", "--prefix", "team"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/a").is_none());
    assert!(repo.ref_sha("refs/merge-memory/pending/team/b").is_none());
    assert_eq!(repo.read("foo.c"), disk);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn delete_during_a_merge_leaves_the_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let disk = repo.read("foo.c");
    let stages = repo.stages();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["delete", "fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert_eq!(repo.read("foo.c"), disk);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn target_placeholder_uses_the_merge_subject() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    repo.write_merge_msg("Merge branch 'feature' into release-5.7\n\n# comment into ignored\n");
    assert_ok(&repo.mememe(&["snapshot", "team/@TARGET@"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/release-5.7").is_some());
    let listed = repo.mememe(&["list", "team/@TARGET@"]);
    assert_ok(&listed);
    assert!(stdout(&listed).contains("team/release-5.7"));
    assert_ok(&repo.mememe(&["delete", "team/@TARGET@"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/release-5.7").is_none());
}

#[test]
fn target_placeholder_uses_the_finished_merge_subject() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    repo.write_merge_msg("Merge rocky-9.6-containers into release/5.6.0\n");
    assert_ok(&repo.mememe(&["snapshot", "pre/@TARGET@"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_eq!(
        repo.must(&["log", "-1", "--format=%s"]),
        "Merge rocky-9.6-containers into release/5.6.0"
    );
    let out = repo.mememe(&["record", "pre/@TARGET@"]);
    assert_ok(&out);
    assert!(repo.ref_sha("refs/merge-memory/pre/release/5.6.0").is_some());
    assert!(repo.ref_sha("refs/merge-memory/pending/pre/release/5.6.0").is_none());
}

#[test]
fn target_placeholder_rejects_a_finished_merge_without_into() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    repo.write_merge_msg("unrelated\n");
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    let out = repo.mememe(&["delete", "pre/@TARGET@"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("merge subject has no target: unrelated"));
    assert!(repo.must(&["for-each-ref", "refs/merge-memory"]).is_empty());
}

#[test]
fn target_placeholder_prefers_the_merge_message_over_head() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    repo.write_merge_msg("Merge branch 'feature' into old-target\n");
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    repo.write("foo.c", "line1\nNEXT\nline3\n");
    repo.commit_all("next-side");
    repo.must(&["checkout", "main"]);
    repo.write("foo.c", "line1\nMAIN2\nline3\n");
    repo.commit_all("main2");
    repo.must(&["checkout", "feature"]);
    assert!(repo.merge("main", "diff3"));
    repo.write_merge_msg("Merge branch 'feature' into release-5.7\n");
    assert_ok(&repo.mememe(&["snapshot", "team/@TARGET@"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/release-5.7").is_some());
    assert!(repo.ref_sha("refs/merge-memory/pending/team/old-target").is_none());
}

#[test]
fn target_placeholder_outside_a_merge_leaves_no_ref() {
    let repo = Repo::new();
    repo.write("foo.c", "ok\n");
    repo.commit_all("base");
    let out = repo.mememe(&["snapshot", "team/@TARGET@"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("no merge in progress"));
    assert!(repo.must(&["for-each-ref", "refs/merge-memory"]).is_empty());
}

#[test]
fn target_placeholder_rejects_a_subject_without_into() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    repo.write_merge_msg("Merge branch 'feature'\n");
    let out = repo.mememe(&["snapshot", "team/@TARGET@"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("merge subject has no target: Merge branch 'feature'"));
    assert!(repo.must(&["for-each-ref", "refs/merge-memory"]).is_empty());
}

#[test]
fn slash_name_round_trips() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").is_some());
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "team/fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").is_none());
    let recorded = repo.ref_sha("refs/merge-memory/team/fix-5-4");
    assert!(recorded.is_some());
    let listed = repo.mememe(&["list"]);
    assert_ok(&listed);
    assert!(stdout(&listed).contains("team/fix-5-4"));
    let detail = repo.mememe(&["list", "team/fix-5-4"]);
    assert_ok(&detail);
    assert!(stdout(&detail).contains("team/fix-5-4"));
    assert_ok(&repo.mememe(&["delete", "team/fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/team/fix-5-4").is_none());
    assert!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").is_none());
}

#[test]
fn rename_moves_a_recorded_name_and_leaves_another() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["snapshot", "other"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "fix-5-4"]));
    let recorded = repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let other = repo.ref_sha("refs/merge-memory/pending/other").unwrap();
    let head = repo.head();
    let out = repo.mememe(&["rename", "fix-5-4", "done"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "renamed fix-5-4 to done\n");
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/done").unwrap(), recorded);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/other").unwrap(), other);
    assert_eq!(repo.head(), head);
    assert_eq!(repo.must(&["cat-file", "-t", &recorded]), "commit");
}

#[test]
fn rename_moves_a_pending_snapshot() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = repo.mememe(&["rename", "fix-5-4", "done"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "renamed fix-5-4 to done\n");
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/done").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/done").is_none());
}

#[test]
fn rename_moves_recorded_and_pending_together() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "--force", "fix-5-4"]));
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let pending = saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = saved.repo.mememe(&["rename", "fix-5-4", "done"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "renamed fix-5-4 to done\n");
    assert!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/done").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/pending/done").unwrap(), pending);
}

#[test]
fn rename_missing_same_or_invalid_leaves_the_ref() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let missing = saved.repo.mememe(&["rename", "missing", "done"]);
    assert_fail(&missing);
    assert!(stderr(&missing).contains("no such mememe: missing"));
    assert!(saved.repo.ref_sha("refs/merge-memory/done").is_none());
    let same = saved.repo.mememe(&["rename", "fix-5-4", "fix-5-4"]);
    assert_fail(&same);
    assert!(stderr(&same).contains("same name: fix-5-4"));
    for name in ["pending", "../x"] {
        assert_fail(&saved.repo.mememe(&["rename", "fix-5-4", name]));
        assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    }
}

#[test]
fn rename_refuses_an_existing_destination() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["snapshot", "other"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let other = repo.ref_sha("refs/merge-memory/pending/other").unwrap();
    let out = repo.mememe(&["rename", "fix-5-4", "other"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("mememe exists: other"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/other").unwrap(), other);
}

#[test]
fn rename_during_a_merge_leaves_the_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let disk = repo.read("foo.c");
    let stages = repo.stages();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["rename", "fix-5-4", "done"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert!(repo.ref_sha("refs/merge-memory/pending/done").is_some());
    assert_eq!(repo.read("foo.c"), disk);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn rename_between_a_name_and_its_prefix() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").unwrap();
    assert_ok(&repo.mememe(&["rename", "team/fix-5-4", "team"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team").unwrap(), pending);
    assert_ok(&repo.mememe(&["rename", "team", "team/fix-5-4"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/team").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").unwrap(), pending);
}

#[test]
fn copy_duplicates_a_recorded_name_and_leaves_it() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let head = saved.repo.head();
    let out = saved.repo.mememe(&["copy", "fix-5-4", "done"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "copied fix-5-4 to done\n");
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/done").unwrap(), recorded);
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/done").is_none());
    assert_eq!(saved.repo.head(), head);
}

#[test]
fn copy_duplicates_a_pending_snapshot() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = repo.mememe(&["copy", "fix-5-4", "done"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "copied fix-5-4 to done\n");
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/done").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/done").is_none());
}

#[test]
fn copy_duplicates_recorded_and_pending_together() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "--force", "fix-5-4"]));
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let pending = saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = saved.repo.mememe(&["copy", "fix-5-4", "done"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "copied fix-5-4 to done\n");
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/done").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/pending/done").unwrap(), pending);
}

#[test]
fn copy_missing_same_or_invalid_leaves_the_ref() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let missing = saved.repo.mememe(&["copy", "missing", "done"]);
    assert_fail(&missing);
    assert!(stderr(&missing).contains("no such mememe: missing"));
    assert!(saved.repo.ref_sha("refs/merge-memory/done").is_none());
    let same = saved.repo.mememe(&["copy", "fix-5-4", "fix-5-4"]);
    assert_fail(&same);
    assert!(stderr(&same).contains("same name: fix-5-4"));
    for name in ["pending", "../x"] {
        assert_fail(&saved.repo.mememe(&["copy", "fix-5-4", name]));
        assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    }
}

#[test]
fn copy_force_replaces_recorded_and_pending() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "--force", "fix-5-4"]));
    assert_ok(&saved.repo.mememe(&["snapshot", "other"]));
    saved.repo.write("foo.c", "line1\nOTHER\nline3\n");
    saved.repo.write("bar.c", "bar-other\n");
    finish_merge(&saved.repo);
    assert_ok(&saved.repo.mememe(&["record", "other"]));
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "--force", "other"]));
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let pending = saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let other_recorded = saved.repo.ref_sha("refs/merge-memory/other").unwrap();
    let other_pending = saved.repo.ref_sha("refs/merge-memory/pending/other").unwrap();
    assert_ne!(recorded, other_recorded);
    assert_ne!(pending, other_pending);
    let head = saved.repo.head();
    let stages = saved.repo.stages();
    let disk = saved.repo.read("foo.c");
    let merge_head = saved.repo.must(&["rev-parse", "MERGE_HEAD"]);
    let out = saved.repo.mememe(&["copy", "--force", "fix-5-4", "other"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "copied fix-5-4 to other\n");
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/other").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/pending/other").unwrap(), pending);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    let again = saved.repo.mememe(&["copy", "--force", "fix-5-4", "other"]);
    assert_ok(&again);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/other").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/pending/other").unwrap(), pending);
    assert_eq!(saved.repo.head(), head);
    assert_eq!(saved.repo.stages(), stages);
    assert_eq!(saved.repo.read("foo.c"), disk);
    assert_eq!(saved.repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn copy_force_drops_a_destination_ref_the_source_lacks() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "other"]));
    saved.repo.write("foo.c", "line1\nOTHER\nline3\n");
    finish_merge(&saved.repo);
    assert_ok(&saved.repo.mememe(&["record", "other"]));
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "--force", "other"]));
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/other").is_some());
    assert_ne!(saved.repo.ref_sha("refs/merge-memory/other").unwrap(), recorded);
    let out = saved.repo.mememe(&["copy", "--force", "fix-5-4", "other"]);
    assert_ok(&out);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/other").unwrap(), recorded);
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/other").is_none());
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
}

#[test]
fn copy_prefix_force_replaces_existing_and_creates_the_rest() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "release/a"]));
    let old = repo.ref_sha("refs/merge-memory/pending/release/a").unwrap();
    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    assert_ok(&repo.mememe(&["snapshot", "team/b"]));
    let team_a = repo.ref_sha("refs/merge-memory/pending/team/a").unwrap();
    let team_b = repo.ref_sha("refs/merge-memory/pending/team/b").unwrap();
    assert_ne!(old, team_a);
    let out = repo.mememe(&["copy", "--force", "--prefix", "team", "release"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "copied team/a to release/a\ncopied team/b to release/b\n");
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/release/a").unwrap(), team_a);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/release/b").unwrap(), team_b);
    assert!(repo.ref_sha("refs/merge-memory/release/a").is_none());
    assert!(repo.ref_sha("refs/merge-memory/release/b").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/a").unwrap(), team_a);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/b").unwrap(), team_b);
}

#[test]
fn copy_force_refuses_same_name_and_a_prefix_conflict() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let same = saved.repo.mememe(&["copy", "--force", "fix-5-4", "fix-5-4"]);
    assert_fail(&same);
    assert!(stderr(&same).contains("same name: fix-5-4"));
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);

    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").unwrap();
    let nested = repo.mememe(&["copy", "--force", "team/fix-5-4", "team"]);
    assert_fail(&nested);
    assert!(stderr(&nested).contains("prefix conflict: team"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/pending/team").is_none());

    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    assert_ok(&repo.mememe(&["snapshot", "kept/a/nested"]));
    let source = repo.ref_sha("refs/merge-memory/pending/team/a").unwrap();
    let child = repo.ref_sha("refs/merge-memory/pending/kept/a/nested").unwrap();
    let conflict = repo.mememe(&["copy", "--prefix", "--force", "team", "kept"]);
    assert_fail(&conflict);
    assert!(stderr(&conflict).contains("prefix conflict: kept/a"));
    assert!(repo.ref_sha("refs/merge-memory/pending/kept/a").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/kept/a/nested").unwrap(), child);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/a").unwrap(), source);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").unwrap(), pending);
}

#[test]
fn copy_refuses_an_existing_destination() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["snapshot", "other"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let other = repo.ref_sha("refs/merge-memory/pending/other").unwrap();
    let out = repo.mememe(&["copy", "fix-5-4", "other"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("mememe exists: other"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/other").unwrap(), other);
}

#[test]
fn copy_refuses_a_prefix_of_the_source() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").unwrap();
    let out = repo.mememe(&["copy", "team/fix-5-4", "team"]);
    assert_fail(&out);
    assert!(stderr(&out).contains("prefix conflict: team"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/pending/team").is_none());
}

#[test]
fn copy_prefix_rewrites_matches_and_leaves_sources() {
    let repo = Repo::new();
    diverged(&repo);
    let feature = repo.head();
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    assert_ok(&repo.mememe(&["snapshot", "team/b"]));
    assert_ok(&repo.mememe(&["snapshot", "other"]));
    assert_ok(&repo.mememe(&["snapshot", "teamwork"]));
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "team/a"]));
    let recorded = repo.ref_sha("refs/merge-memory/team/a").unwrap();
    let team_b = repo.ref_sha("refs/merge-memory/pending/team/b").unwrap();
    let teamwork = repo.ref_sha("refs/merge-memory/pending/teamwork").unwrap();
    repo.must(&["reset", "--hard", &feature]);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "--force", "team/a"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/team/a").unwrap();
    let out = repo.mememe(&["copy", "--prefix", "team", "release"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "copied team/a to release/a\ncopied team/b to release/b\n");
    assert_eq!(repo.ref_sha("refs/merge-memory/team/a").unwrap(), recorded);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/a").unwrap(), pending);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/b").unwrap(), team_b);
    assert_eq!(repo.ref_sha("refs/merge-memory/release/a").unwrap(), recorded);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/release/a").unwrap(), pending);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/release/b").unwrap(), team_b);
    assert!(repo.ref_sha("refs/merge-memory/release/b").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/teamwork").unwrap(), teamwork);
    assert!(repo.ref_sha("refs/merge-memory/pending/teamwork-copy").is_none());
    assert!(repo.ref_sha("refs/merge-memory/pending/other").is_some());
    assert!(repo.ref_sha("refs/merge-memory/pending/release/other").is_none());
}

#[test]
fn copy_prefix_includes_the_exact_name() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let out = saved.repo.mememe(&["copy", "--prefix", "fix-5-4", "saved"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "copied fix-5-4 to saved\n");
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/saved").unwrap(), recorded);
}

#[test]
fn copy_prefix_refuses_same_missing_existing_or_a_parent() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    let source = repo.ref_sha("refs/merge-memory/pending/team/a").unwrap();
    let missing = repo.mememe(&["copy", "--prefix", "missing", "release"]);
    assert_fail(&missing);
    assert!(stderr(&missing).contains("no such mememe: missing"));
    assert!(repo.ref_sha("refs/merge-memory/pending/release").is_none());
    let same = repo.mememe(&["copy", "--prefix", "team", "team"]);
    assert_fail(&same);
    assert!(stderr(&same).contains("same name: team"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/a").unwrap(), source);
    assert_ok(&repo.mememe(&["snapshot", "release/a"]));
    let existing = repo.mememe(&["copy", "--prefix", "team", "release"]);
    assert_fail(&existing);
    assert!(stderr(&existing).contains("mememe exists: release/a"));
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/a").unwrap(), source);
    assert!(repo.ref_sha("refs/merge-memory/pending/release/b").is_none());
    assert_ok(&repo.mememe(&["snapshot", "kept/a/nested"]));
    let nested = repo.ref_sha("refs/merge-memory/pending/kept/a/nested").unwrap();
    let conflict = repo.mememe(&["copy", "--prefix", "team", "kept"]);
    assert_fail(&conflict);
    assert!(stderr(&conflict).contains("prefix conflict: kept/a"));
    assert!(repo.ref_sha("refs/merge-memory/pending/kept/a").is_none());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/kept/a/nested").unwrap(), nested);
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/team/a").unwrap(), source);
}

#[test]
fn copy_prefix_during_a_merge_leaves_the_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let disk = repo.read("foo.c");
    let stages = repo.stages();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    assert_ok(&repo.mememe(&["snapshot", "team/a"]));
    assert_ok(&repo.mememe(&["copy", "--prefix", "team", "release"]));
    assert_eq!(
        repo.ref_sha("refs/merge-memory/pending/team/a").unwrap(),
        repo.ref_sha("refs/merge-memory/pending/release/a").unwrap()
    );
    assert_eq!(repo.read("foo.c"), disk);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn copy_during_a_merge_leaves_the_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let disk = repo.read("foo.c");
    let stages = repo.stages();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["copy", "fix-5-4", "done"]));
    assert_eq!(
        repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(),
        repo.ref_sha("refs/merge-memory/pending/done").unwrap()
    );
    assert_eq!(repo.read("foo.c"), disk);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn show_stat_is_passed_to_git_diff() {
    let saved = saved("diff3");
    for args in [vec!["show", "--stat", "fix-5-4"], vec!["show", "fix-5-4", "--stat"]] {
        let out = saved.repo.mememe(&args);
        assert_ok(&out);
        let text = stdout(&out);
        assert!(text.contains("foo.c"), "{text}");
        assert!(text.contains("bar.c"), "{text}");
        assert!(text.contains("files changed"), "{text}");
        assert!(!text.contains("RESOLVED"), "{text}");
    }
}

#[test]
fn show_prints_the_resolution_diff() {
    let saved = saved("diff3");
    let head = saved.repo.head();
    let out = saved.repo.mememe(&["show", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("RESOLVED"), "{text}");
    assert!(text.contains("bar-fixed"), "{text}");
    assert!(text.contains("<<<<<<<"), "{text}");
    assert_eq!(saved.repo.head(), head);
}

#[test]
fn show_pending_or_unknown_fails() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = repo.mememe(&["show", "fix-5-4"]);
    assert_fail(&pending);
    assert!(stderr(&pending).contains("not recorded: fix-5-4"));
    let missing = repo.mememe(&["show", "missing"]);
    assert_fail(&missing);
    assert!(stderr(&missing).contains("no such mememe: missing"));
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_some());
}

#[test]
fn diff_shows_the_patch_difference_when_the_results_match() {
    let saved = saved("diff3");
    let from = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let from_tree = saved.repo.must(&["rev-parse", &format!("{from}^{{tree}}")]);
    replay(&saved, "diff3");
    let mut conflict = String::from_utf8(saved.repo.read("foo.c")).unwrap();
    conflict.push_str("EXTRA\n");
    saved.repo.write("foo.c", &conflict);
    assert_ok(&saved.repo.mememe(&["snapshot", "other"]));
    saved.repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    saved.repo.write("bar.c", "bar-fixed\n");
    finish_merge(&saved.repo);
    assert_ok(&saved.repo.mememe(&["record", "other"]));
    let to = saved.repo.ref_sha("refs/merge-memory/other").unwrap();
    assert_eq!(saved.repo.must(&["rev-parse", &format!("{to}^{{tree}}")]), from_tree);
    assert!(saved.repo.must(&["diff", &from, &to]).is_empty());
    let head = saved.repo.head();
    let out = saved.repo.mememe(&["diff", "fix-5-4", "other"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains('!'), "{text}");
    assert!(text.contains("EXTRA"), "{text}");
    assert!(text.contains("foo.c"), "{text}");
    assert!(!text.contains("bar-fixed"), "{text}");
    assert_eq!(saved.repo.head(), head);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), from);
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/other").unwrap(), to);
}

#[test]
fn diff_ignores_a_base_marker_hash() {
    let saved = saved("diff3");
    let from = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let snapshot = saved.repo.must(&["rev-parse", &format!("{from}^1")]);
    let blob = saved.repo.must(&["rev-parse", &format!("{snapshot}:foo.c")]);
    let original = String::from_utf8(saved.repo.must_bytes(&["cat-file", "blob", &blob])).unwrap();
    let original_hash = original
        .lines()
        .find_map(|line| {
            line.strip_prefix("||||||| ")
                .filter(|id| !id.is_empty() && id.chars().all(|ch| ch.is_ascii_hexdigit()))
        })
        .expect("diff3 base marker")
        .to_string();
    replay(&saved, "diff3");
    saved.repo.write(
        "foo.c",
        &with_marker_hash(&String::from_utf8(saved.repo.read("foo.c")).unwrap(), "aaaaaaaaaaaa"),
    );
    assert_ok(&saved.repo.mememe(&["snapshot", "other"]));
    saved.repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    saved.repo.write("bar.c", "bar-fixed\n");
    finish_merge(&saved.repo);
    assert_ok(&saved.repo.mememe(&["record", "other"]));
    let refs = saved.repo.must(&["for-each-ref", "refs/merge-memory"]);
    let out = saved.repo.mememe(&["diff", "fix-5-4", "other"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(!text.contains(&original_hash), "{text}");
    assert!(!text.contains("aaaaaaaaaaaa"), "{text}");
    assert!(text.contains("Name:"), "{text}");
    assert_eq!(saved.repo.must(&["for-each-ref", "refs/merge-memory"]), refs);
}

#[test]
fn diff_keeps_a_real_edit_when_the_base_marker_hash_differs() {
    let saved = saved("diff3");
    replay(&saved, "diff3");
    saved.repo.write(
        "foo.c",
        &with_marker_hash(&String::from_utf8(saved.repo.read("foo.c")).unwrap(), "bbbbbbbbbbbb"),
    );
    assert_ok(&saved.repo.mememe(&["snapshot", "other"]));
    saved.repo.write("foo.c", "line1\nOTHER\nline3\n");
    saved.repo.write("bar.c", "bar-fixed\n");
    finish_merge(&saved.repo);
    assert_ok(&saved.repo.mememe(&["record", "other"]));
    let out = saved.repo.mememe(&["diff", "fix-5-4", "other"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("OTHER"), "{text}");
    assert!(text.contains("RESOLVED"), "{text}");
    assert!(!text.contains("bbbbbbbbbbbb"), "{text}");
}

#[test]
fn diff_of_one_mememe_with_itself_is_equal() {
    let saved = saved("diff3");
    let out = saved.repo.mememe(&["diff", "fix-5-4", "fix-5-4"]);
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains('='), "{text}");
    assert!(!text.contains('!'), "{text}");
    assert!(!text.contains("foo.c"), "{text}");
}

#[test]
fn diff_rejects_pending_unknown_and_corrupt() {
    let saved = saved("diff3");
    let merge = saved.repo.head();
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "open"]));
    let pending = saved.repo.mememe(&["diff", "open", "fix-5-4"]);
    assert_fail(&pending);
    assert!(stderr(&pending).contains("not recorded: open"));
    let missing = saved.repo.mememe(&["diff", "fix-5-4", "missing"]);
    assert_fail(&missing);
    assert!(stderr(&missing).contains("no such mememe: missing"));
    saved.repo.must(&["update-ref", "refs/merge-memory/bad", &merge]);
    let corrupt = saved.repo.mememe(&["diff", "bad", "fix-5-4"]);
    assert_fail(&corrupt);
    assert!(stderr(&corrupt).contains("corrupt mememe: bad"));
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/open").is_some());
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/bad").unwrap(), merge);
}

#[test]
fn clear_pending_removes_every_snapshot_and_leaves_recordings() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "other"]));
    assert_ok(&saved.repo.mememe(&["snapshot", "team/more"]));
    let out = saved.repo.mememe(&["clear", "pending"]);
    assert_ok(&out);
    assert_eq!(stdout(&out), "cleared other\ncleared team/more\n");
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/other").is_none());
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/team/more").is_none());
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
    assert_eq!(saved.repo.must(&["cat-file", "-t", &recorded]), "commit");
}

#[test]
fn clear_pending_with_nothing_pending_leaves_recordings() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let out = saved.repo.mememe(&["clear", "pending"]);
    assert_ok(&out);
    assert!(stdout(&out).is_empty());
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
}

#[test]
fn clear_pending_during_a_merge_leaves_the_conflict() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    let disk = repo.read("foo.c");
    let stages = repo.stages();
    let merge_head = repo.must(&["rev-parse", "MERGE_HEAD"]);
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    assert_ok(&repo.mememe(&["clear", "pending"]));
    assert!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_none());
    assert_eq!(repo.read("foo.c"), disk);
    assert_eq!(repo.stages(), stages);
    assert_eq!(repo.must(&["rev-parse", "MERGE_HEAD"]), merge_head);
}

#[test]
fn exists_unknown_name_exits_quietly() {
    let repo = Repo::new();
    repo.write("foo.c", "ok\n");
    repo.commit_all("base");
    let out = repo.mememe(&["exists", "fix-5-4"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).is_empty());
    assert!(stderr(&out).is_empty());
    assert!(repo.must(&["for-each-ref", "refs/merge-memory"]).is_empty());
}

#[test]
fn exists_pending_only_exits_quietly() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    assert_ok(&repo.mememe(&["snapshot", "fix-5-4"]));
    let pending = repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap();
    let out = repo.mememe(&["exists", "fix-5-4"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stdout(&out).is_empty());
    assert!(stderr(&out).is_empty());
    assert_eq!(repo.ref_sha("refs/merge-memory/pending/fix-5-4").unwrap(), pending);
    assert!(repo.ref_sha("refs/merge-memory/fix-5-4").is_none());
}

#[test]
fn exists_recorded() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    let out = saved.repo.mememe(&["exists", "fix-5-4"]);
    assert_ok(&out);
    assert!(stdout(&out).is_empty());
    assert!(stderr(&out).is_empty());
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
}

#[test]
fn exists_recorded_with_a_new_pending_snapshot() {
    let saved = saved("diff3");
    let recorded = saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap();
    replay(&saved, "diff3");
    assert_ok(&saved.repo.mememe(&["snapshot", "--force", "fix-5-4"]));
    assert!(saved.repo.ref_sha("refs/merge-memory/pending/fix-5-4").is_some());
    let out = saved.repo.mememe(&["exists", "fix-5-4"]);
    assert_ok(&out);
    assert!(stdout(&out).is_empty());
    assert!(stderr(&out).is_empty());
    assert_eq!(saved.repo.ref_sha("refs/merge-memory/fix-5-4").unwrap(), recorded);
}

#[test]
fn exists_resolves_the_target_placeholder() {
    let repo = Repo::new();
    diverged(&repo);
    assert!(repo.merge("main", "diff3"));
    repo.write_merge_msg("Merge rocky-9.6-containers into release/5.6.0\n");
    assert_ok(&repo.mememe(&["snapshot", "rocky-9.6-containers/@TARGET@"]));
    let pending = repo.mememe(&["exists", "rocky-9.6-containers/@TARGET@"]);
    assert_eq!(pending.status.code(), Some(1));
    assert!(stdout(&pending).is_empty());
    assert!(stderr(&pending).is_empty());
    repo.write("foo.c", "line1\nRESOLVED\nline3\n");
    repo.write("bar.c", "bar-fixed\n");
    finish_merge(&repo);
    assert_ok(&repo.mememe(&["record", "rocky-9.6-containers/@TARGET@"]));
    let out = repo.mememe(&["exists", "rocky-9.6-containers/@TARGET@"]);
    assert_ok(&out);
    assert!(stdout(&out).is_empty());
    assert!(stderr(&out).is_empty());
    assert!(repo.ref_sha("refs/merge-memory/rocky-9.6-containers/release/5.6.0").is_some());
}

#[test]
fn exists_rejects_an_invalid_name() {
    let repo = Repo::new();
    repo.write("foo.c", "ok\n");
    repo.commit_all("base");
    let out = repo.mememe(&["exists", "pending"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("invalid name"));
    assert!(repo.must(&["for-each-ref", "refs/merge-memory"]).is_empty());
}

#[test]
fn exists_outside_a_repo() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_git-mememe"))
        .current_dir(dir.path())
        .args(["exists", "fix-5-4"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(stderr(&out).contains("not a git repository"));
}

#[test]
fn apply_help_says_pathspecs_are_optional() {
    let dir = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_git-mememe"))
        .current_dir(dir.path())
        .args(["apply", "--help"])
        .env("NO_COLOR", "1")
        .output()
        .unwrap();
    assert_ok(&out);
    let text = stdout(&out);
    assert!(text.contains("Pathspecs after `--` are optional"), "{text}");
    assert!(text.contains("When omitted, every changed path is replayed"), "{text}");
    assert!(
        text.contains("Optional pathspecs. When omitted, every changed path is replayed"),
        "{text}"
    );
}

#[test]
fn help_lists_commands_alphabetically() {
    let dir = tempfile::tempdir().unwrap();
    for args in [&["--help"][..], &["-h"][..], &["help"][..]] {
        let out = Command::new(env!("CARGO_BIN_EXE_git-mememe"))
            .current_dir(dir.path())
            .args(args)
            .env("NO_COLOR", "1")
            .output()
            .unwrap();
        assert_ok(&out);
        let names = command_names(&stdout(&out));
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted, "{args:?}\n{}", stdout(&out));
        assert!(names.iter().any(|name| name == "apply"), "{names:?}");
        assert!(names.iter().any(|name| name == "exists"), "{names:?}");
        assert!(names.iter().any(|name| name == "help"), "{names:?}");
        assert!(names.iter().any(|name| name == "clear"), "{names:?}");
        assert!(names.iter().any(|name| name == "snapshot"), "{names:?}");
        assert!(!names.iter().any(|name| name == "pending"), "{names:?}");
    }
    for args in [&["clear", "--help"][..], &["clear", "-h"][..], &["help", "clear"][..]] {
        let out = Command::new(env!("CARGO_BIN_EXE_git-mememe"))
            .current_dir(dir.path())
            .args(args)
            .env("NO_COLOR", "1")
            .output()
            .unwrap();
        assert_ok(&out);
        let names = command_names(&stdout(&out));
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted, "{args:?}\n{}", stdout(&out));
        assert!(names.iter().any(|name| name == "pending"), "{names:?}");
    }
}

fn command_names(help: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut in_commands = false;
    for line in help.lines() {
        if line.starts_with("Commands:") {
            in_commands = true;
            continue;
        }
        if !in_commands {
            continue;
        }
        if line.trim().is_empty() {
            break;
        }
        let name = line.split_whitespace().next().unwrap();
        names.push(name.to_string());
    }
    names
}

fn with_marker_hash(text: &str, hash: &str) -> String {
    let mut out = String::new();
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\n', '\r']);
        if body.starts_with("||||||| ") {
            out.push_str("||||||| ");
            out.push_str(hash);
            out.push_str(&line[body.len()..]);
        } else {
            out.push_str(line);
        }
    }
    out
}

fn strip_ansi(text: &str) -> String {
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
