use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

pub struct Git {
    root: PathBuf,
}

#[derive(Clone, Debug)]
pub struct StageEntry {
    pub mode: String,
    pub sha: String,
    pub stage: u8,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct BlobFile {
    pub path: String,
    pub mode: String,
    pub sha: String,
}

#[derive(Clone, Debug)]
pub struct RawDiff {
    pub old_mode: String,
    pub new_mode: String,
    pub old_sha: String,
    pub new_sha: String,
    pub status: char,
    pub path: String,
}

#[derive(Clone, Debug)]
pub struct NumStat {
    pub path: String,
    pub plus: u32,
    pub minus: u32,
}

impl Git {
    pub fn discover() -> Result<Self> {
        let cwd = std::env::current_dir().context("current directory")?;
        let output = Command::new("git")
            .current_dir(&cwd)
            .args(["rev-parse", "--show-toplevel"])
            .output()
            .context("git")?;
        if !output.status.success() {
            bail!("not a git repository");
        }
        let root = PathBuf::from(String::from_utf8(output.stdout)?.trim());
        Ok(Git { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn rev_parse(&self, rev: &str) -> Result<String> {
        let text = self.text(&["rev-parse", "--verify", rev])?;
        Ok(text.trim().to_string())
    }

    pub fn try_rev(&self, rev: &str) -> Result<Option<String>> {
        let output = self.raw(&["rev-parse", "--verify", "--quiet", rev], None)?;
        if output.status.success() {
            Ok(Some(String::from_utf8(output.stdout)?.trim().to_string()))
        } else {
            Ok(None)
        }
    }

    pub fn parents(&self, sha: &str) -> Result<Vec<String>> {
        let text = self.text(&["log", "-1", "--format=%P", sha])?;
        Ok(text.split_whitespace().map(str::to_string).collect())
    }

    pub fn subject(&self, sha: &str) -> Result<String> {
        let text = self.text(&["log", "-1", "--format=%s", sha])?;
        Ok(crate::memory::sanitize(text.trim_end_matches('\n')))
    }

    pub fn committer_local(&self, sha: &str) -> Result<String> {
        let text = self.text(&[
            "log",
            "-1",
            "--date=format-local:%Y-%m-%d %H:%M:%S",
            "--format=%cd",
            sha,
        ])?;
        Ok(text.trim().to_string())
    }

    pub fn short(&self, sha: &str) -> Result<String> {
        let full = self.rev_parse(sha)?;
        Ok(full.chars().take(12).collect())
    }

    pub fn porcelain(&self) -> Result<Vec<u8>> {
        self.bytes(&["status", "--porcelain"])
    }

    pub fn stages(&self) -> Result<Vec<StageEntry>> {
        let bytes = self.bytes(&["ls-files", "--stage", "-z"])?;
        parse_stage_z(&bytes)
    }

    pub fn blob(&self, sha: &str) -> Result<Vec<u8>> {
        if is_absent(sha) {
            return Ok(Vec::new());
        }
        self.bytes(&["cat-file", "blob", sha])
    }

    pub fn hash_object(&self, bytes: &[u8]) -> Result<String> {
        let text = self.stdin_text(&["hash-object", "-w", "--stdin"], bytes)?;
        Ok(text.trim().to_string())
    }

    pub fn commit_tree(&self, tree: &str, parents: &[String], message: &str) -> Result<String> {
        self.commit_tree_as(None, tree, parents, message)
    }

    pub fn recommit(&self, source: &CommitData, parents: &[String]) -> Result<String> {
        self.commit_tree_as(Some(source), &source.tree, parents, &source.message)
    }

    pub fn read_commit(&self, sha: &str) -> Result<CommitData> {
        let text = self.text(&["cat-file", "commit", sha])?;
        parse_commit(sha, &text)
    }

    fn commit_tree_as(
        &self,
        source: Option<&CommitData>,
        tree: &str,
        parents: &[String],
        message: &str,
    ) -> Result<String> {
        let mut args = vec!["commit-tree".to_string(), tree.to_string()];
        for parent in parents {
            args.push("-p".to_string());
            args.push(parent.clone());
        }
        args.push("-F".to_string());
        args.push("-".to_string());
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = if let Some(source) = source {
            self.raw_env(
                &refs,
                Some(message.as_bytes()),
                &[
                    ("GIT_AUTHOR_NAME", source.author.name.as_str()),
                    ("GIT_AUTHOR_EMAIL", source.author.email.as_str()),
                    ("GIT_AUTHOR_DATE", source.author.date.as_str()),
                    ("GIT_COMMITTER_NAME", source.committer.name.as_str()),
                    ("GIT_COMMITTER_EMAIL", source.committer.email.as_str()),
                    ("GIT_COMMITTER_DATE", source.committer.date.as_str()),
                ],
            )?
        } else {
            self.raw(&refs, Some(message.as_bytes()))?
        };
        let bytes = finish(&refs, output)?;
        Ok(String::from_utf8_lossy(&bytes).trim().to_string())
    }

    pub fn write_tree(&self) -> Result<String> {
        Ok(self.text(&["write-tree"])?.trim().to_string())
    }

    pub fn worktree_matches_index(&self) -> Result<bool> {
        Ok(self.text(&["diff-files", "--name-only"])?.is_empty())
    }

    pub fn has_untracked(&self) -> Result<bool> {
        let bytes = self.bytes(&["ls-files", "--others", "--exclude-standard", "-z"])?;
        Ok(!bytes.is_empty())
    }

    pub fn merge_heads(&self) -> Result<Vec<String>> {
        let Some(text) = self.read_git_file("MERGE_HEAD")? else {
            return Ok(Vec::new());
        };
        Ok(text
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect())
    }

    /// First line of `MERGE_MSG` while a merge is in progress.
    pub fn merge_subject(&self) -> Result<Option<String>> {
        let Some(text) = self.read_git_file("MERGE_MSG")? else {
            return Ok(None);
        };
        Ok(text
            .lines()
            .next()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string))
    }

    pub fn read_git_file(&self, name: &str) -> Result<Option<String>> {
        let path = self.git_path(name)?;
        if !path.is_file() {
            return Ok(None);
        }
        Ok(Some(std::fs::read_to_string(&path).with_context(|| format!("read {name}"))?))
    }

    fn git_path(&self, name: &str) -> Result<PathBuf> {
        let text = self.text(&["rev-parse", "--git-path", name])?;
        let path = PathBuf::from(text.trim());
        if path.is_absolute() {
            Ok(path)
        } else {
            Ok(self.root.join(path))
        }
    }

    pub fn update_ref(&self, name: &str, sha: &str) -> Result<()> {
        self.run(&["update-ref", name, sha])
    }

    pub fn update_ref_tx(&self, script: &str) -> Result<()> {
        self.stdin_text(&["update-ref", "--stdin"], script.as_bytes()).map(|_| ())
    }

    pub fn diff_commits(
        &self,
        from: &str,
        to: &str,
        options: &[&str],
        paths: &[&str],
    ) -> Result<String> {
        let mut cmd = Vec::with_capacity(options.len() + paths.len() + 3);
        cmd.push("diff");
        cmd.extend_from_slice(options);
        cmd.push(from);
        cmd.push(to);
        cmd.extend_from_slice(paths);
        self.text(&cmd)
    }

    pub fn diff_raw(&self, from: &str, to: &str) -> Result<Vec<RawDiff>> {
        let bytes = self.bytes(&[
            "diff-tree",
            "-r",
            "--no-renames",
            "--raw",
            "-z",
            &format!("{from}^{{tree}}"),
            &format!("{to}^{{tree}}"),
        ])?;
        parse_raw_z(&bytes)
    }

    pub fn numstat(&self, from: &str, to: &str) -> Result<Vec<NumStat>> {
        let bytes = self.bytes(&[
            "diff-tree",
            "-r",
            "--no-renames",
            "--numstat",
            "-z",
            &format!("{from}^{{tree}}"),
            &format!("{to}^{{tree}}"),
        ])?;
        parse_numstat_z(&bytes)
    }

    pub fn for_each_ref(&self, prefix: &str) -> Result<Vec<(String, String)>> {
        let text = self.text(&["for-each-ref", "--format=%(objectname) %(refname)", prefix])?;
        let mut refs = Vec::new();
        for line in text.lines() {
            let Some((sha, name)) = line.split_once(' ') else {
                continue;
            };
            refs.push((sha.to_string(), name.to_string()));
        }
        Ok(refs)
    }

    pub fn merge_file(&self, ours: &[u8], base: &[u8], theirs: &[u8]) -> Result<Option<Vec<u8>>> {
        let dir = std::env::temp_dir().join(format!(
            "git-mememe-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir)?;
        let ours_path = dir.join("ours");
        let base_path = dir.join("base");
        let theirs_path = dir.join("theirs");
        std::fs::write(&ours_path, ours)?;
        std::fs::write(&base_path, base)?;
        std::fs::write(&theirs_path, theirs)?;
        let output = Command::new("git")
            .args([
                "merge-file",
                "-p",
                ours_path.to_str().unwrap(),
                base_path.to_str().unwrap(),
                theirs_path.to_str().unwrap(),
            ])
            .output()
            .context("git merge-file")?;
        let _ = std::fs::remove_dir_all(&dir);
        let code = output.status.code().unwrap_or(255);
        if code == 0 {
            Ok(Some(output.stdout))
        } else if (1..128).contains(&code) {
            Ok(None)
        } else {
            bail!("git merge-file failed: {}", String::from_utf8_lossy(&output.stderr).trim());
        }
    }

    pub fn run(&self, args: &[&str]) -> Result<()> {
        self.text(args).map(|_| ())
    }

    pub fn read_worktree(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let full = self.root.join(path);
        if !full.exists() {
            return Ok(None);
        }
        Ok(Some(std::fs::read(&full).with_context(|| path.to_string())?))
    }

    pub fn write_worktree(&self, path: &str, bytes: &[u8], mode: &str) -> Result<()> {
        let full = self.root.join(path);
        if let Some(parent) = full.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&full, bytes).with_context(|| path.to_string())?;
        set_mode(&full, mode)?;
        self.run(&["add", "--", path])
    }

    pub fn remove_worktree(&self, path: &str) -> Result<()> {
        self.run(&["rm", "-f", "--", path])
    }

    fn text(&self, args: &[&str]) -> Result<String> {
        let output = self.raw(args, None)?;
        finish(args, output).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn bytes(&self, args: &[&str]) -> Result<Vec<u8>> {
        let output = self.raw(args, None)?;
        finish(args, output)
    }

    fn stdin_text(&self, args: &[&str], stdin: &[u8]) -> Result<String> {
        let output = self.raw(args, Some(stdin))?;
        finish(args, output).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn raw(&self, args: &[&str], stdin: Option<&[u8]>) -> Result<Output> {
        self.raw_env(args, stdin, &[])
    }

    fn raw_env(&self, args: &[&str], stdin: Option<&[u8]>, env: &[(&str, &str)]) -> Result<Output> {
        let mut cmd = Command::new("git");
        cmd.current_dir(&self.root)
            .args(args)
            .stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        for (key, value) in env {
            cmd.env(key, value);
        }
        let mut child = cmd.spawn().context("git")?;
        if let Some(bytes) = stdin {
            use std::io::Write;
            child.stdin.as_mut().context("stdin")?.write_all(bytes).context("git stdin")?;
        }
        child.wait_with_output().context("git")
    }
}

pub struct CommitData {
    pub sha: String,
    pub tree: String,
    pub parents: Vec<String>,
    pub author: Identity,
    pub committer: Identity,
    pub message: String,
}

pub struct Identity {
    pub name: String,
    pub email: String,
    pub date: String,
}

fn parse_commit(sha: &str, text: &str) -> Result<CommitData> {
    let (header, message) = text.split_once("\n\n").context("commit")?;
    let mut tree = None;
    let mut parents = Vec::new();
    let mut author = None;
    let mut committer = None;
    for line in header.lines() {
        if let Some(value) = line.strip_prefix("tree ") {
            tree = Some(value.to_string());
        } else if let Some(value) = line.strip_prefix("parent ") {
            parents.push(value.to_string());
        } else if let Some(value) = line.strip_prefix("author ") {
            author = Some(parse_identity(value)?);
        } else if let Some(value) = line.strip_prefix("committer ") {
            committer = Some(parse_identity(value)?);
        }
    }
    Ok(CommitData {
        sha: sha.to_string(),
        tree: tree.context("commit tree")?,
        parents,
        author: author.context("commit author")?,
        committer: committer.context("commit committer")?,
        message: message.to_string(),
    })
}

fn parse_identity(value: &str) -> Result<Identity> {
    let email_at = value.rfind('<').context("identity")?;
    let email_end = value.rfind('>').context("identity")?;
    if email_end < email_at {
        bail!("identity");
    }
    Ok(Identity {
        name: value[..email_at].trim().to_string(),
        email: value[email_at + 1..email_end].to_string(),
        date: value[email_end + 1..].trim().to_string(),
    })
}

pub fn is_absent(sha: &str) -> bool {
    !sha.is_empty() && sha.chars().all(|ch| ch == '0')
}

fn finish(args: &[&str], output: Output) -> Result<Vec<u8>> {
    if output.status.success() {
        Ok(output.stdout)
    } else {
        bail!("git {} failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim());
    }
}

fn parse_stage_z(bytes: &[u8]) -> Result<Vec<StageEntry>> {
    let mut entries = Vec::new();
    for record in bytes.split(|byte| *byte == 0) {
        if record.is_empty() {
            continue;
        }
        let (meta, path) = split_once(record, b'\t').context("ls-files stage")?;
        let meta = std::str::from_utf8(meta)?;
        let mut parts = meta.split(' ');
        let mode = parts.next().context("mode")?.to_string();
        let sha = parts.next().context("sha")?.to_string();
        let stage: u8 = parts.next().context("stage")?.parse()?;
        entries.push(StageEntry { mode, sha, stage, path: String::from_utf8(path.to_vec())? });
    }
    Ok(entries)
}

fn parse_raw_z(bytes: &[u8]) -> Result<Vec<RawDiff>> {
    let parts: Vec<&[u8]> = bytes.split(|byte| *byte == 0).filter(|p| !p.is_empty()).collect();
    let mut diffs = Vec::new();
    let mut index = 0;
    while index + 1 < parts.len() {
        let meta = std::str::from_utf8(parts[index])?;
        let path = String::from_utf8(parts[index + 1].to_vec())?;
        index += 2;
        let meta = meta.trim_start_matches(':');
        let fields: Vec<&str> = meta.split_whitespace().collect();
        if fields.len() < 5 {
            bail!("diff-tree: {meta}");
        }
        let status = fields[4].chars().next().context("status")?;
        diffs.push(RawDiff {
            old_mode: fields[0].to_string(),
            new_mode: fields[1].to_string(),
            old_sha: fields[2].to_string(),
            new_sha: fields[3].to_string(),
            status,
            path,
        });
    }
    Ok(diffs)
}

fn parse_numstat_z(bytes: &[u8]) -> Result<Vec<NumStat>> {
    let mut stats = Vec::new();
    for record in bytes.split(|byte| *byte == 0) {
        if record.is_empty() {
            continue;
        }
        let text = std::str::from_utf8(record)?;
        let mut fields = text.split('\t');
        let plus = fields.next().context("numstat plus")?;
        let minus = fields.next().context("numstat minus")?;
        let path = fields.next().context("numstat path")?;
        stats.push(NumStat {
            path: path.to_string(),
            plus: plus.parse().unwrap_or(0),
            minus: minus.parse().unwrap_or(0),
        });
    }
    Ok(stats)
}

#[derive(Default)]
struct Dir {
    files: BTreeMap<String, (String, String)>,
    dirs: BTreeMap<String, Dir>,
}

pub fn write_tree(git: &Git, files: &[BlobFile]) -> Result<String> {
    let mut root = Dir::default();
    for file in files {
        insert(&mut root, &file.path, &file.mode, &file.sha);
    }
    write_dir(git, &root)
}

fn insert(node: &mut Dir, path: &str, mode: &str, sha: &str) {
    match path.split_once('/') {
        Some((head, tail)) => {
            let child = node.dirs.entry(head.to_string()).or_default();
            insert(child, tail, mode, sha);
        }
        None => {
            node.files.insert(path.to_string(), (mode.to_string(), sha.to_string()));
        }
    }
}

fn write_dir(git: &Git, dir: &Dir) -> Result<String> {
    let mut lines = Vec::new();
    for (name, (mode, sha)) in &dir.files {
        lines.push((name.clone(), format!("{mode} blob {sha}\t{name}")));
    }
    for (name, child) in &dir.dirs {
        let sha = write_dir(git, child)?;
        lines.push((name.clone(), format!("040000 tree {sha}\t{name}")));
    }
    lines.sort_by(|left, right| left.0.cmp(&right.0));
    let mut input = String::new();
    for (_, line) in lines {
        input.push_str(&line);
        input.push('\n');
    }
    let text = git.stdin_text(&["mktree"], input.as_bytes())?;
    Ok(text.trim().to_string())
}

fn split_once(bytes: &[u8], sep: u8) -> Option<(&[u8], &[u8])> {
    let index = bytes.iter().position(|byte| *byte == sep)?;
    Some((&bytes[..index], &bytes[index + 1..]))
}

fn set_mode(path: &Path, mode: &str) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let bits = if mode.ends_with("755") { 0o755 } else { 0o644 };
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits))?;
    }
    #[cfg(not(unix))]
    {
        let _ = (path, mode);
    }
    Ok(())
}
