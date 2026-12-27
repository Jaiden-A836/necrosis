# Liminal Backrooms

First-person stealth horror in Backrooms Level 0, drawn as ASCII through a CRT. You fall
asleep after one corrupted game of Snake, wake in the yellow maze, and have to find the lit
green door without being caught. All graphics and sound are generated in code.

## Run

    cargo run --release

Building needs a Rust toolchain (1.89 or newer). On Linux, ALSA and X11 development
packages are also needed. Mouse capture and full screen are implemented for macOS.

## Controls

| Key | Action |
| --- | --- |
| W A S D | Move |
| Mouse, arrows, Q/E | Look |
| Shift | Sprint (uses stamina, loud) |
| Ctrl (hold) or C (toggle) | Crouch (quiet) |
| Alt | Hold breath |
| F | Flashlight |
| M | Next soundtrack |
| Esc | Pause / back |
| Cmd+Q, Cmd+W | Quit |
| Ctrl+Cmd+F (or F11), green button | Full screen |
| F1, then 1 / 2 | Cycle glyph ramp / palette |

Menus also work with the arrow keys and Enter; Left/Right changes a setting.

## Options

    --no-audio          run without opening an audio device
    --save FILE         use this save file
    --screenshot FILE   render headlessly to a PNG (with --scene NAME, --frames N, --size WxH)

Scenes: menu, settings, intro, house, desk, snake, corrupt, crash, bed, wake, pickup,
loading, game, entity, hunt, pause, death, gameover, escaped.

Progress, best escape time and settings are saved in
`~/Library/Application Support/liminal-backrooms/save.json`.
