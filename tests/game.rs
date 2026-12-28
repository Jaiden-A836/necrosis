//! Whole-game checks, driven through the same commands a player gives.

use necrosis::app::{App, Input, Screen};
use necrosis::body::Part;
use necrosis::campaign::CHAPTERS;
use necrosis::enemy::{Enemy, Kind, Rest};
use necrosis::game::{self, Commands, Game, Out};
use necrosis::gfx::{Canvas, Key};
use necrosis::inventory::Item;
use necrosis::level::{ahead, heading, Point};
use necrosis::save::Store;
use necrosis::story::Ending;

const DT: f32 = 1.0 / 60.0;

fn chapter(index: usize) -> Game {
    let mut carry = game::fresh(false);
    carry.chapter = index;
    let mut g = Game::enter(&carry);
    g.scene = None;
    g
}

fn quiet(mut g: Game) -> Game {
    g.enemies.clear();
    g.triggers.clear();
    g
}

fn steps(g: &mut Game, c: Commands, n: usize) {
    for _ in 0..n {
        g.step(DT, c);
    }
}

/// Runs any scene to its end, answering with the first choice.
fn watch(g: &mut Game) {
    for _ in 0..600 {
        if g.scene.is_none() {
            return;
        }
        let choosing = g.scene.as_ref().is_some_and(|s| s.choice.is_some());
        g.step(
            DT,
            Commands {
                answer: choosing.then_some(0),
                skip: !choosing,
                ..Default::default()
            },
        );
    }
    panic!("scene never ended");
}

fn face(g: &mut Game, at: Point) {
    g.player.yaw = heading(g.player.pos, at);
}

/// A foe straight ahead in the open hall of the first chapter.
fn hall(kind: Kind, far: f32) -> Game {
    let mut g = quiet(chapter(0));
    g.player.pos = g.level.center((3, 8));
    g.player.yaw = std::f32::consts::FRAC_PI_2;
    let at = ahead(g.player.pos, g.player.yaw, far);
    let mut e = Enemy::new(kind, at, Rest::Stand, 1);
    e.yaw = g.player.yaw + std::f32::consts::PI;
    g.enemies.push(e);
    g
}

const AIM: Commands = Commands {
    forward: 0.0,
    strafe: 0.0,
    run: false,
    crouch: false,
    aim: true,
    turn: (0.0, 0.0),
    fire: false,
    knife: false,
    firing: false,
    reload: false,
    interact: false,
    flashlight: false,
    crouch_toggle: false,
    quick_turn: false,
    weapon: None,
    firebomb: false,
    flash: false,
    heal: false,
    answer: None,
    skip: false,
    advance: false,
};

#[test]
fn shooting_spends_rounds_downs_an_enemy_and_reloading_refills() {
    let mut g = hall(Kind::Patient, 4.0);
    let loaded = g.loaded[1];
    let spare = g.reserve();
    for _ in 0..loaded {
        g.step(DT, Commands { fire: true, ..AIM });
        g.player.pitch = -0.08;
        g.player.yaw = std::f32::consts::FRAC_PI_2;
        steps(&mut g, AIM, 25);
        if g.enemies[0].down() {
            break;
        }
    }
    assert!(g.enemies[0].down(), "{:?}", g.enemies[0].wounds);
    assert!(g.loaded[1] < loaded);
    let used = loaded - g.loaded[1];
    steps(
        &mut g,
        Commands {
            reload: true,
            ..AIM
        },
        1,
    );
    steps(&mut g, AIM, 120);
    assert_eq!(g.loaded[1], 12);
    assert!(g.reserve() < spare || used == 0);
}

#[test]
fn walls_stop_bullets() {
    let mut g = quiet(chapter(0));
    let level = &g.level;
    // Two rooms with a wall between them.
    let (from, to) = (level.center((1, 1)), level.center((5, 1)));
    g.player.pos = from;
    face(&mut g, to);
    g.enemies
        .push(Enemy::new(Kind::Patient, to, Rest::Stand, 0));
    assert!(g.aim(g.eye(), g.forward(), 40.0).is_none());
}

