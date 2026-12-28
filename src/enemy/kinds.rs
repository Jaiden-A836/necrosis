//! The table of every kind of infected: how it looks, senses and fights.

use crate::body::{Look, Plan};
use crate::mesh::Skin;
use crate::texture::Tex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Patient,
    Staff,
    Police,
    Crawler,
    Runner,
    Nurse,
    Orderly,
    Riot,
    Screamer,
    Bloater,
    Bloomed,
    Trine,
    Regrown,
    Shed,
    Hound,
    SplitHound,
    Rats,
    Crows,
    Weaver,
    Flayed,
    Drowned,
    Lurcher,
    Choir,
    Warden,
    Surgeon,
    Eel,
    Mother,
    PatientZero,
}

/// What makes a kind different in a fight.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traits {
    pub leaps: bool,
    pub bursts: bool,
    pub screams: bool,
    /// Shots to the front of the body do little.
    pub armoured: bool,
    pub grabs: bool,
    /// Only lives in water.
    pub aquatic: bool,
    /// Grows back health while standing.
    pub heals: bool,
    /// Leaves its dead host and takes another.
    pub sheds: bool,
    /// Calls up smaller things.
    pub breeds: bool,
    /// Cannot be put down for good until the story says so.
    pub hunts_you: bool,
    pub boss: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Spec {
    pub name: &'static str,
    pub health: f32,
    /// Grafts showing on the body.
    pub grafts: usize,
    pub walk: f32,
    pub run: f32,
    pub damage: f32,
    /// How far it sees ahead, in metres. Zero is blind.
    pub sight: f32,
    /// How far a full racket carries to it.
    pub hearing: f32,
    pub radius: f32,
    pub reach: f32,
    /// Which of the six voices it uses.
    pub voice: usize,
    pub traits: Traits,
}

const NO: Traits = Traits {
    leaps: false,
    bursts: false,
    screams: false,
    armoured: false,
    grabs: false,
    aquatic: false,
    heals: false,
    sheds: false,
    breeds: false,
    hunts_you: false,
    boss: false,
};

impl Kind {
    pub const ALL: [Kind; 28] = [
        Kind::Patient,
        Kind::Staff,
        Kind::Police,
        Kind::Crawler,
        Kind::Runner,
        Kind::Nurse,
        Kind::Orderly,
        Kind::Riot,
        Kind::Screamer,
        Kind::Bloater,
        Kind::Bloomed,
        Kind::Trine,
        Kind::Regrown,
        Kind::Shed,
        Kind::Hound,
        Kind::SplitHound,
        Kind::Rats,
        Kind::Crows,
        Kind::Weaver,
        Kind::Flayed,
        Kind::Drowned,
        Kind::Lurcher,
        Kind::Choir,
        Kind::Warden,
        Kind::Surgeon,
        Kind::Eel,
        Kind::Mother,
        Kind::PatientZero,
    ];

