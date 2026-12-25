---
name: agent-desmume
description: Drive a headless Nintendo DS emulator (DeSmuME) from the shell — boot ROMs, step frames, screenshot (with optional touch-coord ruler overlay), press buttons, touch the bottom screen at normalized 0-1 coords or integer pixel coords, save/load states, read/poke main RAM, read NUL-terminated strings with arbitrary codecs, inspect/write CPU registers, set code breakpoints and memory watchpoints (step halts early on hit), import/export battery saves, record/play TAS movies, toggle individual GPU layers. Use when testing or validating NDS ROMs (especially fan translations) without the GUI emulator. The tool is `agent-desmume`; an auto-spawned daemon persists emulator state across invocations.
---

# agent-desmume — headless Nintendo DS emulator control

A persistent-daemon CLI that wraps DeSmuME (via `py-desmume`) so an agent can drive a Nintendo DS ROM without a window manager. Each CLI call is a one-shot request; the daemon process owns the live emulator state between calls.

## Start here

This file is a stub, not the usage guide. Before you run any other `agent-desmume` command, load the guide from the CLI:

```bash
agent-desmume skills get core          # start here: quick start, batch, workflows, memory map, limitations
agent-desmume skills get reference     # every verb, argument, and error field
agent-desmume skills get core --full   # both guides in one output
```

These commands do not start the daemon. If `skills` is an unrecognized subcommand, the installed client is too old: build it again (see Installation). Until then, read `src/agent_desmume/skill_data/core.md` in the repo.

## When to use

- Manually testing a fan translation ROM is too slow; you want an agent to navigate menus and capture screenshots.
- You need to dump or scan main RAM during gameplay (e.g. find where a Japanese string sits so you can re-poke a translated version).
- You want reproducible regression tests: savestate at a known scene, replay inputs, diff screenshots.
- You're hunting for crashes during specific input sequences.

**Don't** use it for: realtime gameplay, audio testing (audio is muted), microphone-required scenes (not yet supported — see Limitations in the core guide).

## Installation

`pip install` compiles a patched DeSmuME 0.9.13 `libdesmume.so` from source (the PyPI py-desmume 0.0.9 wheel ships 0.9.12 without zlib support, which can't load compressed `.dst` files made by the standalone GUI). First install takes ~9 minutes.

```bash
# Build deps for DeSmuME (Debian / Ubuntu):
sudo apt install -y meson ninja-build pkg-config libsdl2-dev libpcap-dev \
  libglib2.0-dev zlib1g-dev libopenal-dev libsoundtouch-dev libagg-dev \
  python3-dev libgl1

git clone https://github.com/pakoito/agent-desmume.git
cd agent-desmume
python3 -m venv .venv
.venv/bin/pip install -e .
```

Two binaries land in `.venv/bin/` (`agent-desmume`, `agent-desmume-daemon`). The CLI client is also available as a much faster Rust binary at `cli-rs/`. Recommended layout:

```bash
# Daemon (Python) on PATH:
ln -s "$(pwd)/.venv/bin/agent-desmume-daemon" ~/.local/bin/agent-desmume-daemon

# CLI client — pick one:
#   (a) Rust build, ~2–3 ms warm per call (~50× faster than the Python CLI):
cargo build --release --manifest-path cli-rs/Cargo.toml
ln -s "$(pwd)/cli-rs/target/release/agent-desmume" ~/.local/bin/agent-desmume
#   (b) Python fallback, ~125–450 ms per call:
# ln -s "$(pwd)/.venv/bin/agent-desmume" ~/.local/bin/agent-desmume
```

Both clients speak the same Unix-socket JSON protocol; pick one symlink. The daemon stays Python in either case.

Optional: register the agent skill with Claude Code so agents discover it automatically.
```bash
mkdir -p ~/.claude/skills/agent-desmume
ln -s "$(pwd)/SKILL.md" ~/.claude/skills/agent-desmume/SKILL.md
```

**After each `git pull`, build the Rust client again.** The guide is embedded in the binary, so an old binary prints an old guide.
