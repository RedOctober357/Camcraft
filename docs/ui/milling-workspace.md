<!-- Original guide to the CamCraft milling fork, based on its desktop code and CamCraft controls. -->

# Milling in FusionCraft

FusionCraft adds tabs and a slate Dark theme for milling in CamCraft. Other
machine types keep their usual layout. The same toolpaths, controller
capabilities and post formats apply.

## Set the post for new jobs

Open **Post process → Library**, select a post and choose **Set as default**.
To change this job too, check the setup name on **Use for** and click it.
For a custom default on Windows, put a CamCraft post that declares the
machines it serves in `%APPDATA%\camcraft\posts` or the `CAMCRAFT_POSTS`
folder. Click **Refresh**. Session-only posts cannot be defaults.

- On a blank start or **File → New**, the default machine's named post takes
  priority. If the machine has no post or cannot be loaded, CamCraft tries
  your compatible library default. With neither preference, a blank milling
  job keeps the standard built-in post. Later setups inherit the document
  post unless they have their own.
- Changing machines can replace an automatic choice. Manually choosing a
  post keeps your choice. Opening a saved job preserves its post settings.
- If your configured post is missing, unreadable or incompatible, the
  setup shows **Select a post**. CamCraft refuses to post its operations.
  Open **Issues → Choose post** for each affected setup, then select a
  compatible library entry and choose **Use for**. A machine that supplies
  its own post can also resolve the issue. Reopening the file or undoing a
  correction preserves the requirement to choose a post. The usual
  compatibility, review and export checks still apply.

## Work through a setup

1. **Set up the job.** Choose the active setup in the Browser. With the
   standard desktop arrangement the editor floats on the right. **Setup**
   contains the machine, work coordinate system, model, fixture and tools.
   **Stock** opens the blank and material controls. **Post Process** links
   the post to the setup and shows the work offset. Setup edits apply
   directly. Check **Review** links for outstanding problems.
2. **Choose the work offset.** Open **Work offset**. With more than 12
   entries you can type a label or offset number. If offset 61 reads
   `G54 P55`, type `P55` or `61`. Typing `55` finds offset 55. Click a
   row or press Enter to select it. Escape cancels. Choosing a register
   leaves the physical zero in place. The Browser selection follows the
   target of each tab. Check that selection before pressing Delete.
3. **Choose an operation.** The milling ribbon uses the active machine's
   supported commands. Open a group's menu for additional strategies.
   Right-click an operation to pin it. The Browser shows actual tool
   numbers and estimated times for current paths when available. Use
   the Browser header menu for visibility, Expand all and Collapse all.
4. **Choose a cutter.** In **Tool**, open **Select** for a searchable
   library with the document tools, local and shipped tools, filters,
   cutting data and the **Info** preview. Check the assigned cutter and
   the feeds. Edits to a shared tool can affect multiple operations.
5. **Edit the operation.** Point at each icon to read its name. Depending
   on the strategy, the editor exposes Tool Orientation, Geometry, Heights,
   Passes or Cycle, Linking, Accuracy and Results. Switching tabs keeps
   draft edits. Apply saves the draft, OK accepts it and Cancel discards
   uncommitted changes. Review any issues before generating.
6. **Check the destination of a probing operation separately.** The
   current operation can report and stop or target G54 through G59. A
   longer setup offset table does not extend the probe's supported
   destinations. Keep the post's compatibility and review checks enabled.

## Change the look

In **Settings → Appearance**, clear **Slate colors for milling in Dark theme**
to keep the tabs with the standard colors. Light and custom themes retain
their palettes. Clear **Tabbed milling workspace** to restore the standard
layout. Choose **OK** to save or **Cancel** to discard pending changes.
These settings stay out of project files.

For the default panel arrangement, drag the editor's title vertically,
double-click it to return to its normal position or drag its edge to
resize. The top buttons fold and restore the panels. Choose **Display**
to switch projection or show the grid. The desktop milling defaults are
orthographic projection and a hidden grid. A saved panel layout, an extra
panel or a narrow screen can use the ordinary dock with the expanded
setup tabs. Reset the panel arrangement to restore the default layout.

## Update and build the fork

Use the `fusion-ui` branch of [FusionCraft](../../README.md) for the native
milling workspace. The application and executable retain the CamCraft name.

Begin with the [fork update prompt](../../CAMCRAFT-FORK.md). It describes
the two branches, the temporary integration worktree, the checks for the
native layout and post settings, and how to keep a known working release.
Preview and verify from their respective checkouts with PowerShell 7.

```powershell
pwsh -NoProfile -File scripts/preview-milling-update.ps1
# Run in the candidate checkout after integrating the chosen upstream commit.
pwsh -NoProfile -File scripts/test-milling-update.ps1 -Screenshots
```

On Windows, run these commands from the repository root with Rust and the
MSVC build tools installed. Use a fresh output folder. Packaging replaces
the staged version folder and ZIP there.

```powershell
cargo build --release --locked -p camcraft-ui -p camcraft-app -p camcraft-post -p camcraft-simview
cargo xtask package --bin-dir target/release --out ../dist-mill
```

Keep the bundled assets beside the executables. A portable build shares
the usual preferences by default. To isolate settings and recent files,
set `CAMCRAFT_CONFIG_DIR` to a separate absolute folder before launching.
Libraries have their own locations, including `CAMCRAFT_POSTS`.

For a windowless 3D check, run
`.\camcraft-ui.exe --headless --read-only examples/first-part.camproj`
from the staged folder.
