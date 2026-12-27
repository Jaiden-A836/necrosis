//! Saint Orsola, ground floor: reception, waiting hall and records.

use super::{Chapter, Safe, File, Theme, Trigger};
use crate::enemy::{Kind, Rest};
use crate::inventory::Item;
use crate::story::SceneId;
use crate::synth::Surface;
use crate::texture::Tex;

pub const CHAPTER: Chapter = Chapter {
    name: "I. ADMISSIONS",
    place: "Saint Orsola Hospital",
    grid: &[
        "###########################",
        "#P..#n.s..s.#..W..#..a.k..#",
        "#...#.......#.b.b.#.......#",
        "#...D...e...D.....D...e...#",
        "#i..#.......#..e..#.....n.#",
        "##D###..k..####D########D##",
        "#.....................n..##",
        "#..e....L....L.....e....###",
        "#.........t.........S...A.X",
        "###D####.......####D#######",
        "#$..&###..kk...###....i..##",
        "#....###.e.....###..h..e.##",
        "#..n.###.......###.h.....##",
        "#i...###...i...###i.....n##",
        "###########################",
    ],
    briefing: [
        "The doors were chained from the inside.",
        "Every light that still works is humming.",
        "Somewhere a radio is asking if anyone can hear.",
    ],
    goal: "Find the ward key and get deeper into the hospital.",
    foes: &[
        (Kind::Patient, Rest::Sit),
        (Kind::Staff, Rest::Feed),
        (Kind::Patient, Rest::PlayDead),
        (Kind::Patient, Rest::Dormant),
        (Kind::Police, Rest::Wander),
        (Kind::Patient, Rest::Wander),
        (Kind::Crawler, Rest::Ambush),
    ],
    items: &[
        (Item::PistolAmmo, 12),
        (Item::Herb, 1),
        (Item::PistolAmmo, 10),
        (Item::Herb, 1),
        (Item::PistolAmmo, 12),
    ],
    files: &[
        File {
            title: "Admissions log",
            text: "23:10. Man, forties, dog bite to the hand. Calm.\n23:40. Same man. Says his hand is thinking.\n00:05. Six more bites, none from a dog.\n00:20. I have stopped writing down names.\nDrug safe is now 3-1-7. Do not write that down anywhere.",
        },
        File {
            title: "Notice from Halden Institute",
            text: "Staff of partner hospitals are reminded that trial patients must be returned to Halden care at the first sign of tissue overgrowth. Do not attempt amputation. It does not help, and we cannot replace your staff.",
        },
        File {
            title: "Visitor sign-in sheet",
            text: "Okafor, visiting Ward 2, in 19:40. Okafor, out: blank.\nLund, visiting Ward 2, in 20:05. Out: blank.\nAcross the bottom in marker: NOBODY SIGNS OUT. STOP LETTING THEM IN.",
        },
        File {
            title: "Torn prescription pad",
            text: "They get up. I shot nothing, I am a doctor, but the officer did. Head. Twice. It got up in half a minute and it was faster.\nIf one goes down, DO NOT WALK AWAY. Break it while it is open.",
        },
        File {
            title: "A child's drawing, with writing",
            text: "Mum says the man on the floor is sleeping.\nHe is not sleeping. His finger keeps going.",
        },
    ],
    events: &[Trigger::Scene(SceneId::TrappedMan)],
    safe: Some(Safe {
        code: [3, 1, 7],
        loot: &[(Item::Shells, 6), (Item::Parts, 1)],
    }),
    keys: ["Ward key", "", ""],
    boss: None,
    opening: Some(SceneId::FirstContact),
    closing: Some(SceneId::Glass),
    theme: Theme {
        wall: Tex::Plaster,
        wall_tint: [0.86, 0.84, 0.70],
        dado: Tex::Wood,
        dado_tint: [0.75, 0.62, 0.50],
        floor: Tex::FloorTile,
        floor_tint: [0.95, 0.90, 0.80],
        ceiling_tint: [0.80, 0.77, 0.66],
        lamp: [1.0, 0.82, 0.55],
        fog: [0.012, 0.010, 0.007],
        thickness: 0.055,
        ambient: [0.040, 0.036, 0.030],
        grade: [1.04, 1.0, 0.90],
        surface: Surface::Tile,
        gore: 0.35,
    },
};
