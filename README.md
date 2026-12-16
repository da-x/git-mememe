# git-mememe

`git-mememe` remembers a conflicted merge under a name you choose, then replays that memory onto a later merge of the same work. It keeps the conflict resolutions and the edits made outside the conflict hunks, such as a build fix on the new upstream.

A merge chain merges the feature again from scratch on every hop. `git rerere` stores a resolution only when the conflict hunk text matches exactly, including the diff3 base, and it never stores an edit that sits outside a conflict. The next hop asks for both pieces of work again. A mememe records the whole finished tree against the unresolved tree, so both come back together.

The records live in the repository you are merging, as ordinary commits under `refs/merge-memory`. They are not parents of the real merge and they are not on your branch.

## Usage

While a merge is in progress and the index still has unmerged paths, before any edits:

```sh
git mememe snapshot <name>
```

Finish the merge. Extra fixes can be in the merge commit or in later commits. When `git status` is clean (an untracked file counts as dirty):

```sh
git mememe record <name>
```

Or leave the merge uncommitted. Stage the whole resolution first: no unmerged paths, and no unstaged or untracked files.

```sh
git mememe record --staged <name>
```

`--staged` records the index as the fix commit. `HEAD`, the index, the worktree, and `MERGE_HEAD` stay as they were.

On the next hop, once that merge is conflicted again:

```sh
git mememe apply <name>
```

`list` with no name lists every mememe. `list <name>` shows one.

Git dispatches `git mememe` to the `git-mememe` binary on `PATH`. The topics install hook (`bash .topics-install` from the topics workdir) builds the release binary into `~/.local/bin` when sources are newer than the installed binary. `git mememe --help` is rewritten by Git into a man-page lookup; `git mememe help` prints the command list.

## wrap-mememe

`helpers/wrap-mememe` wraps the conflicted part of a merge. Run `start` immediately after `git merge` stops with conflicts, before editing those files. Run `end` after `git add` and the merge commit.

```sh
git merge <source>
helpers/wrap-mememe start <version-branch>
# resolve whatever is still conflicted
git add -u
git commit --no-edit
helpers/wrap-mememe end <version-branch>
```

`<version-branch>` is the branch being merged into, such as `release/5.7.0`. The mememe name is `<source>/<version-branch>`. `<source>` comes from the merge subject: the text before the last ` into ` on a line `Merge <source> into <version>`. A trailing hop suffix ` (+N)` is dropped, so `Merge feature (+2) into release/5.7.0` with `release/5.7.0` is stored as `feature/release/5.7.0`. At `start` that subject is the first line of `MERGE_MSG`. At `end` the merge is already committed, so the subject is the first line of `HEAD`.

`start` runs `git mememe snapshot --force <name>` while the merge is still conflicted, then `git mememe exists <name>`. The first time that name has no recorded fix, the script stops there and you resolve the conflict by hand. When a fix is already stored, `start` runs `git mememe apply <name>` onto the conflict. A snapshot failure stops before `exists` and `apply`. When a recording exists, apply's status is the script's status.

`end` runs `git mememe record <name>` against the committed merge. The next `start` for this name can apply that fix.

Any other invocation prints `usage: wrap-mememe start|end <version-branch>` and exits 2. A subject that is not `Merge ... into ...` prints `merge subject has no source` and exits 1.

## snapshot

Requires `MERGE_HEAD` and at least one unmerged path.

It builds a tree of the repository as it sits. Unmerged paths are stored as the bytes on disk, conflict markers included. A path Git calls deleted by us (stage 1 and stage 3, no stage 2) is left out. Every other path is the stage-0 blob already in the index. libgit2 writes that tree from the index in memory and does not write the index back, so the index, `HEAD`, and `MERGE_HEAD` stay put.

That tree becomes a commit with subject `UNRESOLVED MERGE`. The body records the name, ours (`HEAD`), and theirs (`MERGE_HEAD`). The parents are the ones `git commit` would write after `git add` of those conflicted paths: `HEAD`, then every commit in `MERGE_HEAD`. `git show` on that commit is the combined diff, so it presents the hunks that match neither parent. The commit is stored at `refs/merge-memory/pending/<name>`. If that ref already exists, snapshot fails with `snapshot exists` unless `--force` is given, which replaces the pending snapshot. The recorded ref stays either way. Aborting the merge leaves both refs where they are.

## record

Requires the pending snapshot for this name. The result to replay is the tree of `HEAD`, or, with `--staged`, the tree of the index.

Without `--staged`, the worktree must be clean (an untracked file counts as dirty) and `HEAD` must be a commit. That tree is the result, including fixup commits made after the merge.

