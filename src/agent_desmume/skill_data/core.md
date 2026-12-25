# agent-desmume core guide

A persistent-daemon CLI that wraps DeSmuME (via `py-desmume`) so an agent can drive a Nintendo DS ROM without a window manager. Each CLI call is a one-shot request; the daemon process owns the live emulator state between calls.

This guide has the main workflows. For every verb, argument, and error field, run `agent-desmume skills get reference`. Read it before you use registers, breakpoints, watchpoints, battery saves, movies, or GPU layers.

## Quick start

```bash
agent-desmume boot /path/to/game.nds       # load ROM (auto-spawns daemon)
agent-desmume step 180                     # advance ~3 seconds of frames
agent-desmume screenshot shot.png          # PNG of both screens stacked (256x384)
agent-desmume screenshot top.png  --screen top      # top only  (256x192)
agent-desmume screenshot bot.png  --screen bottom   # bottom (touchable) only
agent-desmume screenshot shot.png --overlay         # add touch-coord rulers (see the tap workflow)
agent-desmume tap START                    # press + step a few frames + release
agent-desmume touch 0.5 0.7                # touch bottom screen at normalized (50%, 70%)
agent-desmume touch 128 96 --pixels        # … or by integer pixel (0..255 x 0..191)
agent-desmume untouch
agent-desmume stop                         # shut down the daemon
```

Add `--json` to any command to get the machine-readable response.

## Sequences: prefer `batch`

For anything that fires 2+ verbs in a row (menu navigation, "press → wait → screenshot", state-restore-then-poke), use `agent-desmume batch -` and feed the steps as one JSON payload on stdin. The daemon executes them under a single lock, returns one response with per-step results, and you pay just one socket round trip.

```bash
agent-desmume batch - <<'EOF'
[
  {"verb": "state_load",  "args": {"slot": 1}},
  {"verb": "press",       "args": {"key": "A"}},
  {"verb": "step",        "args": {"n": 4}},
  {"verb": "release",     "args": {"key": "A"}},
  {"verb": "step",        "args": {"n": 60}},
  {"verb": "screenshot",  "args": {"path": "/tmp/after.png", "screen": "bottom"}}
]
EOF
```

The same six verbs as six individual CLI calls take 6× the per-call startup. Even with the fast Rust CLI (~3 ms warm), batch is still the right pattern for sequences — one acquired lock, atomic ordering, deterministic timing between steps. The payload is a JSON array of `{verb, args}` objects. `batch FILE` reads it from a file, and `batch -` reads it from stdin.

## Common workflows

### "Get past the splash and capture the title screen"
```bash
agent-desmume boot game.nds
agent-desmume step 600           # ~10s; long enough for most splashes
agent-desmume screenshot title.png
```

### "Tap a UI element you can only see in a screenshot"
```bash
agent-desmume screenshot menu.png --screen bottom --overlay
# Open menu.png. The rulers (all 4 sides) are touch coords. Read off the pixel
# coords of whatever you want to tap (e.g. an "OK" button at ~x=210, y=170).
agent-desmume touch 210 170 --pixels
agent-desmume screenshot aim.png --screen bottom --overlay   # magenta dot shows the contact point
agent-desmume step 5
agent-desmume untouch
agent-desmume step 30
agent-desmume screenshot after.png --screen bottom --overlay
# Cross-check both shots — the dot in aim.png tells you whether you hit the
# button you meant to before the game responds in after.png.
```

### "Navigate a menu"
```bash
agent-desmume boot game.nds
agent-desmume step 600
agent-desmume tap START          # advance from title
agent-desmume step 120
agent-desmume tap DOWN; agent-desmume tap DOWN; agent-desmume tap A    # pick 3rd menu item
agent-desmume step 180
agent-desmume screenshot menu_result.png
```

### "Snapshot before a hard scene, replay variants"
```bash
agent-desmume state save-file checkpoint.dst   # save the moment before the boss
agent-desmume tap A; agent-desmume step 120; agent-desmume screenshot variant_a.png
agent-desmume state load-file checkpoint.dst   # rewind
agent-desmume tap B; agent-desmume step 120; agent-desmume screenshot variant_b.png
```

### "Find a string in main RAM"

There's no `scan` verb yet — fall back to dumping a range and grepping locally:
```bash
agent-desmume --json read-mem 0x02000000 0x100000 \
  | python3 -c "import sys,json; d=json.load(sys.stdin)['result']; \
                open('/tmp/wram.bin','wb').write(bytes.fromhex(d['hex']))"
# Then search the dump with whatever encoding the game uses
strings -e l /tmp/wram.bin | head     # UTF-16-LE
strings        /tmp/wram.bin | head   # ASCII
# For Shift-JIS:
iconv -f shift_jis -t utf-8 /tmp/wram.bin 2>/dev/null | strings | head
```

Once you have an address, read it directly:
```bash
agent-desmume --json read-string 0x021A8C40 --codec shift_jis --max 128
```

### "Find where the game writes a known field" (watchpoint workflow)

