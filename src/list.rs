use anyhow::{bail, Result};
use owo_colors::colors::xterm::DustyGray;
use owo_colors::{AnsiColors, Style};
use std::collections::BTreeMap;

use crate::conflict::has_conflict_markers;
use crate::git::{is_absent, Git, RawDiff};
use crate::memory;

struct ViewModel {
    name: String,
    recorded: Option<Recorded>,
    pending: Option<CommitLine>,
}

struct Recorded {
    unresolved: CommitLine,
    resolution: CommitLine,
    paths: Vec<PathChange>,
}

struct CommitLine {
    sha: String,
    created: String,
    subject: String,
}

struct PathChange {
    path: String,
    kind: Kind,
    plus: u32,
    minus: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Conflict,
    Extra,
    Add,
    Delete,
}

struct ListRow {
    name: String,
    sha: String,
    created: String,
    recorded: bool,
    pending: bool,
}

pub fn show(name: &str, color: bool) -> Result<String> {
    let git = Git::discover()?;
    let name = memory::resolve_name(name, git.merge_subject()?.as_deref())?;
    let model = load(&git, &name)?;
    Ok(render(&model, color))
}

pub fn list(color: bool) -> Result<String> {
    let git = Git::discover()?;
    let rows = load_list(&git)?;
    if rows.is_empty() {
        return Ok(String::new());
    }
    Ok(render_list(&rows, color))
}

fn load(git: &Git, name: &str) -> Result<ViewModel> {
    let recorded_sha = git.try_rev(&memory::recorded_ref(name))?;
    let pending_sha = git.try_rev(&memory::pending_ref(name))?;
    if recorded_sha.is_none() && pending_sha.is_none() {
        bail!("no such mememe: {name}");
    }
    let recorded = recorded_sha.as_ref().map(|sha| load_recorded(git, sha)).transpose()?;
    let pending = pending_sha.as_ref().map(|sha| commit_line(git, sha)).transpose()?;
    Ok(ViewModel { name: name.to_string(), recorded, pending })
}

fn load_recorded(git: &Git, link: &str) -> Result<Recorded> {
    let parents = git.parents(link)?;
    if parents.len() != 1 {
        bail!("corrupt mememe");
    }
    let unresolved = &parents[0];
    let stats = git.numstat(unresolved, link)?;
    let mut paths = Vec::new();
    for diff in git.diff_raw(unresolved, link, &[])? {
        let stat = stats.iter().find(|item| item.path == diff.path);
        let (plus, minus) = stat.map(|item| (item.plus, item.minus)).unwrap_or((0, 0));
        paths.push(PathChange { kind: kind_of(git, &diff)?, path: diff.path, plus, minus });
    }
    paths.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(Recorded {
        unresolved: commit_line(git, unresolved)?,
        resolution: commit_line(git, link)?,
        paths,
    })
}

fn kind_of(git: &Git, diff: &RawDiff) -> Result<Kind> {
    if is_absent(&diff.old_sha) {
        return Ok(Kind::Add);
    }
    if is_absent(&diff.new_sha) {
        return Ok(Kind::Delete);
    }
    let base = git.blob(&diff.old_sha)?;
    if has_conflict_markers(&base) {
        Ok(Kind::Conflict)
    } else {
        Ok(Kind::Extra)
    }
}

fn commit_line(git: &Git, sha: &str) -> Result<CommitLine> {
    Ok(CommitLine {
        sha: git.short(sha)?,
        created: git.committer_local(sha)?,
        subject: git.subject(sha)?,
    })
}

fn load_list(git: &Git) -> Result<Vec<ListRow>> {
    let mut rows = BTreeMap::new();
    for (sha, refname) in git.for_each_ref("refs/merge-memory")? {
        if let Some(name) = refname.strip_prefix("refs/merge-memory/pending/") {
            if name.is_empty() {
                continue;
            }
            let row = rows.entry(name.to_string()).or_insert_with(|| ListRow {
                name: name.to_string(),
                sha: String::new(),
                created: String::new(),
                recorded: false,
                pending: false,
            });
            row.pending = true;
            if !row.recorded {
                row.sha = short12(&sha);
                row.created = git.committer_local(&sha)?;
            }
        } else if let Some(name) = refname.strip_prefix("refs/merge-memory/") {
            if name.is_empty() {
                continue;
            }
            let row = rows.entry(name.to_string()).or_insert_with(|| ListRow {
                name: name.to_string(),
                sha: String::new(),
                created: String::new(),
                recorded: false,
                pending: false,
            });
            row.recorded = true;
            row.sha = short12(&sha);
            row.created = git.committer_local(&sha)?;
        }
    }
    Ok(rows.into_values().collect())
}

