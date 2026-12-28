# Necrosis

First-person survival horror. You are Rick Hale, a night-shift paramedic, bitten in the first
minute and somehow not turning. The dead at Saint Orsola hospital get back up, because
something inside them is rebuilding them.

Low-poly 3D with a retro filter and modern lighting. Every model, texture, sound and voice is
made in code. Very gory, with sudden loud scares. Bodies fall under their own weight.

Look, animation, combat and sound rules are in [docs/design.md](docs/design.md).

## Run

    cargo run --release

Building needs a Rust toolchain and a graphics card supported by wgpu. It is developed on
macOS; Linux also needs the ALSA and X11 development packages.

## Surviving

- **They get back up.** Enough damage only puts a host down. Finish it while it is open (knife,
  stomp, a well-placed shot or fire), or it rises faster and changed.
- **Some carry three Grafts.** All three have to break.
- **Ammunition is short.** You cannot put down everything. Running is a real choice.
- **Not every body is dead.** Some sit and wait, some play dead, some come through windows.
  Board a window before it gives.
- **Safe rooms** hold the item box and the save point. Nothing follows you in.

The game has a prologue, six chapters, four bosses, a pursuer, seven choices and four endings.

## Controls

| Key | Action |
| --- | --- |
| W A S D | Move |
| Mouse, arrows | Look |
| Right mouse or Alt | Aim |
| Left mouse or Space | Fire (wilder when not aiming); swing with the knife out |
| R | Reload |
| X | Quick knife cut, whatever is in hand |
| 1 to 5 | Knife, pistol, shotgun, magnum, flame launcher |
| E | Take, read, open, board, finish a downed body, shove a staggered one |
| Q | Turn around |
| Shift | Run |
| Ctrl (hold) or C (toggle) | Crouch (quiet) |
| G, H | Firebomb, flash grenade |
| V | Use a healing item |
| F | Flashlight |
| Tab | Case; skip a scene |
| 1, 2 or click | Answer a choice |
| Esc | Pause, back |
| Cmd+Q, Cmd+W | Quit |
| Ctrl+Cmd+F (or F11) | Full screen |

## Settings

Volume, music, mouse speed, field of view, retro filter (Full, Light, Off), brightness, head
movement, gore (Full, Reduced), subtitle size and full screen. A new game asks for Standard
or Assisted difficulty.

## Options

    --no-audio          run without opening an audio device
    --save FILE         use this save file
    --screenshot FILE   render without a window to a PNG (with --scene NAME, --frames N, --size WxH)
    --play SCRIPT       play from a script of inputs, saving pictures beside it

Scene names: menu, difficulty, prologue, card:N, chapter:N, safe:N (chapters 1 to 6), kind:N,
down:N, sit:N (monsters), scene:N (story scenes), ending:N, fight, gore, window, strongbox,
case, box, file, settings, pause, death, feet:N (look down; 1 mid-kick).

The save is kept in `~/Library/Application Support/necrosis/save.json` on macOS.

## License

MIT
