use crate::app::{App, Screen, Status};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph},
    Frame,
};

const INSTRUCTIONS: &str =
    "q: quit  1: setup  2: run  3: settings  4: logs  b: build  p: play  S: setup  u: update  F5: refresh";

pub fn draw(f: &mut Frame<'_>, app: &App) {
    draw_ui(f, app);
}

fn draw_ui(f: &mut Frame<'_>, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header
            Constraint::Min(0),    // body
            Constraint::Length(1), // footer
        ])
        .split(f.size());

    draw_header(f, chunks[0], app);
    match app.screen {
        Screen::Dashboard => draw_dashboard(f, chunks[1], app),
        Screen::Setup => draw_setup(f, chunks[1], app),
        Screen::Run => draw_run(f, chunks[1], app),
        Screen::Settings => draw_settings(f, chunks[1], app),
        Screen::Logs => draw_logs(f, chunks[1], app),
    }
    draw_footer(f, chunks[2]);
}

fn draw_header(f: &mut Frame<'_>, area: Rect, app: &App) {
    let status_chips = vec![
        ("Setup", app.setup_done),
        ("Build", app.build_done),
        ("Game", app.game_configured),
        ("GPU", app.gpu_amd),
    ];

    let chip_spans: Vec<Span> = status_chips
        .into_iter()
        .map(|(label, status)| {
            let (sym, color) = match status {
                Status::Ok => ("✓", Color::Green),
                Status::Missing => ("✗", Color::Red),
                Status::Unknown => ("?", Color::Yellow),
            };
            Span::styled(
                format!(" {} {} ", sym, label),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            )
        })
        .collect();

    let title = Span::styled(
        " VIctory TUI ",
        Style::default()
            .fg(Color::Cyan)
            .bg(Color::DarkGray)
            .add_modifier(Modifier::BOLD),
    );

    let chips_line = Line::from(chip_spans.clone());
    let header_block = Block::default().borders(Borders::ALL).title(title);
    f.render_widget(&header_block, area);

    // Draw chips on the right side of the header area.
    let inner = header_block.inner(area);
    let chips_width = chip_spans.iter().map(|s| s.width()).sum::<usize>() + 1;
    let chips_area = Rect {
        x: inner.x.saturating_add(inner.width.saturating_sub(chips_width as u16)),
        y: inner.y,
        width: chips_width as u16,
        height: inner.height,
    };
    f.render_widget(Paragraph::new(chips_line), chips_area);
}

fn draw_footer(f: &mut Frame<'_>, area: Rect) {
    let block = Block::default().borders(Borders::ALL);
    f.render_widget(&block, area);
    let inner = block.inner(area);
    f.render_widget(Paragraph::new(INSTRUCTIONS), inner);
}

/* ---------------------------------------------------------------- */
/* Dashboard                                                        */
/* ---------------------------------------------------------------- */

fn draw_dashboard(f: &mut Frame<'_>, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(area);

    draw_sidebar(f, chunks[0], app);
    draw_command_panel(f, chunks[1], app);
}

fn draw_sidebar(f: &mut Frame<'_>, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(12), Constraint::Min(0)])
        .split(area);

    draw_status_cards(f, chunks[0], app);
    draw_quick_actions(f, chunks[1], app);
}

fn draw_status_cards(f: &mut Frame<'_>, area: Rect, app: &App) {
    let cards = [
        ("Setup", app.setup_done, "deps, mesa, wine, prefix"),
        ("Build", app.build_done, "victory.exe"),
        ("Game", app.game_configured, "run.conf"),
        ("GPU", app.gpu_amd, "AMD card"),
    ];

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3); 4])
        .split(area);

    for (i, (label, status, detail)) in cards.into_iter().enumerate() {
        let (sym, color) = match status {
            Status::Ok => ("✓", Color::Green),
            Status::Missing => ("✗", Color::Red),
            Status::Unknown => ("?", Color::Yellow),
        };

        let line = Line::from(vec![
            Span::styled(
                format!(" {sym}  {label:<10}"),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(detail, Style::default().fg(Color::DarkGray)),
        ]);

        let block = Block::default().borders(Borders::NONE);
        f.render_widget(block, chunks[i]);
        f.render_widget(Paragraph::new(line), chunks[i]);
    }
}

