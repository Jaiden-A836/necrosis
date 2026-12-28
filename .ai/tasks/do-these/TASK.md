# Do these

<!-- Rendered from task.json. Change it with `dotfiles ai task`, not by editing this file. -->

Status: done · started 2026-12-27 18:11 · updated 2026-12-27 19:02

## Goal

I want you to do these:

1. Inside the game/elvels certain things dont render proply
2. aniamtions are lacking a lot, non of the enemies and such feel like scary monsters
3. There could be even more VFX
4. It's too easy to kill any mosnters (in RE3/4/2 it's a lot harder)
5. There is no in-game knife, hitting feels wierd. There's just a lot of issues and it need to be polished, some SFX sounds odd (such as oud dirpping noises out of nowhere)

## Steps

1. [x] Fix level marks drawn as solid squares · has: `src/mesh.rs:DECAL`
2. [x] Rework blood and combat feedback · has: `src/gore.rs:splash_floor`
3. [x] Add quick knife, kicks, left hand and player body · has: `src/game/view.rs:fn own_body`
4. [x] Animate monsters, add ragdoll falls, toughen combat · exists: `src/ragdoll.rs`
5. [x] Fix dripping sounds and write design docs · exists: `docs/design.md`

## Handoff

- Done: 5 of 5 steps.
- Files touched: `src/ragdoll.rs`, `src/game/view.rs`, `docs/design.md`

## Log

- 2026-12-27 18:16 prompt: OH something to tweak: decals and blood and feedback from combat needs to be greatly fixed (combat sucks. This is a side note that i forgot 
- 2026-12-27 18:18 prompt: <task-notification> <task-id>bv4zq53h7</task-id> <tool-use-id>toolu_01UKFW9PvouN9Trg14pNpdsQ</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-27 18:24 prompt: slight thign I forgot to mention: when blood gets on player model, it covers it 100% in blood and neds up looking like red skin, I also noti
- 2026-12-27 18:25 prompt: <task-notification> <task-id>bzlzlxn0e</task-id> <tool-use-id>toolu_017tYv7YmQ8H8hyLDtizZmR6</tool-use-id> <output-file>/private/tmp/claude-
- 2026-12-27 19:02 edited 3: src/ragdoll.rs, src/game/view.rs, docs/design.md; step 1 done (checks pass); step 2 done (checks pass); step 3 done (checks pass); step 4 done (checks pass); step 5 done (checks pass); all steps done
