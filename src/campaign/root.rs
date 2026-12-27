//! The Root: where the hospital has become one body.

use super::{Chapter, File, Theme, Trigger};
use crate::enemy::{Kind, Rest};
use crate::inventory::Item;
use crate::story::SceneId;
use crate::synth::Surface;
use crate::texture::Tex;

pub const CHAPTER: Chapter = Chapter {
    name: "VI. THE ROOT",
    place: "Beneath everything",
    grid: &[
        "###########################",
        "#P...#.f...#......#.n.f...#",
        "#....D..e..D..ee..D..e..a.#",
        "#X...#...f.#......#.......#",
        "##D###########D######D#####",
        "#..i.#..n....e.....f......#",
        "#.$.&D..e..........e...e..#",
        "#..i.#.......f...n.f......#",
        "############A##############",
        "######.......t........#####",
        "######..f.........f...#####",
        "######.......e........#####",
        "######..i.........i...#####",
        "######n........n......#####",
        "###########################",
    ],
    briefing: [
        "The walls are warm and they are breathing.",
        "Every Graft in the city is a thread of this one.",
        "It knows your name because you have its blood.",
    ],
    goal: "Find Patient Zero. Then get out.",
    foes: &[
        (Kind::Bloomed, Rest::Stand),
        (Kind::SplitHound, Rest::Wander),
        (Kind::Choir, Rest::Stand),
        (Kind::Lurcher, Rest::Dormant),
        (Kind::Weaver, Rest::Ambush),
        (Kind::Trine, Rest::Sit),
        (Kind::Regrown, Rest::Stand),
        (Kind::Bloater, Rest::Wander),
        (Kind::PatientZero, Rest::Stand),
    ],
    items: &[
        (Item::Shells, 12),
        (Item::MagnumAmmo, 12),
        (Item::PistolAmmo, 30),
        (Item::Firebomb, 3),
    ],
    files: &[
        File {
            title: "Ana's bracelet",
            text: "A hospital band, grown into the wall. VELL, ANA. Trial participant 0.\nUnder it, in ink that has been gone over many times: MY NAME IS ANA.",
        },
        File {
            title: "Research diary, last page",
            text: "She answers when spoken to. I have stopped speaking to her. It is easier to believe there is nobody in there.\nThere is somebody in there.",
        },
        File {
            title: "Demolition order",
            text: "In the event of total loss: fuel lines to the lower chamber, manual ignition. The operator will not have time to leave. Select staff without dependants.",
        },
        File {
            title: "Tess Okoro's notebook page",
            text: "Names, so somebody has them: Weiss. Lund. The boy in pyjamas. The man behind the door.\nI put down fourteen people tonight. I am going to say every name to a judge.",
        },
        File {
            title: "Consent form, never signed",
            text: "Name: Ana Vell. Age 9. Procedure: experimental tissue repair following burns.\n\nIn the margin, in a child's hand, much later and very large: IT HURTS WHEN THEY CUT THE OTHERS TOO.",
        },
    ],
    events: &[Trigger::Scene(SceneId::PatientZero)],
    safe: None,
    keys: ["Heart key", "", ""],
    boss: Some(Kind::PatientZero),
    opening: Some(SceneId::Root),
    closing: Some(SceneId::Last),
    theme: Theme {
        wall: Tex::Muscle,
        wall_tint: [0.70, 0.50, 0.50],
        dado: Tex::Graft,
        dado_tint: [0.72, 0.55, 0.55],
        floor: Tex::Flesh,
        floor_tint: [0.50, 0.28, 0.26],
        ceiling_tint: [0.44, 0.24, 0.24],
        lamp: [1.0, 0.36, 0.24],
        fog: [0.030, 0.004, 0.004],
        thickness: 0.062,
        ambient: [0.058, 0.024, 0.022],
        grade: [1.12, 0.92, 0.90],
        surface: Surface::Flesh,
        gore: 1.0,
    },
};