fn short12(sha: &str) -> String {
    sha.chars().take(12).collect()
}

fn render(model: &ViewModel, color: bool) -> String {
    let mut out = String::new();
    out.push_str(&paint(color, Style::new().cyan().bold(), &model.name));
    if model.recorded.is_some() {
        out.push_str("  ");
        out.push_str(&paint(color, Style::new().green().bold(), "recorded"));
    }
    if model.pending.is_some() {
        out.push_str("  ");
        out.push_str(&paint(color, Style::new().yellow().bold(), "pending"));
    }
    out.push('\n');

    let mut labels = Vec::new();
    if model.recorded.is_some() {
        labels.extend(["unresolved", "resolution"]);
    } else if model.pending.is_some() {
        labels.push("unresolved");
    }
    if model.recorded.is_some() && model.pending.is_some() {
        labels.push("pending");
    }
    let label_width = labels.iter().map(|label| label.len()).max().unwrap_or(0);

    out.push('\n');
    if let Some(recorded) = &model.recorded {
        push_sha(&mut out, color, "unresolved", label_width, &recorded.unresolved);
        push_sha(&mut out, color, "resolution", label_width, &recorded.resolution);
        if !recorded.paths.is_empty() {
            out.push('\n');
            let path_width =
                recorded.paths.iter().map(|path| path.path.chars().count()).max().unwrap_or(0);
            for path in &recorded.paths {
                push_path(&mut out, color, path, path_width);
            }
        }
    } else if let Some(pending) = &model.pending {
        push_sha(&mut out, color, "unresolved", label_width, pending);
    }

    if model.recorded.is_some() {
        if let Some(pending) = &model.pending {
            out.push('\n');
            push_sha(&mut out, color, "pending", label_width, pending);
        }
    }
    out
}

fn push_sha(out: &mut String, color: bool, label: &str, width: usize, line: &CommitLine) {
    out.push_str(&paint(color, Style::new().fg::<DustyGray>(), label));
    out.push_str(&" ".repeat(width - label.len()));
    out.push_str("  ");
    out.push_str(&paint(color, Style::new().color(AnsiColors::Magenta), &line.sha));
    out.push_str("  ");
    out.push_str(&paint(color, Style::new().fg::<DustyGray>(), &line.created));
    out.push_str("  ");
    out.push_str(&paint(color, Style::new().dimmed(), &line.subject));
    out.push('\n');
}

fn push_path(out: &mut String, color: bool, path: &PathChange, width: usize) {
    let style = match path.kind {
        Kind::Conflict | Kind::Delete => Style::new().red(),
        Kind::Extra | Kind::Add => Style::new().green(),
    };
    let word = match path.kind {
        Kind::Conflict => "conflict",
        Kind::Extra => "extra",
        Kind::Add => "add",
        Kind::Delete => "delete",
    };
    out.push(' ');
    out.push_str(&paint(color, style, &path.path));
    out.push_str(&" ".repeat(width - path.path.chars().count()));
    out.push_str("  ");
    out.push_str(&paint(color, Style::new().green(), &format!("+{}", path.plus)));
    out.push(' ');
    out.push_str(&paint(color, Style::new().red(), &format!("-{}", path.minus)));
    out.push_str("  ");
    out.push_str(word);
    out.push('\n');
}

fn render_list(rows: &[ListRow], color: bool) -> String {
    let width = rows.iter().map(|row| row.name.chars().count()).max().unwrap_or(0);
    let mut out = String::new();
    for row in rows {
        out.push_str(&paint(color, Style::new().color(AnsiColors::Magenta), &row.sha));
        out.push_str("  ");
        out.push_str(&paint(color, Style::new().fg::<DustyGray>(), &row.created));
        out.push_str("  ");
        out.push_str(&paint(color, Style::new().cyan().bold(), &row.name));
        out.push_str(&" ".repeat(width - row.name.chars().count()));
        out.push_str("  ");
        if row.recorded {
            out.push_str(&paint(color, Style::new().green().bold(), "recorded"));
        }
        if row.recorded && row.pending {
            out.push(' ');
        }
        if row.pending {
            out.push_str(&paint(color, Style::new().yellow().bold(), "pending"));
        }
        out.push('\n');
    }
    out
}

fn paint(color: bool, style: Style, text: &str) -> String {
    if color {
        style.style(text).to_string()
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests;
