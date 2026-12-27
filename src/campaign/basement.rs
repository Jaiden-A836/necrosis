//! The flooded basement: kennels, boilers and the pump hall.

use super::{Chapter, File, Theme, Trigger};
use crate::enemy::{Kind, Rest};
use crate::inventory::Item;
use crate::story::SceneId;
use crate::synth::Surface;
use crate::texture::Tex;

pub const CHAPTER: Chapter = Chapter {
    name: "III. BELOW",
    place: "The flooded basement",
    grid: &[
        "###########################",
        "#P.....#wwwwwww#....#..i..#",
        "#......Dwwwwwww#.v..D.....#",
        "#..v...#wwwwwww#...n#..e..#",
        "##D#####..e..###....#....n#",
        "#..i..#.......#..######D###",
        "#.$.&.#..www..#.........w##",
        "#..n..D..www..D.e..ww...w.#",
        "#.i...#..wew..#....ww..nw.#",
        "#######.......###########e#",
        "#a.e..#...t...#wwwwwwwwwww#",
        "#.....D.......AwwwwwewwwwwX",
        "#..x..#.......#wwwwwwwwwww#",
        "#i..e.#..i..n.#wwwwwwwwwww#",
        "###########################",
    ],
    briefing: [
        "The pumps stopped some hours ago.",
        "The research dogs were kept down here.",
        "Nothing is barking.",
    ],
    goal: "Find the pump room key and get across the hall.",
    foes: &[
        (Kind::Drowned, Rest::Ambush),
        (Kind::Hound, Rest::Sit),
        (Kind::Rats, Rest::Wander),
        (Kind::Drowned, Rest::Stand),
        (Kind::Trine, Rest::Stand),
        (Kind::Hound, Rest::Feed),
        (Kind::Eel, Rest::Stand),
        (Kind::SplitHound, Rest::Sit),
    ],
    items: &[
        (Item::PistolAmmo, 16),
        (Item::Shells, 6),
        (Item::Herb, 1),
        (Item::Parts, 1),
        (Item::Magnum, 1),
    ],
    files: &[
        File {
            title: "Kennel feeding log",
            text: "Six dogs on trial feed. Six dogs off their feed.\nFive dogs on trial feed.\nThe sixth has not left. There is just less of it, and more of the others.",
        },
        File {
            title: "Kennel record",
            text: "Subjects D-1 to D-6 injected with the Vesper serum for bone repair study. D-3 healed a broken leg in nine minutes. D-3 then healed the leg again, unprompted, into a second joint.",
        },
        File {
            title: "Waterlogged letter",
            text: "Imre, you told the board it cannot pass between species. You knew about the rats in January. I have copies. If anything happens to me, they are in a yellow case in the pump hall.",
        },
        File {
            title: "Maintenance ticket 3318",
            text: "Sump pump blocked again. Pulled out hair, a shoe cover, and something that pulled back.\nPriority raised. I am not going down there alone.",
        },
        File {
            title: "Maintenance note",
            text: "Something big in the sump. Lost the grapple and most of the chain. DO NOT stand in the water near the outflow.",
        },
    ],
    events: &[Trigger::Scene(SceneId::Water)],
    safe: None,
    keys: ["Pump room key", "", ""],
    boss: Some(Kind::Eel),
    opening: Some(SceneId::Basement),
    closing: Some(SceneId::Drain),
    theme: Theme {
        wall: Tex::Plaster,
        wall_tint: [0.46, 0.40, 0.34],
        dado: Tex::Metal,
        dado_tint: [0.55, 0.50, 0.44],
        floor: Tex::FloorTile,
        floor_tint: [0.46, 0.46, 0.40],
        ceiling_tint: [0.34, 0.32, 0.28],
        lamp: [1.0, 0.66, 0.30],
        fog: [0.006, 0.010, 0.012],
        thickness: 0.075,
        ambient: [0.022, 0.028, 0.034],
        grade: [0.94, 0.99, 1.04],
        surface: Surface::Water,
        gore: 0.45,
    },
};
