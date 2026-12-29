# This fork

Unofficial fork of [SimoHypers/limusic](https://github.com/SimoHypers/limusic), GPL-3.0 like upstream.
It adds a companion server compatible with [YouTube Music Desktop App](https://github.com/ytmdesktop/ytmdesktop)'s
API v1, so Macro Deck can drive Limusic, and it updates itself from this repository.

Problems go to this repository's issues, never upstream.

- Where it stands against upstream, and what was left out: [UPSTREAM.md](UPSTREAM.md)
- Trying it with Macro Deck: [docs/MACRO-DECK.md](docs/MACRO-DECK.md) (in French)

## Files only this fork has

They cannot conflict.

| Path | What |
| --- | --- |
| `src-tauri/src/companion/` | The server. Its `mod.rs` says what each file does. |
| `src-tauri/src/fork.rs` | Tests: no official update address, issue address or signing key is left. |
| `src-tauri/src/shell_identity.rs` | One app id, icon and set of shortcuts on Windows, however the app was started. |
| `src-tauri/fork-hooks.nsh` | The installer has Windows read the icon again. |
| `ui/src/lib/assets/favicon-dark.svg` | The icon on a dark theme. |
| `src-tauri/icons/icon.svg`, `small.png` | The icon's original, and its version for the tray. |
| `ui/src/lib/components/PlaylistTags.svelte` | The playlists that hold the song playing, above its title. |
| `ui/src/lib/components/LayoutSettings.svelte`, `TitlebarSearch.svelte` | Settings > Appearance > Layout, and the search field it can put on the titlebar. |
| `ui/src/lib/companion.svelte.ts` | The server's state, for the page. |
| `ui/src/lib/components/IntegrationsSettings.svelte`, `CompanionPrompt.svelte` | The settings tab and the approval prompt. |
| `.github/README.md`, `README.fr.md`, `assets/fork/` | The front page, in English and French, and its pictures. GitHub shows it before the root `README.md`, which stays upstream's. Keep both languages in step. |
| `scripts/companion-e2e/` | The official Socket.IO client against our server. |
| `scripts/fork/` | Version number and signature check for releases. |
| `.github/workflows/fork-release.yml`, `.github/actions/fork-windows-setup/` | The release workflow. |

## Upstream files this fork changes

If one conflicts, take upstream's version and redo the change in the last column.

| File | Why | To redo |
| --- | --- | --- |
| `src-tauri/Cargo.toml` | Socket.IO server | The `socketioxide` line and its comment, under `[dependencies]`. |
| `src-tauri/Cargo.toml` | Shortcuts (`shell_identity.rs`) | In the `windows` features: `Win32_Storage_EnhancedStorage`, `Win32_Storage_FileSystem`, `Win32_System_Com_StructuredStorage`, `Win32_System_Variant`, `Win32_UI_Shell_PropertiesSystem`. |
| `Cargo.lock` | Follows the server | Take upstream's, then `cargo check -p limusic-app`. |
| `src-tauri/src/lib.rs` | Plugs the server in | `mod companion;`, `#[cfg(test)] mod fork;`, `companion::init(&handle);` in `setup` once `AppState` is managed, and the five `companion::companion_*` commands in `generate_handler!`. |
| `src-tauri/src/lib.rs` | One identity on Windows | `mod shell_identity;`, `shell_identity::init();` at the top of `run`, `shell_identity::log();` after `init_logging`. All three for Windows only. |
| `src-tauri/src/commands.rs` | Changes no event announces | `companion::notify(&state.app, Change::State)` at the end of `write_rating`, `playlist_created` in `create_playlist`, `playlist_deleted` in `delete_playlist`. |
| `src-tauri/src/commands.rs` | A fresher playlist index when asked | `max_age_secs` in `sync_playlist_index`. |
| `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` | Liked Music under the user's own name, description and cover (`src-tauri/src/liked.rs`) | `liked::rename` in `get_library`, `liked::dress` in `get_playlist`, `liked::edit` in `edit_playlist_details`, no upload for it in `sync_cover` and `clear_cover_on_youtube`, WebP and GIF allowed in `store_cover`. |
| `src-tauri/src/commands.rs` | Updates | `release_notes` and `BETA_MANIFEST` point here, at `releases/latest`. |
| `src-tauri/src/hotkeys.rs` | The server likes like the hotkey does | `toggle_liked_music` is `pub(crate)`. |
| `src-tauri/src/native.rs` | No official native app | `MANIFEST` points here; `const HANDOFF: bool = false` makes `key()` answer `None` and `hand_over()` return. |
| `src-tauri/tauri.conf.json` | Updates | `plugins.updater.endpoints` and `pubkey`. Never the `identifier`: it is the user's profile. |
| `ui/src/lib/updater.svelte.ts` | Updates | `RELEASES_URL`. |
| `ui/src/lib/components/SettingsDialog.svelte` | The tab, the issue address, the notice | The `integrations` entry in `TABS` and its branch, the two imports, the address in `openBugForm`, `fork_notice` in About. |
| `ui/src/lib/settings-search.ts` | The tab is searchable | `'integrations'` in `SettingsTab`, and its two entries in `TABLE`. |
| `ui/src/routes/+layout.svelte` | The approval prompt | The import and `<CompanionPrompt />`, beside `<LinkSharePrompt />`. |
| `ui/src/lib/player.svelte.ts`, `api.ts` | Songs added from elsewhere are noticed | `refreshSavedIndex` in place of the plain `syncPlaylistIndex` call in `loadSavedIndex`, and its `crawl?.edits.push` in `noteSavedIn` and `noteUnsavedFrom`. |
| `ui/src/lib/components/AddToPlaylist.svelte` | Says which playlists already have the song | `holds`, `first` and the sort, the line under the title, the two headings, the badge, Enter skipping those that have it. |
| `ui/src/lib/components/PlayerBar.svelte`, `NowPlaying.svelte`, `TheaterMode.svelte` | Playlist tags | `<PlaylistTags>` above the title, and 2rem more under the picture in the last two (`under`, `titleRoom`). |
| `ui/src/lib/player.svelte.ts`, `ui/src/lib/components/AddToPlaylist.svelte`, `NewPlaylistDialog.svelte` | Moving songs to another playlist | `TrackMove`, `ui.addMove` and its `finish`; `addSongsToPlaylist` and `addSongsToPlaylists` answer whether all are in. |
| `ui/src/routes/playlist/[id]/+page.svelte`, `ui/src/lib/components/EditPlaylistDialog.svelte` | Customize Liked Music | The menu entry and dialog for `isLiked`, its thumb kept out of the backdrop, `liked` and `reset` in the dialog. |
| `ui/src/routes/playlist/[id]/+page.svelte`, `ui/src/lib/components/TrackSelectionBar.svelte`, `TrackSelectButton.svelte`, `TrackRow.svelte` | Quicker selection | `moveSelected`, `onMove`, `onWindowKey`, the buttons' labels, Ctrl or Shift on a row's click. |
| `ui/src/routes/+layout.svelte`, `ui/src/lib/components/NowPlaying.svelte`, `LyricsPanel.svelte` | Moving the sidebar and the player bar | The page and the views over it are in a box of their own beside the sidebar, so the last two start at `left-0` instead of the sidebar's width. `flex-row-reverse`, `playerTop`. |
| `ui/src/lib/components/Sidebar.svelte`, `Titlebar.svelte`, `HomeHero.svelte` | The same, and the search field | `right` for the border, the collapse arrow and the active mark; `layoutSearch` around the name on the titlebar and around Home's field. |
| `ui/src/lib/theme.svelte.ts`, `settings-search.ts`, `ui/src/lib/components/AppearanceSettings.svelte` | The layout setting | `layoutSearch`, `layoutSidebar`, `layoutPlayer`, their three checks in `initTheme`, the `layout` section, `<LayoutSettings />`. |
| `ui/src/lib/theme.svelte.ts`, `settings-search.ts`, `ui/src/lib/components/AppearanceSettings.svelte` | The playlist tags' setting | `playlistTags`, after `playerAlbum` everywhere. |
| `ui/src/lib/locales/en.json`, `fr.json` | Texts | `add_playlist.others` and `in_none`, `settings.themes.playlist_tags` and `_hint`, `settings.layout`, `settings.sections.layout`, `selection.start` to `remove_short`, `settings.integrations`, `settings.tabs.integrations` and `_hint`, `settings.about.fork_notice`. |
| `src-tauri/icons/*` | The fork's icon | Keep ours, never merge these. See "Icons". |
| `src-tauri/tauri.windows.conf.json` | The installer's icon and hook | `bundle.windows.nsis.installerIcon` and `installerHooks`. |
| `src-tauri/src/appicon.rs` | The tray icon | `bundled` reads `icons/small.png`. |
| `src-tauri/src/discord.rs` | The badge on the Discord card | `BADGE_URL` points here. |
| `ui/src/lib/assets/favicon.svg` | The fork's icon | Keep ours. |
| `ui/src/lib/appicon.svelte.ts` | Black icon on a light theme, white on a dark one | `picked`, and `appIcon` as a getter over `mode.current`. |
| `ui/src/lib/components/LogoMark.svelte`, `LimusicLoader.svelte`, `ui/src/lib/recapcard.ts` | The one-colour logo | `BARS` in place of `RIND` and `NOTE`. |
| `crates/player/src/lib.rs` | A second skip as a fade starts cut instead of fading, and failed upstream's own test on GitHub | The `pending` lock at the top of `wants_manual_fade`. Drop it if upstream fixes it. |
| `README.md` | Says it is a fork | The notice at the top. |

### Icons

Five bars in `src-tauri/icons/icon.svg`, for large sizes. Three wider bars under 48 px, where five blur:
`ui/src/lib/assets/favicon.svg` (black) and `favicon-dark.svg` (white, on a dark theme). Windows, the
installer and the tray are always black.

After changing `icon.svg`, copy over `src-tauri/icons/` the files that exist there, not the Android and
iOS ones, from:

```
npx --yes @tauri-apps/cli@2.11.5 icon src-tauri/icons/icon.svg -o <a temporary folder>
```

`small.png` is the `128x128@2x.png` the same command makes from `favicon.svg`. `icon.ico` and the PNGs
from 32 to 256 px are the owner's own drawing: the 16, 24 and 32 px ones have three bars. In `icon.ico`
the 32 px image must come first: Tauri makes the window's icon from the first one.

Left as they are, on purpose: links to upstream in the credits, Discord and Ko-fi buttons, the address
of the repository in the User-Agent sent to lyrics services and ListenBrainz (the version in it ends in
`.fork.N`), and the pinned libmpv download, which upstream hosts and whose SHA-256 is checked.
`scripts/release.sh` and `scripts/announce.sh` are upstream's: do not run them.

## Merging from upstream

```
git fetch upstream
git switch -c sync/upstream master
git merge upstream/master
```

Then settle conflicts with the table above, update `UPSTREAM.md`, and run every check in `CLAUDE.md`.
Compare two files by hand each time, nothing merges them: `.github/workflows/windows-release.yml` and
`fork-release.yml` (with its action). A new libmpv, Tauri CLI or build step there has to be copied here.

```
git diff <last merged commit> upstream/master -- .github/workflows/windows-release.yml
```

Leave the version lines as upstream has them. Look also at new UI events: `EVENTS` in `companion/mod.rs`
lists the ones after which the state is sent again.

## Versions

Upstream's version, then this fork's number, which is the workflow's run number:
`1.6.0-rc.5.fork.7`, and `1.6.0-release.fork.8` once upstream is on a plain 1.6.0. Not `1.6.0-fork.8`:
`fork` sorts before `rc`, so the updater would take it for older. `scripts/fork/set-version.mjs` writes it
at build time and nothing commits it.

Installed copies only ever move up. To undo a bad release, publish a newer one built from the older code.

## Releasing

1. GitHub > Actions > *Fork release (Windows)* > Run workflow, on `master`.
2. It runs the tests and builds the signed installer. If both pass, it leaves a **draft** release.
3. Install the draft's `-setup.exe` and try it.
4. Write the notes and publish the draft. From then on, installed copies are offered it.

### Once, on GitHub

- Actions tab: enable workflows (GitHub switches them off on a fork).
- Settings > General > Features: tick Issues, for the *Report a problem* button in the app.
- Switch off the workflows that are not used:

```
gh workflow disable website.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable pr-gate.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable stream-health.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable mac-retry.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable macos-release.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable linux-release.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable windows-release.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable karaoke-macos.yml -R Melchiiiorr/limusic-with-integration
gh workflow disable karaoke-gpu-linux.yml -R Melchiiiorr/limusic-with-integration
```

`checks.yml` can stay on: it runs the tests on every push to `master`.

### Signing key

Installed copies only accept an update signed with this fork's private key. Its owner makes it, on their
own computer. It asks for a password:

```
npx --yes @tauri-apps/cli@2.11.5 signer generate -w "$HOME\.tauri\limusic-fork.key"
```

The private key goes in the repository's secrets, never in the repository, a chat or a log:

```
Get-Content -Raw "$HOME\.tauri\limusic-fork.key" | gh secret set TAURI_SIGNING_PRIVATE_KEY -R Melchiiiorr/limusic-with-integration
gh secret set TAURI_SIGNING_PRIVATE_KEY_PASSWORD -R Melchiiiorr/limusic-with-integration
```

The content of `limusic-fork.key.pub`, which is public, goes in `plugins.updater.pubkey` in
`src-tauri/tauri.conf.json`.

**Keep a copy of the key file and its password somewhere safe.** Without them no installed copy can be
updated again: every one has to be installed anew by hand.

`LASTFM_API_KEY` and `LASTFM_API_SECRET` are optional. Without them the app is built without Last.fm.

## Installing, and going back

The installer replaces the official app and keeps its profile, `%APPDATA%\com.limusic.desktop`. Back it up
first. From 1.6.0 on that is Settings > Data & storage. 1.5.0 has no backup, so quit Limusic (from its tray
icon too) and copy the folder:

```
Copy-Item -Recurse "$env:APPDATA\com.limusic.desktop" "$HOME\Documents\limusic-backup"
```

To go back, uninstall without ticking the box that deletes the app's data, then install the official
version from <https://github.com/SimoHypers/limusic/releases>. If it is older and does not start well on
the profile, put the backup back.
