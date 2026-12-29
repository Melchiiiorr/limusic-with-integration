<div align="center">

<img src="../src-tauri/icons/icon.svg" alt="" width="112">

# Limusic, with integrations

**The ad-free YouTube Music client for Windows, plus Macro Deck support and handier playlists.**

<b>English</b> · <a href="README.fr.md">Français</a>

<a href="https://github.com/Melchiiiorr/limusic-with-integration/releases/latest"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows-a10935?style=for-the-badge" height="40"></a>

<img alt="Latest release" src="https://img.shields.io/github/v/release/Melchiiiorr/limusic-with-integration?style=flat-square&label=latest&color=a10935">
<img alt="GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-1881cc?style=flat-square">

</div>

> [!NOTE]
> Unofficial fork of [SimoHypers/limusic](https://github.com/SimoHypers/limusic), where Limusic itself is made. Something wrong here? Tell [this repository](https://github.com/Melchiiiorr/limusic-with-integration/issues), not them.

## What this fork adds

| | |
| --- | --- |
| **[Macro Deck support](#companion)** | Control Limusic from Macro Deck, and see the song playing there. |
| **[Playlist tags](#tags)** | See which playlists a song is already in, before adding it twice. |
| **[Quick selection](#select)** | Pick several songs, then move, copy or remove them at once. |
| **[Your own Liked Music](#liked)** | Give it a name, a description and a cover you like. |
| **[Movable layout](#layout)** | Put the search field, the sidebar and the player bar where you want. |
| **[One app on Windows](#windows)** | The same icon and identity, however Limusic was started. |

<img src="../assets/fork/layout-en.webp" alt="Limusic with the search field and the player bar on top, and the sidebar on the right">

<a id="companion"></a>

## Macro Deck support

Limusic answers like [YouTube Music Desktop App](https://github.com/ytmdesktop/ytmdesktop), so Macro Deck's integration for that app works with it: title, artist and cover, play, pause, skip, volume, and a Like button that stays in sync both ways.

It is off by default, only programs on your own computer can connect, and you approve each one. Turn it on in **Settings › Integrations**. Step by step: [docs/MACRO-DECK.md](../docs/MACRO-DECK.md) (in French).

<img src="../assets/fork/integrations-en.webp" alt="Macro Deck support">

<a id="tags"></a>

## Playlist tags

The playlists that hold the song playing are shown above its title. Click one to open it.

When you add a song, the playlists that already have it come first, marked **Already there**.

<table><tr>
<td width="50%"><img src="../assets/fork/tags-en.webp" alt="The song playing, with its playlists above the title"></td>
<td width="50%"><img src="../assets/fork/add-en.webp" alt="The add dialog, with the playlists that already have the song"></td>
</tr></table>

<a id="select"></a>

## Quick selection

| Do this | To |
| --- | --- |
| `Ctrl` + click | Pick a song |
| `Shift` + click | Pick everything in between |
| `Ctrl` + `A` | Pick the whole playlist |
| `Delete`, twice | Remove what is picked |
| `Esc` | Cancel |

**Move** takes songs off the playlist only once they are all in the other one.

<img src="../assets/fork/select-en.webp" alt="Quick selection">

<a id="liked"></a>

## Your own Liked Music

YouTube does not let anyone rename that playlist. Here you can, from its **⋮ › Customize** menu: name, description, and a JPEG, PNG, WebP or GIF cover that also colors the top of the page.

It stays on your computer, nothing is sent to YouTube, and one click brings the original back.

<table><tr>
<td width="55%"><img src="../assets/fork/liked-en.webp" alt="Your own Liked Music"></td>
<td width="45%"><img src="../assets/fork/likededit-en.webp" alt="The dialog to customize Liked Music"></td>
</tr></table>

<a id="layout"></a>

## Movable layout

In **Settings › Appearance › Layout**, click a piece of the small window to move it: search on Home or on the title bar, sidebar left or right, player bar at the bottom or the top. The picture at the top of this page shows all three moved.

<a id="windows"></a>

## One app on Windows

Started with Windows or from the taskbar, Limusic is now the same app, with one icon, so tools that look for it find it. The fork also has an icon of its own, to tell it from the official app.

## Install

1. Download the `-setup.exe` from the [latest release](https://github.com/Melchiiiorr/limusic-with-integration/releases/latest) and run it. Windows may warn you, because the installer has no paid certificate.
2. If Limusic is already installed, choose **Do not uninstall**.

It **replaces** the official app and keeps your account, settings and playlists. Make a backup first, in **Settings › Data & storage**. Later versions are offered inside the app. To go back, see [FORK.md](../FORK.md#installing-and-going-back).

Only Windows builds are made here. For Linux and macOS, use [the official app](https://github.com/SimoHypers/limusic/releases/latest).

## The rest is Limusic

Lyrics, karaoke, Listen Together, Discord, Last.fm and everything else come from the original project: read [its presentation](../README.md), and [support its author](https://ko-fi.com/simohypers) if you like it.

For developers: [FORK.md](../FORK.md) lists every change, [UPSTREAM.md](../UPSTREAM.md) says which version it follows. Licensed under [GPL-3.0](../LICENSE), like the original. Not affiliated with YouTube or Google.
