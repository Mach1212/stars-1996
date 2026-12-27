//! The computer the original runs on: Windows for Workgroups 3.11 in DOSBox-X, with Stars! as its shell.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::thread::sleep;
use std::time::{Duration, Instant};

use stars_protocol::play::{Action, Files};
use stars_protocol::Bytes;

use crate::screen::{Picture, Screen, ScreenError};

/// What DOSBox-X is set to, without its drives.
const SETTINGS: &str = include_str!("../../../tools/reference/dosbox.conf");
const DISPLAY: &str = ":77";
/// How long the screen, and Windows with Stars! in it, may take to come up.
const SCREEN_PATIENCE: Duration = Duration::from_secs(20);
const START_PATIENCE: Duration = Duration::from_secs(90);
const AGAIN: Duration = Duration::from_millis(250);
/// The title of Stars! has hundreds of colors. What Windows shows before it has sixteen at most.
const COLORS: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum MachineError {
    #[error("{0}")]
    Screen(#[from] ScreenError),
    #[error("{0}: {1}")]
    File(PathBuf, io::Error),
    #[error("{0} did not start: {1}")]
    Program(&'static str, io::Error),
    #[error("the original did not come up in time")]
    Slow,
    #[error("the original does not run: start it again")]
    Ended,
    #[error("{0:?} is not the name of a file")]
    Name(String),
}

type Result<T, E = MachineError> = std::result::Result<T, E>;

pub struct Machine {
    /// The folder with `STARS.exe`, `STARS!.HLP`, `STARS.INI` and `WINDOWS`.
    original: PathBuf,
    /// A folder to write in.
    work: PathBuf,
    screen: Screen,
    dosbox: Option<Child>,
    /// Ends with this program.
    _server: Child,
}

impl Machine {
    pub fn new(original: PathBuf, work: PathBuf) -> Result<Self> {
        let size = format!(
            "{}x{}x24",
            stars_protocol::play::WIDTH,
            stars_protocol::play::HEIGHT
        );
        let server = Command::new("Xvfb")
            .args([DISPLAY, "-screen", "0", &size, "-nolisten", "tcp"])
            .spawn()
            .map_err(|error| MachineError::Program("Xvfb", error))?;
        let begun = Instant::now();
        let screen = loop {
            match Screen::connect(DISPLAY) {
                Ok(screen) => break screen,
                Err(error) if begun.elapsed() > SCREEN_PATIENCE => return Err(error.into()),
                Err(_) => sleep(AGAIN),
            }
        };
        Ok(Self {
            original,
            work,
            screen,
            dosbox: None,
            _server: server,
        })
    }

    /// Starts the original anew with nothing but these files on its drive S:.
    pub fn start(&mut self, files: &Files) -> Result<Picture> {
        self.stop();
        let games = self.games();
        for folder in [self.windows(), games.clone()] {
            if folder.exists() {
                fs::remove_dir_all(&folder).map_err(|error| MachineError::File(folder, error))?;
            }
        }
        fs::create_dir_all(&games).map_err(|error| MachineError::File(games.clone(), error))?;
        for (name, Bytes(bytes)) in files {
            let plain = |c: char| c.is_ascii_alphanumeric() || "!#$%&'()-@^_`{}~.".contains(c);
            if name.starts_with('.') || !name.chars().all(plain) {
                return Err(MachineError::Name(name.clone()));
            }
            write(&games.join(name.to_ascii_uppercase()), bytes)?;
        }
        // Windows writes into its own folder while it runs.
        copy(&self.original.join("WINDOWS"), &self.windows())?;
        self.set_up_windows()?;

        let settings = self.work.join("dosbox.conf");
        let [work, original, games] = [&self.work, &self.original, &games].map(|p| p.display());
        let drives = format!(
            "[autoexec]\n\
             mount c \"{work}/c\"\n\
             mount p \"{original}\"\n\
             mount s \"{games}\"\n\
             c:\n\
             set PATH=C:\\WINDOWS\n\
             set TEMP=C:\\WINDOWS\\TEMP\n\
             device c:\\windows\\ifshlp.sys\n\
             s:\n\
             c:\\windows\\win\n\
             exit\n"
        );
        write(&settings, format!("{SETTINGS}{drives}").as_bytes())?;
        let log = self.work.join("dosbox.log");
        let output = File::create(&log).map_err(|error| MachineError::File(log, error))?;
        let dosbox = Command::new("dosbox-x")
            .args(["-nopromptfolder", "-fastlaunch", "-conf"])
            .arg(&settings)
            .env("DISPLAY", DISPLAY)
            .env("SDL_AUDIODRIVER", "dummy")
            .env("HOME", &self.work)
            .stdout(output)
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|error| MachineError::Program("DOSBox-X", error))?;
        self.dosbox = Some(dosbox);
        self.come_up()
    }

    pub fn act(&mut self, action: &Action) -> Result<Picture> {
        self.check()?;
        self.screen.carry_out(action)?;
        let picture = self.screen.settled()?;
        self.check()?;
        Ok(picture)
    }

    /// What is on drive S:.
    pub fn files(&self) -> Result<Files> {
        let games = self.games();
        let failed = |error| MachineError::File(games.clone(), error);
        let mut files = Files::new();
        for entry in fs::read_dir(&games).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            if entry.path().is_file() {
                let bytes = fs::read(entry.path());
                let bytes = bytes.map_err(|error| MachineError::File(entry.path(), error))?;
                let name = entry.file_name().to_string_lossy().into_owned();
                files.insert(name, Bytes(bytes));
            }
        }
        Ok(files)
    }

    fn windows(&self) -> PathBuf {
        self.work.join("c/WINDOWS")
    }

    fn games(&self) -> PathBuf {
        self.work.join("s")
    }

    fn set_up_windows(&self) -> Result<()> {
        // Stars! in place of the Program Manager, so that Windows ends when Stars! does.
        let path = self.windows().join("SYSTEM.INI");
        let before = fs::read(&path).map_err(|error| MachineError::File(path.clone(), error))?;
        let mut after = Vec::with_capacity(before.len());
        for line in before.split_inclusive(|byte| *byte == b'\n') {
            if line.to_ascii_lowercase().starts_with(b"shell=") {
                after.extend_from_slice(b"shell=P:\\STARS.EXE\r\n");
            } else {
                after.extend_from_slice(line);
            }
        }
        write(&path, &after)?;
        // With it Stars! does not ask for a serial number.
        let settings = self.original.join("STARS.INI");
        if settings.exists() {
            let bytes = fs::read(&settings);
            let bytes = bytes.map_err(|error| MachineError::File(settings, error))?;
            write(&self.windows().join("STARS.INI"), &bytes)?;
        }
        Ok(())
    }

    /// Waits until the title of Stars! stands on the screen.
    fn come_up(&mut self) -> Result<Picture> {
        let begun = Instant::now();
        while begun.elapsed() < START_PATIENCE {
            self.check()?;
            let picture = self.screen.settled()?;
            if picture.colors() >= COLORS {
                return Ok(picture);
            }
        }
        self.stop();
        Err(MachineError::Slow)
    }

    /// Stars! can be left, and takes Windows and DOSBox-X with it.
    fn check(&mut self) -> Result<()> {
        let runs = |dosbox: &mut Child| matches!(dosbox.try_wait(), Ok(None));
        if self.dosbox.as_mut().is_some_and(runs) {
            return Ok(());
        }
        self.dosbox = None;
        Err(MachineError::Ended)
    }

    fn stop(&mut self) {
        if let Some(mut dosbox) = self.dosbox.take() {
            // It may have ended by itself.
            let _ = dosbox.kill();
            let _ = dosbox.wait();
        }
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::write(path, bytes).map_err(|error| MachineError::File(path.to_path_buf(), error))
}

/// Copies a folder. The copies can be written to, whatever the files in it could.
fn copy(from: &Path, to: &Path) -> Result<()> {
    let failed = |error| MachineError::File(from.to_path_buf(), error);
    fs::create_dir_all(to).map_err(|error| MachineError::File(to.to_path_buf(), error))?;
    for entry in fs::read_dir(from).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy(&path, &to)?;
        } else {
            let bytes = fs::read(&path).map_err(|error| MachineError::File(path, error))?;
            write(&to, &bytes)?;
        }
    }
    Ok(())
}