#[test]
fn a_downed_body_can_be_finished_and_stays_down() {
    let mut g = hall(Kind::Patient, 1.2);
    let mut rng = fastrand::Rng::with_seed(1);
    let from = g.player.pos;
    while !g.enemies[0].down() {
        g.enemies[0].hit(Part::Torso, 30.0, 0.0, false, from, &mut rng);
    }
    assert_eq!(g.prompt().as_deref(), Some("Finish it"));
    steps(
        &mut g,
        Commands {
            interact: true,
            ..Default::default()
        },
        1,
    );
    assert!(!g.enemies[0].alive());
}

#[test]
fn a_trine_needs_all_three_grafts_broken() {
    let mut g = hall(Kind::Trine, 2.0);
    let mut rng = fastrand::Rng::with_seed(1);
    let from = g.player.pos;
    let e = &mut g.enemies[0];
    for i in 0..3 {
        assert!(e.alive());
        for _ in 0..10 {
            e.hit(Part::Graft(i), 40.0, 0.0, true, from, &mut rng);
        }
    }
    assert!(!e.alive());
}

#[test]
fn a_grab_can_be_broken() {
    let mut g = hall(Kind::Orderly, 1.4);
    g.enemies[0].wake();
    for _ in 0..600 {
        g.step(DT, Commands::default());
        if g.grab.is_some() {
            break;
        }
    }
    assert!(g.grab.is_some());
    for _ in 0..game::STRUGGLE {
        g.step(
            DT,
            Commands {
                interact: true,
                ..Default::default()
            },
        );
    }
    assert!(g.grab.is_none() && g.player.health > 0.0);
}

#[test]
fn an_unfought_enemy_kills_and_the_game_says_so() {
    let mut g = hall(Kind::Runner, 4.0);
    g.enemies[0].wake();
    let mut died = false;
    for _ in 0..60 * 60 {
        g.step(DT, Commands::default());
        died |= g.out.contains(&Out::Died);
        g.out.clear();
    }
    assert!(died);
}

#[test]
fn a_locked_door_opens_only_with_its_key() {
    let mut g = quiet(chapter(0));
    let i = g
        .level
        .doors
        .iter()
        .position(|d| d.lock == Some(0))
        .expect("a locked door");
    let door = g.level.doors[i].at;
    g.player.pos = (door.0 - 1.8, door.1);
    face(&mut g, door);
    g.interact();
    assert!(g.level.doors[i].shut() && g.level.doors[i].lock.is_some());
    let key = g
        .level
        .markers
        .iter()
        .find(|m| m.sign == b'a')
        .expect("a key")
        .at;
    g.player.pos = key;
    steps(&mut g, Commands::default(), 2);
    assert!(g.keys[0]);
    g.player.pos = (door.0 - 1.8, door.1);
    face(&mut g, door);
    g.interact();
    steps(&mut g, Commands::default(), 60);
    assert!(!g.level.doors[i].shut() && g.level.doors[i].lock.is_none());
}

#[test]
fn a_save_restores_the_run() {
    let mut g = chapter(0);
    g.enemies[0].finish();
    g.keys[0] = true;
    g.items[0].taken = true;
    g.inventory.add(Item::Shells, 5);
    g.player.pos = g.level.center((3, 8));
    g.player.health = 41.0;
    g.flags.opened_door = true;
    let c = g.checkpoint();
    let back = Game::load(&c);
    assert!(!back.enemies[0].alive() && back.enemies[1].alive());
    assert!(back.keys[0] && back.items[0].taken && back.flags.opened_door);
    assert_eq!(back.inventory, g.inventory);
    assert_eq!((back.player.pos, back.player.health), (g.player.pos, 41.0));
}

