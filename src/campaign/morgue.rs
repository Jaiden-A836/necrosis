//! The morgue, the service tunnels and the street behind the hospital.

use super::{Chapter, File, Theme, Trigger};
use crate::enemy::{Kind, Rest};
use crate::inventory::Item;
use crate::story::SceneId;
use crate::synth::Surface;
use crate::texture::Tex;

pub const CHAPTER: Chapter = Chapter {
    name: "IV. THE COLD ROOMS",
    place: "Morgue and ambulance yard",
    grid: &[
        "###########################",
        "#P..#l.l.l#W......#W..ni..#",
        "#...D.....#.g.g.g.D..e....#",
        "#...#..e..D...e...#.......#",
        "#...#.....#.g.g.g.#..a....#",
        "##D########.......####D####",
        "#..n...####i...n..###.....#",
        "#$.&...D..#####D####..e...#",
        "#...c..#..#.......#.......#",
        "#...n.n#.e..........e..i..#",
        "#..i...####...t...####B####",
        "###########,,,,,,,,,,,,,,,#",
        "#,,,,,,,,e,,,,,x,,,,,,,,,,#",
        "#,i,,x,,,,,,,,,,,,,e,,,t,AX",
        "###########################",
    ],
    briefing: [
        "The drawers are open from the inside.",
        "Something heavy is walking on the floor above.",
        "It stops when you stop.",
    ],
    goal: "Reach the ambulance yard gate.",
    foes: &[
        (Kind::Shed, Rest::PlayDead),
        (Kind::Flayed, Rest::Stand),
        (Kind::Regrown, Rest::Dormant),
        (Kind::Crows, Rest::Wander),
        (Kind::Lurcher, Rest::Stand),
        (Kind::Runner, Rest::Feed),
        (Kind::Warden, Rest::Ambush),
        (Kind::Riot, Rest::Wander),
    ],
    items: &[
        (Item::MagnumAmmo, 6),
        (Item::PistolAmmo, 18),
        (Item::Shells, 6),
        (Item::FirstAid, 1),
        (Item::Flamer, 1),
    ],
    files: &[
        File {
            title: "Body tags",
            text: "Drawer 4: deceased 01:10. Refiled 01:50. Refiled 02:30.\nDrawer 4 is now strapped.\nDrawer 4 is now empty.",
        },
        File {
            title: "Taxi dispatch printout",
            text: "Car 12, where are you.\nCar 12, the bridge is closed, police are turning everyone back.\nCar 12, what's that noise.\nCar 12.\nCar 12.",
        },
        File {
            title: "Coroner's recording, transcribed",
            text: "Body 17 has no heartbeat and is watching me. I asked it to blink if it understood. It blinked. I have locked the drawer and I will not open it again, and it is still asking.",
        },
        File {
            title: "Halden recovery order",
            text: "WARDEN unit released to retrieve subject H. Subject H received the trial stabiliser after a road accident two years ago and is the only known host to resist conversion. Return alive if convenient.",
        },
        File {
            title: "Flyer under a wiper",
            text: "HALDEN CARES. Free wound follow-up for trial patients. No appointment needed. We will come to you.\nSomeone has scratched out the last line until the paper tore.",
        },
    ],
    events: &[Trigger::Scene(SceneId::Warden), Trigger::Scene(SceneId::Mika)],
    safe: None,
    keys: ["Gate key", "Tunnel key", ""],
    boss: None,
    opening: Some(SceneId::Pulse),
    closing: None,
    theme: Theme {
        wall: Tex::WallTile,
        wall_tint: [0.62, 0.68, 0.76],
        dado: Tex::Metal,
        dado_tint: [0.65, 0.70, 0.78],
        floor: Tex::FloorTile,
        floor_tint: [0.55, 0.60, 0.68],
        ceiling_tint: [0.50, 0.54, 0.62],
        lamp: [0.62, 0.74, 1.0],
        fog: [0.010, 0.014, 0.024],
        thickness: 0.052,
        ambient: [0.030, 0.038, 0.056],
        grade: [0.90, 0.97, 1.10],
        surface: Surface::Tile,
        gore: 0.55,
    },
};
