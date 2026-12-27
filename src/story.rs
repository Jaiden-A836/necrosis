//! The story: scenes played out in front of the player, the choices in them and
//! the endings they lead to. Speech is murmured and subtitled.

mod script;

use crate::body::{Look, Stance};
use serde::{Deserialize, Serialize};

/// Who is speaking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    Rick,
    Mika,
    Okoro,
    Sand,
    Stranger,
    Zero,
}

impl Who {
    pub fn name(self) -> &'static str {
        match self {
            Who::Rick => "RICK",
            Who::Mika => "MIKA",
            Who::Okoro => "OKORO",
            Who::Sand => "DR. SAND (RADIO)",
            Who::Stranger => "MAN",
            Who::Zero => "ANA",
        }
    }

    /// Which murmured voice.
    pub fn voice(self) -> usize {
        self as usize
    }

    pub fn look(self) -> Look {
        let mut look = match self {
            Who::Rick => Look::human([0.20, 0.34, 0.26], [0.12, 0.14, 0.18]),
            Who::Mika => {
                let mut l = Look::human([0.20, 0.36, 0.28], [0.12, 0.14, 0.18]);
                l.scale = 0.95;
                l.girth = 0.9;
                l
            }
            Who::Okoro => {
                let mut l = Look::human([0.14, 0.18, 0.34], [0.09, 0.10, 0.15]);
                l.scale = 0.97;
                l.skin.tint *= 0.62;
                l
            }
            Who::Sand => Look::human([0.82, 0.82, 0.80], [0.25, 0.24, 0.22]),
            Who::Stranger => Look::human([0.55, 0.42, 0.26], [0.22, 0.20, 0.18]),
            Who::Zero => {
                let mut l = Look::human([0.8, 0.8, 0.82], [0.6, 0.6, 0.6]);
                l.scale = 0.72;
                l.girth = 0.75;
                l
            }
        };
        // The man in the road has already turned.
        look.alive = self != Who::Stranger;
        look
    }
}

/// What the story remembers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Flags {
    pub stayed_with_mika: bool,
    pub opened_door: bool,
    pub told_okoro: bool,
    pub okoro_alive: bool,
    pub has_evidence: bool,
    /// Kept the suppressant by giving Mika a quick end.
    pub kept_dose: bool,
    pub gave_blood: bool,
    pub carried_cure: bool,
    pub met_okoro: bool,
}

/// The seven decisions, each with two answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Mika,
    Door,
    Bite,
    Water,
    Mercy,
    Blood,
    Cure,
}

impl Choice {
    pub const ALL: [Choice; 7] = [
        Choice::Mika,
        Choice::Door,
        Choice::Bite,
        Choice::Water,
        Choice::Mercy,
        Choice::Blood,
        Choice::Cure,
    ];

    pub fn options(self) -> [&'static str; 2] {
        match self {
            Choice::Mika => ["Stay with Mika", "Run while you can"],
            Choice::Door => ["Open the door", "Leave him"],
            Choice::Bite => ["Show her the bite", "Pull your sleeve down"],
            Choice::Water => ["Pull Okoro out", "Grab the evidence case"],
            Choice::Mercy => ["End it for Mika", "Give Mika your only dose"],
            Choice::Blood => ["Give Sand your blood", "Broadcast what Halden did"],
            Choice::Cure => ["Carry the cure out in you", "Burn it, and you with it"],
        }
    }

    /// The answer taken if the player waits too long.
    pub fn default_answer(self) -> usize {
        match self {
            Choice::Mika | Choice::Mercy | Choice::Cure => 0,
            Choice::Door | Choice::Bite | Choice::Water | Choice::Blood => 1,
        }
    }

    pub fn record(self, answer: usize, flags: &mut Flags) {
        let first = answer == 0;
        match self {
            Choice::Mika => flags.stayed_with_mika = first,
            Choice::Door => flags.opened_door = first,
            Choice::Bite => flags.told_okoro = first,
            Choice::Water => {
                flags.okoro_alive = first;
                flags.has_evidence = !first;
            }
            Choice::Mercy => flags.kept_dose = first,
            Choice::Blood => flags.gave_blood = first,
            Choice::Cure => flags.carried_cure = first,
        }
    }
}

/// Seconds to answer before the choice is made for you.
pub const CHOICE_SECS: f32 = 12.0;