    pub fn spec(self) -> Spec {
        let s = |name, health, walk, run, damage, sight, hearing, voice| Spec {
            name,
            health,
            grafts: 0,
            walk,
            run,
            damage,
            sight,
            hearing,
            radius: 0.36,
            reach: 1.25,
            voice,
            traits: NO,
        };
        match self {
            Kind::Patient => s("Infected patient", 90.0, 0.7, 1.9, 14.0, 9.0, 16.0, 1),
            Kind::Staff => s("Infected staff", 100.0, 0.8, 2.1, 14.0, 10.0, 16.0, 1),
            Kind::Police => s("Infected officer", 130.0, 0.8, 2.0, 16.0, 11.0, 16.0, 1),
            Kind::Crawler => s("Crawler", 60.0, 0.6, 1.3, 10.0, 7.0, 14.0, 1),
            Kind::Runner => s("Runner", 80.0, 1.4, 4.3, 13.0, 13.0, 20.0, 0),
            Kind::Nurse => Spec {
                reach: 1.5,
                ..s("Nurse", 100.0, 1.3, 3.9, 18.0, 12.0, 18.0, 2)
            },
            Kind::Orderly => Spec {
                radius: 0.55,
                reach: 1.7,
                traits: Traits { grabs: true, ..NO },
                ..s("Orderly", 280.0, 0.9, 2.3, 26.0, 10.0, 14.0, 4)
            },
            Kind::Riot => Spec {
                traits: Traits {
                    armoured: true,
                    ..NO
                },
                ..s("Riot officer", 170.0, 0.9, 2.1, 18.0, 11.0, 14.0, 1)
            },
            Kind::Screamer => Spec {
                traits: Traits {
                    screams: true,
                    ..NO
                },
                ..s("Screamer", 70.0, 0.8, 1.6, 8.0, 12.0, 22.0, 0)
            },
            Kind::Bloater => Spec {
                radius: 0.55,
                traits: Traits { bursts: true, ..NO },
                ..s("Bloater", 120.0, 0.55, 1.2, 30.0, 8.0, 12.0, 4)
            },
            Kind::Bloomed => Spec {
                grafts: 1,
                reach: 1.7,
                ..s("Bloomed", 140.0, 1.0, 2.8, 22.0, 9.0, 22.0, 5)
            },
            Kind::Trine => Spec {
                grafts: 3,
                traits: Traits { grabs: true, ..NO },
                ..s("Trine", 120.0, 0.9, 2.4, 20.0, 11.0, 18.0, 5)
            },
            Kind::Regrown => Spec {
                traits: Traits { heals: true, ..NO },
                ..s("Regrown", 150.0, 1.0, 2.9, 18.0, 11.0, 18.0, 3)
            },
            Kind::Shed => Spec {
                traits: Traits { sheds: true, ..NO },
                ..s("Shed", 90.0, 0.9, 2.2, 14.0, 10.0, 16.0, 3)
            },
            Kind::Hound => Spec {
                radius: 0.32,
                traits: Traits { leaps: true, ..NO },
                ..s("Hound", 55.0, 1.6, 5.2, 11.0, 14.0, 24.0, 3)
            },
            Kind::SplitHound => Spec {
                radius: 0.34,
                grafts: 1,
                traits: Traits { leaps: true, ..NO },
                ..s("Split hound", 90.0, 1.5, 5.0, 17.0, 12.0, 24.0, 3)
            },
            Kind::Rats => Spec {
                radius: 0.3,
                reach: 0.9,
                ..s("Rats", 45.0, 1.2, 2.8, 4.0, 6.0, 16.0, 5)
            },
            Kind::Crows => Spec {
                radius: 0.3,
                reach: 1.0,
                ..s("Crows", 35.0, 1.0, 4.0, 5.0, 8.0, 26.0, 2)
            },
            Kind::Weaver => Spec {
                radius: 0.55,
                traits: Traits { leaps: true, ..NO },
                ..s("Weaver", 130.0, 1.4, 3.8, 20.0, 12.0, 18.0, 5)
            },
            Kind::Flayed => Spec {
                reach: 1.5,
                traits: Traits { leaps: true, ..NO },
                ..s("Flayed", 140.0, 1.0, 4.6, 24.0, 0.0, 30.0, 0)
            },
            Kind::Drowned => Spec {
                traits: Traits {
                    grabs: true,
                    aquatic: true,
                    ..NO
                },
                ..s("Drowned", 110.0, 1.0, 2.6, 16.0, 5.0, 18.0, 1)
            },
            Kind::Lurcher => Spec {
                radius: 0.45,
                reach: 2.1,
                ..s("Lurcher", 210.0, 0.8, 2.6, 30.0, 10.0, 16.0, 4)
            },
            Kind::Choir => Spec {
                radius: 0.75,
                reach: 1.9,
                grafts: 3,
                traits: Traits {
                    grabs: true,
                    screams: true,
                    ..NO
                },
                ..s("Choir", 320.0, 0.7, 1.7, 28.0, 10.0, 20.0, 4)
            },
            Kind::Warden => Spec {
                radius: 0.55,
                reach: 1.9,
                traits: Traits {
                    hunts_you: true,
                    ..NO
                },
                ..s("The Warden", 520.0, 1.5, 2.9, 30.0, 40.0, 40.0, 4)
            },
            Kind::Surgeon => Spec {
                radius: 0.6,
                reach: 2.1,
                grafts: 3,
                traits: Traits {
                    boss: true,
                    leaps: true,
                    ..NO
                },
                ..s("The Surgeon", 500.0, 1.2, 3.4, 26.0, 40.0, 40.0, 2)
            },
            Kind::Eel => Spec {
                radius: 0.8,
                reach: 2.4,
                grafts: 3,
                traits: Traits {
                    boss: true,
                    aquatic: true,
                    ..NO
                },
                ..s("The Eel", 600.0, 1.6, 3.6, 28.0, 40.0, 40.0, 5)
            },
            Kind::Mother => Spec {
                radius: 0.9,
                reach: 2.4,
                grafts: 3,
                traits: Traits {
                    boss: true,
                    breeds: true,
                    screams: true,
                    ..NO
                },
                ..s("The Mother", 800.0, 0.6, 1.3, 30.0, 40.0, 40.0, 4)
            },
            Kind::PatientZero => Spec {
                radius: 0.5,
                reach: 1.9,
                grafts: 3,
                traits: Traits {
                    boss: true,
                    leaps: true,
                    ..NO
                },
                ..s("Patient Zero", 420.0, 1.1, 3.2, 26.0, 40.0, 40.0, 0)
            },
        }
    }

