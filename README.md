# agent-desmume

agent-desmume is a command-line tool that controls a Nintendo DS emulator without a GUI. Agents and scripts use it to test DS ROMs, for example fan translations.

A daemon runs the emulator and keeps its state between commands. The CLI sends each command to the daemon through a Unix socket.

The emulator is DeSmuME 0.9.13, from a [fork of py-desmume](https://github.com/pakoito/py-desmume/tree/0.9.13-agent-desmume) that can load compressed savestates.

## Install

### 1. Install the daemon

`pip install` downloads the py-desmume fork and builds `libdesmume.so` from source with `meson` and `ninja`. **The first install takes approximately 9 minutes** on one core. Subsequent installs use the wheel cache.

```bash
# Build dependencies for DeSmuME (Debian / Ubuntu):
sudo apt install -y meson ninja-build pkg-config libsdl2-dev libpcap-dev \
  libglib2.0-dev zlib1g-dev libopenal-dev libsoundtouch-dev libagg-dev \
  python3-dev libgl1

git clone https://github.com/pakoito/agent-desmume.git
cd agent-desmume
python3 -m venv .venv
.venv/bin/pip install -e .
```

Add the daemon to a directory that is on your `$PATH`, for example `~/.local/bin`:

```bash
ln -s "$(pwd)/.venv/bin/agent-desmume-daemon" ~/.local/bin/agent-desmume-daemon
```

### 2. Install the CLI

There are two CLI clients. They have the same commands and use the same protocol. Install one of them.

| Client | Time for each command | Location |
|---|---|---|
| Rust (recommended) | 2–3 ms when the daemon runs | `cli-rs/` |
| Python | approximately 450 ms | `.venv/bin/agent-desmume` |

To install the Rust client:

```bash
cargo build --release --manifest-path cli-rs/Cargo.toml
ln -s "$(pwd)/cli-rs/target/release/agent-desmume" ~/.local/bin/agent-desmume
```

**After each `git pull`, build the Rust client again.** The binary contains the agent guide, so an old binary prints an old guide.

To install the Python client:

```bash
ln -s "$(pwd)/.venv/bin/agent-desmume" ~/.local/bin/agent-desmume
```

The Rust client starts `agent-desmume-daemon` from `$PATH`. To use a different daemon command, set `AGENT_DESMUME_DAEMON_CMD`.

### 3. Register the skill (optional)

If you register the skill, Claude Code can find the tool automatically:

```bash
mkdir -p ~/.claude/skills/agent-desmume
ln -s "$(pwd)/SKILL.md" ~/.claude/skills/agent-desmume/SKILL.md
```

## Usage

```bash
agent-desmume boot /path/to/game.nds
agent-desmume step 600                  # run 600 frames (approximately 10 seconds)
agent-desmume screenshot title.png      # both screens, 256×384 PNG
agent-desmume screenshot title.png --overlay   # add rulers that show touch coordinates
agent-desmume tap START                 # press, step, and release
agent-desmume touch 0.5 0.7             # touch the bottom screen at 50%, 70%
agent-desmume touch 128 96 --pixels     # touch at a pixel (0..255, 0..191)
agent-desmume untouch                   # release the touch screen
agent-desmume state save 1              # save the state to slot 1
agent-desmume read-string 0x021A8C40 --codec shift_jis
agent-desmume stop                      # stop the daemon
```

The first command starts the daemon. The daemon runs until you use `stop`. To get JSON output, add `--json` to a command.

### Guide for agents

The CLI contains its own usage guide. Agents must read it before they use the tool:

```bash
agent-desmume skills list              # list the guides
agent-desmume skills get core          # quick start, batch, workflows, NDS memory map, limitations
agent-desmume skills get reference     # every verb, argument, and error field
agent-desmume skills get core --full   # both guides in one output
```

The source files are [`core.md`](src/agent_desmume/skill_data/core.md) and [`reference.md`](src/agent_desmume/skill_data/reference.md). [`SKILL.md`](SKILL.md) is a stub that points to these commands.

## Features

- **Frames:** run an exact number of frames. The result is deterministic.
- **Screenshots:** save the top screen, the bottom screen, or both as PNG. `--overlay` adds rulers that show touch coordinates.
- **Input:** press buttons, touch the screen, and open or close the lid. Touch coordinates are normalized (0–1) or in pixels.
- **Savestates:** save and load states in slots or files.
- **Battery saves:** import `.sav`, `.dsv`, `.duc`, and `.dss` files, and export `.dsv` files. `boot` automatically loads `<rom-basename>.dsv` or `<rom-basename>.sav` from the ROM directory. It tries `.dsv` first.
- **Memory:** read and write DS memory. Read NUL-terminated strings with a codec that you select.
- **Registers:** read and write ARM9 and ARM7 registers.
- **Breakpoints and watchpoints:** stop `step` early when the CPU runs an address (`break add ADDR`), or reads or writes memory (`watch add ADDR --mode read|write`). Each hit records the PC, the THUMB flag, and the registers of the instruction that caused it.
- **Movies:** record and play DeSmuME movies for repeatable tests.
- **GPU layers:** show or hide each layer on each screen, for example to isolate text in a screenshot.
- **Sessions:** run more than one emulator at the same time with `--session NAME`.

## Limitations

- **Microphone:** the tool cannot send microphone input, so you cannot complete scenes that need it. The `mic on|off` command is only a stub. `libdesmume.so` does not export the microphone functions. To add them, you must patch DeSmuME in the py-desmume fork and build the wheel again.
- **Real-time playback:** the emulator runs only when you use `step`. You cannot watch a game at normal speed.
- **PC register:** a write to the PC does not change the next instruction. The value goes to `r15`, but the ARM core has already fetched `next_instruction`. To correct this, py-desmume must also expose `desmume_memory_set_next_instruction`.

For the full list, refer to [`core.md`](src/agent_desmume/skill_data/core.md).

## Architecture

```
agent-desmume CLI ─── Unix socket / NDJSON ──> agent-desmume-daemon (Python)
                                                       │
                                                       └── py-desmume (Cython)        ← pakoito/py-desmume fork
                                                              └── libdesmume.so       ← built locally from pakoito/desmume
```

`pyproject.toml` pins the py-desmume fork, and that fork pins the DeSmuME fork:

- [`pakoito/py-desmume@0.9.13-agent-desmume`](https://github.com/pakoito/py-desmume/tree/0.9.13-agent-desmume) contains the SkyTemple bindings. Its DeSmuME submodule points to the fork below.
- [`pakoito/desmume@0.9.13-agent-desmume`](https://github.com/pakoito/desmume/tree/0.9.13-agent-desmume) contains DeSmuME `release_0_9_13` with three patches:
  - `-D_GNU_SOURCE` in the interface meson build. This corrects `strdup` and `realpath` errors with modern glibc.
  - `-DHAVE_LIBZ` in the interface meson build. This lets the emulator read and write compressed savestates. The DeSmuME 0.9.13 GUI always writes compressed `.dst` files.
  - Three C exports from the SkyTemple fork: `desmume_close`, `desmume_backup_import_file`, and `desmume_backup_export_file`. The py-desmume Python wrapper needs them.

**Do not use the py-desmume 0.0.9 wheel from PyPI.** It contains DeSmuME 0.9.12 without `HAVE_LIBZ`, so it cannot load compressed savestates.

## Project layout

- `src/agent_desmume/daemon.py`: the daemon, a JSON server on a Unix socket. It also contains the `RichError` class and the functions that examine input files (`_inspect_rom_file`, `_inspect_savestate_file`, `_inspect_battery_file`, `_inspect_movie_file`, `_inspect_output_path`).
- `src/agent_desmume/cli.py`: the Python client.
- `cli-rs/`: the Rust client.
- `src/agent_desmume/skill_data/`: the agent guides that `skills get` prints. Python ships them as package data. Rust embeds them at build time.
- `SKILL.md`: the stub that points to `skills get core`.
- `pyproject.toml`: the entry points and the py-desmume dependency.

Each session keeps its socket, PID file, and `daemon.log` in `$XDG_RUNTIME_DIR/agent-desmume/<session>/`. If `$XDG_RUNTIME_DIR` is not set, the directory is `~/.cache/agent-desmume/<session>/`.

## License

GPL-3.0-or-later, because py-desmume is GPLv3+ and DeSmuME is GPLv2+. Refer to [`LICENSE`](LICENSE).

## Credits

- [DeSmuME](https://github.com/TASEmulators/desmume) is the emulator.
- [py-desmume](https://github.com/SkyTemple/py-desmume) supplies the Python bindings. The SkyTemple project maintains it.
