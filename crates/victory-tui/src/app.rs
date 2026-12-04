use crate::commands::{CommandHandle, CommandStatus, is_run_active};
use anyhow::Result;
use crossterm::event::KeyCode;
use std::path::{Path, PathBuf};

/// One of the top-level screens.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Dashboard,
    Setup,
    Run,
    Settings,
    Logs,
}

/// Status of a detected prerequisite.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Ok,
    Missing,
    Unknown,
}

/// Result of spawning a setup/build/run command.
#[derive(Default)]
pub struct PendingCommand {
    pub handle: Option<CommandHandle>,
    pub kind: CommandKind,
    pub running: bool,
    pub finished: bool,
    pub status: CommandStatus,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum CommandKind {
    #[default]
    None,
    Setup,
    Build,
    Run,
    Update,
}

pub struct App {
    pub root: PathBuf,
    pub screen: Screen,
    pub pending: Option<PendingCommand>,

    /// Cached environment detection.
    pub setup_done: Status,
    pub build_done: Status,
    pub game_configured: Status,
    pub gpu_amd: Status,
    pub run_active: bool,
    pub needs_refresh: bool,

    /// Scrolled log text for the Logs screen / command output pane.
    pub log_lines: Vec<String>,
    pub log_scroll: usize,

    /// Scroll offset for the command output panel (dashboard/setup/run).
    /// Auto-resets to 0 when new output arrives so it follows the bottom.
    pub command_scroll: usize,

    /// Settings editor state (run.conf).
    pub settings_text: String,
    pub settings_dirty: bool,
    pub settings_path: PathBuf,
}

impl App {
    pub fn new() -> Result<Self> {
        let root = std::env::current_dir()?;
        let settings_path = root.join("run.conf");
        let settings_text = std::fs::read_to_string(&settings_path)
            .unwrap_or_else(|_| "// No run.conf yet. Use Settings to configure your game folder.\n".to_string());

        let mut app = Self {
            root,
            screen: Screen::Dashboard,
            pending: None,
            setup_done: Status::Unknown,
            build_done: Status::Unknown,
            game_configured: Status::Unknown,
            gpu_amd: Status::Unknown,
            run_active: false,
            needs_refresh: true,
            log_lines: Vec::new(),
            log_scroll: 0,
            command_scroll: 0,
            settings_text,
            settings_dirty: false,
            settings_path,
        };
        app.refresh_status()?;
        Ok(app)
    }

    /// Re-read environment state from disk/processes.
    pub fn refresh_status(&mut self) -> Result<()> {
        self.setup_done = detect_setup(&self.root);
        self.build_done = detect_build(&self.root);
        self.game_configured = detect_game(&self.root);
        self.gpu_amd = detect_gpu();
        self.run_active = is_run_active();
        self.needs_refresh = false;
        Ok(())
    }

    pub fn handle_key(&mut self, code: KeyCode) -> Result<bool> {
        // Scroll the command output panel (j/k) on any screen that shows it.
        match code {
            KeyCode::Char('j') | KeyCode::Down => {
                self.command_scroll = self.command_scroll.saturating_add(1);
                return Ok(false);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.command_scroll = self.command_scroll.saturating_sub(1);
                return Ok(false);
            }
            _ => {}
        }

        // If a command is running, only let the user quit back to the dashboard.
        if self.pending.as_ref().map_or(false, |p| p.running) {
            match code {
                KeyCode::Char('q') | KeyCode::Esc => {
                    self.pending = None;
                    self.refresh_status()?;
                }
                _ => {}
            }
            return Ok(false);
        }

        match self.screen {
            Screen::Dashboard => self.handle_dashboard(code),
            Screen::Setup => self.handle_setup(code),
            Screen::Run => self.handle_run(code),
            Screen::Settings => self.handle_settings(code),
            Screen::Logs => self.handle_logs(code),
        }
    }

    /* ---------------------------------------------------------------- */
    /* Dashboard                                                        */
    /* ---------------------------------------------------------------- */

    fn handle_dashboard(&mut self, code: KeyCode) -> Result<bool> {
        match code {
            KeyCode::Char('q') | KeyCode::Char('Q') => return Ok(true),
            KeyCode::Char('1') | KeyCode::Char('s') => self.screen = Screen::Setup,
            KeyCode::Char('2') | KeyCode::Char('r') => self.screen = Screen::Run,
            KeyCode::Char('3') | KeyCode::Char('t') => self.screen = Screen::Settings,
            KeyCode::Char('4') | KeyCode::Char('l') => self.screen = Screen::Logs,
            KeyCode::Char('u') => self.start_command(CommandKind::Update),
            KeyCode::Char('b') => self.start_command(CommandKind::Build),
            KeyCode::Char('p') => self.start_command(CommandKind::Run),
            KeyCode::Char('S') => self.start_command(CommandKind::Setup),
            KeyCode::F(5) => self.refresh_status()?,
            _ => {}
        }
        Ok(false)
    }

    /* ---------------------------------------------------------------- */
    /* Setup                                                            */
    /* ---------------------------------------------------------------- */

    fn handle_setup(&mut self, code: KeyCode) -> Result<bool> {
        match code {
            KeyCode::Esc | KeyCode::Char('q') => self.screen = Screen::Dashboard,
            KeyCode::Char('1') => self.start_command(CommandKind::Setup),
            KeyCode::Char('b') => self.start_command(CommandKind::Build),
            KeyCode::Char('f') => self.start_command(CommandKind::Setup), // fsr4 handled by setup flag below
            _ => {}
        }
        Ok(false)
    }

    /* ---------------------------------------------------------------- */
    /* Run                                                              */
    /* ---------------------------------------------------------------- */