/// Something a scene's actor or camera does.
#[derive(Clone, Copy, Debug)]
pub enum Beat {
    Say(Who, &'static str),
    Think(&'static str),
    Wait(f32),
    /// Puts someone `ahead` metres in front and `side` to the right.
    Enter(Who, f32, f32, Stance),
    Walk(Who, f32, f32, f32),
    Pose(Who, Stance),
    Leave(Who),
    /// Blood bursts from someone.
    Wound(Who),
    Shot,
    Crash,
    Scare,
    Ask(Choice),
    /// Plays one list or the other.
    If(fn(&Flags) -> bool, &'static [Beat], &'static [Beat]),
    /// Darkness comes (true) or lifts.
    Black(bool),
    /// Looking out of the windscreen as the road goes by.
    Drive(bool),
    /// Flat on your back or back on your feet.
    Fallen(bool),
    Met,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneId {
    Prologue,
    FirstContact,
    TrappedMan,
    Glass,
    Okoro,
    Stairwell,
    Basement,
    Water,
    Drain,
    Pulse,
    Warden,
    Mika,
    Sand,
    Mother,
    Decision,
    Root,
    PatientZero,
    Last,
}

impl SceneId {
    pub const ALL: [SceneId; 18] = [
        SceneId::Prologue,
        SceneId::FirstContact,
        SceneId::TrappedMan,
        SceneId::Glass,
        SceneId::Okoro,
        SceneId::Stairwell,
        SceneId::Basement,
        SceneId::Water,
        SceneId::Drain,
        SceneId::Pulse,
        SceneId::Warden,
        SceneId::Mika,
        SceneId::Sand,
        SceneId::Mother,
        SceneId::Decision,
        SceneId::Root,
        SceneId::PatientZero,
        SceneId::Last,
    ];

    pub fn beats(self) -> &'static [Beat] {
        script::beats(self)
    }
}

/// Someone standing in a scene, relative to where the player started watching.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub who: Who,
    pub ahead: f32,
    pub side: f32,
    pub stance: Stance,
    goal: (f32, f32),
    pace: f32,
    pub phase: f32,
}

/// Something a scene asks the game to do.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Speak(Who, f32),
    Shot,
    Crash,
    Scare,
    Wound(Who),
    Chose(Choice, usize),
}

/// A scene being played.
pub struct Scene {
    pub id: SceneId,
    queue: std::collections::VecDeque<Beat>,
    timer: f32,
    pub line: Option<(Who, &'static str, bool)>,
    pub choice: Option<Choice>,
    pub actors: Vec<Actor>,
    pub black: f32,
    black_goal: f32,
    pub driving: bool,
    pub fallen: bool,
    /// Seconds since it began.
    pub age: f32,
    /// How far the head has turned to the driver, 0 to 1.
    pub glance: f32,
    /// Rise or fall of the gaze toward whoever is in front.
    pub tilt: f32,
}

fn reading_time(text: &str) -> f32 {
    1.6 + text.chars().count() as f32 * 0.052
}

impl Scene {
    pub fn new(id: SceneId) -> Self {
        Scene {
            id,
            queue: id.beats().iter().copied().collect(),
            timer: 0.0,
            line: None,
            choice: None,
            actors: Vec::new(),
            black: 0.0,
            black_goal: 0.0,
            driving: false,
            fallen: false,
            age: 0.0,
            glance: 0.0,
            tilt: 0.0,
        }
    }

    pub fn done(&self) -> bool {
        self.queue.is_empty() && self.timer <= 0.0 && self.choice.is_none()
    }

    /// Seconds left to answer.
    pub fn time_left(&self) -> f32 {
        self.timer.max(0.0)
    }

    /// Takes an answer to the question on screen.
    pub fn answer(&mut self, answer: usize, flags: &mut Flags, cues: &mut Vec<Cue>) {
        if let Some(choice) = self.choice.take() {
            choice.record(answer.min(1), flags);
            cues.push(Cue::Chose(choice, answer.min(1)));
            self.timer = 0.0;
        }
    }

    /// Drops the current line so the next beat comes at once.
    pub fn hurry(&mut self) {
        if self.choice.is_none() {
            self.timer = 0.0;
        }
    }

