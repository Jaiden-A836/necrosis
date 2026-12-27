//! Halden's own floors: clean, bright and worse.

use super::{Chapter, Safe, File, Theme, Trigger};
use crate::enemy::{Kind, Rest};
use crate::inventory::Item;
use crate::story::SceneId;
use crate::synth::Surface;
use crate::texture::Tex;

pub const CHAPTER: Chapter = Chapter {
    name: "V. HALDEN",
    place: "Institute laboratories",
    grid: &[
        "###########################",
        "#P....#s..s..#.W...#..v.v.#",
        "#.i...D......D..e..D...e..#",
        "#..v..#...e..#..i..#..an..#",
        "##D#########D#########D####",
        "#......................S..#",
        "#..e....v....e....v....e..#",
        "#.........................#",
        "####D########A########D####",
        "#$.&.#.n.#..v...v..#.i.e..#",
        "#....D...#........n#......#",
        "#..i.#...#....e....#..n...#",
        "#..n.#.e.#v...t...v#...i..#",
        "######...#....X....#...####",
        "###########################",
    ],
    briefing: [
        "The power here never failed.",
        "Every door remembers your face.",
        "That should not be possible.",
    ],
    goal: "Get the director's key and face what is in the growth lab.",
    foes: &[
        (Kind::Staff, Rest::Stand),
        (Kind::Regrown, Rest::Dormant),
        (Kind::Weaver, Rest::Ambush),
        (Kind::Bloomed, Rest::Stand),
        (Kind::Flayed, Rest::Sit),
        (Kind::Trine, Rest::Wander),
        (Kind::Orderly, Rest::Stand),
        (Kind::Mother, Rest::Stand),
        (Kind::Weaver, Rest::Wander),
    ],
    items: &[
        (Item::MagnumAmmo, 8),
        (Item::Shells, 10),
        (Item::Fuel, 100),
        (Item::Pouch, 1),
        (Item::PistolAmmo, 24),
    ],
    files: &[
        File {
            title: "Containment checklist",
            text: "Seals: checked. Air handling: checked. Release valve, line 3: opened under authorisation I.S.\nThe next box, reason, is empty.\nReserve locker combination, this quarter: 2-8-5.",
        },
        File {
            title: "Sand, private journal",
            text: "We did not set out to make a parasite. We set out to stop a wound from dying. It turns out a thing that will not let tissue die must, eventually, decide what the tissue is for.",
        },
        File {
            title: "Trial consent form",
            text: "Participant: R. Hale. Treatment: tissue repair adjunct, blind. Date: seven years ago.\nYou remember the motorbike, the burns, and fifty pounds for your trouble.",
        },
        File {
            title: "Board minutes",
            text: "Item 6. Controlled release at Saint Orsola approved to gather field data before the licensing hearing. Dr. Sand to manage. Vote: four for, none against, one absent.",
        },
        File {
            title: "Trial file: HALE, R.",
            text: "Road accident, chest crushed. Given stabiliser V-0 without consent while unconscious. Full recovery in six days. Flag for observation. Flag for retrieval.",
        },
    ],
    events: &[Trigger::Scene(SceneId::Mother)],
    safe: Some(Safe {
        code: [2, 8, 5],
        loot: &[(Item::MagnumAmmo, 8), (Item::FirstAid, 1), (Item::Parts, 1)],
    }),
    keys: ["Director's key", "", ""],
    boss: Some(Kind::Mother),
    opening: Some(SceneId::Sand),
    closing: Some(SceneId::Decision),
    theme: Theme {
        wall: Tex::WallTile,
        wall_tint: [0.96, 0.98, 1.0],
        dado: Tex::Metal,
        dado_tint: [0.95, 0.98, 1.0],
        floor: Tex::FloorTile,
        floor_tint: [0.95, 0.98, 1.0],
        ceiling_tint: [0.92, 0.94, 0.96],
        lamp: [0.90, 0.95, 1.0],
        fog: [0.018, 0.022, 0.028],
        thickness: 0.040,
        ambient: [0.060, 0.066, 0.076],
        grade: [0.96, 1.0, 1.05],
        surface: Surface::Tile,
        gore: 0.3,
    },
};