#[test]
fn every_chapter_can_be_finished() {
    for index in 0..CHAPTERS.len() {
        let mut g = chapter(index);
        watch(&mut g);
        // Collect what is needed and remove what would interrupt.
        g.keys = [true; 3];
        g.triggers.clear();
        for e in &mut g.enemies {
            e.finish();
        }
        steps(&mut g, Commands::default(), 2);
        if index == CHAPTERS.len() - 1 {
            watch(&mut g);
            assert!(g.escape.is_some(), "carrying the cure starts the escape");
        }
        g.player.pos = g.level.exit;
        g.interact();
        let mut done = Vec::new();
        for _ in 0..5 {
            done.append(&mut g.out);
            watch(&mut g);
            done.append(&mut g.out);
        }
        let finished = done
            .iter()
            .any(|o| matches!(o, Out::ChapterDone | Out::Ended(_)));
        assert!(finished, "chapter {index}: {done:?}");
    }
}

#[test]
fn a_boss_has_to_die_before_the_way_opens() {
    let mut g = chapter(1);
    g.scene = None;
    g.player.pos = g.level.exit;
    g.interact();
    assert!(g.out.iter().all(|o| *o != Out::ChapterDone) && g.scene.is_none());
}

#[test]
fn burning_it_all_ends_the_game_at_once() {
    let mut g = chapter(5);
    g.triggers.clear();
    for e in &mut g.enemies {
        e.finish();
    }
    steps(&mut g, Commands::default(), 1);
    let mut ended = None;
    for _ in 0..600 {
        let choosing = g.scene.as_ref().is_some_and(|s| s.choice.is_some());
        g.step(
            DT,
            Commands {
                answer: choosing.then_some(1),
                skip: !choosing,
                ..Default::default()
            },
        );
        for o in g.out.drain(..) {
            if let Out::Ended(e) = o {
                ended = Some(e);
            }
        }
    }
    assert_eq!(ended, Some(Ending::Burn));
}

#[test]
fn the_prologue_leads_to_the_first_chapter() {
    let mut g = Game::prologue(false);
    let mut done = false;
    for _ in 0..60 * 240 {
        g.step(DT, Commands::default());
        done |= g.out.contains(&Out::ChapterDone);
        g.out.clear();
        if done {
            break;
        }
    }
    assert!(done);
    let next = g.next_chapter();
    assert_eq!(next.chapter, 0);
    assert!(Game::enter(&next).scene.is_some());
}

fn press(app: &mut App, key: Key) {
    app.update(
        DT,
        &Input {
            pressed: vec![key],
            ..Default::default()
        },
    );
}

#[test]
fn the_menus_start_pause_and_return() {
    let mut app = App::new(Store::memory(), 1);
    let mut canvas = Canvas::new(1280, 720);
    app.draw(&mut canvas);
    press(&mut app, Key::Enter);
    assert_eq!(app.screen, Screen::Difficulty);
    press(&mut app, Key::Enter);
    assert_eq!(app.screen, Screen::Playing);
    assert!(app.game.prologue);
    press(&mut app, Key::Escape);
    assert_eq!(app.screen, Screen::Paused);
    press(&mut app, Key::Escape);
    assert_eq!(app.screen, Screen::Playing);
    app.draw(&mut canvas);
}

#[test]
fn every_screen_can_be_set_up_and_drawn() {
    let mut names: Vec<String> = [
        "menu",
        "difficulty",
        "prologue",
        "fight",
        "gore",
        "case",
        "box",
        "file",
        "settings",
        "pause",
        "death",
        "window",
        "strongbox",
    ]
    .map(String::from)
    .to_vec();
    names.extend((1..=6).flat_map(|i| {
        [
            format!("card:{i}"),
            format!("chapter:{i}"),
            format!("safe:{i}"),
        ]
    }));
    names.extend((0..Kind::ALL.len()).flat_map(|i| [format!("kind:{i}"), format!("down:{i}")]));
    names.extend((0..18).map(|i| format!("scene:{i}")));
    names.extend((0..4).map(|i| format!("ending:{i}")));
    let mut canvas = Canvas::new(960, 540);
    for name in names {
        let mut app = App::new(Store::memory(), 1);
        app.stage(&name).unwrap_or_else(|e| panic!("{name}: {e}"));
        app.view = canvas.size();
        for _ in 0..30 {
            app.update(DT, &Input::default());
        }
        app.draw(&mut canvas);
        if let Some(world) = app.world() {
            assert!(
                world
                    .moving
                    .indices
                    .iter()
                    .all(|&i| (i as usize) < world.moving.vertices.len()),
                "{name}"
            );
        }
    }
    assert!(App::new(Store::memory(), 1).stage("nowhere").is_err());
}

