# Where this fork stands against upstream

Upstream: <https://github.com/SimoHypers/limusic>, branch `master`.

| Last upstream commit merged | Date | Version there |
| --- | --- | --- |
| `8848838312b8b0f3fc3707ef27dc2a2308276c90` | 2026-12-22 | 1.6.0-rc.5 |

Update this table in the merge itself. How to merge: [FORK.md](FORK.md#merging-from-upstream).

## Left out on purpose

| Upstream feature | Why |
| --- | --- |
| Offer to try the new native app, and handing launches to it (`native.rs`) | It would replace this fork with the official app, which has no companion server. |
| Beta channel | It pointed at upstream's releases. The switch is still in Settings, and reads this fork's only channel. |
| macOS, Linux, website and pull request workflows | Only a Windows installer is needed. The files are kept, the workflows are switched off on GitHub. |
| MSI installer | The updater uses the NSIS one, and WiX refuses this fork's version numbers. |

## Ahead

Upstream is rewriting the app without Tauri (`feat/gpui-native`, meant to be 2.0). None of this fork's
code will merge into that: the companion server is to be written again there if the new app does not
have one. Until then, do not merge a `master` that has become the native app.
