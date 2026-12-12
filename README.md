# Lyfe Studio

Lyfe Sync's desktop app suite: **Lyfe Write**, **Lyfe Sheets**, **Lyfe Slides**, **Lyfe Photo**, **Lyfe PDF**, **Lyfe Film**, **Lyfe Mail**, **Lyfe Music** and **Lyfe Synch** (the web app in its own window), installed and
kept up to date by the **Lyfe Studio** launcher. It's a separate product from the Lyfe Sync web and Android app.

**People download one file:** `LyfeStudioSetup.exe` from the
[latest release](https://github.com/TheRevolutionists/lyfe-studio/releases/latest).

## Folders

```
apps/<id>/  each app's code; each app is its own repo (TheRevolutionists/<id>)
prototypes/ earlier code kept for reference (Lyfe Music 0.3), not built or shipped
launcher/   the Lyfe Studio launcher (Rust + egui)
brand/      brand.json (names, colours, file types) and the icons
tools/      build.ps1, package.py, release.py (and the one-time rebrand tools)
target/     build output (generated)
dist/       what package.py makes for release.py (generated)
```

## Changing an app and shipping it

Needs Rust (rustup), Visual Studio 2022 C++ tools, Python 3 and `gh` signed in.

1. Edit the code in `apps/<id>`, then bump its version in `apps/<id>/Cargo.toml`
   (`[workspace.package] version`). The launcher offers "Update" when the version goes up.
2. Build and publish:

   ```powershell
   .\tools\build.ps1 lyfe-pdf          # or no argument for everything
   python tools/package.py
   $env:GH_TOKEN = (gh auth token); python tools/release.py
   ```

   This replaces the files in the current release. Everyone's Lyfe Studio then shows
   **Update to <version>** on that app. Nobody has to download anything again.
3. Commit and push the app's code: `git -C apps/lyfe-pdf commit -am "..."` then `git -C apps/lyfe-pdf push`.

When you change the **launcher** itself, bump `launcher/Cargo.toml`'s version first. `release.py`
then makes a new release, and Lyfe Studio offers to update itself.

`build.ps1` keeps this computer's folder names out of the programs. Commits use the GitHub
no-reply address, so no personal email goes public.

## Getting upstream bug fixes

The apps started from open-source projects that keep improving. To bring their newest fixes in
without losing our changes:

```powershell
python tools/sync_upstream.py            # or name apps: lyfe-pdf lyfe-film
```

Each app repo keeps a branch `upstream` holding only the rebranded upstream code; the script updates
it and merges it into `main`, so git keeps our edits and adds theirs. It reports conflicts if both
sides changed the same lines. A conflict in `Cargo.lock` is fine: take upstream's copy
(`git checkout --theirs Cargo.lock`). Then bump each app's version, build, package and release.

## Opening files

When an app is installed, the launcher tells Windows which file types it opens
(Lyfe PDF: `.pdf`; Lyfe Sheets: `.xlsx` `.xlsm` `.xlsb` `.ods` `.csv` `.tsv`; Lyfe Slides: `.pptx` `.ppt` `.ppsx` `.pps` `.potx` `.pot`; Lyfe Photo: `.psd` `.png` `.jpg` `.webp` `.tiff` and other images; Lyfe Write: `.docx` `.doc` `.rtf` `.odt` `.txt` `.md` and templates;
Lyfe Mail: `.eml` `.ics` `.mbox` `.vcf`). They then appear under **Open with** and in
**Settings > Apps > Default apps**. If Lyfe Studio itself is picked to open a file, it passes the
file to the right app.

## Where the apps came from

Lyfe Music started from SoundCraft, a full open-source DAW, and is becoming the pattern-first studio in the Lyfe Synch DAW spec; its plan is `apps/lyfe-music/LYFE-ROADMAP.md`. The original Lyfe Music 0.3 beat maker is in `prototypes/lyfe-music-0.3/`, the reference for its step sequencer and piano roll.

The apps listed below started as rebranded copies of open-source projects, used under the MIT License or the
Apache License 2.0. The licences require that each app's `LICENSE-MIT`, `LICENSE-APACHE` and
`NOTICE` files stay with it, so keep those files.

| App | Started from |
|---|---|
| Lyfe Write | [WordCraft](https://github.com/storytold/wordcraft) |
| Lyfe Sheets | [GridCraft](https://github.com/storytold/gridcraft) |
| Lyfe Slides | [DeckCraft](https://github.com/storytold/deckcraft) |
| Lyfe Photo | [PhotoCraft](https://github.com/storytold/photocraft) |
| Lyfe PDF | [PdfCraft](https://github.com/storytold/pdfcraft) |
| Lyfe Film | [FilmCraft](https://github.com/storytold/filmcraft) |
| Lyfe Mail | [MailCraft](https://github.com/UCSLabs/mailcraft) |
| Lyfe Music | [SoundCraft](https://github.com/storytold/soundcraft) |

`tools/rebrand.py` (with `patches/`, `tools/setup.ps1` and `upstream/`) made that first copy. Now that
`apps/<id>` is each app's own code, it won't overwrite an app unless you pass `--force`, which
would throw your changes away.

Lyfe Synch (`apps/lyfe-synch`) is our own code: a small window around lyfesynch.com, using the WebView2 that comes with Windows.

Each program is named after its app: `lyfe-synch.exe`, `lyfe-write.exe`, `lyfe-sheets.exe`, `lyfe-slides.exe`, `lyfe-photo.exe`, `lyfe-pdf.exe`, `lyfe-film.exe`, `lyfe-mail.exe`, `lyfe-music.exe`.

## Not done yet

- No code signing: Windows warns "unknown publisher" on first run.
- Lyfe Mail's Microsoft 365 sign-in uses UCS Labs' Microsoft app registration. Register our own before launch.
- Interface is English-only.
