# Updating this CamCraft milling fork

Copy the following request into a new session when you want to update the fork.

> Update RedOctober357/Camcraft from NeoTech/Camcraft, preserving the native milling workspace on fusion-ui. Read CAMCRAFT-FORK.md and docs/ui/milling-workspace.md first. Check the remotes and current work, preview the merge, and do the integration on a temporary branch based on my existing fusion-ui head. Preserve the milling layout, all native commands and safety checks, my default post and extended work offsets, and upstream fixes. Verify both layouts and show current native screenshots. Publish tested source only to my fork. Keep main as a clean upstream mirror, keep private data local and leave upstream PR 9381 alone.

## Before merging

1. Confirm the remotes by URL. The fork is `origin` and the source is `upstream`. Inspect local status and fetch both branches. A checkout made with a single-branch refspec may need `git fetch origin refs/heads/fusion-ui:refs/remotes/origin/fusion-ui`. Compare the local and remote feature heads. Preserve any local commits, untracked work and remote changes. Never reset the user's branch to upstream, rewrite published history or force-push.
2. Run `pwsh -NoProfile -File scripts/preview-milling-update.ps1`. This checks the prospective merge against the fetched upstream head and lists overlapping files. It never checks out, merges into, or pushes a branch. An exit code of 1 means conflicts to resolve. An exit code of 2 means the check could not finish. A clean result still needs tests.
3. Record the original feature SHA, upstream SHA and the last known working package. Create a new worktree on a temporary integration branch from the current feature head. Use the exact fetched upstream SHA for the merge. Advance the fork's `main` only by fast-forward and only if the old mirror is its ancestor. Never put the UI work on the mirror.

## What must survive

- Keep the fork's default tabbed desktop mill layout and its dark palette. Other machine types, the classic layout, light and custom themes must remain usable. Compare native renders against the approved second mockup when the local examples are available.
- Preserve the grouped milling ribbon, real command gates, compact Browser, setup and operation editors, tool selection and editing, view navigation and viewport picking. Confirm no disappeared operations, diagnostics, hotkeys, field focus, draft edits or undo paths. Keep upstream additions reachable through the custom UI.
- Keep the per-user post library, default discovery, startup and new-job behavior. Existing jobs retain their own selected post. Derive offsets from the active post's table. With the local X7 post check 1 → G54, 6 → G59, 7 → G54P1, 61 → G54P55 and 105 → G54P99. Exercise searching, selecting, undoing and reopening. Check unsupported offsets are refused and probing remains subject to its own supported destinations.
- Track upstream validation, geometry, controller and simulation fixes. Adapt the presentation to the updated command model. Resolve conflicting sections individually. Avoid blanket “ours” or “theirs” resolutions. Keep fork-only code in small focused modules with narrow connections to upstream.
- Never commit the user's Fusion post, personal controller scripts, machine or tool libraries, private samples, local profiles, rendered job captures or absolute personal paths. Never send output to a controller as part of UI verification.

## Verify the candidate

From the temporary checkout, run the focused checks below with PowerShell 7, Git, the Rust toolchain and the native build dependencies available. Leave the original checkout available. Use separate target directories if the other checkout is building.

```powershell
git diff --check
pwsh -NoProfile -File scripts/test-milling-update.ps1 -Screenshots
cargo xtask gate quick --base main
```

Use the pinned upstream commit for the gate's base if the local mirror still points to a different commit. The test script runs the application and UI suites against isolated directories, checks for missing suites, and prints a temporary folder for the logs and four sets of native images. Compare the desktop, small and classic views. The turning view loads a shipped lathe project while the preference for milling tabs stays on. Keep these images local. If graphics are unavailable, run the tests without `-Screenshots` and complete the visual check on a graphics-capable machine before release. A test that was renamed upstream may need a corresponding filter update. Check the new coverage.

For the optional installed-post test, set `$post` to the full path of the trusted **CamCraft** post on the local machine. Supply the expected position and displayed name of each offset. Use this set for the X7.

```powershell
pwsh -NoProfile -File scripts/test-milling-update.ps1 -Screenshots -MillPost $post -WorkOffsets '1=G54,6=G59,7=G54P1,61=G54P55,105=G54P99'
```

Only the explicit post check reads that library. It uses separate preferences, verifies startup, New and a saved manual choice, then checks each table entry. On long lists it searches by name and number, reopens the changed project in memory and checks Undo for entries after the first. Keep the temporary logs local.

Check the editor after opening a document, after a fresh setup, after changing the post and after reopening a saved job. Verify a previously working post fallback, a refusal, a probe, a drilled hole, a rotary operation, an edited tool, Cancel, Undo and the layout toggle. Compare representative NC output on private copies when a merge changes motion or posting. Verify offsets, rotary clamp and release order, and the limits on probing independently.

## Before publishing an update

Use an isolated configuration, test tool and post directories and scratch copies of projects. Run the focused UI and application regression tests and the repository checks. Pay attention to changes to dependencies and compiler versions. Rebuild the actual native app, verify the package and inspect representative screenshots of the approved milling layout at desktop and smaller sizes. Also inspect the classic layout and a non-milling workspace. Verify the user inputs are unchanged. A merge that builds can still lose behavior.

Advance `fusion-ui` by fast-forward only from the recorded starting point to the verified integration result. If the remote moved, integrate the new commits and repeat the checks. Push to `origin/fusion-ui` without force. Keep the last working build available for rollback. Report the old and new heads, conflicts and resolutions, tests performed, any limitations and where to find the build. If a check fails, keep the last working branch and publish no broken replacement.