    /// Runs to the end without the showing, stopping only at a question.
    pub fn skip(&mut self, flags: &mut Flags, cues: &mut Vec<Cue>) {
        if self.choice.is_some() {
            return;
        }
        self.timer = 0.0;
        self.line = None;
        while let Some(beat) = self.queue.pop_front() {
            match beat {
                Beat::Ask(_) => {
                    self.step(beat, flags, cues);
                    return;
                }
                Beat::Say(..) | Beat::Think(_) | Beat::Wait(_) => {}
                Beat::Shot | Beat::Crash | Beat::Scare | Beat::Wound(_) => {}
                _ => self.step(beat, flags, cues),
            }
        }
        // Anyone still walking has arrived.
        for a in &mut self.actors {
            (a.ahead, a.side) = a.goal;
            a.pace = 0.0;
            if a.stance == Stance::Walk {
                a.stance = Stance::Stand;
            }
        }
        self.black = self.black_goal;
    }

    fn actor(&mut self, who: Who) -> Option<&mut Actor> {
        self.actors.iter_mut().find(|a| a.who == who)
    }

    fn step(&mut self, beat: Beat, flags: &mut Flags, cues: &mut Vec<Cue>) {
        match beat {
            Beat::Say(who, text) => {
                self.timer = reading_time(text);
                self.line = Some((who, text, false));
                cues.push(Cue::Speak(who, self.timer));
            }
            Beat::Think(text) => {
                self.timer = reading_time(text);
                self.line = Some((Who::Rick, text, true));
            }
            Beat::Wait(secs) => {
                self.timer = secs;
                self.line = None;
            }
            Beat::Enter(who, ahead, side, stance) => {
                self.actors.retain(|a| a.who != who);
                self.actors.push(Actor {
                    who,
                    ahead,
                    side,
                    stance,
                    goal: (ahead, side),
                    pace: 0.0,
                    phase: 0.0,
                });
            }
            Beat::Walk(who, ahead, side, pace) => {
                if let Some(a) = self.actor(who) {
                    a.goal = (ahead, side);
                    a.pace = pace;
                    a.stance = if pace > 2.0 {
                        Stance::Run
                    } else {
                        Stance::Walk
                    };
                }
            }
            Beat::Pose(who, stance) => {
                if let Some(a) = self.actor(who) {
                    // A pose ends any walk under way.
                    (a.goal, a.pace) = ((a.ahead, a.side), 0.0);
                    a.stance = stance;
                }
            }
            Beat::Leave(who) => self.actors.retain(|a| a.who != who),
            Beat::Wound(who) => cues.push(Cue::Wound(who)),
            Beat::Shot => cues.push(Cue::Shot),
            Beat::Crash => cues.push(Cue::Crash),
            Beat::Scare => cues.push(Cue::Scare),
            Beat::Ask(choice) => {
                self.choice = Some(choice);
                self.timer = CHOICE_SECS;
            }
            Beat::If(test, yes, no) => {
                let list = if test(flags) { yes } else { no };
                for &beat in list.iter().rev() {
                    self.queue.push_front(beat);
                }
            }
            Beat::Black(on) => self.black_goal = f32::from(on),
            Beat::Drive(on) => self.driving = on,
            Beat::Fallen(on) => self.fallen = on,
            Beat::Met => flags.met_okoro = true,
        }
    }

    pub fn update(&mut self, dt: f32, flags: &mut Flags, cues: &mut Vec<Cue>) {
        self.age += dt;
        let look = self.driving && matches!(self.line, Some((Who::Mika, _, _)));
        self.glance += (f32::from(look) - self.glance) * (dt * 3.0).min(1.0);
        self.black += (self.black_goal - self.black).clamp(-dt * 1.6, dt * 1.6);
        for a in &mut self.actors {
            a.phase += dt
                * if a.pace > 0.0 {
                    1.2 + a.pace * 2.4
                } else {
                    1.2
                };
            if a.pace > 0.0 {
                let (dx, dz) = (a.goal.0 - a.ahead, a.goal.1 - a.side);
                let d = dx.hypot(dz);
                let step = a.pace * dt;
                if d <= step {
                    (a.ahead, a.side) = a.goal;
                    a.pace = 0.0;
                    if a.stance == Stance::Walk {
                        a.stance = Stance::Stand;
                    }
                } else {
                    a.ahead += dx / d * step;
                    a.side += dz / d * step;
                }
            }
        }
        self.timer -= dt;
        if self.timer > 0.0 {
            return;
        }
        if let Some(choice) = self.choice {
            self.answer(choice.default_answer(), flags, cues);
        }
        self.line = None;
        while self.timer <= 0.0 {
            let Some(beat) = self.queue.pop_front() else {
                break;
            };
            self.step(beat, flags, cues);
        }
    }
}

/// How the night ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Cure,
    Spread,
    Burn,
    Turn,
}