Say you discovered that the player's HP byte lives at `0x021A0C40`. To find the code that decrements it:
```bash
agent-desmume state save-file before_hit.dst         # baseline
agent-desmume watch add 0x021A0C40 --mode write
# do whatever causes HP to drop (touch the enemy, etc.)
agent-desmume --json step 600                         # halts after the frame with the write
# Read "hits" in this response: hits[].pc = the code that wrote it.
# Do not use `regs read` for this. The CPU has already run to the end of the frame.
agent-desmume watch clear-all
```

### "Set a code breakpoint at a known routine"
```bash
agent-desmume break add 0x022F8818                    # the routine you want to inspect
agent-desmume --json step 600                         # halts after the frame with the hit
# Read "hits" in this response: hits[].regs = the registers at the breakpoint.
# `regs read` and `read-mem` show the state at the end of the frame, not at the hit.
agent-desmume --json read-mem 0x0210A000 64
agent-desmume break clear 0x022F8818
```

### "Bring in a real save file"
```bash
agent-desmume boot game.nds
agent-desmume backup import my_save.dsv               # auto-resets after import
agent-desmume step 300                                # let it boot to the post-load state
agent-desmume screenshot loaded.png
```

### "Record a TAS for regression"
```bash
agent-desmume boot game.nds
agent-desmume movie record /tmp/run.dsm --author paco
# … drive the agent through the scene …
agent-desmume movie stop
# Later, replay deterministically:
agent-desmume boot game.nds
agent-desmume movie play /tmp/run.dsm
agent-desmume step 1800
agent-desmume screenshot result.png
```

### "Isolate the text layer for cleaner screenshots"
```bash
# Disable BG0..BG2 + OBJ on the top screen, leaving only BG3 (often where dialogue lives):
for i in 0 1 2 4; do agent-desmume gpu layer main $i off; done
agent-desmume step 1
agent-desmume screenshot text_only.png --screen top
# Restore:
for i in 0 1 2 4; do agent-desmume gpu layer main $i on; done
```

### "Spawn two sessions in parallel"
```bash
agent-desmume --session a boot game-jp.nds
agent-desmume --session b boot game-en.nds
agent-desmume --session a step 600; agent-desmume --session a screenshot a.png
agent-desmume --session b step 600; agent-desmume --session b screenshot b.png
```

## NDS memory map cheat sheet

| Region | Address | Size | Notes |
|---|---|---|---|
| Main RAM | `0x02000000`–`0x023FFFFF` | 4 MB | Where game state, dialogue buffers, NPCs live. Most translation-relevant data is here. |
| Shared WRAM | `0x03000000`–`0x03007FFF` | 32 KB | ARM7/ARM9 IPC scratch. |
| ARM9 I/O | `0x04000000`+ | — | Hardware registers (GPU, IPC, DMA, timers). |
| Palette RAM | `0x05000000`–`0x050007FF` | 2 KB | BG + OBJ palettes. |
| VRAM | `0x06000000`–`0x06FFFFFF` | up to 656 KB | Tile / framebuffer storage. |
| OAM | `0x07000000`–`0x070007FF` | 2 KB | Sprite attributes. |
| Cart ROM | `0x08000000`+ | — | Slot-2 (GBA) — usually unmapped for DS-only carts. |

For fan translations, scan **main RAM** (`0x02000000`–`0x023FFFFF`) for the text encoding the ROM uses (usually Shift-JIS, sometimes a custom table, occasionally UTF-16-LE).

## Limitations

- **Microphone**: not exposed. The `mic` verb is only a stub. Mic-required scenes ("blow into the mic" puzzles) cannot be passed. Adding it would mean a fourth patch in [`pakoito/desmume`](https://github.com/pakoito/desmume/tree/0.9.13-agent-desmume) exposing `desmume_input_mic_*` symbols, plus matching ctypes glue in the py-desmume fork.
- **Real-time / 60fps playback**: not built in. Each `step` is synchronous frame stepping — fine for agent control, not for a human watching. Build a separate viewer if you need that.
- **Jump-to-PC** (`regs write … pc=0x…`): writing PC does not redirect execution. The value lands in `r15`, but ARM's prefetched `next_instruction` runs on the next step regardless. py-desmume's r15 setter calls `desmume_memory_write_register` only; redirecting would also need `desmume_memory_set_next_instruction`, which isn't bound. Reading PC always works. (Not a JIT issue — `CommonSettings.use_jit` defaults to `false` and the daemon leaves it that way.)
- **Hit cap**: breakpoint/watchpoint hits are capped at 32 records per drain to keep responses small in tight loops; the `hit_cap_reached` flag tells you when extras were dropped.
- **`backup export`** silently returns `exported: false` if the game hasn't yet initialized save data (you need to play through at least one save point first).
- **DeSmuME version coupling**: savestates (`.dst`) are pinned to the exact minor version that wrote them. The daemon targets 0.9.13 — saves from 0.9.12 or future 0.9.14 will fail with a `RichError` whose `inspection.creator_desmume` reveals the mismatch.

## Discovery

If you need the live, authoritative list of supported verbs and keys for the running daemon:
```bash
agent-desmume --json info
```
