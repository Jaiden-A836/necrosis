//! Drives whole sessions through the app with scripted input.

use liminal_backrooms::app::{Action, App, Input, Screen};
use liminal_backrooms::gfx::{Canvas, Key};
use liminal_backrooms::save::Store;
use liminal_backrooms::{HEIGHT, WIDTH};

const DT: f32 = 1.0 / 60.0;

fn idle(app: &mut App, secs: f32) {
    for _ in 0..(secs / DT) as usize {
        app.update(DT, &Input::default());
    }
}

fn press(app: &mut App, key: Key) {
    app.update(
        DT,
        &Input {
            down: vec![key],
            pressed: vec![key],
            ..Default::default()
        },
    );
}

fn click(app: &mut App, action: Action) {
    let r = app
        .buttons()
        .into_iter()
        .find(|b| b.action == action)
        .unwrap_or_else(|| panic!("no {action:?} button"))
        .rect;
    let at = Some((r.x + r.w / 2, r.y + r.h / 2));
    app.update(
        DT,
        &Input {
            mouse: at,
            left: true,
            ..Default::default()
        },
    );
}

/// Menu, through the whole story, into the maze.
fn start() -> App {
    let mut app = App::new(Store::memory(), 11);
    click(&mut app, Action::Play);
    idle(&mut app, 1.0);
    assert_eq!(app.screen, Screen::Story);
    press(&mut app, Key::Space);
    for _ in 0..(90.0 / DT) as usize {
        app.update(DT, &Input::default());
        if app.screen == Screen::Playing {
            break;
        }
    }
    assert_eq!(app.screen, Screen::Playing);
    assert!(app.store.data.intro_completed);
    idle(&mut app, 0.5);
    app
}

#[test]
fn walking_to_the_green_door_wins() {
    let mut app = start();
    let path = app.level.find_path(app.player.pos, app.level.exit);
    let mut waypoint = 0;
    for _ in 0..(120.0 / DT) as usize {
        // Keep the creature out of the way; this test is about the route.
        app.entity.reset(app.level.entity_spawn);
        let goal = path[waypoint.min(path.len() - 1)];
        let (dx, dz) = (goal.0 - app.player.pos.0, goal.1 - app.player.pos.1);
        if dx.hypot(dz) < 0.3 {
            waypoint += 1;
        }
        app.player.yaw = dx.atan2(-dz);
        app.update(
            DT,
            &Input {
                down: vec![Key::W],
                ..Default::default()
            },
        );
        if app.screen != Screen::Playing {
            break;
        }
    }
    assert_eq!(app.screen, Screen::Escaped);
    assert!(app.store.data.best_escape_secs.is_some_and(|t| t > 5.0));
}

#[test]
fn standing_in_front_of_it_loses_and_retry_restarts() {
    let mut app = start();
    app.entity.pos = (app.player.pos.0 + 5.0, app.player.pos.1);
    app.entity.yaw = -std::f32::consts::FRAC_PI_2;
    idle(&mut app, 8.0);
    assert_eq!(app.screen, Screen::Death);
    press(&mut app, Key::R);
    idle(&mut app, 1.0);
    assert_eq!(app.screen, Screen::Loading);
    idle(&mut app, 2.5);
    press(&mut app, Key::Space);
    idle(&mut app, 1.0);
    assert_eq!(app.screen, Screen::Playing);
    assert!(!app.entity.caught && app.run_time < 2.0);
}

#[test]
fn pause_settings_and_resume_keep_the_run() {
    let mut app = start();
    let before = app.run_time;
    press(&mut app, Key::Escape);
    assert_eq!(app.screen, Screen::Paused);
    idle(&mut app, 2.0);
    assert_eq!(app.run_time, before);
    click(&mut app, Action::OpenSettings);
    let fov = app.store.data.settings.fov;
    click(&mut app, Action::Fov);
    assert!(app.store.data.settings.fov > fov);
    press(&mut app, Key::Escape);
    assert_eq!(app.screen, Screen::Paused);
    click(&mut app, Action::MainMenu);
    idle(&mut app, 1.0);
    click(&mut app, Action::Resume);
    idle(&mut app, 3.5);
    press(&mut app, Key::Space);
    idle(&mut app, 0.6);
    assert_eq!(app.screen, Screen::Playing);
    assert!(app.run_time >= before);
}

#[test]
fn losing_focus_pauses() {
    let mut app = start();
    app.update(
        DT,
        &Input {
            focus_lost: true,
            ..Default::default()
        },
    );
    assert_eq!(app.screen, Screen::Paused);
}

#[test]
fn escape_alone_never_quits() {
    let mut app = App::new(Store::memory(), 3);
    press(&mut app, Key::Escape);
    assert!(!app.quit);
    // It highlights Quit, so a deliberate Enter still leaves.
    press(&mut app, Key::Enter);
    assert!(app.quit);

    let mut app = start();
    app.stage("gameover").unwrap();
    press(&mut app, Key::Escape);
    idle(&mut app, 1.0);
    assert!(!app.quit && app.screen == Screen::Menu);
}

#[test]
fn right_click_never_presses_quit() {
    let mut app = App::new(Store::memory(), 4);
    let r = app
        .buttons()
        .into_iter()
        .find(|b| b.action == Action::Quit)
        .unwrap()
        .rect;
    app.update(
        DT,
        &Input {
            mouse: Some((r.x + 1, r.y + 1)),
            right: true,
            ..Default::default()
        },
    );
    assert!(!app.quit);
}

#[test]
fn the_story_waits_in_the_background() {
    let mut app = App::new(Store::memory(), 5);
    click(&mut app, Action::Play);
    idle(&mut app, 1.0);
    let timer = app.story.timer;
    for _ in 0..600 {
        app.update(
            DT,
            &Input {
                background: true,
                ..Default::default()
            },
        );
    }
    assert_eq!(app.story.timer, timer);
}

#[test]
fn every_button_fits_at_any_window_shape() {
    for (w, h) in [
        (800, 450),
        (1280, 720),
        (1280, 693),
        (1919, 1079),
        (1152, 720),
    ] {
        let mut canvas = Canvas::new(w, h);
        for name in App::SCENES {
            let mut app = App::new(Store::memory(), 1);
            app.store.data.has_played = true;
            app.stage(name).unwrap();
            app.draw(&mut canvas);
            for b in app.buttons() {
                let r = b.rect;
                assert!(
                    r.x >= 0 && r.y >= 0 && r.x + r.w <= w as i32 && r.y + r.h <= h as i32,
                    "{name} {:?} at {w}x{h}",
                    b.action
                );
            }
        }
    }
}

#[test]
fn every_scene_draws() {
    let mut canvas = Canvas::new(WIDTH, HEIGHT);
    for name in App::SCENES {
        let mut app = App::new(Store::memory(), 1);
        app.stage(name).unwrap();
        app.update(DT, &Input::default());
        app.draw(&mut canvas);
        assert!(canvas.px.iter().any(|&p| p != canvas.px[0]), "{name}");
    }
    assert!(App::new(Store::memory(), 1).stage("nope").is_err());
}
