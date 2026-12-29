<!-- Original guide to the CamCraft milling fork, based on its desktop code and CamCraft controls. -->

# Milling in the desktop fork

The desktop fork adds tabs and a slate Dark theme for milling. Other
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

1. In the **Browser**, check the setup's work offset, machine and post.
   Select the active setup to open **Machine**, **Stock**, **Work zero**,
   **Tools** or **Holding**. Choose **All** to see every group.
2. Under **Work zero**, open **Work offset**. With more than 12 offsets,
   search by label or offset number. If offset 61 reads `G54 P55`, type
   `P55` or `61`. Typing `55` finds offset 55. Click a row or press Enter
   to select it. Escape cancels. Choosing a register leaves work zero in place.
3. Choose an operation from the ribbon. The machine determines which
   commands appear. Pinned commands stay first in each group. The Browser
   shows assigned tool numbers. On **Tool**, check the cutter and feeds.
   Open the tool library to compare the current cutter with a candidate.
4. Use **Geometry**, **Heights**, **Passes**, **Linking** and **Accuracy**
   where offered. Switching tabs keeps draft edits. Choose **Apply** to
   save them. The 19 types of 2D, 3D and drilling operations also offer
   **All**. The 13 multi-axis types and the probe use their own sections.
   For probing, check the destination and tolerance under **Results**.
   The setup register and the probe action appear separately. The current
   probe operation can request **Report and stop** or a destination from
   **G54** through **G59**, even when the post offers more setup offsets.

**Review** links on Setup open another section that needs attention.
Switching between **Stock** and **Work zero** changes the Browser
selection too. Check the selection before pressing Delete.

## Change the look

In **Settings → Appearance**, clear **Slate colors for milling in Dark theme**
to keep the tabs with the standard colors. Light and custom themes retain
their palettes. Clear **Tabbed milling workspace** to restore the standard
layout. Choose **OK** to save or **Cancel** to discard pending changes.
These settings stay out of project files.

On a new or reset layout, the Browser and Properties panels use more of
the available space on wide displays. Dragging a panel edge or loading
a saved layout keeps your own sizes. A wide Tool tab can display the
assigned cutter and shank using the tool library model. The library
itself provides the detailed view with the holder.

## Update and build the fork

Start with a clean checkout. Here `origin` is your fork and `upstream` is
the source repository. Keep `main` as a mirror. Stop if a fast-forward
fails or the two hashes differ.

```sh
git fetch origin
git fetch upstream
git switch main
git merge --ff-only origin/main
git merge --ff-only upstream/main
git rev-parse main upstream/main
```

Push the mirror and merge it into the feature branch. Skip the
`origin/fusion-ui` step if that branch only exists locally.

```sh
git push origin main
git switch fusion-ui
git merge --ff-only origin/fusion-ui
git merge upstream/main
```

Resolve conflicts on `fusion-ui`, review changes and run the
[project checks](../process/testing.md) before `git push -u origin fusion-ui`.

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