With `--staged`, a merge must be in progress and the resolution must already be staged. The index must contain no unmerged paths. The worktree must match the index, and there must be no untracked files. Staged differences against `HEAD` are the merge result. `git write-tree` reads the index into a tree and does not update a ref or the index, so `HEAD`, the worktree, and the in-progress merge stay put.

Either way, record creates one fix commit. Its tree is the result tree, its only parent is the unresolved snapshot, and its subject is `RESOLUTION`. `git show` on it is the diff from the conflicted tree to the finished tree, including edits outside the conflict hunks. No other commit is written. `record --staged` reads the index with `git write-tree` and does not create a merge commit of its own.

One ref transaction then points `refs/merge-memory/<name>` at the fix commit and deletes `refs/merge-memory/pending/<name>`. Recording the same name again moves that ref to the new fix commit.

## delete

`git mememe delete <name>` removes that name from merge memory. It deletes `refs/merge-memory/<name>` and `refs/merge-memory/pending/<name>`, whichever of them exist, in one ref transaction. Each delete is checked against the ref's current sha. The commits stay in the object database. `HEAD`, the index, the worktree, and an in-progress merge stay put. A missing name prints `no such mememe: <name>` and exits 1. Success prints `deleted <name>`.

`git mememe delete --prefix <prefix>` does the same for every mememe whose name is `<prefix>` or starts with `<prefix>/`. `team` matches `team` and `team/fix-5-4`, and does not match `teamwork`. The deletes share one transaction. Names print in sorted order as `deleted <name>`. No match prints `no such mememe: <prefix>`.

## clear

`git mememe clear pending` deletes every `refs/merge-memory/pending/<name>` ref in one transaction. Recorded resolutions stay. The commits stay in the object database. `HEAD`, the index, the worktree, and an in-progress merge stay put. Each removed name prints `cleared <name>`. When nothing is pending, the command prints nothing and exits 0.

## rename

`git mememe rename <from> <to>` moves that name. It moves `refs/merge-memory/<from>` and `refs/merge-memory/pending/<from>`, whichever exist, to `<to>` in one ref transaction. The commits stay as they are, including the `Name` line inside them. `HEAD`, the index, the worktree, and an in-progress merge stay put. A missing source prints `no such mememe: <from>`. An existing destination prints `mememe exists: <to>`. The same name twice prints `same name: <from>`. Success prints `renamed <from> to <to>`.

## copy

`git mememe copy <from> <to>` duplicates that name. It creates `refs/merge-memory/<to>` and `refs/merge-memory/pending/<to>` for whichever of those refs exist on `<from>`, both pointing at the same commits. The commits stay as they are, including the `Name` line. `HEAD`, the index, the worktree, and an in-progress merge stay put. A missing source prints `no such mememe: <from>`. An existing destination prints `mememe exists: <to>`. The same name twice prints `same name: <from>`. A destination that is a prefix of a name which stays, or that sits under one, prints `prefix conflict: <to>` and writes nothing. Success prints `copied <from> to <to>`.

`git mememe copy --force <from> <to>` overwrites `<to>`. The destination's recorded ref and pending ref become those of `<from>`: a ref `<from>` has is created or updated, and a ref `<from>` lacks is deleted. A missing source, the same name, and a prefix conflict still fail, and nothing is written.

`git mememe copy --prefix <from> <to>` copies every mememe under `<from>`, rewriting that prefix to `<to>`. `team/fix-5-4` becomes `release/fix-5-4`, and the exact name `<from>` becomes `<to>`. The same checks apply to each destination, and nothing is written unless every one passes. `--force` overwrites each destination that already exists. Lines print in source order as `copied <source> to <destination>`.

## exists

`git mememe exists <name>` exits 0 when a recorded fix for that name is stored, and 1 when it is not. A pending snapshot alone exits 1, because `apply` cannot replay it. There is no output either way. `@TARGET@` is resolved the same way as for the other commands. An invalid name prints `invalid name`, and running outside a repository prints `not a git repository`. Nothing is written.

## show

`git mememe show <name>` prints `git diff` between the unresolved snapshot and the fix. The patch is the conflict markers becoming the resolution, the edits outside those hunks, and files the resolution added or removed. Any other arguments are passed through to `git diff`, so `git mememe show --stat <name>` and `git mememe show <name> --stat` both print the stat. The name is the first argument that does not start with `-`. A pending snapshot with no fix prints `not recorded: <name>`. An unknown name prints `no such mememe: <name>`. A fix whose parent count is not one prints `corrupt mememe: <name>`. No merge is required, and nothing in the repository is written.

## diff

