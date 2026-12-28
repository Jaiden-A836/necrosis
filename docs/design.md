# Design and style

How Necrosis should look, move, sound and fight. Change this file when a rule changes.

## Look

- Low-poly bodies built from tapered segments; the same segments are what bullets hit.
- Every texture is painted in code. Textures from `Blood` onward use alpha as opacity and are
  blended over surfaces; a mark placed with `Mesh::decal` goes through that pass.
- Dark rooms, warm or cold lamps, a torch, dust in the beams, a retro filter.
- Flesh is damp, not lacquered. Highlights on bodies and blood are kept low so neither turns
  white in the torch.

## Monsters

They should frighten before they touch you.

- Grey skin, dark sockets, a hanging jaw, hooked claws, ribs where something fed.
- Never still: heaving chest, lolling head that snaps sideways, one bad leg that drags.
- Hunting: arms out, jaw working, eyes red.
- An attack has a readable draw-back, a lunge and a recovery. Claws come down from overhead
  or swipe across, depending on the body.
- A hit jerks the body, shoves it and holds it for an instant.
- A fallen body goes limp under gravity, lies where it drops and can be kicked about by
  walking through it. One that rises is drawn back up from where it lay.

## Combat

Survival horror, not a shooter: ammunition is short and one of them is a problem.

- Health is the chart figure times `TOUGHNESS`; speed and damage use `HASTE` and `FEROCITY`
  (`src/enemy.rs`). Stagger builds up to `STAGGER_AT` (`src/graft.rs`).
- The knife is weak, quiet and always to hand. The blade lands partway through the swing.
- Every blow that lands answers: a mark at the crosshair, spray forward and back, blood on the
  wall and floor behind, a jolt of the view and, up close, blood on the screen.

## The player

- A whole body: legs and boots below, seen by looking down.
- The right hand holds the weapon. The left holds the torch, steadies the gun, loads, guards
  with the knife out, throws and pushes off a grab.
- Kicks and stomps show the leg.
- Blood on the hands is spots and runs, never a solid coat.

## Effects

Blood mist and drops, wall splatter with runs, pools, severed pieces, bullet holes, plaster
dust, muzzle smoke, spent cases, flame, spores over bodies that are about to rise. Every list
is capped (`src/gore.rs`).

## Sound

Synthesized. A sound should have a source the player can place. Wet sounds are low and gritty,
never clean rising tones, which read as dripping water. Distant noises are quiet and rare.
