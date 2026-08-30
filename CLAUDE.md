# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## What this is

Fastpotify is a native Spotify client in Rust: [egui](https://github.com/emilk/egui)
for the interface, [librespot](https://github.com/librespot-org/librespot) for
playback, the Spotify Web API for everything else. It runs on Linux, macOS, and
Windows. There is no browser engine in the process, and adding one would defeat
the point of the project.

## Commands

The toolchain is pinned in `rust-toolchain.toml` (1.98.0). Do not bump it
casually: an upgrade changes rustfmt and clippy output, so the version bump and
the resulting formatting or lint churn belong in one commit.

```bash
cargo build                      # debug build
cargo run                        # run it
cargo test                       # all tests
cargo test <name>                # one test, e.g. cargo test jump_back_in_resolves_what_it_can
cargo test --features demo       # what CI runs; needed for the headless render test
cargo fmt --all --check          # CI fails on any diff
cargo clippy --all-targets --features demo -- -D warnings   # CI treats warnings as errors
```

Run all three of `fmt --check`, `clippy`, and `test --features demo` before
pushing; `.github/workflows/ci.yml` runs exactly those, on Ubuntu, macOS, and
Windows.

Linux needs the GUI and audio development packages before anything builds:

```bash
sudo apt install libasound2-dev libpulse-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev
```

`nix develop` provides all of it along with the pinned toolchain.

### The demo feature

`--features demo` fills the app with sample data and never touches the network.
It carries the headless render test and the screenshot flags:

```bash
cargo run --features demo -- --demo --demo-page home
cargo run --features demo -- --demo-shot out.png --demo-page playlist:pl1 --demo-shot-delay 4
```

`--demo-show` takes a comma-separated list: `queue`, `devices`, `shortcuts`,
`create`, `light`, `lyrics`, `scripts`, `faster`.

Sample data lives in `src/demo.rs::populate`. **When you add a surface, give the
demo data something to show in it** — otherwise `every_surface_renders_headless`
lays out an empty section and proves nothing. `demo::test_app` and
`demo::discard` build and tear down an isolated `App` for tests.

Rendering the app is the fastest way to check visual work. On a machine with no
display, `xvfb-run` plus `LIBGL_ALWAYS_SOFTWARE=1` is enough for `--demo-shot`.

## Architecture

### The two sides, and the channel between them

`src/backend.rs` is the whole story: **egui runs on the main thread and must
never block.** A dedicated tokio runtime hosts the librespot engine, the Web API
client, sign-in, and artwork fetching. The two sides talk over channels, and
every event from the backend calls `request_repaint` so the app stays
event-driven and idle when nothing is happening.

Anything that waits — a network call, a file read, decoding audio — belongs on
the backend side. If you find yourself wanting to block in `src/ui/`, you want a
message to the backend instead.

### State and the action loop

`src/app.rs` holds `App`, the long-lived application state. It outlives any
window: closing to the tray destroys the window, and the loop in `main.rs`
builds a new one around the same `App`.

Views never mutate state directly. They push an `Action` (`src/model.rs`) onto
`app.actions`, and `App::apply_actions` drains the queue after the frame is laid
out — applying an action may push more, and the loop runs until it is empty.
This keeps `&mut App` out of the middle of a layout pass.

`Loadable<T>` (`NotLoaded` / `Loading` / `Loaded` / `Failed`) is how every
fetched thing is modelled. Views are expected to draw all four states; the
spinners and error rows in `src/ui/widgets.rs` exist for that.

### Layout

`src/ui/mod.rs::show` is the window: player bar at the bottom, sidebar on the
left, optional queue and lyrics panels on the right, everything else in the
central panel. Each page is a module under `src/ui/`.

### Colour

Everything colour-related goes through `Palette` in `src/theme.rs` — never
hard-code a `Color32` in a view. The palette is rebuilt in `App::apply_theme`
whenever the light/dark choice, the system accent, or translucency changes, and
that is the only place it is assigned.

- `Palette::with_accent` takes an accent from outside the app; on macOS
  `src/system_accent.rs` reads `NSColor.controlAccentColor`, re-read once a
  second so a change in System Settings shows up without a restart.
- `Palette::translucent` drops alpha on the window and sidebar fills only.
  Anything carrying text stays solid. `ui::blend` preserves the base's alpha
  for the same reason — a translucent window must survive being tinted by
  album art.

### Platform code

Platform differences are handled by swapping a module, not by branching inside
one — see the `#[path = ...]` module aliases in `src/lib.rs`: `mpris.rs` on
Linux, `media_native.rs` elsewhere; `tray.rs` on Linux, `tray_native.rs`
elsewhere. macOS additionally has `mac_menu.rs` (the application menu) and
`system_accent.rs`.

**macOS code cannot be compiled from Linux** — the dependency graph needs an
Apple cross-toolchain. To check AppKit API usage without a Mac, copy the
function into a scratch crate that depends only on the relevant crate, copy
`rust-toolchain.toml` next to it, and run
`cargo check --target aarch64-apple-darwin`. That catches signature and feature
mistakes; it does not prove the code behaves correctly at runtime. Say so when
reporting work that has only been checked this way.

## Conventions

Match the surrounding code. A few things are consistent throughout and easy to
get wrong:

- **British spelling** in prose and identifiers: `normalisation`, `colour`,
  `honours`.
- **Comments explain why, not what.** The codebase is unusually well commented,
  and every comment earns its place by explaining a decision, a platform quirk,
  or a constraint that is not visible in the code. Do not add comments that
  restate the line below them.
- **Commit subjects are short imperative sentences** describing the behaviour,
  not the patch: "Show who added each song to a shared playlist", "Resume what
  was playing at the next launch". The body explains what was wrong before and
  why this is the fix.
- Settings are one readable JSON file (`src/settings.rs`); a new preference
  needs a field, a default, a Settings row in `src/ui/settings.rs`, and a line
  in `docs/_reference/settings-and-files.md`.

## Documentation

`README.md` and the Jekyll site in `docs/` are part of the deliverable, not an
afterthought. A user-visible change updates the relevant ones:
`docs/_guide/using-fastpotify.md` for behaviour, and
`docs/_reference/settings-and-files.md` for any new setting or file.
