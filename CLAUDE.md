# Limusic, unofficial fork

Rust + Tauri 2 + SvelteKit 5. Read `CONTRIBUTING.md` before changing code, and `FORK.md` and
`UPSTREAM.md` before touching a file upstream has too.

## Rules

- Change as little as possible in upstream's files. New code goes in files of its own
  (`src-tauri/src/companion/`); existing files only get the hook. List every upstream file touched in `FORK.md`.
- Work on a branch, never on `master`. One commit per step.
- Never open a pull request or an issue on SimoHypers/limusic. Check `-R` on every `gh` command.
- Never ask for a key, a password or a token in chat. Never write one in the repository or a log.
- Never publish a release without asking first. The workflow only makes drafts.
- Never point an update, release or issue address at upstream, and never change the identifier
  `com.limusic.desktop`: it is the user's profile. `src-tauri/src/fork.rs` tests both.
- Say what was not tested, and what the user has to try themself.
- Code, comments and commits in English. Interface texts in English and French.
  Answer the user in simple French.
- Do not restyle the interface unless asked. shadcn-svelte components, HugeIcons only, theme colours.

## Companion server

- It behaves as YTMDesktop's: same routes, state shape, error codes, and limits never stricter.
  Reference: `src/main/integrations/companion-server/` in ytmdesktop/ytmdesktop.
- `127.0.0.1` only, `Host` checked, no CORS, off by default. Tokens are stored hashed only, and stay out
  of backups and the diagnostics report.
- Commands go through the functions the UI uses. An unknown rating is `-1`, never a guess.
- Some UI events are emitted while the queue is locked: a listener only pushes to the channel.

## Checks

All of them before a merge, with `ui/build` present (`pnpm build`) or the app does not compile:

```
cargo fmt --all --check
cargo test --all --locked
cd ui && pnpm check && pnpm test
node --experimental-strip-types scripts/fork/version.check.mjs
npm ci --prefix scripts/companion-e2e
cargo test -p limusic-app --lib official_client -- --ignored
```

On Windows, first follow `docs/BUILD-PLATFORMS.md` for libmpv, then:

- the folder's path has a space, which `RUSTFLAGS` cannot carry: use `CARGO_ENCODED_RUSTFLAGS`, with
  0x1f between `-L` and `native=<repo>\.libmpv`;
- set `STATIC_VCRUNTIME=true`, and put `.libmpv` on `PATH` to run tests or the app.

To run the app beside the installed one, without its data: build with
`TAURI_CONFIG={"identifier":"com.limusic.companiontest"}`, run `pnpm dev` in `ui/`, and start it with
`LIMUSIC_COMPANION_PORT=19863` if YTMDesktop holds 9863 (debug builds only).