fn draw_quick_actions(f: &mut Frame<'_>, area: Rect, app: &App) {
    let actions = [
        ("s", "Setup", "./setup.sh — deps, dlls, mesa, vkd3d, wine, prefix, victory"),
        ("b", "Build", "./build.sh — cargo build --release"),
        ("p", "Play", "./run.sh play — launch the game"),
        ("u", "Update", "./update.sh — merge upstream + rebuild"),
    ];

    let items: Vec<ListItem> = actions
        .iter()
        .map(|(key, label, desc)| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" [{key}] "),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::raw(*label),
                Span::styled(" — ", Style::default().fg(Color::DarkGray)),
                Span::styled(*desc, Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled("Quick actions", Style::default().fg(Color::Cyan))),
        )
        .style(Style::default().fg(Color::White));
    f.render_widget(list, area);

    if app.run_active {
        let warn = Paragraph::new(Line::from(vec![
            Span::styled("⚠ ", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
            Span::styled(
                "A run is already active.",
                Style::default().fg(Color::Red),
            ),
            Span::raw("  Finish it before launching play."),
        ]))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled("Notice", Style::default().fg(Color::Red))),
        );
        let notice_area = Rect {
            x: area.x,
            y: area.y.saturating_add(actions.len() as u16 + 4),
            width: area.width,
            height: 3,
        };
        f.render_widget(warn, notice_area);
    }
}

fn draw_command_panel(f: &mut Frame<'_>, area: Rect, app: &App) {
    let pending = app.pending.as_ref();
    let running = pending.map_or(false, |p| p.running);

    let title = if running {
        "Command output (running…)".to_string()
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

    let visible_height = (area.height as usize).saturating_sub(2);
    let total = app.log_lines.len();
    // Clamp scroll so it can't scroll past the bottom.
    let max_scroll = total.saturating_sub(visible_height);
    let scroll = app.command_scroll.min(max_scroll);

    let visible: Vec<ListItem> = app
        .log_lines
        .iter()
        .skip(scroll)
        .take(visible_height)
        .map(|l| ListItem::new(Line::from(Span::raw(l))))
        .collect();

    let list = List::new(visible)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled(
                    format!("{title}  (scroll: j/k)"),
                    Style::default().fg(Color::Cyan),
                )),
        )
        .style(Style::default().fg(Color::White));
    f.render_widget(list, area);

    if running {
        let ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis();
        let spinner = match (ms / 200) % 8 {
            0 => "⠋", 1 => "⠙", 2 => "⠹", 3 => "⠸",
            4 => "⠼", 5 => "⠴", 6 => "⠦", _ => "⠇",
        };
        let spin_area = Rect {
            x: area.x.saturating_add(area.width.saturating_sub(14)),
            y: area.y.saturating_add(area.height.saturating_sub(1)),
            width: 14,
            height: 1,
        };
        if spin_area.width > 0 && spin_area.height > 0 && spin_area.x < f.size().width && spin_area.y < f.size().height {
            let spin = Paragraph::new(Span::styled(
                format!("{spinner} running"),
                Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
            ));
            f.render_widget(spin, spin_area);
        }
    }
}

/* ---------------------------------------------------------------- */
/* Setup screen                                                     */
/* ---------------------------------------------------------------- */

fn draw_setup(f: &mut Frame<'_>, area: Rect, app: &App) {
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
                    format!(" [{key}] "),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::raw(*label),
                Span::styled(" — ", Style::default().fg(Color::DarkGray)),
                Span::styled(*desc, Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled("Setup steps", Style::default().fg(Color::Cyan))),
        )
        .style(Style::default().fg(Color::White));
    f.render_widget(list, chunks[0]);

    draw_command_panel(f, chunks[1], app);
}

/* ---------------------------------------------------------------- */
/* Run screen                                                       */
/* ---------------------------------------------------------------- */

fn draw_run(f: &mut Frame<'_>, area: Rect, app: &App) {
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
                    format!(" [{key}] "),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ),
                Span::raw(*label),
                Span::styled(" — ", Style::default().fg(Color::DarkGray)),
                Span::styled(*desc, Style::default().fg(Color::DarkGray)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled("Run modes", Style::default().fg(Color::Cyan))),
        )
        .style(Style::default().fg(Color::White));
    f.render_widget(list, chunks[0]);

    let ready = app.build_done == Status::Ok && app.game_configured == Status::Ok;
    let note_text = if !ready {
        "Not ready: build the game and configure your game folder first."
    } else {
        "Ready to play."
    };
    let note = Paragraph::new(Span::styled(
        note_text,
        Style::default().fg(if ready { Color::Green } else { Color::Red }),
    ));
    f.render_widget(note, chunks[1]);

    draw_command_panel(f, Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(10), Constraint::Min(0)])
        .split(area)[1], app);
}

/* ---------------------------------------------------------------- */
/* Settings screen                                                  */
/* ---------------------------------------------------------------- */

fn draw_settings(f: &mut Frame<'_>, area: Rect, app: &App) {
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

fn draw_logs(f: &mut Frame<'_>, area: Rect, app: &App) {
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
