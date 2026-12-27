//! The six levels: floorplans, their monsters, objectives and story text.

use crate::entity::Kind;
use crate::synth::Surface;

/// `#` wall, `.` floor, `P` player, `E` monster, `X` exit, `L` pillar,
/// `o` objective, `b` battery, `c` bottle, `n` note, `g` noisy floor,
/// `h` corpse, `H` hanging body.
pub struct Chapter {
    pub name: &'static str,
    pub monster: Kind,
    pub grid: &'static [&'static str],
    /// Shown on the card before the level.
    pub briefing: [&'static str; 3],
    /// What the player is told on arrival.
    pub goal: &'static str,
    /// Plural name of the objective, for the counter.
    pub objective: &'static str,
    pub prompt: &'static str,
    /// Seconds the interact key must be held for an objective.
    pub hold: f32,
    /// How the monster works, shown on the card and after a death.
    pub rule: &'static str,
    pub notes: [&'static str; 3],
    pub wall: [f32; 3],
    pub floor: [f32; 3],
    pub trim: [f32; 3],
    /// Palette used while the player keeps the default phosphor.
    pub palette: usize,
    pub ambient: f32,
    /// How quickly distance fades to black.
    pub fog: f32,
    /// What the floor and the noisy patches are made of.
    pub surface: Surface,
    pub hazard: Surface,
    /// How much faster than usual the monster starts.
    pub speed: f32,
    /// Colour of the objective.
    pub token: [f32; 3],
    /// Trees instead of walls, and no ceiling.
    pub outdoors: bool,
}

pub const CHAPTERS: [Chapter; 6] = [
    Chapter {
        name: "I. THE HUM",
        monster: Kind::Listener,
        grid: &[
            "###############",
            "#P..#..n..#..o#",
            "#.#.#.###.#.#.#",
            "#c#...#h..#.#.#",
            "#.#####.###.#.#",
            "#...g.#..g..#b#",
            "###.#.#####.#.#",
            "#o..#..L..#...#",
            "#.###..gg.###H#",
            "#.#..h#.#..n#.#",
            "#.#.###.###.#c#",
            "#n#...#..o#...#",
            "#.###.###.###.#",
            "#..b..#...g..EX",
            "###############",
        ],
        briefing: [
            "Yellow rooms. Wet carpet. A light you cannot find.",
            "A green door, sealed. A box beside it with empty sockets.",
            "Something with no eyes is chewing.",
        ],
        goal: "FIND 3 FUSES. MAKE NO SOUND.",
        objective: "FUSES",
        prompt: "[E] TAKE FUSE",
        hold: 0.0,
        rule: "IT is blind. When it screams, do not move. Throw bottles.",
        notes: [
            "It counts you on the way down.",
            "Stand still. It only hears what wants to leave.",
            "You have written this before. Look at the hand.",
        ],
        wall: [0.79, 0.74, 0.37],
        floor: [0.60, 0.55, 0.24],
        trim: [0.36, 0.31, 0.14],
        palette: 1,
        ambient: 0.16,
        fog: 0.02,
        surface: Surface::Carpet,
        hazard: Surface::Glass,
        speed: 1.0,
        token: [1.0, 0.78, 0.20],
        outdoors: false,
    },
    Chapter {
        name: "II. THE BATHS",
        monster: Kind::Drowned,
        grid: &[
            "###################",
            "#P#..gg.ng#.gg.gng#",
            "#.###.#.#g#.###.#g#",
            "#.g.#b#.g.g.gg.g#.#",
            "###g#.#g####o#g.#g#",
            "#.#.#g#.gh#...gg..#",
            "#.#o###g#.#g#g###.#",
            "#.#.g.gL#..g#..ggn#",
            "#g#.#.####.c#g#####",
            "#g...b#.....#.#.g.#",
            "#c###gg.#o#g#.#b#.#",
            "#...#g#g#g..#.#...#",
            "###.#g#..g###L#.###",
            "#ggo#ggL#..c.ggE.X#",
            "###################",
        ],
        briefing: [
            "Tiled halls. Black water lying perfectly still.",
            "Four valves will drain the way out.",
            "Do not let your feet tell it where you are.",
        ],
        goal: "OPEN 4 VALVES. STAY ON DRY TILE.",
        objective: "VALVES",
        prompt: "HOLD [E] TO TURN THE VALVE",
        hold: 1.2,
        rule: "In water it is fast and feels you. On dry tile it is nearly blind.",
        notes: [
            "The water keeps the shape of everyone who stood in it.",
            "It cannot hold you on dry ground.",
            "Two of you went in. One is still counting.",
        ],
        wall: [0.45, 0.66, 0.66],
        floor: [0.30, 0.45, 0.47],
        trim: [0.14, 0.24, 0.26],
        palette: 4,
        ambient: 0.13,
        fog: 0.035,
        surface: Surface::Tile,
        hazard: Surface::Water,
        speed: 1.04,
        token: [1.0, 0.30, 0.20],
        outdoors: false,
    },
    Chapter {
        name: "III. THE WARD",
        monster: Kind::Nurse,
        grid: &[
            "#################",
            "#P....#...H...#o#",
            "#.###.#.#####.#.#",
            "#.#b..#.#n..#...#",
            "#.#.###.#.#.###.#",
            "#...#h....#...#.#",
            "###.#.##L##.#.#c#",
            "#o..#.#ggg#.#...#",
            "#.###.#ggg#.###.#",
            "#.#n..##.##...#.#",
            "#.#.#o....b.#.#.#",
            "#.c.#.###.###.#.#",
            "#.###.#o..#n..#.#",
            "#..b..#.#...#.EX#",
            "#################",
        ],
        briefing: [
            "Rows of beds. Sheets tied down over nothing.",
            "Four tapes hold the code to the service door.",
            "She only moves in the dark you are not looking at.",
        ],
        goal: "TAKE 4 TAPES. KEEP YOUR LIGHT ON HER.",
        objective: "TAPES",
        prompt: "[E] TAKE TAPE",
        hold: 0.0,
        rule: "She cannot move while your light holds her. Save the battery.",
        notes: [
            "Patient insists the trees followed them indoors.",
            "Do not blink for her. She takes it as permission.",
            "Discharge: never. Reason: not yet empty.",
        ],
        wall: [0.72, 0.78, 0.80],
        floor: [0.36, 0.44, 0.46],
        trim: [0.42, 0.05, 0.04],
        palette: 4,
        ambient: 0.12,
        fog: 0.035,
        surface: Surface::Tile,
        hazard: Surface::Water,
        speed: 1.08,
        token: [0.85, 0.90, 0.95],
        outdoors: false,
    },
    Chapter {
        name: "IV. THE ARCHIVE",
        monster: Kind::Echo,
        grid: &[
            "###################",
            "#P#..L...b..g..o..#",
            "#.#.#...###.####..#",
            "#..c.g..#...#.....#",
            "#######b....#.#.#.#",
            "#.....#...#.#.c...#",
            "#.#########o###.#.#",
            "#.b..g..L.#..h..#n#",
            "#.#####...#####g#.#",
            "#.....n.#...#...g.#",
            "#.###.#.#...#.#.#.#",
            "#...#...#...#.#n.g#",
            "###o..#.#####.###.#",
            "#...#.#...o.#....g#",
            "#.###......g#.#####",
            "#c....#h..#..H.E.X#",
            "###################",
        ],
        briefing: [
            "Shelves to the ceiling. Every folder is thin.",
            "Four pages have your name. Take them back.",
            "Behind you, someone is walking exactly where you walked.",
        ],
        goal: "TAKE 4 PAGES. NEVER CROSS YOUR OWN PATH.",
        objective: "PAGES",
        prompt: "[E] TAKE PAGE",
        hold: 0.0,
        rule: "It follows your footsteps and never leaves them. Keep moving. Do not double back.",
        notes: [
            "Every page is your name. The dates are tomorrow.",
            "You are not finished walking behind yourself.",
            "Visitor returned. Visitor returned. Visitor",
        ],
        wall: [0.34, 0.24, 0.16],
        floor: [0.22, 0.17, 0.12],
        trim: [0.55, 0.45, 0.28],
        palette: 2,
        ambient: 0.2,
        fog: 0.045,
        surface: Surface::Carpet,
        hazard: Surface::Glass,
        speed: 1.12,
        token: [0.95, 0.92, 0.80],
        outdoors: false,
    },
    Chapter {
        name: "V. THE NEST",
        monster: Kind::Mother,
        grid: &[
            "###################",
            "#P....#.....#....o#",
            "#.##..#.###.#.###.#",
            "#.#b.....n..#.#h..#",
            "#.#.###.###...#.#.#",
            "#...#.....#.###.#.#",
            "###...#L#.......#c#",
            "#o..#.....#.#.#...#",
            "#.#.###.#.#.#.###.#",
            "#.#n....#...#...#.#",
            "#.#####.###.###.#.#",
            "#...c.#..b..#n....#",
            "#.###...###...###.#",
            "#..H..#..o....#.EX#",
            "###################",
        ],
        briefing: [
            "The walls are warm. The floor gives.",
            "Three sacs are breathing. One of them breathes like you.",
            "She is patient, and she only runs in straight lines.",
        ],
        goal: "BURN 3 SACS.",
        objective: "SACS",
        prompt: "HOLD [E] TO BURN THE SAC",
        hold: 1.8,
        rule: "She charges straight. Turn a corner and she stuns herself. Light draws her.",
        notes: [
            "She does not keep them. She makes them again.",
            "Some of hers come out holding a torch.",
            "If one has your face, do not help it.",
        ],
        wall: [0.52, 0.12, 0.10],
        floor: [0.34, 0.07, 0.07],
        trim: [0.70, 0.55, 0.45],
        palette: 5,
        ambient: 0.17,
        fog: 0.03,
        surface: Surface::Flesh,
        hazard: Surface::Water,
        speed: 1.14,
        token: [0.55, 0.03, 0.02],
        outdoors: false,
    },
    Chapter {
        name: "VI. THE ROOTS",
        monster: Kind::Moth,
        grid: &[
            "#####################",
            "#P#..H...n.........H#",
            "#.#.###.#######o#####",
            "#.#...#c#......g....#",
            "#.#####.#.#####.#h#.#",
            "#....n#.....n.......#",
            "#####.#.#.###.###.#o#",
            "#..h#gg...........#.#",
            "#...#.#.#o####...c#.#",
            "#b#.#.#...#.#.b...#.#",
            "#.#.#.#.#.g.#.###.#.#",
            "#.#.H.#.#.#.....#.Hg#",
            "#.#.#####.###.#h##.##",
            "#.#...c.....o...g...#",
            "#.#o#...####..#.#.###",
            "#.....#gb.....#..E.X#",
            "#####################",
        ],
        briefing: [
            "The wood again. Under it, this time.",
            "Five cold lamps mark the way back up.",
            "Something above the branches is looking for a light.",
        ],
        goal: "LIGHT 5 LAMPS. THEN HIDE YOUR OWN.",
        objective: "LAMPS",
        prompt: "HOLD [E] TO LIGHT THE LAMP",
        hold: 1.5,
        rule: "It sees only light. Switch yours off and it loses you.",
        notes: [
            "The lamps were put out so you would stop coming back.",
            "It cannot find what does not shine.",
            "You were the door. You were always the door.",
        ],
        wall: [0.17, 0.14, 0.12],
        floor: [0.13, 0.11, 0.08],
        trim: [0.10, 0.08, 0.06],
        palette: 4,
        ambient: 0.1,
        fog: 0.06,
        surface: Surface::Earth,
        hazard: Surface::Water,
        speed: 1.18,
        token: [1.0, 0.85, 0.40],
        outdoors: true,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Level;

    #[test]
    fn every_level_can_be_finished() {
        for chapter in &CHAPTERS {
            assert!(chapter
                .grid
                .iter()
                .all(|r| r.len() == chapter.grid[0].len()));
            let level = Level::new(chapter.grid);
            assert_ne!(level.exit, (0.0, 0.0), "{}", chapter.name);
            let notes = level
                .items
                .iter()
                .filter(|i| i.kind == crate::level::Item::Note);
            assert_eq!(notes.count(), 3, "{}", chapter.name);
            let targets = level.items.iter().map(|i| i.pos).chain([level.exit]);
            for target in targets {
                assert!(
                    !level.find_path(level.player_spawn, target).is_empty(),
                    "{} {target:?}",
                    chapter.name
                );
            }
        }
    }
}