    fn handle_run(&mut self, code: KeyCode) -> Result<bool> {
        match code {
            KeyCode::Esc | KeyCode::Char('q') => self.screen = Screen::Dashboard,
            KeyCode::Char('p') => self.start_command(CommandKind::Run),
            _ => {}
        }
        Ok(false)
    }

    /* ---------------------------------------------------------------- */
    /* Settings                                                         */
    /* ---------------------------------------------------------------- */

    fn handle_settings(&mut self, code: KeyCode) -> Result<bool> {
        match code {
            KeyCode::Esc | KeyCode::Char('q') => {
                if self.settings_dirty {
                    // Ask is overkill here; just return to dashboard without saving.
                }
                self.screen = Screen::Dashboard;
            }
            KeyCode::Char('s') => self.save_settings()?,
            KeyCode::Char('r') => {
                self.settings_text = std::fs::read_to_string(&self.settings_path)
                    .unwrap_or_default();
                self.settings_dirty = false;
            }
            KeyCode::Char(c) if c.is_ascii() => {
                self.settings_text.push(c);
                self.settings_dirty = true;
            }
            KeyCode::Backspace => {
                self.settings_text.pop();
                self.settings_dirty = true;
            }
            KeyCode::Enter => {
                self.settings_text.push('\n');
                self.settings_dirty = true;
            }
            _ => {}
        }
        Ok(false)
    }

    fn save_settings(&mut self) -> Result<()> {
        std::fs::write(&self.settings_path, &self.settings_text)?;
        self.settings_dirty = false;
        self.refresh_status()?;
        Ok(())
    }

    /* ---------------------------------------------------------------- */
    /* Logs                                                             */
    /* ---------------------------------------------------------------- */

    fn handle_logs(&mut self, code: KeyCode) -> Result<bool> {
        match code {
            KeyCode::Esc | KeyCode::Char('q') => self.screen = Screen::Dashboard,
            KeyCode::Char('j') | KeyCode::Down => {
                self.log_scroll = self.log_scroll.saturating_add(1);
            }
            KeyCode::Char('k') | KeyCode::Up => {
                self.log_scroll = self.log_scroll.saturating_sub(1);
            }
            KeyCode::Char('G') => {
                self.log_scroll = self.log_lines.len().saturating_sub(1);
            }
            KeyCode::Char('g') => self.log_scroll = 0,
            KeyCode::Char('c') => {
                self.log_lines.clear();
                self.log_scroll = 0;
            }
            _ => {}
        }
        Ok(false)
    }

    /* ---------------------------------------------------------------- */
    /* Command launching                                                */
    /* ---------------------------------------------------------------- */

    fn start_command(&mut self, kind: CommandKind) {
        let script = match kind {
            CommandKind::Setup => "./setup.sh",
            CommandKind::Build => "./build.sh",
            CommandKind::Run => "./run.sh play",
            CommandKind::Update => "./update.sh",
            CommandKind::None => return,
        };

        self.pending = Some(PendingCommand {
            handle: Some(CommandHandle::new(kind, &self.root, script)),
            kind,
            running: true,
            finished: false,
            status: CommandStatus::Running,
        });
    }

    /// Called each frame to check whether a spawned command has finished and
    /// to drain any newly produced log lines into the app's log.
    pub fn poll_command(&mut self) {
        let Some(pending) = self.pending.as_mut() else {
            return;
        };
        let Some(handle) = pending.handle.as_mut() else {
            return;
        };

        // Drain any newly produced output lines into the log so the UI shows
        // them in real time while the command is still running.
        if let Ok(mut out) = handle.output.try_lock() {
            let new_lines: Vec<String> = out.drain(..).collect();
            drop(out);
            if !new_lines.is_empty() {
                self.log_lines.extend(new_lines);
                // Auto-follow the bottom of the command panel when new output arrives.
                self.command_scroll = 0;
            }
        }

        if !pending.running {
            return;
        }
        if let Some(status) = handle.try_recv() {
            pending.running = false;
            pending.finished = true;
            pending.status = status;
            self.needs_refresh = true;

            // Auto-refresh status after a setup/build/update so the dashboard
            // reflects the new state.
            match pending.kind {
                CommandKind::Setup | CommandKind::Build | CommandKind::Update => {
                    let _ = self.refresh_status();
                }
                _ => {}
            }
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new().expect("failed to create app")
    }
}

/* ------------------------------------------------------------------ */
/* Environment detection                                              */
/* ------------------------------------------------------------------ */

fn detect_setup(root: &Path) -> Status {
    // Mesa install dir is a strong signal that setup has completed.
    if root.join("deps/mesa-inst").exists()
        && root.join("deps/vkd3d/build").exists()
        && root.join("deps/wineserver").exists()
    {
        return Status::Ok;
    }
    Status::Missing
}

fn detect_build(root: &Path) -> Status {
    let exe = root.join("target/x86_64-pc-windows-msvc/release/victory.exe");
    if exe.exists() {
        return Status::Ok;
    }
    Status::Missing
}

fn detect_game(root: &Path) -> Status {
    if root.join("run.conf").exists() {
        return Status::Ok;
    }
    Status::Missing
}

fn detect_gpu() -> Status {
    // Look for an AMD (0x1002) GPU in sysfs.
    if let Ok(entries) = std::fs::read_dir("/sys/class/drm") {
        for entry in entries.flatten() {
            let device = entry.path().join("device");
            if let Ok(vendor) = std::fs::read_to_string(device.join("vendor")) {
                if vendor.trim() == "0x1002" {
                    return Status::Ok;
                }
            }
        }
    }
    Status::Missing
}

pub fn detect_fs4(root: &Path) -> Status {
    if root.join("deps/fsr4/system32/amdxcffx64.dll").exists() {
        return Status::Ok;
    }
    Status::Missing
}
