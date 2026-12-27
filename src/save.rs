//! Progress and settings, stored as JSON.

use crate::inventory::Inventory;
use crate::story::Flags;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FOV_OPTIONS: [f32; 4] = [55.0, 65.0, 75.0, 85.0];
pub const RETRO_OPTIONS: [(f32, &str); 3] = [(1.0, "FULL"), (0.45, "LIGHT"), (0.0, "OFF")];
pub const BRIGHTNESS_OPTIONS: [f32; 5] = [0.8, 0.9, 1.0, 1.2, 1.45];
pub const SENS_DEFAULT: f32 = 0.0022;
pub const SENS_MIN: f32 = 0.0008;
pub const SENS_MAX: f32 = 0.0050;
pub const TRACKS: [&str; 4] = ["OFF", "THE HUM BENEATH", "BOWED DARK", "HOLLOW CHOIR"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub volume: f32,
    pub muted: bool,
    pub track: usize,
    pub sensitivity: f32,
    pub fov: f32,
    /// Index into `RETRO_OPTIONS`.
    pub retro: usize,
    pub brightness: f32,
    pub head_bob: bool,
    pub gore: bool,
    pub big_subtitles: bool,
    pub fullscreen: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            volume: 0.85,
            muted: false,
            track: 1,
            sensitivity: SENS_DEFAULT,
            fov: 65.0,
            retro: 0,
            brightness: 1.0,
            head_bob: true,
            gore: true,
            big_subtitles: false,
            fullscreen: false,
        }
    }
}

impl Settings {
    /// Forces values read from disk back into range.
    fn sanitize(&mut self) {
        let d = Settings::default();
        if !self.volume.is_finite() {
            self.volume = d.volume;
        }
        if !self.sensitivity.is_finite() {
            self.sensitivity = d.sensitivity;
        }
        self.volume = self.volume.clamp(0.0, 1.0);
        self.sensitivity = self.sensitivity.clamp(SENS_MIN, SENS_MAX);
        if !FOV_OPTIONS.contains(&self.fov) {
            self.fov = d.fov;
        }
        self.retro %= RETRO_OPTIONS.len();
        if !BRIGHTNESS_OPTIONS.contains(&self.brightness) {
            self.brightness = d.brightness;
        }
        self.track %= TRACKS.len();
    }

    /// Volume steps by 10%; stepping up from full wraps to silent.
    pub fn step_volume(&mut self, up: bool) {
        self.volume = if up && self.volume >= 0.99 {
            0.0
        } else {
            let d = if up { 0.1 } else { -0.1 };
            (((self.volume + d) * 100.0).round() / 100.0).clamp(0.0, 1.0)
        };
    }

    pub fn step_sensitivity(&mut self, up: bool) {
        self.sensitivity = if up && self.sensitivity >= SENS_MAX - 0.0001 {
            SENS_MIN
        } else {
            let d = if up { 0.0004 } else { -0.0004 };
            (((self.sensitivity + d) * 10000.0).round() / 10000.0).clamp(SENS_MIN, SENS_MAX)
        };
    }

    pub fn step_fov(&mut self, up: bool) {
        let n = FOV_OPTIONS.len();
        let i = FOV_OPTIONS.iter().position(|&f| f == self.fov).unwrap_or(0);
        self.fov = FOV_OPTIONS[(i + if up { 1 } else { n - 1 }) % n];
    }

    pub fn step_retro(&mut self, up: bool) {
        let n = RETRO_OPTIONS.len();
        self.retro = (self.retro + if up { 1 } else { n - 1 }) % n;
    }

    pub fn step_brightness(&mut self, up: bool) {
        let n = BRIGHTNESS_OPTIONS.len();
        let i = BRIGHTNESS_OPTIONS
            .iter()
            .position(|&b| b == self.brightness)
            .unwrap_or(2);
        self.brightness = BRIGHTNESS_OPTIONS[(i + if up { 1 } else { n - 1 }) % n];
    }

    pub fn step_track(&mut self, up: bool) {
        let n = TRACKS.len();
        self.track = (self.track + if up { 1 } else { n - 1 }) % n;
    }
}