/// Run by hand in a release build: `cargo test --release frame_time -- --ignored --nocapture`.
#[test]
#[ignore = "needs a graphics card and prints a timing"]
fn frame_time() {
    use necrosis::gpu::Gpu;
    let mut gpu = Gpu::headless().expect("no graphics card");
    let mut app = App::new(Store::memory(), 1);
    app.stage("gore").unwrap();
    let mut canvas = Canvas::new(1280, 720);
    app.view = canvas.size();
    app.update(DT, &Input::default());
    app.draw(&mut canvas);
    let world = app.world().unwrap();
    gpu.capture(Some(&world), &canvas).unwrap();
    let start = std::time::Instant::now();
    for _ in 0..120 {
        gpu.capture(Some(&world), &canvas).unwrap();
    }
    println!(
        "{:.2} ms a frame",
        start.elapsed().as_secs_f64() * 1000.0 / 120.0
    );
}

#[test]
fn a_boarded_window_holds_and_an_open_one_lets_something_in() {
    let mut g = quiet(chapter(0));
    let w = g.windows[0];
    g.player.pos = w.at;
    g.board(0);
    steps(&mut g, Commands::default(), 700);
    assert!(g.enemies.is_empty());

    let mut g = quiet(chapter(0));
    g.player.pos = g.windows[0].at;
    steps(&mut g, Commands::default(), 700);
    assert_eq!(g.enemies.len(), 1);
    assert_eq!(
        Game::load(&g.checkpoint()).windows[0].pane,
        g.windows[0].pane
    );
}

#[test]
fn every_safe_opens_with_the_code_written_in_its_chapter() {
    for (i, info) in CHAPTERS.iter().enumerate() {
        let Some(safe) = info.safe else { continue };
        let [a, b, c] = safe.code;
        let written = format!("{a}-{b}-{c}");
        assert!(
            info.files.iter().any(|f| f.text.contains(&written)),
            "{}",
            info.name
        );
        let mut g = quiet(chapter(i));
        assert!(g.strongbox.is_some(), "{}", info.name);
        assert!(!g.try_safe([0, 0, 0]));
        assert!(g.try_safe(safe.code));
        assert!(Game::load(&g.checkpoint()).strongbox.unwrap().open);
    }
}

#[test]
fn death_takes_the_shape_of_what_did_it() {
    use necrosis::game::extras::Fate;
    assert_eq!(Fate::of(Some(Kind::Hound)), Fate::Torn);
    assert_eq!(Fate::of(Some(Kind::Warden)), Fate::Thrown);
    assert_eq!(Fate::of(None), Fate::Buried);
    let mut g = quiet(chapter(0));
    let at = ahead(g.player.pos, g.player.yaw, 1.0);
    g.enemies
        .push(Enemy::new(Kind::Patient, at, Rest::Stand, 0));
    g.enemies[0].wake();
    g.player.health = 0.01;
    for _ in 0..600 {
        g.step(DT, Commands::default());
        if g.dying.is_some() {
            break;
        }
    }
    assert_eq!(g.dying.expect("still alive").fate, Fate::Bitten);
}

#[test]
fn the_quick_knife_cuts_with_a_gun_still_in_hand() {
    let mut g = hall(Kind::Patient, 1.2);
    let held = g.weapon;
    let before = g.enemies[0].wounds.health;
    let cut = Commands {
        knife: true,
        aim: false,
        ..AIM
    };
    g.step(1.0 / 60.0, cut);
    assert_eq!(
        g.enemies[0].wounds.health, before,
        "the blade takes a moment"
    );
    for _ in 0..20 {
        g.step(1.0 / 60.0, Commands { aim: false, ..AIM });
    }
    assert!(g.enemies[0].wounds.health < before);
    assert_eq!(g.weapon, held);
}
