use crate::app::{App, Screen, Status};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{
        Block, Borders, List, ListItem, Paragraph,
    },
    Frame,
};

pub fn draw(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // title bar
            Constraint::Min(0),    // body
            Constraint::Length(1), // help bar
        ])
        .split(f.size());

    draw_title(f, chunks[0], app);
    match app.screen {
        Screen::Dashboard => draw_dashboard(f, chunks[1], app),
        Screen::Setup => draw_setup(f, chunks[1], app),
        Screen::Run => draw_run(f, chunks[1], app),
        Screen::Settings => draw_settings(f, chunks[1], app),
        Screen::Logs => draw_logs(f, chunks[1], app),
    }
    draw_help(f, chunks[2], app);
}

fn draw_title(f: &mut Frame, area: Rect, app: &App) {
    let title = format!(
        "VIctory TUI  |  screen: {:?}  |  F5 refresh  |  q quit",
        app.screen
    );
    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(
            title,
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ));
    f.render_widget(block, area);
}

fn draw_help(f: &mut Frame, area: Rect, _app: &App) {
    let help = Line::from(vec![
        Span::raw("1 setup  2 run  3 settings  4 logs  "),
        Span::styled("b build  p play  S setup  u update  ", Style::default().fg(Color::Yellow)),
        Span::raw("F5 refresh  q quit"),
    ]);
    let block = Block::default().borders(Borders::ALL);
    f.render_widget(block, area);
    f.render_widget(Paragraph::new(help), area);
}

/* ---------------------------------------------------------------- */
/* Dashboard                                                        */
/* ---------------------------------------------------------------- */

fn draw_dashboard(f: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(11), // status cards
            Constraint::Min(0),     // quick actions + command output
        ])
        .split(area);

    draw_status_cards(f, chunks[0], app);

    let body = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(chunks[1]);

    draw_quick_actions(f, body[0], app);
    draw_command_output(f, body[1], app);
}

fn status_style(s: Status) -> Style {
    match s {
        Status::Ok => Style::default().fg(Color::Green),
        Status::Missing => Style::default().fg(Color::Red),
        Status::Unknown => Style::default().fg(Color::Yellow),
    }
}

fn status_label(s: Status) -> &'static str {
    match s {
        Status::Ok => "ready",
        Status::Missing => "missing",
        Status::Unknown => "unknown",
    }
}

fn draw_status_cards(f: &mut Frame, area: Rect, app: &App) {
    let cards = [
        ("Setup", app.setup_done, "deps built & patched"),
        ("Build", app.build_done, "victory.exe present"),
        ("Game", app.game_configured, "run.conf configured"),
        ("GPU", app.gpu_amd, "AMD card detected"),
    ];

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(25); 4])
        .split(area);

    for (i, (label, status, detail)) in cards.into_iter().enumerate() {
        let block = Block::default()
            .borders(Borders::ALL)
            .title(Span::styled(
                label,
                Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD),
            ));

        // Inner area of the block for the text.
        let inner = block.inner(chunks[i]);
        f.render_widget(block, chunks[i]);

        let text = vec![
            Line::from(Span::styled(
                status_label(status),
                status_style(status).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                detail,
                Style::default().fg(Color::DarkGray),
            )),
        ];
        let paragraph = Paragraph::new(text);
        f.render_widget(paragraph, inner);
    }
}

