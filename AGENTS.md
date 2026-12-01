# Relics

Relics is an unofficial Silo client for Linux, with extras for Omarchy. The library window uses GPUI and gpui-omarchy. libmpv plays video in its own window.

## Builds

A full GPUI build takes every core it can get and about 16 GB of disk per target dir, and other agents share the machine.

- Run every cargo command as `CARGO_TARGET_DIR=$HOME/.cache/relics-target taskset -c 0-3 nice -n 19 cargo ... -j 4`. The shared target dir also applies in a worktree, so a new worktree rebuilds only the app crate.
- Run one cargo command at a time, and one implementer agent at a time.
- Clean up before your final reply of the task:
  1. Stop each rig that you started, as `docs/rig.md` says.
  2. Delete `target/` in the worktree, if a cargo command ran without `CARGO_TARGET_DIR`.
  3. If `du -sh ~/.cache/relics-target` shows more than 30 GB and `pgrep -x cargo` finds no build, delete `~/.cache/relics-target`.

## Live runs

To run the real app against a fake Silo server, change the Server, and take screenshots, follow `docs/rig.md`.

## Silo API

Before you add or change a Silo call, update the Silo pin, or work on a `silo-drift` issue, read `docs/silo-upstream.md`.

## Pull requests

To show screenshots or recordings in a pull request: if brrbin is on `PATH`, run `brrbin publish --help` and follow it. If it exits with code 4, stop and ask the user to run `brrbin login`. If brrbin is not installed, or it exits with code 6, attach the screenshots to the pull request. Mask each token in every capture. A brrbin Evidence is private to the maintainers, so publish it without a review by the user. A screenshot that you attach to the pull request is public, because the repo is public. Also mask the Silo server address in it, and show it to the user before you attach it.

## Agent skills

### Issue tracker

Issues live in GitHub Issues on s0up4200/relics. Use the `gh` CLI. See `docs/agents/issue-tracker.md`.

### Triage labels

The repo uses the six default triage labels. Each label has the same name as its role. See `docs/agents/triage-labels.md`.

### Domain docs

The repo has a single context, with `GLOSSARY.md` and `docs/adr/` at the root. See `docs/agents/domain.md`.

## Rules and their checks

Each rule for agents in this repo, with what enforces it. "Nothing" means that only this file holds the rule, so a break of it is a repeat that needs a check.

| Rule | What enforces it |
| --- | --- |
| Rust code is formatted with rustfmt. | `cargo fmt --check` in CI. |
| Each `unsafe` block and `unsafe impl` has a `// SAFETY:` comment. | `undocumented_unsafe_blocks` in `Cargo.toml`, an error under `cargo clippy -- -D warnings` in CI. |
| Only `src/mpv.rs` uses libmpv. Other code plays through `player::Media`. | `disallowed-types` in `clippy.toml`. |
| Each image loads through the artwork cache of `src/artwork.rs`. | `disallowed-methods` on `gpui::img` in `clippy.toml`. |
| Only `Client::live_updates` in `src/api/live.rs` opens the events socket. | `disallowed-types` and `disallowed-methods` in `clippy.toml`. |
| A PR title starts with a type, such as `fix:` or `feat(player):`. | `.github/workflows/pr-title.yml`. |
| The rig runs only in a Hyprland session where no person works, such as on agent-box. | The rig window opens only with the options of `bench::Bench`, and `Bench::find` exits when a monitor is a real screen (`examples/rig.rs`). |
| The rig never reads or writes the real keyring or app state. | `examples/rig.rs` turns off the keyring, starts from a fresh state, and saves it only in the scratch directory that it gets. Nothing checks that the directory is new. |
| Keys reach the rig only through `POST /rig/key`, never through `hyprctl`, `wtype`, or `ydotool`. | Nothing stops a script. The rig refuses the desktop of a person, so no rig window is there to get a key. |
| Read `docs/silo-upstream.md` before a change to a Silo call or to the Silo pin. | Nothing on the pull request. Each Monday, `.github/workflows/silo-drift.yml` updates an issue when the Silo API moved past the pin. |
| Cargo runs on 4 cores with the shared target dir, one command at a time, and each task cleans up. One implementer agent runs at a time. | Nothing. See Builds. |
| Each capture on GitHub has every token and the Silo server address masked. | Nothing. See Pull requests. |
| A page that replaces its list keeps the focus on the same item, through `src/selection.rs`. | Each page that reloads a list uses it, and each Settings row is keyed by its item. Nothing makes a new page use it. |
| A response applies only to the Profile that sent the request. | Each `Client` acts for one Profile that never changes. `Client::open_profile` makes the client of another Profile. |
