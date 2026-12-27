//! The surgical wards, where they tried to learn how to kill what would not die.

use super::{Chapter, File, Safe, Theme, Trigger};
use crate::enemy::{Kind, Rest};
use crate::inventory::Item;
use crate::story::SceneId;
use crate::synth::Surface;
use crate::texture::Tex;

pub const CHAPTER: Chapter = Chapter {
    name: "II. SURGERY",
    place: "Second floor wards",
    grid: &[
        "###########################",
        "#P..#b.b.b#b.b.b#..W.#..a.#",
        "#...#.....#.....#.e..#n...#",
        "#...D..e..D..e..D....D..e.#",
        "#.i.#.....#.....#....#....#",
        "###D###D######D####D#######",
        "#.....................#####",
        "#.e......e.......e....B...#",
        "#....n................#Se.#",
        "##D#####D######A###D###...#",
        "#$.&#g.g.g#.....#....#..i.#",
        "#...#.....#..t..#..h.#....#",
        "#n.i#..e..#.c...#ne..#..X.#",
        "#...#i....#...W.#i..n#....#",
        "###########################",
    ],
    briefing: [
        "Curtains drawn round every bed.",
        "Someone has been operating by torchlight.",
        "The instruments are laid out. The patients are not.",
    ],
    goal: "Get the theatre key, then the stairwell key.",
    foes: &[
        (Kind::Patient, Rest::Sit),
        (Kind::Nurse, Rest::Dormant),
        (Kind::Staff, Rest::Feed),
        (Kind::Nurse, Rest::Stand),
        (Kind::Orderly, Rest::Stand),
        (Kind::Patient, Rest::PlayDead),
        (Kind::Runner, Rest::Wander),
        (Kind::Surgeon, Rest::Dormant),
        (Kind::Screamer, Rest::Stand),
        (Kind::Bloater, Rest::Wander),
    ],
    items: &[
        (Item::Shotgun, 1),
        (Item::Shells, 8),
        (Item::Antiseptic, 1),
        (Item::PistolAmmo, 14),
        (Item::Powder, 1),
    ],
    files: &[
        File {
            title: "Scrub nurse's note",
            text: "We took the arm at the shoulder. By the time we had the stump closed, the arm on the tray was still opening its hand.\nDr. Weiss laughed. I have never heard him laugh.\nIf I don't come back: the theatre safe is 4-0-9.",
        },
        File {
            title: "Ward 4 whiteboard",
            text: "Bed 1: awake, asks for daughter.\nBed 2: awake, asks for water.\nBed 3: awake, asks us to stop.\nBeds 4 to 9: see basement.",
        },
        File {
            title: "Operation notes, theatre 2",
            text: "Patient 4. Removed the growth from the neck. It continued to move in the dish and then toward the patient. Burned it. Patient did not rise again. THAT is the answer: the thing inside, not the body.",
        },
        File {
            title: "Letter, never sent",
            text: "Mum, I'm not hurt. If the news says the hospital is safe it isn't. Don't come. If I turn up at your door and I'm smiling, don't open it.",
        },
        File {
            title: "Staff message board",
            text: "Night team: Dr. Aubel has not slept and will not leave theatre. If he asks you to hold someone down, check first that they are one of THEM.",
        },
    ],
    events: &[Trigger::Scene(SceneId::Okoro)],
    safe: Some(Safe {
        code: [4, 0, 9],
        loot: &[(Item::MagnumAmmo, 6), (Item::Parts, 1)],
    }),
    keys: ["Theatre key", "Stairwell key", ""],
    boss: Some(Kind::Surgeon),
    opening: None,
    closing: Some(SceneId::Stairwell),
    theme: Theme {
        wall: Tex::WallTile,
        wall_tint: [0.72, 0.84, 0.74],
        dado: Tex::WallTile,
        dado_tint: [0.42, 0.56, 0.50],
        floor: Tex::FloorTile,
        floor_tint: [0.80, 0.92, 0.88],
        ceiling_tint: [0.70, 0.76, 0.70],
        lamp: [0.72, 0.92, 0.80],
        fog: [0.006, 0.012, 0.010],
        thickness: 0.060,
        ambient: [0.028, 0.040, 0.034],
        grade: [0.92, 1.04, 0.97],
        surface: Surface::Tile,
        gore: 0.6,
    },
};
