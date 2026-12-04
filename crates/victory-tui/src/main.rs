mod app;
mod commands;
mod ui;

use crate::app::App;
use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    Terminal,
};
use std::io;
use std::time::Duration;

const POLL_INTERVAL: Duration = Duration::from_millis(100);

fn main() -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let app_result = (|| -> Result<()> {
        let mut app = App::new()?;
        let res = run_app(&mut terminal, &mut app);
        res
    })();

    let _ = restore_terminal();
    app_result
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<()> {
    loop {
        // Re-detect environment state each frame so the dashboard cards stay
        // current (e.g. setup finishing, build producing victory.exe, a run
        // ending) without needing to press F5.
        let _ = app.refresh_status();

        // Check whether a spawned command has finished and update state.
        app.poll_command();

        terminal.draw(|f| ui::draw(f, app))?;

        // Poll for input with a short timeout so the UI keeps redrawing and
        // checking command completion while a long script (setup.sh, build.sh)
        // is running, instead of blocking until a key is pressed.
        if event::poll(POLL_INTERVAL)? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match app.handle_key(key.code) {
                    Ok(quit) if quit => return Ok(()),
                    Err(e) => return Err(e),
                    _ => {}
                }
            }
        }
    }
}

fn restore_terminal() -> Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture)?;
    Ok(())
}
