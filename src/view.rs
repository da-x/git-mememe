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
    older: usize,
}

struct Recorded {
    unresolved: CommitLine,
    resolution: CommitLine,
    final_commit: CommitLine,
    paths: Vec<PathChange>,
}

struct CommitLine {
    sha: String,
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
    recorded: bool,
    pending: bool,
}

pub fn show(name: &str) -> Result<String> {
    memory::validate_name(name)?;
    let git = Git::discover()?;
    let model = load(&git, name)?;
    Ok(render(&model))
}

pub fn list() -> Result<String> {
    let git = Git::discover()?;
    let rows = load_list(&git)?;
    if rows.is_empty() {
        return Ok(String::new());
    }
    Ok(render_list(&rows))
}

fn load(git: &Git, name: &str) -> Result<ViewModel> {
    let recorded_sha = git.try_rev(&memory::recorded_ref(name))?;
    let pending_sha = git.try_rev(&memory::pending_ref(name))?;
    if recorded_sha.is_none() && pending_sha.is_none() {
        bail!("no such mememe: {name}");
    }
    let recorded = recorded_sha.as_ref().map(|sha| load_recorded(git, sha)).transpose()?;
    let pending = pending_sha.as_ref().map(|sha| commit_line(git, sha)).transpose()?;
    let older = match &recorded_sha {
        Some(sha) => older_count(git, sha)?,
        None => 0,
    };
    Ok(ViewModel { name: name.to_string(), recorded, pending, older })
}

