# agent-desmume reference

## Verbs (full reference)

All verbs accept `--session NAME` (default `default`, overridable via `$AGENT_DESMUME_SESSION`) for parallel emulator instances, and `--json` for structured output.

### Daemon lifecycle
- `agent-desmume start [ROM]` — explicit daemon start; optionally boot a ROM in the same call.
- `agent-desmume stop` — gracefully shut down this session's daemon.
- `agent-desmume ping` — round-trip check; returns `{pong, frame, rom}`.
- `agent-desmume info` — daemon capabilities (key list, verb list, screen geometry).
- `agent-desmume status` — `{running, frame, rom}`.

### ROM control
- `agent-desmume boot ROM_PATH` — load a `.nds` ROM (auto-spawns daemon if needed).
- `agent-desmume close` — close the ROM (daemon stays up).
- `agent-desmume reset` — soft-reset the current ROM.

**Battery save auto-discovery on boot.** When you `boot game.nds`, DeSmuME looks **in the same directory as the ROM** for a save file with the matching basename: `game.dsv` (DeSmuME's format) is tried first, then `game.sav` (raw). If found, it's loaded automatically. Saves the game writes during play are persisted back to `game.dsv` next to the ROM, so booting from a Windows path like `/mnt/c/games/foo.nds` will write `foo.dsv` straight onto the Windows drive. If your save lives elsewhere or has a different name, boot the ROM then call `backup import PATH` (see Battery save section).

### Time
- `agent-desmume step [N]` — cycle N frames (default 1). Each frame is ~16.7 ms of in-game time. Stepping is deterministic.

### Capture
- `agent-desmume screenshot PATH [--screen top|bottom|both] [--overlay]` — write PNG.
  - `both` = 256×384, top above bottom (default).
  - `top` = 256×192. `bottom` = 256×192 (this is the touch screen).
  - `--overlay` pads the PNG with **rulers on all 4 sides (top, bottom, left, right)** labelled in **touch-screen coords** (pixels + percent). The margin is **52 px** on every side and is advertised as `pad=52px` in each corner — subtract it from any canvas pixel before mapping to image pixels. For `--screen bottom`, the rulers map 1:1 to the args you'd pass to `touch`. For `--screen both`, the y-axis labels only the touch (bottom) half of the image — image y=192 is touch y=0 — and a red line marks the screen boundary; the top half is labelled "TOP (no touch)". For `--screen top`, labels are pixel-only in grey since the top screen isn't touchable. Use this when you need an LLM to look at a screenshot and decide where to `touch`.
  - When a touch is currently active (you've called `touch` and not yet `untouch`), `--overlay` also draws a small **magenta dot** at the contact point on `bottom` / `both` screenshots — useful for confirming "did I tap where I meant to?". The response JSON includes `"touch": {"x", "y"}` whenever a touch is live.

### Input
- `agent-desmume press KEY` / `agent-desmume release KEY` — press/release one button.
- `agent-desmume tap KEY [--frames N]` — press, step N frames (default 2), release, step 1 more frame. Use for menu navigation.
- `agent-desmume keys [KEY ...]` — replace the entire pressed-key set (everything not listed is released).
- `agent-desmume touch X Y [--pixels]` — touch the **bottom (touch) screen**. The top screen is never touchable. Origin (0,0) is the **top-left of the bottom screen**, +x goes right, +y goes down.
  - Default: normalized coords, `0.0`–`1.0` on each axis. `0.5 0.5` is dead center.
  - `--pixels`: integer pixel coords clamped to `0..255` (x) and `0..191` (y). Mirrors what `--overlay` rulers show.
- `agent-desmume untouch` — release the stylus.
- `agent-desmume mic on|off` — stub only. The verb exists, but it does not send microphone input to the game (see Limitations in the core guide).

**Valid KEY values** (case-insensitive, `KEY_` prefix optional): `A B X Y L R START SELECT UP DOWN LEFT RIGHT LID`.

### Memory
- `agent-desmume read-mem ADDR LEN` — read LEN bytes from ADDR. ADDR accepts decimal or `0x...` hex. Returns `{addr, len, hex}` where `hex` is the bytes as lowercase hex.
- `agent-desmume write-mem ADDR HEX` — write the bytes encoded as a hex string to ADDR.
- `agent-desmume read-string ADDR [--codec NAME] [--max N]` — read up to N bytes from ADDR, stop at first NUL, decode with the given codec. Default codec is `shift_jis` (Japan ROMs), default max 256. Use `--codec utf-16-le` for UTF-16, `--codec ascii` / `--codec latin-1` for English, `--codec cp932` for extended Shift-JIS.

Example: dump 64 bytes of main RAM near a known string pointer:
```bash
agent-desmume --json read-mem 0x02000100 64
# {"id":1,"ok":true,"result":{"addr":33554688,"len":64,"hex":"4e696e74656e646f..."}}

agent-desmume --json read-string 0x02000100 --codec shift_jis
# {"id":1,"ok":true,"result":{"addr":33554688,"codec":"shift_jis","bytes":N,"hex":"...","text":"スタート","terminated":true}}
```

### CPU registers
- `agent-desmume regs read [arm9|arm7]` — dump all 16 GP regs (r0–r15) plus `sp` (r13), `lr` (r14), `pc` (r15) aliases. Defaults to ARM9.
- `agent-desmume regs write arm9|arm7 r0=42 pc=0x022f8818 …` — set one or more registers. Hex (`0x…`) and decimal values both accepted.

Caveat: `pc =` (jump-to) does not redirect execution. Writing `r15` lands in the register file, but the ARM core has already prefetched `next_instruction`, so the next step runs the old instruction anyway. Redirecting would require also calling `desmume_memory_set_next_instruction`, which py-desmume's r15 setter doesn't do. Reading PC always works. (DeSmuME's JIT is off — `CommonSettings.use_jit` defaults to `false` and the daemon doesn't enable it — so JIT isn't the cause.)

### Breakpoints and watchpoints

The emulator core fires hooks **synchronously** during a frame; the daemon catches them, queues hit records, and makes the running `step` halt early. After a halt, the response includes a `hits` array. The queue is capped (32 entries) to handle tight loops — when full, `hit_cap_reached: true` is set; subsequent hits in the same frame are dropped.

- `agent-desmume break add ADDR [--size N]` — break when the CPU executes the instruction at ADDR. Default size 2 (sufficient for thumb/arm instructions; bump for wider regions).
- `agent-desmume break clear ADDR` — remove one breakpoint.
- `agent-desmume break clear-all` — wipe all breakpoints.
- `agent-desmume break list` — show active breakpoints.

- `agent-desmume watch add ADDR --mode read|write [--size N]` — break when ADDR (or any of size N bytes from it) is read or written.
- `agent-desmume watch clear ADDR --mode read|write` — remove one watchpoint.
- `agent-desmume watch clear-all` — wipe all watchpoints.
- `agent-desmume watch list` — show active watchpoints.

- `agent-desmume hits [--peek]` — drain (or peek) pending hits without stepping. Useful if you want to inspect what fired during the last step without re-stepping.

Each hit record: `{kind: "exec"|"read"|"write", watch_addr: <the addr you registered>, hit_addr: <the actual access addr>, size: N, frame: F, cpu: "arm9"|"arm7", pc: <instruction addr>, thumb: bool, lr: L, sp: S, regs: {r0..r15, cpsr}}`. `hit_addr` may differ from `watch_addr` when `size > 1`.

The CPU fields are captured **inside the hook**, while the instruction that fired it is executing:
- `pc` is the address of that instruction: the code that did the read/write, or the breakpoint address itself for `exec`. `lr` is usually the caller's return address.
- `regs` holds the registers at that moment. `regs.r15` is the raw pipeline value (`pc + 8` in ARM, `pc + 4` in THUMB); use `pc`.
- For a `write`, the store has already landed, so a `read-mem` of `hit_addr` after the step shows the value it wrote, unless later code in the same frame overwrote it.
- Hooks don't report which CPU fired them. Hits are attributed to the ARM9, which runs game code. The exception is an `exec` hit at the ARM7's current instruction, which reports `cpu: "arm7"`. A `read`/`write` performed by the ARM7 (e.g. IPC or sound buffers in main RAM) is still reported with ARM9 registers.
- Hits past the 32-entry cap are dropped without capturing registers.

**Don't use `regs read` after a halt to find the writer.** `step` only checks for hits at frame boundaries, so by the time it returns the frame has run to completion. `regs read` then shows wherever the CPU idled (often an ITCM wait loop at `0x01FF8xxx`), not the instruction that fired the hook.

Hooks match the **exact address the CPU uses**, with no mirror folding. Main RAM is mirrored every 4 MB (e.g. `0x0219B2BC` == `0x0259B2BC` == `0x027FFxxx`-style aliases for the top of RAM). A watch on one alias does not fire when the game accesses another, so watch the address the code actually uses (NitroSDK's shared area, for instance, is normally accessed at `0x027FFxxx`, not `0x023FFxxx`).

Disable early-halt for a single step (run all N frames regardless of hits): pass `--json` and post a custom batch, or… (currently always halts on hit; if you need a no-halt mode tell me).

Example — find the code that writes a known RAM cell:
```bash
agent-desmume watch add 0x021A0C40 --mode write --size 4
agent-desmume --json step 600             # halts after the frame with the write; hits are in this response
# → "hits": [{"kind": "write", "hit_addr": ..., "pc": 34704472, "thumb": false, "lr": ..., "regs": {...}}]
#   pc = the store instruction; disassemble around it to see which register held the base address
agent-desmume watch clear-all
```
(`step` drains the hit queue into its own response, so a separate `hits` call afterwards returns nothing. Read the hits from the `step` response, or from the `step` item's result when using `batch`.)

### State persistence
- `agent-desmume state save SLOT` / `agent-desmume state load SLOT` — 10 numbered slots (0–9). Ephemeral, in-memory. Loading a slot that's never been written to fails with `inspection.exists: false`.
- `agent-desmume state save-file PATH` / `agent-desmume state load-file PATH` — savestate to a real file. Persists across daemon restarts. Loads both **compressed** and uncompressed `.dst` files produced by DeSmuME 0.9.13 (the GUI emulator always writes compressed).

### Battery save (.sav / .dsv)
The on-cartridge backup memory the game actually writes to. If your save is `game.dsv` or `game.sav` sitting next to `game.nds`, **plain `boot` already picks it up** (see the ROM control section). The verbs below are for the cases where the save is somewhere else or has a different name.
- `agent-desmume backup import PATH [--force-size N]` — load `.sav` (raw), `.dsv` (DeSmuME), `.duc` (Action Replay), or `.dss` (DSOrganize). Auto-resets the emulator on success. `--force-size` is bytes (0 = auto-detect; common values 65536, 524288).
- `agent-desmume backup export PATH` — dump current backup memory to a `.dsv` file. Returns `exported: false` if the game hasn't yet initialized save data.

### Movie / TAS replay (.dsm)
Reproducible input traces, great for regression tests.
- `agent-desmume movie record PATH [--author NAME]` — start recording a fresh movie at the current frame.
- `agent-desmume movie play PATH` — play back a movie file.
- `agent-desmume movie stop` — stop the current record/play.
- `agent-desmume movie status` — `{active, recording, playing, finished, length, name, …}`.

### GPU layers
Toggle individual background / sprite layers per screen — handy for isolating text in screenshots (turn off all BG layers except the one the dialogue lives on).
- `agent-desmume gpu layer main|sub IDX on|off`
  - `main` = top screen, `sub` = bottom screen.
  - `IDX` 0–3 = BG0–BG3, 4 = OBJ (sprites).

### Batch
- `agent-desmume batch FILE` (or `-` for stdin) — execute a JSON array of `{verb, args}` objects atomically. Returns per-step results. Faster than N round trips for menu sequences.

Example batch input:
```json
[
  {"verb": "press",   "args": {"key": "A"}},
  {"verb": "step",    "args": {"n": 4}},
  {"verb": "release", "args": {"key": "A"}},
  {"verb": "step",    "args": {"n": 60}},
  {"verb": "screenshot", "args": {"path": "/tmp/after.png", "screen": "bottom"}}
]
```

## Rich error responses

When a file-touching verb (`boot`, `state save-file`, `state load-file`, `backup import`, `movie record`, `movie play`, `state save`/`load` for slots) fails, the JSON error payload includes two extra fields:

```json
{
  "ok": false,
  "error": "RichError: Unable to load savesate.",
  "hint": "savestate was created by DeSmuME 9.13.0 (raw=91300) but the daemon is running DeSmuME 9.12.0 …",
  "inspection": {
    "path": "/abs/path.dst",
    "signature_ok": true,
    "format_version": 12,
    "creator_desmume": "9.13.0 (raw=91300)",
    "compressed": true,
    "zlib_ok": true
  }
}
```

py-desmume's underlying C library routes its real error messages through a no-op `msgBoxFake` callback, so the daemon pre-inspects the input file (NDS header, .dst signature/version/zlib stream, .dsv `|-DESMUME SAVE-|` trailer, output-path writability) and attaches what it found. The `hint` is a one-line plain-English diagnosis derived from the inspection; the `inspection` dict has the raw data your code can branch on.

Treat `inspection` as informational, not contractual — fields are added or refined as new failure modes show up.
