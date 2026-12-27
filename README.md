# Liminal Backrooms

First-person stealth horror in the Backrooms, drawn as ASCII through a CRT. You walk a
black wood to a door that stands on its own, and go down six levels behind it. All graphics
and sound are synthesized in code. Contains gore and sudden loud scares.

## Run

    cargo run --release

Building needs a Rust toolchain (1.89 or newer). On Linux, ALSA and X11 development
packages are also needed. Mouse capture and full screen are implemented for macOS.

## Levels

Each level needs its objectives before the green door opens. Monsters start faster the
deeper you are, and speed up with every objective you take.

| Level | Objective | Monster | Power | Weakness |
| --- | --- | --- | --- | --- |
| I, The Hum | 3 fuses | Listener | Hears everything; screams to catch movement | Blind; stand still, throw bottles |
| II, The Baths | 4 valves | Drowned | Fast, and feels anyone standing in water | Slow and nearly blind on dry tile |
| III, The Ward | 4 tapes | Nurse | Very fast; drains your battery when close | Cannot move while your light holds her |
| IV, The Archive | 4 pages | Echo | Follows your footsteps; cannot be distracted | Never leaves your trail |
| V, The Nest | burn 3 sacs | Mother | Charges; sees your light from far off | Turns slowly; a missed charge stuns her |
| VI, The Roots | 5 lamps | Moth | Sees your light from anywhere and flies to it | Cannot find you in the dark |

Three notes are hidden on each level; finding twelve of the eighteen changes the ending.

## Controls

| Key | Action |
| --- | --- |
| W A S D | Move |
| Mouse, arrows | Look |
| Shift | Sprint (uses stamina, loud) |
| Ctrl (hold) or C (toggle) | Crouch (quiet) |
| Alt | Hold breath |
| E (hold on sacs) | Take, read, burn |
| G or click | Throw a bottle |
| F | Flashlight (battery runs down) |
| M | Next soundtrack |
| Space | Skip the opening |
| Esc | Pause / back |
| Cmd+Q, Cmd+W | Quit |
| Ctrl+Cmd+F (or F11), green button | Full screen |
| F1, then 1 / 2 | Cycle glyph ramp / palette |

Menus also work with the arrow keys and Enter; Left/Right changes a setting.

## Options

    --no-audio          run without opening an audio device
    --save FILE         use this save file
    --screenshot FILE   render headlessly to a PNG (with --scene NAME, --frames N, --size WxH)

Scenes: menu, settings, intro, walk, watcher, door, loading, game, entity, hunt, pause,
death, gameover, escaped, baths, drowned, ward, nurse, archive, echo, nest, mother, roots,
moth, note, ending, jumpscare.

Level reached, notes, deaths, best full-run time and settings are saved in
`~/Library/Application Support/liminal-backrooms/save.json`.