    /// The body of this kind; `seed` varies clothes and skin.
    pub fn look(self, seed: u32) -> Look {
        let pick = |options: &[[f32; 3]]| options[seed as usize % options.len()];
        let trousers = pick(&[[0.20, 0.22, 0.30], [0.25, 0.20, 0.16], [0.16, 0.16, 0.18]]);
        let shirt = pick(&[
            [0.42, 0.38, 0.32],
            [0.30, 0.36, 0.45],
            [0.48, 0.22, 0.18],
            [0.34, 0.40, 0.28],
            [0.44, 0.42, 0.38],
        ]);
        let mut l = Look::human(shirt, trousers);
        let pallor = [
            [0.66, 0.70, 0.60],
            [0.60, 0.62, 0.62],
            [0.72, 0.66, 0.54],
            [0.50, 0.52, 0.48],
        ];
        // Grey and bloodless, and dark enough not to flare in the torch.
        l.skin.tint *= glam::Vec3::from_array(pallor[seed as usize % pallor.len()]) * 0.74;
        let gown = Skin::new(Tex::Gown, [0.62, 0.62, 0.6]).span(0.6);
        let flesh = Skin::new(Tex::Flesh, [0.85, 0.75, 0.70])
            .gloss(0.35)
            .span(0.6);
        let raw = Skin::new(Tex::Muscle, [0.72, 0.6, 0.58])
            .gloss(0.45)
            .span(0.3);
        let scrubs = |c| Skin::new(Tex::Cloth, c).span(0.6);
        match self {
            Kind::Patient => {
                if !seed.is_multiple_of(3) {
                    l.top = gown;
                    l.legs = l.skin;
                }
            }
            Kind::Staff => {
                l.top = scrubs(pick(&[
                    [0.25, 0.50, 0.48],
                    [0.50, 0.52, 0.50],
                    [0.24, 0.36, 0.58],
                ]));
                l.legs = scrubs([0.22, 0.42, 0.42]);
            }
            Kind::Police | Kind::Riot => {
                l.top = scrubs([0.14, 0.18, 0.30]);
                l.legs = scrubs([0.08, 0.09, 0.13]);
                l.armour = self == Kind::Riot;
            }
            Kind::Crawler => {
                l.top = gown;
                l.legs = raw;
            }
            Kind::Runner => {
                l.girth = 0.86;
                l.top = raw;
            }
            Kind::Nurse => {
                l.girth = 0.85;
                l.top = scrubs([0.52, 0.48, 0.45]);
                l.legs = l.skin;
                l.blades = true;
                l.hair = seed.is_multiple_of(2);
                l.eyes = false;
            }
            Kind::Orderly => {
                l.scale = 1.22;
                l.girth = 1.5;
                l.top = scrubs([0.46, 0.48, 0.44]);
                l.hair = false;
            }
            Kind::Screamer => {
                l.girth = 0.75;
                l.top = gown;
                l.legs = l.skin;
                l.hair = false;
            }
            Kind::Bloater => {
                l.girth = 2.1;
                l.top = Skin::new(Tex::Graft, [0.75, 0.85, 0.55])
                    .gloss(1.0)
                    .glow(0.08)
                    .span(0.5);
                l.hair = false;
            }
            Kind::Bloomed => {
                l.bloomed = true;
                l.top = gown;
                l.skin = flesh;
            }
            Kind::Trine => {
                l.girth = 1.2;
                l.scale = 1.08;
                l.top = flesh;
                l.hair = false;
            }
            Kind::Regrown => {
                l.skin = Skin::new(Tex::Muscle, [0.8, 0.55, 0.5])
                    .gloss(0.5)
                    .span(0.45);
                l.top = l.skin;
                l.hair = false;
            }
            Kind::Shed => {
                l.skin.tint *= 0.6;
                l.eyes = false;
            }
            Kind::Hound | Kind::SplitHound => {
                l.plan = Plan::Quad;
                l.skin = Skin::new(Tex::Flesh, [0.36, 0.28, 0.24])
                    .gloss(0.4)
                    .span(0.4);
                l.bloomed = self == Kind::SplitHound;
            }
            Kind::Rats => {
                l.plan = Plan::Swarm;
                l.skin = Skin::new(Tex::Hair, [0.8, 0.7, 0.65]).gloss(0.3).span(0.2);
                l.top = flesh;
            }
            Kind::Crows => {
                l.plan = Plan::Flyer;
                l.skin = Skin::new(Tex::Hair, [0.25, 0.25, 0.3]).gloss(0.5).span(0.2);
                l.top = Skin::new(Tex::Vinyl, [0.6, 0.5, 0.3]);
            }
            Kind::Weaver => {
                l.plan = Plan::Ceiling;
                l.skin = Skin::new(Tex::Vinyl, [0.26, 0.16, 0.14])
                    .gloss(0.85)
                    .span(0.5);
                l.top = Skin::new(Tex::Metal, [0.35, 0.22, 0.18])
                    .gloss(0.8)
                    .span(0.3);
            }
            Kind::Flayed => {
                l.skin = raw;
                l.top = raw;
                l.legs = raw;
                l.hair = false;
                l.eyes = false;
                l.girth = 0.92;
                l.scale = 1.05;
            }
            Kind::Drowned => {
                l.skin = Skin::new(Tex::Flesh, [0.45, 0.62, 0.62])
                    .gloss(0.95)
                    .span(0.6);
                l.top = scrubs([0.14, 0.22, 0.22]).gloss(0.8);
                l.girth = 1.15;
                l.hair = false;
            }
            Kind::Lurcher => {
                l.lurch = true;
                l.girth = 1.2;
                l.top = flesh;
                l.hair = false;
            }
            Kind::Choir => {
                l.plan = Plan::Fused;
                l.skin = flesh;
                l.legs = raw;
                l.scale = 1.05;
            }
            Kind::Warden => {
                l.scale = 1.32;
                l.girth = 1.35;
                l.top = Skin::new(Tex::Vinyl, [0.11, 0.10, 0.09])
                    .gloss(0.55)
                    .span(0.6);
                l.legs = l.top;
                l.skin.tint *= 0.65;
                l.hair = false;
            }
            Kind::Surgeon => {
                l.scale = 1.3;
                l.girth = 1.25;
                l.top = Skin::new(Tex::Gown, [0.6, 0.55, 0.5]).gloss(0.6).span(0.6);
                l.blades = true;
                l.lurch = true;
                l.hair = false;
            }
            Kind::Eel => {
                l.plan = Plan::Serpent;
                l.scale = 1.45;
                l.skin = Skin::new(Tex::Flesh, [0.35, 0.42, 0.38])
                    .gloss(1.0)
                    .span(0.7);
            }
            Kind::Mother => {
                l.plan = Plan::Fused;
                l.scale = 1.55;
                l.skin = Skin::new(Tex::Graft, [1.1, 0.9, 0.85])
                    .gloss(0.9)
                    .glow(0.05)
                    .span(0.7);
                l.legs = raw;
            }
            Kind::PatientZero => {
                l.scale = 1.12;
                l.girth = 0.8;
                l.skin = Skin::new(Tex::Flesh, [1.15, 1.1, 1.1])
                    .gloss(0.5)
                    .glow(0.05)
                    .span(0.6);
                l.top = gown;
                l.legs = l.skin;
                l.hair = true;
            }
        }
        l
    }
}
