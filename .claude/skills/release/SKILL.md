---
name: release
description: Cut a negadice release — return to main, dispatch the Release GitHub Actions workflow (CalVer, no inputs), wait for it to finish, and pull the version bump back. Use when the user wants to release, cut a build, ship, or run the release workflow.
---

# Release negadice

Drives the `Release` workflow (`.github/workflows/release.yml`). That workflow
takes **no inputs**: it derives a CalVer version (`YY.M.PATCH`, UTC date), builds
macOS (universal `.dmg`) + Windows installers, and only if **every** build
succeeds does the `publish` job touch `main` — committing a `release <version>`
bump, pushing it, and creating a **draft** GitHub release with the installers.
A failed build leaves no commit, no tag, nothing to clean up.

Your job is to run this safely and end by pulling the bump back to local `main`.

## Preconditions — check first, stop on any failure

1. `gh auth status` succeeds (authenticated to the repo).
2. `git status --porcelain` is **empty**. If the working tree is dirty, **stop**
   and tell the user — do not stash, commit, or discard anything on their behalf.
3. Get onto an up-to-date main:
   ```bash
   git fetch origin
   git checkout main
   git pull --ff-only origin main
   ```
   If the `--ff-only` pull fails (local `main` diverged), **stop** and report —
   do not rebase or force.
4. No release is already in flight (avoid stacking on the `release` concurrency
   group and grabbing the wrong run):
   ```bash
   gh run list --workflow=release.yml --json status \
     --jq '[.[] | select(.status=="in_progress" or .status=="queued")] | length'
   ```
   If this is not `0`, **stop** and report the in-progress run.

## Confirm what ships

Show the commit that will be released and get a go-ahead before dispatching
(a release creates a tag + commit + draft — outward-facing and awkward to undo):

```bash
git log --oneline -1 origin/main
```

State "Releasing <that commit> from main" and wait for the user to confirm.

## Dispatch and capture the _correct_ run

`gh workflow run` does not return a run id, and `gh run list | head` races with
other runs. Record a timestamp first, then match on it:

```bash
BEFORE=$(date -u +%Y-%m-%dT%H:%M:%SZ)
gh workflow run release.yml --ref main
RID=""
for i in $(seq 1 15); do
  sleep 5
  RID=$(gh run list --workflow=release.yml --event=workflow_dispatch --branch main \
    --json databaseId,createdAt \
    --jq "[.[] | select(.createdAt >= \"$BEFORE\")] | sort_by(.createdAt) | last | .databaseId")
  [ -n "$RID" ] && break
done
echo "run id: $RID"
```

Always dispatch with `--ref main` — the workflow pushes the release bump to
whatever branch it runs on. If `$RID` stays empty, stop and let the user check
the Actions tab rather than guessing a run.

## Wait for completion

The dual-platform Tauri build takes ~15 min. Watch in the **background** (it can
outlast a single foreground call) and let it notify you on exit:

```bash
gh run watch "$RID" --exit-status --interval 25
```

`--exit-status` exits non-zero if the run fails.

## On completion

- **Success** (exit 0): pull the `release <version>` bump back:

  ```bash
  git pull --ff-only origin main
  ```

  Then **write the release notes into the draft** (see below), report the new
  version/tag, and remind the user the release stays a **draft** — you filled in
  the notes, but they review and Publish it manually.

- **Failure** (non-zero): **do not pull** — `main` is untouched on build failure.
  Report which jobs failed and how to inspect:
  ```bash
  gh run view "$RID"
  gh run view "$RID" --log-failed   # or: gh run view "$RID" --web
  ```

## Write the release notes (success only)

The workflow creates the release as a **draft** with a placeholder body. Replace
that body with real, user-facing notes generated from the actual change range —
never invent entries, and never publish.

1. Find the tag range. The new tag points at the release commit (`HEAD`); the
   previous tag is the one before it:

   ```bash
   NEW_TAG=$(git describe --tags --abbrev=0)
   PREV_TAG=$(git tag --sort=-v:refname | sed -n 2p)
   git log --oneline "$PREV_TAG..$NEW_TAG"
   ```

   Optionally cross-reference merged PRs for wording:
   `gh pr list --state merged --base main --limit 30 --json number,title,mergedAt`.

2. Write the notes in **this fixed format** — Japanese, user-facing, sections in
   this fixed order, and **omit any section that has no items**:

   ```markdown
   <今回の目玉を1〜2文で。無理に書かず、内部だけの回なら省略可>

   ### 新機能

   - 〜できるようになりました

   ### 改善

   - 〜が使いやすく／速くなりました

   ### 修正

   - 〜の不具合を直しました

   ### 内部・その他

   - 依存更新・ビルド調整など（ユーザーに影響しないもの）

   ---

   対応: macOS (Universal) / Windows ・ インストーラは下の Assets から
   ```

   Rules: the release title already carries `negadice <tag>`, so don't repeat a
   heading. Describe **user impact**, not code ("メモ欄が見やすくなりました",
   not "draw_memo をリファクタ"). Fold schema regen / dependency bumps / CI
   tweaks into 内部・その他 or drop them. Base every bullet on the real range
   above. Trailing `(#<PR>)` is optional.

3. Write to the draft **without publishing** (use a file to avoid escaping
   multi-line Japanese):

   ```bash
   gh release edit "$NEW_TAG" --notes-file <path-to-notes.md>
   ```

   Then print the draft URL so the user can review and Publish:
   `gh release view "$NEW_TAG" --json url --jq .url`.

## Notes

- Version is UTC-date based; near a month boundary the month/patch may differ
  from local-time expectation. That's the workflow's design, not a bug.
- If `publish` pushed the bump but the release-create step failed, `main` still
  advanced — the ff pull is still correct, but the draft release may be missing;
  surface that from the run view.
