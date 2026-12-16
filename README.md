# git-mememe

`git-mememe` remembers a conflicted merge, then replays that memory onto a later merge of the same work. It keeps the conflict resolutions and the edits made outside the conflict hunks, such as a build fix on the new upstream.

A merge chain merges the feature again from scratch on every hop. `git rerere` stores a resolution only when the conflict hunk text matches exactly, including the diff3 base, and it never stores an edit that sits outside a conflict. The next hop asks for both pieces of work again. A mememe records the whole finished tree against the unresolved tree, so both come back together.

The records live in the repository you are merging, as ordinary commits under `refs/merge-memory`. They are not parents of the real merge and they are not on your branch.

[`helpers/wrap-mememe`](#wrap-mememe) is how you run this. It wraps the low-level `git mememe` commands around a conflicted merge. Those commands are documented in [docs/git-mememe.md](docs/git-mememe.md).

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

## License

MIT. See [LICENSE](LICENSE).