`git mememe diff <from> <to>` prints `git range-diff` between the two resolutions. Each side is the patch from that mememe's unresolved snapshot to its fix, so this is a diff of those diffs. Before the comparison, a whole line in an unresolved snapshot that is `|||||||` followed by a hex object id is treated as `|||||||`. The recorded commits are not changed. A change both resolutions make in the same way drops out. A result that differs, or a snapshot that differed before the same result, shows up. The direction is from `<from>` to `<to>`. A pending snapshot with no fix prints `not recorded: <name>`. An unknown name prints `no such mememe: <name>`. A fix whose parent count is not one prints `corrupt mememe: <name>`. No merge is required. No ref is updated, and the index and worktree stay as they are.

## apply

Requires a recorded resolution for this name. A snapshot that was never recorded is `not recorded`. With a merge in progress, the resolution is replayed onto that conflict. With no merge in progress the command prints `no merge in progress; pass --force to apply anyway`. `git mememe apply --force <name>` replays onto the current worktree anyway, including during a rebase.

For each path that differs between the unresolved snapshot and the recorded result, it replays with a three-way merge:

- base is the unresolved blob
- ours is the file in the current worktree
- theirs is the blob from the recorded result

When the worktree still matches the unresolved blob, the recorded result is taken whole. The labels on `<<<<<<<`, `|||||||`, and `>>>>>>>` lines are ignored in that comparison, so a new merge base id or branch name does not hide the same hunk. That is how an edit outside the conflict comes back, and how a resolution whose markers still match is applied. When the recorded blob matches the unresolved blob, the current worktree is kept. Otherwise `git merge-file` merges the three texts.

A clean result is written into the worktree and staged. A result that still conflicts is left untouched, so a path that was unmerged stays unmerged. A blob that contains a NUL byte is reported as binary and left alone. An added file is created and staged. A deleted file is removed from the worktree and the index. Paths outside that unresolved-versus-final diff are left alone.

Each replayed path prints `<path> applied`, `<path> conflict`, or `<path> binary`. The command exits 0 only when every one of those paths applied. Clean paths are still written when another path conflicts.

Pathspecs after `--` are optional. When omitted, every changed path is replayed. When they are given, they are passed to `git diff-tree`, and `git mememe apply <name> -- foo.c` replays `foo.c` while leaving every other path in the worktree and the index as it is. A directory prefix and a magic pathspec such as `:(glob)` match the same way they do for `git show`. A pathspec that matches no changed path prints nothing and exits 0. `--` alone also replays every changed path.

## list

`git mememe list` lists every name under `refs/merge-memory`. Each line shows a 12-character hash (the recorded tip when one exists, otherwise the pending snapshot), that commit's committer time in the local zone as `YYYY-MM-DD HH:MM:SS`, and whether the name is `recorded`, `pending`, or both. An empty list prints `no mememes` and exits 1. An unknown name prints `no such mememe: <name>` and exits 1.

`git mememe list <name>` shows that record: the unresolved commit and the fix commit, each with its committer time in that same form, then each changed path with added and removed line counts. A path is labeled `conflict` when the unresolved blob contains conflict markers, `extra` when it is an edit outside those markers, `add` when the resolution created it, or `delete` when the resolution removed it. A new snapshot taken after a record appears as its own pending line.

Colors are on when stdout is a terminal. A pipe or a file gets the same text without color codes.

## Names

A name is one or more ref components separated by `/`. Each component starts with a letter or digit and continues with letters, digits, `.`, `_`, `+`, or `-`. The name `pending` is reserved, and so is any name that starts with `pending/`, because that prefix holds pending snapshots. Git cannot store a name that is a prefix of another name. The name is the only selector. There is no automatic match on the conflict text.

A name may contain `@TARGET@`. While a merge is in progress, that token is replaced with the target from the first line of `MERGE_MSG`. When no merge is in progress and `HEAD` has more than one parent, the same replacement uses the first line of that commit's subject. The line must look like `Merge <anything> into <target>`, and `<target>` is the text after the last ` into `. `snapshot team/@TARGET@` with subject `Merge branch 'feature' into release-5.7` stores `team/release-5.7`. A name without the token does not read the merge message or `HEAD`. If `HEAD` is not a merge and no merge is in progress, the command prints `no merge in progress`.

## Refs

| Ref | What it holds |
| --- | --- |
| `refs/merge-memory/pending/<name>` | The latest unresolved snapshot. Replaced by `snapshot --force`. Removed by `delete` and `clear pending`. Moved by `rename`. Copied by `copy`. |
| `refs/merge-memory/<name>` | The recorded resolution. Updated by `record`. Removed by `delete`. Moved by `rename`. Copied by `copy`. |

## License

MIT. See [LICENSE](LICENSE).