fn load_recorded(git: &Git, link: &str) -> Result<Recorded> {
    let parents = git.parents(link)?;
    if parents.len() < 2 {
        bail!("corrupt mememe");
    }
    let unresolved = &parents[0];
    let final_sha = &parents[1];
    let stats = git.numstat(unresolved, final_sha)?;
    let mut paths = Vec::new();
    for diff in git.diff_raw(unresolved, final_sha)? {
        let stat = stats.iter().find(|item| item.path == diff.path);
        let (plus, minus) = stat.map(|item| (item.plus, item.minus)).unwrap_or((0, 0));
        paths.push(PathChange { kind: kind_of(git, &diff)?, path: diff.path, plus, minus });
    }
    paths.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(Recorded {
        unresolved: commit_line(git, unresolved)?,
        resolution: commit_line(git, link)?,
        final_commit: commit_line(git, final_sha)?,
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
    Ok(CommitLine { sha: git.short(sha)?, subject: git.subject(sha)? })
}

fn older_count(git: &Git, link: &str) -> Result<usize> {
    let mut count = 0;
    let mut link = link.to_string();
    let mut seen = std::collections::BTreeSet::new();
    loop {
        if !seen.insert(link.clone()) {
            break;
        }
        let parents = git.parents(&link)?;
        if parents.is_empty() {
            break;
        }
        let unresolved_parents = git.parents(&parents[0])?;
        if unresolved_parents.is_empty() {
            break;
        }
        count += 1;
        link = unresolved_parents[0].clone();
    }
    Ok(count)
}

fn load_list(git: &Git) -> Result<Vec<ListRow>> {
    let mut rows = BTreeMap::new();
    for (sha, refname) in git.for_each_ref("refs/merge-memory")? {
        if let Some(name) = refname.strip_prefix("refs/merge-memory/pending/") {
            if name.is_empty() || name.contains('/') {
                continue;
            }
            let row = rows.entry(name.to_string()).or_insert_with(|| ListRow {
                name: name.to_string(),
                sha: short12(&sha),
                recorded: false,
                pending: false,
            });
            row.pending = true;
            if !row.recorded {
                row.sha = short12(&sha);
            }
        } else if let Some(name) = refname.strip_prefix("refs/merge-memory/") {
            if name.is_empty() || name.contains('/') {
                continue;
            }
            let row = rows.entry(name.to_string()).or_insert_with(|| ListRow {
                name: name.to_string(),
                sha: short12(&sha),
                recorded: false,
                pending: false,
            });
            row.recorded = true;
            row.sha = short12(&sha);
        }
    }
    Ok(rows.into_values().collect())
}

fn short12(sha: &str) -> String {
    sha.chars().take(12).collect()
}

fn render(model: &ViewModel) -> String {
    let mut out = String::new();
    out.push_str(&paint(Style::new().cyan().bold(), &model.name));
    if model.recorded.is_some() {
        out.push_str("  ");
        out.push_str(&paint(Style::new().green().bold(), "recorded"));
    }
    if model.pending.is_some() {
        out.push_str("  ");
        out.push_str(&paint(Style::new().yellow().bold(), "pending"));
    }
    out.push('\n');

    let mut labels = Vec::new();
    if model.recorded.is_some() {
        labels.extend(["unresolved", "resolution", "final"]);
    } else if model.pending.is_some() {
        labels.push("unresolved");
    }
    if model.recorded.is_some() && model.pending.is_some() {
        labels.push("pending");
    }
    let label_width = labels.iter().map(|label| label.len()).max().unwrap_or(0);

    out.push('\n');
    if let Some(recorded) = &model.recorded {
        push_sha(&mut out, "unresolved", label_width, &recorded.unresolved);
        push_sha(&mut out, "resolution", label_width, &recorded.resolution);
        push_sha(&mut out, "final", label_width, &recorded.final_commit);
        if !recorded.paths.is_empty() {
            out.push('\n');
            let path_width =
                recorded.paths.iter().map(|path| path.path.chars().count()).max().unwrap_or(0);
            for path in &recorded.paths {
                push_path(&mut out, path, path_width);
            }
        }
    } else if let Some(pending) = &model.pending {
        push_sha(&mut out, "unresolved", label_width, pending);
    }

    if model.recorded.is_some() {
        if let Some(pending) = &model.pending {
            out.push('\n');
            push_sha(&mut out, "pending", label_width, pending);
        }
    }
    if model.older > 0 {
        out.push('\n');
        out.push_str(&paint(Style::new().fg::<DustyGray>(), &format!("{} older", model.older)));
        out.push('\n');
    }
    out
}

fn push_sha(out: &mut String, label: &str, width: usize, line: &CommitLine) {
    out.push_str(&paint(Style::new().fg::<DustyGray>(), label));
    out.push_str(&" ".repeat(width - label.len()));
    out.push_str("  ");
    out.push_str(&paint(Style::new().color(AnsiColors::Magenta), &line.sha));
    out.push_str("  ");
    out.push_str(&paint(Style::new().dimmed(), &line.subject));
    out.push('\n');
}

fn push_path(out: &mut String, path: &PathChange, width: usize) {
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
    out.push_str(&paint(style, &path.path));
    out.push_str(&" ".repeat(width - path.path.chars().count()));
    out.push_str("  ");
    out.push_str(&paint(Style::new().green(), &format!("+{}", path.plus)));
    out.push(' ');
    out.push_str(&paint(Style::new().red(), &format!("-{}", path.minus)));
    out.push_str("  ");
    out.push_str(word);
    out.push('\n');
}

fn render_list(rows: &[ListRow]) -> String {
    let width = rows.iter().map(|row| row.name.chars().count()).max().unwrap_or(0);
    let mut out = String::new();
    for row in rows {
        out.push_str(&paint(Style::new().color(AnsiColors::Magenta), &row.sha));
        out.push_str("  ");
        out.push_str(&paint(Style::new().cyan().bold(), &row.name));
        out.push_str(&" ".repeat(width - row.name.chars().count()));
        out.push_str("  ");
        if row.recorded {
            out.push_str(&paint(Style::new().green().bold(), "recorded"));
        }
        if row.recorded && row.pending {
            out.push(' ');
        }
        if row.pending {
            out.push_str(&paint(Style::new().yellow().bold(), "pending"));
        }
        out.push('\n');
    }
    out
}

fn paint(style: Style, text: &str) -> String {
    style.style(text).to_string()
}

#[cfg(test)]
mod tests;