/// Where a run stands, taken at the start of a chapter and at each save point.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Checkpoint {
    pub chapter: usize,
    pub pos: (f32, f32),
    pub yaw: f32,
    pub health: f32,
    pub inventory: Inventory,
    /// Index into `combat::WEAPONS` of the weapon in hand.
    pub weapon: usize,
    /// Rounds loaded in each weapon.
    pub loaded: [u32; 5],
    pub upgrades: [u32; 5],
    pub keys: [bool; 3],
    pub unlocked: Vec<usize>,
    pub taken: Vec<usize>,
    pub killed: Vec<usize>,
    pub events: Vec<usize>,
    pub files: Vec<usize>,
    pub flags: Flags,
    pub assisted: bool,
    pub seconds: f32,
    /// State of each window, as `game::extras::Pane`.
    pub windows: Vec<u8>,
    pub safe_open: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Save {
    pub version: u32,
    pub checkpoint: Option<Checkpoint>,
    pub deaths: u32,
    /// One bit per ending seen.
    pub endings: u32,
    pub settings: Settings,
}

pub const VERSION: u32 = 1;

pub struct Store {
    path: Option<PathBuf>,
    pub data: Save,
    /// Shown to the player when the file could not be read or written.
    pub error: Option<String>,
}

impl Store {
    /// A store that never touches the disk.
    pub fn memory() -> Self {
        Store {
            path: None,
            data: Save::default(),
            error: None,
        }
    }

    pub fn open(path: &Path) -> Self {
        let mut store = Store {
            path: Some(path.to_path_buf()),
            data: Save::default(),
            error: None,
        };
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Save>(&text) {
                Ok(data) => store.data = data,
                Err(e) => store.error = Some(format!("Save file is corrupt, starting fresh: {e}")),
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => store.error = Some(format!("Cannot read save file: {e}")),
        }
        store.data.settings.sanitize();
        if let Some(c) = &mut store.data.checkpoint {
            c.chapter = c.chapter.min(crate::campaign::CHAPTERS.len() - 1);
            c.weapon %= crate::combat::WEAPONS.len();
        }
        store
    }

    pub fn write(&mut self) {
        let Some(path) = &self.path else { return };
        let result = (|| -> std::io::Result<()> {
            if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir)?;
            }
            let tmp = path.with_extension("tmp");
            std::fs::write(&tmp, serde_json::to_string_pretty(&self.data)?)?;
            std::fs::rename(&tmp, path)
        })();
        if let Err(e) = result {
            self.error = Some(format!("Cannot write save file: {e}"));
        }
    }
}

/// `$HOME/Library/Application Support` on macOS, XDG data dir elsewhere.
pub fn default_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library/Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| home.map(|h| h.join(".local/share")))
    };
    base.map(|b| b.join("necrosis/save.json"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        let d = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf();
        // Tests write inside the shared build directory, not the source tree.
        std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or(d)
            .join(format!("necrosis-test-{}", std::process::id()))
    }

    #[test]
    fn round_trip_and_bad_files() {
        let path = dir().join("save.json");
        let mut s = Store::open(&path);
        assert!(s.error.is_none() && s.data.checkpoint.is_none());
        s.data.checkpoint = Some(Checkpoint::default());
        s.data.settings.fov = 75.0;
        s.write();
        assert_eq!(Store::open(&path).data, s.data);

        std::fs::write(&path, "{ not json").unwrap();
        let bad = Store::open(&path);
        assert!(bad.error.is_some() && bad.data == Save::default());

        std::fs::write(
            &path,
            r#"{"settings":{"volume":9,"fov":3,"retro":99,"track":99}}"#,
        )
        .unwrap();
        let odd = Store::open(&path).data.settings;
        assert_eq!(
            (odd.volume, odd.fov, odd.retro, odd.track),
            (1.0, 65.0, 0, 3)
        );
        std::fs::remove_dir_all(dir()).unwrap();
    }

    #[test]
    fn steps_wrap_and_clamp() {
        let mut s = Settings {
            volume: 1.0,
            sensitivity: SENS_MAX,
            ..Default::default()
        };
        s.step_volume(true);
        s.step_sensitivity(true);
        assert_eq!((s.volume, s.sensitivity), (0.0, SENS_MIN));
        s.step_volume(false);
        s.step_fov(false);
        assert_eq!((s.volume, s.fov), (0.0, 55.0));
    }
}
