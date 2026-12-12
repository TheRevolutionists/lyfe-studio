# Working on Lyfe Studio

Rules for every assistant working here (Codex/ChatGPT, Claude, or anyone else). Two assistants take
turns on this folder; following these keeps them from undoing each other's work. README.md explains
the project; this file is how to change it safely.

## What this is

Lyfe Studio is Lyfe Sync's Windows desktop suite: the **launcher** (`launcher/`, Rust + egui) installs,
updates and opens the apps. It is separate from the Lyfe Sync web/Android app (`Documents\Lyfe Sync`).

| Where | What |
|---|---|
| `brand/brand.json` | the single list of apps: id, name, program name (`exe`), colours, file types. The launcher compiles it in |
| `apps/<id>/` | Write, Sheets, Slides, Photo, PDF, Film, Mail, Music: each is **its own git repo** (`TheRevolutionists/<id>`) with branches `main` and `upstream`. This repo ignores them |
| `apps/lyfe-synch/` | our own small program (Rust, tao + wry), not from an open-source project: lyfesynch.com in its own window. The website updates it; release it only when the window itself changes |
| `prototypes/lyfe-music-0.3/` | the first, from-scratch Lyfe Music: reference for porting its beat features. Not built or shipped |
| `upstream/` | untouched clones of the open-source projects. Never edit |
| `tools/` | `build.ps1`, `package.py`, `release.py`, `sync_upstream.py`; `rebrand.py` + `patches/` made the first copies |

## Before you start, and before you hand over

- Run `git status` here **and** in the `apps/<id>` you'll touch. Changes you didn't make are the other
  assistant's unfinished work: don't edit, revert, reformat or commit them. Ask the user first.
- Finish with your work committed (and pushed), so the next assistant starts from a clean line.
  A `Cargo.lock` changed only by a build is fine to commit with your change.
- Don't run two builds at once; they share `target/` and lock it.

## Never

- `python tools/rebrand.py --force` on an existing app: it rebuilds `apps/<id>` from upstream and
  **throws away every edit**. Use `tools/sync_upstream.py` to get upstream changes.
- Remove or edit `LICENSE-MIT`, `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION*`, or copyright/SPDX lines.
  The MIT/Apache licences require them.
- Bring back upstream branding: ArtCraft or UCS Labs names, logos or trademark files, getartcraft.com,
  ArtCraft's Discord, or links/issue trackers at `storytold/*` or `UCSLabs/*`. Links go to
  https://lyfesynch.com or `github.com/TheRevolutionists/<id>`.
- Re-enable Lyfe Mail's upstream updater: `RELEASE_KEYS` stays `["", ""]` until we have our own key.
- Commit with a personal email. Each repo is configured with the GitHub no-reply address
  (`186120714+TheRevolutionists@users.noreply.github.com`); set it in any new repo.
- Publish programs built any way but `tools/build.ps1`. It strips this computer's folder paths
  (and Windows user name) out of the binaries; plain `cargo build` leaves thousands in.

Lyfe Music's plan (the DAW spec mapped onto what SoundCraft already does) is
`apps/lyfe-music/LYFE-ROADMAP.md`; work through its milestones in order.

## Shipping a change

1. Edit `apps/<id>`, then **raise its version** (`[workspace.package] version` in `apps/<id>/Cargo.toml`).
   The launcher shows "Update" only when the version in the release is higher than the installed one.
2. `.\tools\build.ps1 <id>` (full builds take 5–50 minutes per app; run them in the background).
3. `python tools/package.py`
4. `$env:GH_TOKEN = (gh auth token); python tools/release.py`. (Microsoft Store Python can't read
   gh's saved login, hence the token.)
5. Commit and push the app's repo, and this repo if tools/launcher/brand changed.

There is **one** GitHub release, on `TheRevolutionists/lyfe-studio`, tagged with the launcher's version.
`release.py` replaces its files in place. People download only `LyfeStudioSetup.exe`; the launcher
fetches each `<id>-windows-x64.zip` and `versions.json` from that release itself. Release from one
assistant at a time, and say in the commit message what you released.

Changing the **launcher** (or adding an app, since brand.json is compiled into it): raise
`launcher/Cargo.toml`'s version. `release.py` then makes a new release; delete the previous one
(`gh release delete vX --cleanup-tag`) so there is still only one, and the old launcher updates itself.

## Adding an app

brand.json entry (id, name, `exe`, colours, glyph, `extensions`, `file_kind`); `python tools/make_icons.py`;
an icon line in `launcher/src/brand.rs`; a line in `tools/build.ps1`; a public repo with the no-reply
email; raise the launcher version. For an app from an open-source project, `upstream/` clone plus
`tools/rebrand.py <id>` (first time only) and keep its licence files.

## Upstream fixes

`python tools/sync_upstream.py [id...]` merges the open-source projects' newest code into each app's
`main` through its `upstream` branch, keeping our edits. If a patch in `patches/` no longer matches,
fix the patch (make it tolerate code that's already right), not the app. On a `Cargo.lock` conflict take
upstream's (`git checkout --theirs Cargo.lock`). Then raise versions and ship as above.

## Checking your work

- `launcher\target\release\lyfe-studio.exe --install <id>` / `--uninstall <id>` / `--versions` run
  without a window: install from the release, remove, or print the newest versions.
- Each program is `%LOCALAPPDATA%\Programs\Lyfe Studio\apps\<id>\<exe>.exe`, and takes a file path.
- Lyfe PDF hands Word/Excel/PowerPoint/OpenDocument files opened from Explorer to Lyfe Write,
  Sheets or Slides (`apps/lyfe-pdf/apps/pdfcraft/src/sibling_apps.rs`). Keep that: converting them
  through LibreOffice hangs when the default printer is unreachable.
