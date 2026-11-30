# Lyfe Studio

Lyfe Sync's desktop app suite. It's a separate product from the Lyfe Sync web and Android app.

| App | Based on (open source, MIT OR Apache-2.0) |
|---|---|
| **Lyfe Studio** (the launcher you download) | written from scratch, `launcher/` |
| **Lyfe Write** (documents) | [WordCraft](https://github.com/storytold/wordcraft) by the ArtCraft Team |
| **Lyfe PDF** | [PdfCraft](https://github.com/storytold/pdfcraft) by the ArtCraft Team |
| **Lyfe Film** (video editing) | [FilmCraft](https://github.com/storytold/filmcraft) by the ArtCraft Team |
| **Lyfe Mail** (mail, calendar, contacts) | [MailCraft](https://github.com/UCSLabs/mailcraft) by UCS Labs |

## Folders

```
brand/      brand.json (names, colours, repo owner) and the generated icons. Edit names here.
tools/      make_icons.py, rebrand.py, package.py
patches/    code changes the rebrand applies (common/ = every app, <id>/ = one app)
launcher/   the Lyfe Studio launcher (Rust + egui), our own code
upstream/   untouched clones of the open-source apps   (not committed; tools/setup.ps1)
apps/       the rebranded copies rebrand.py writes        (generated, don't edit by hand)
target/     build output shared by the four apps          (generated)
dist/       the download: "Lyfe Studio" folder + LyfeStudio-windows-x64.zip (generated)
```

**Never edit `apps/` by hand.** `rebrand.py` deletes and rewrites it. Put changes in `patches/`
so they survive upstream updates.

## Build everything (Windows)

Needs Rust 1.95+ (rustup), Visual Studio 2022 C++ tools and Python 3 with Pillow.

```powershell
python tools/make_icons.py          # only when brand.json colours/letters change
python tools/rebrand.py             # upstream/ -> apps/
.\tools\build.ps1                   # builds the launcher and all four apps (release)
python tools/package.py             # -> dist/
python tools/release.py             # -> GitHub releases (needs `gh auth login`)
```

## GitHub

| Repo | What's in it |
|---|---|
| [TheRevolutionists/lyfe-studio](https://github.com/TheRevolutionists/lyfe-studio) | this folder (tools, patches, launcher). Releases: `LyfeStudioSetup.exe` and the offline bundle |
| [lyfe-write](https://github.com/TheRevolutionists/lyfe-write), [lyfe-pdf](https://github.com/TheRevolutionists/lyfe-pdf), [lyfe-film](https://github.com/TheRevolutionists/lyfe-film), [lyfe-mail](https://github.com/TheRevolutionists/lyfe-mail) | the rebranded source in `apps/<id>` (its own git repo). Releases: `<id>-windows-x64.zip`, which the launcher installs |

After a rebrand, commit and push each `apps/<id>` (`git -C apps/lyfe-pdf commit -am "..."` then `push`),
bump the version if you want a new release, then run `package.py` and `release.py`.
Commits use the GitHub no-reply address, so no personal email goes public.

## Pulling in upstream updates

```powershell
git -C upstream/wordcraft pull      # same for pdfcraft, filmcraft, mailcraft
python tools/rebrand.py lyfe-write  # re-apply the rebrand, then build and package again
```

If a patch no longer matches, `rebrand.py` stops and names the file and pattern. Fix the patch.

## What the rebrand changes

- Display names: WordCraft → Lyfe Write, PdfCraft → Lyfe PDF, FilmCraft → Lyfe Film,
  MailCraft → Lyfe Mail, ArtCraft / Craft App Suite → Lyfe Studio. Copyright and SPDX lines,
  LICENSE, NOTICE and ATTRIBUTION files are left exactly as upstream wrote them.
- Bundle ids `ai.storyteller.*` / `io.github.billsecond.mailcraft` → `com.lyfesync.<id>`.
- Links to getartcraft.com and ArtCraft's Discord → https://lyfesynch.com.
- Every app icon → brand/icons. Upstream logo/trademark folders are deleted, as their licences require.
- Windows installer GUIDs regenerated, so a Lyfe Studio app never replaces a real Craft install.
- Built-in updaters point at `github.com/TheRevolutionists/<id>` releases. Lyfe Mail's updater
  has its signing keys emptied, so it never downloads anything until we add our own key.
- Each NOTICE gets a header saying it's a modified version by Lyfe Sync, not endorsed by upstream.

## Known gaps (outline stage)

- Program files are still named `wordcraft.exe`, `pdfcraft.exe` and so on inside each app folder.
  Start menu entries, window titles and installer names say Lyfe.
- Internal code names (crates `wordcraft-*`, settings keys, single-instance names) are unchanged.
  Lyfe Write may collide with a real WordCraft open on the same PC.
- Lyfe Mail's Microsoft 365 sign-in uses UCS Labs' Azure app registration. We need our own before release.
- Translations: the interface is English-only until the craft-i18n catalogs are rebranded too.
- No code signing yet. Windows SmartScreen will warn on first run.
- The launcher doesn't update itself yet. Download a newer LyfeStudioSetup.exe to update it.
- Some upstream docs and screenshots in the app repos still show the original Craft names.