fn draw_quick_actions(f: &mut Frame, area: Rect, app: &App) {
    let actions = [
        ("s", "Setup", "Run ./setup.sh (deps, mesa, wine, prefix...)"),
        ("b", "Build", "Run ./build.sh (cargo build --release)"),
        ("p", "Play", "Run ./run.sh play"),
        ("u", "Update", "Merge upstream main + rebuild (./update.sh)"),
        ("F5", "Refresh", "Re-check environment status"),
    ];

    let items: Vec<ListItem> = actions
        .iter()
        .map(|(key, label, desc)| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{key:<4}"),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!(" {label:<10} ")),
                Span::styled(*desc, Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Quick actions"),
        )
        .style(Style::default().fg(Color::White));
    f.render_widget(list, area);

    if app.run_active {
        let warn = Paragraph::new(Line::from(vec![
            Span::styled(
                "A run is already active (um-*.scope).",
                Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
            Span::raw("  Finish it or stop it before launching play."),
        ]))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Notice"),
        );
        // Render notice below the list in a small strip.
        let notice_area = Rect {
            x: area.x,
            y: area.y.saturating_add(actions.len() as u16 + 3),
            width: area.width,
            height: 3,
        };
        f.render_widget(warn, notice_area);
    }
}

fn draw_command_output(f: &mut Frame, area: Rect, app: &App) {
    let pending = app.pending.as_ref();
    let running = pending.map_or(false, |p| p.running);
    let title = if running {
        "Command output (running...)".to_string()
    } else if let Some(p) = pending {
        let label = match p.status {
            crate::commands::CommandStatus::Success => "ok",
            crate::commands::CommandStatus::Failure => "failed",
            crate::commands::CommandStatus::Running => "running",
        };
        format!("Command output ({label})")
    } else {
        "Command output".to_string()
    };

    let visible: Vec<ListItem> = app
        .log_lines
        .iter()
        .rev()
        .take((area.height as usize).saturating_sub(2))
        .rev()
        .map(|l| ListItem::new(Line::from(Span::raw(l))))
        .collect();

    let list = List::new(visible)
        .block(Block::default().borders(Borders::ALL).title(title))
        .style(Style::default().fg(Color::White));
    f.render_widget(list, area);

    if running {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let spinner = match (ms / 200) % 4 {
            0 => "⠋",
            1 => "⠙",
            2 => "⠹",
            _ => "⠸",
        };
        // Draw spinner at bottom-right of the output pane.
        let spin_area = Rect {
            x: area.x.saturating_add(area.width.saturating_sub(12)),
            y: area.y.saturating_add(area.height.saturating_sub(1)),
            width: 12,
            height: 1,
        };
        if spin_area.width > 0 && spin_area.height > 0 && spin_area.x < f.size().width && spin_area.y < f.size().height {
            let spin = Paragraph::new(Span::styled(
                format!("{spinner} running"),
                Style::default().fg(Color::Yellow),
            ));
            f.render_widget(spin, spin_area);
        }
    }
}

/* ---------------------------------------------------------------- */
/* Setup screen                                                     */
/* ---------------------------------------------------------------- */

fn draw_setup(f: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(0)])
        .split(area);

    let steps = [
        ("1", "setup", "deps tools, dlls, mesa, vkd3d, wine, prefix, victory"),
        ("b", "build", "./build.sh — cargo build --release"),
        ("f", "fsr4", "./setup.sh fsr4 — optional FSR 4 step"),
    ];

    let items: Vec<ListItem> = steps
        .iter()
        .map(|(key, label, desc)| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{key:<4}"),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!(" {label:<10} ")),
                Span::styled(*desc, Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Setup steps"),
        )
        .style(Style::default().fg(Color::White));
    f.render_widget(list, chunks[0]);

    draw_command_output(f, chunks[1], app);
}

/* ---------------------------------------------------------------- */
/* Run screen                                                       */
/* ---------------------------------------------------------------- */

fn draw_run(f: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(8), Constraint::Min(0)])
        .split(area);

    let modes = [
        ("p", "play", "Launch the game (./run.sh play)"),
        ("s", "shaders", "Translate shaders (./run.sh shaders)"),
        ("w", "warm", "Prepare pipelines (./run.sh warm)"),
    ];

    let items: Vec<ListItem> = modes
        .iter()
        .map(|(key, label, desc)| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{key:<4}"),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!(" {label:<10} ")),
                Span::styled(*desc, Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(Block::default().borders(Borders::ALL).title("Run modes"))
        .style(Style::default().fg(Color::White));
    f.render_widget(list, chunks[0]);

    let ready = app.build_done == Status::Ok && app.game_configured == Status::Ok;
    let note = if !ready {
        "Not ready: build the game (b) and configure your game folder (3 settings) first."
    } else {
        "Ready to play. Press p to launch ./run.sh play."
    };
    let note = Paragraph::new(Span::styled(
        note,
        Style::default().fg(if ready { Color::Green } else { Color::Red }),
    ));
    f.render_widget(note, chunks[1]);

    draw_command_output(f, Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(0)])
        .split(area)[1], app);
}

/* ---------------------------------------------------------------- */
/* Settings screen                                                  */
/* ---------------------------------------------------------------- */

fn draw_settings(f: &mut Frame, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0), Constraint::Length(3)])
        .split(area);

    let hint = Paragraph::new(Line::from(vec![
        Span::raw("Edit run.conf directly. "),
        Span::styled("s save", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::raw("  r reload  Esc back"),
    ]));
    f.render_widget(hint, chunks[0]);

    let paragraph = Paragraph::new(app.settings_text.clone())
        .block(Block::default().borders(Borders::ALL).title("run.conf"));
    f.render_widget(paragraph, chunks[1]);

    let dirty = if app.settings_dirty {
        " (unsaved)"
    } else {
        ""
    };
    let status = Paragraph::new(Line::from(vec![
        Span::raw("run.conf"),
        Span::styled(dirty, Style::default().fg(Color::Yellow)),
    ]));
    f.render_widget(status, chunks[2]);
}

/* ---------------------------------------------------------------- */
/* Logs screen                                                      */
/* ---------------------------------------------------------------- */

fn draw_logs(f: &mut Frame, area: Rect, app: &App) {
    let total = app.log_lines.len();
    let view: Vec<ListItem> = app
        .log_lines
        .iter()
        .skip(app.log_scroll)
        .take((area.height as usize).saturating_sub(2))
        .map(|l| ListItem::new(Line::from(Span::raw(l))))
        .collect();

    let list = List::new(view)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("Logs ({total} lines)")),
        )
        .style(Style::default().fg(Color::White));
    f.render_widget(list, area);
}