impl Ending {
    pub fn of(f: &Flags) -> Ending {
        if !f.carried_cure {
            Ending::Burn
        } else if !f.kept_dose && !f.gave_blood {
            Ending::Turn
        } else if f.gave_blood && !f.has_evidence {
            Ending::Spread
        } else {
            Ending::Cure
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Ending::Cure => "DAYBREAK",
            Ending::Spread => "CARRIER",
            Ending::Burn => "CLEAN BURN",
            Ending::Turn => "THE HOST",
        }
    }

    pub fn text(self, f: &Flags) -> Vec<&'static str> {
        let mut out = match self {
            Ending::Cure => vec![
                "Rick walks out of Saint Orsola at six in the morning.",
                "His blood holds the Graft still. In a month there is a vaccine.",
            ],
            Ending::Spread => vec![
                "Rick walks out, and Halden's people are waiting with a needle.",
                "They have his blood. By spring the Graft is on three continents.",
            ],
            Ending::Burn => vec![
                "The fuel lines open and the Root screams with every mouth it has.",
                "Rick does not try the stairs. The city wakes to smoke, and nothing else.",
            ],
            Ending::Turn => vec![
                "Rick makes it to the street. The dose went to someone else.",
                "He sits down against the wall, and waits, and feels his hand start to think.",
            ],
        };
        out.push(if f.okoro_alive {
            "Officer Okoro testifies for eleven days and does not once lower their eyes."
        } else {
            "Officer Okoro's name is on a plaque that does not say how."
        });
        out.push(if f.has_evidence {
            "The yellow case reaches a newsroom. Halden's board is arrested."
        } else if f.gave_blood {
            "Halden calls it a tragic accident, and is believed."
        } else {
            "The broadcast is called a hoax, then quietly stops being called one."
        });
        if f.opened_door {
            out.push("A man named Bram Cole tells anyone who will listen that a paramedic opened a door.");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(id: SceneId, flags: &mut Flags, answer: usize) -> Vec<Cue> {
        let mut scene = Scene::new(id);
        let mut cues = Vec::new();
        for _ in 0..60_000 {
            scene.update(1.0 / 60.0, flags, &mut cues);
            if scene.choice.is_some() {
                scene.answer(answer, flags, &mut cues);
            }
            if scene.done() {
                return cues;
            }
        }
        panic!("{id:?} never ends");
    }

    #[test]
    fn every_scene_ends_and_can_be_skipped() {
        for id in SceneId::ALL {
            for answer in 0..2 {
                play(id, &mut Flags::default(), answer);
            }
            let mut scene = Scene::new(id);
            let (mut flags, mut cues) = (Flags::default(), Vec::new());
            for _ in 0..8 {
                scene.skip(&mut flags, &mut cues);
                scene.answer(0, &mut flags, &mut cues);
            }
            scene.skip(&mut flags, &mut cues);
            assert!(scene.done(), "{id:?}");
        }
    }

    #[test]
    fn every_choice_is_asked_somewhere_and_changes_something() {
        let mut asked = Vec::new();
        for id in SceneId::ALL {
            for cue in play(id, &mut Flags::default(), 0) {
                if let Cue::Chose(c, _) = cue {
                    asked.push(c);
                }
            }
        }
        for choice in Choice::ALL {
            assert!(asked.contains(&choice), "{choice:?}");
            let (mut a, mut b) = (Flags::default(), Flags::default());
            choice.record(0, &mut a);
            choice.record(1, &mut b);
            assert_ne!(a, b);
        }
    }

    #[test]
    fn all_four_endings_can_be_reached() {
        let mut seen = Vec::new();
        for bits in 0..128u32 {
            let mut f = Flags::default();
            for (i, choice) in Choice::ALL.into_iter().enumerate() {
                choice.record((bits >> i & 1) as usize, &mut f);
            }
            let ending = Ending::of(&f);
            assert!(!ending.text(&f).is_empty());
            if !seen.contains(&ending) {
                seen.push(ending);
            }
        }
        assert_eq!(seen.len(), 4);
    }
}
