use crate::app::{App, Screen, Status, detect_fs4};
use ratatui::{
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph},
    Frame,
};

const INSTRUCTIONS: &str =
    "q: quit  1: setup  2: run  3: settings  4: logs  b: build  p: play  S: setup  u: update  F5: refresh";

// Dracula theme palette.
const DRACULA_BG: Color = Color::Rgb(40, 42, 54);
const DRACULA_FG: Color = Color::Rgb(248, 248, 242);
const DRACULA_CYAN: Color = Color::Rgb(139, 233, 253);
const DRACULA_GREEN: Color = Color::Rgb(80, 250, 123);
const DRACULA_RED: Color = Color::Rgb(255, 85, 85);
const DRACULA_YELLOW: Color = Color::Rgb(241, 250, 140);
const DRACULA_PURPLE: Color = Color::Rgb(189, 147, 249);
const DRACULA_PINK: Color = Color::Rgb(255, 121, 198);
const DRACULA_COMMENT: Color = Color::Rgb(98, 114, 164);
const DRACULA_SELECTION: Color = Color::Rgb(68, 71, 90);

pub fn draw(f: &mut Frame<'_>, app: &App) {
    draw_ui(f, app);
}

fn draw_ui(f: &mut Frame<'_>, app: &App) {
    // Paint the whole screen with the Dracula background so cleared areas match.
    let bg = ratatui::widgets::Paragraph::new("")
        .block(
            Block::default()
                .style(Style::default().bg(DRACULA_BG)),
        );
    f.render_widget(bg, f.size());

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
                Status::Ok => ("✓", DRACULA_GREEN),
                Status::Missing => ("✗", DRACULA_RED),
                Status::Unknown => ("?", DRACULA_YELLOW),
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
            .fg(DRACULA_FG)
            .bg(DRACULA_PURPLE)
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
/* Dashboard (single page)                                          */
/* ---------------------------------------------------------------- */

fn draw_dashboard(f: &mut Frame<'_>, area: Rect, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(10), // status + progress bars
            Constraint::Length(8),  // quick actions
            Constraint::Min(0),     // command output
        ])
        .split(area);

    draw_status_with_bars(f, chunks[0], app);
    draw_quick_actions(f, chunks[1], app);
    draw_command_panel(f, chunks[2], app);
}

fn draw_status_with_bars(f: &mut Frame<'_>, area: Rect, app: &App) {
    let items = [
        ("Setup", app.setup_done, "deps, dlls, mesa, vkd3d, wine, prefix, victory"),
        ("Build", app.build_done, "./build.sh — cargo build --release"),
        ("Game", app.game_configured, "run.conf configured"),
        ("GPU", app.gpu_amd, "AMD card detected"),
        ("FSR4", detect_fs4(&app.root), "./setup.sh fsr4 — optional"),
    ];

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3); 5])
        .split(area);

    for (i, (label, status, detail)) in items.into_iter().enumerate() {
        let (sym, color, pct) = match status {
            Status::Ok => ("✓", DRACULA_GREEN, 1000),
            Status::Missing => ("✗", DRACULA_RED, 0),
            Status::Unknown => ("?", DRACULA_YELLOW, 500),
        };

        // Label line
        let label_line = Line::from(vec![
            Span::styled(
                format!(" {sym}  {label:<10}"),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::raw("  "),
            Span::styled(detail, Style::default().fg(DRACULA_COMMENT)),
        ]);

        // Progress bar line
        let gauge = Gauge::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(Span::styled(
                        format!(" {label} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    )),
            )
            .gauge_style(Style::default().fg(color).bg(DRACULA_SELECTION))
            .ratio(pct as f64 / 1000.0);

        f.render_widget(Paragraph::new(label_line), chunks[i]);
        f.render_widget(gauge, chunks[i]);
    }
}

/* ---------------------------------------------------------------- */
/* Quick actions (dashboard)                                        */
/* ---------------------------------------------------------------- */

fn draw_quick_actions(f: &mut Frame<'_>, area: Rect, _app: &App) {
    let actions = [
        ("S", "setup", "Run ./setup.sh"),
        ("b", "build", "Run ./build.sh"),
        ("p", "play", "Run ./run.sh play"),
        ("u", "update", "Run ./update.sh"),
    ];

    let items: Vec<ListItem> = actions
        .iter()
        .map(|(key, label, desc)| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" [{key}] "),
                    Style::default().fg(DRACULA_YELLOW).add_modifier(Modifier::BOLD),
                ),
                Span::raw(*label),
                Span::styled(" — ", Style::default().fg(DRACULA_COMMENT)),
                Span::styled(*desc, Style::default().fg(DRACULA_COMMENT)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled("Quick actions", Style::default().fg(DRACULA_CYAN))),
        )
        .style(Style::default().fg(DRACULA_FG));
    f.render_widget(list, area);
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
                    Style::default().fg(DRACULA_CYAN),
                )),
        )
        .style(Style::default().fg(DRACULA_FG));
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
                Style::default().fg(DRACULA_PINK).add_modifier(Modifier::BOLD),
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
        .constraints([
            Constraint::Length(8),  // steps
            Constraint::Length(8),  // quick actions
            Constraint::Min(0),     // command output
        ])
        .split(area);

    draw_setup_steps(f, chunks[0], app);
    draw_setup_actions(f, chunks[1], app);
    draw_command_panel(f, chunks[2], app);
}

fn draw_setup_steps(f: &mut Frame<'_>, area: Rect, app: &App) {
    let items = [
        ("deps (mesa, vkd3d, wine)", app.setup_done),
        ("victory binary built", app.build_done),
        ("run.conf configured", app.game_configured),
        ("AMD GPU detected", app.gpu_amd),
        ("FSR4 dlls present", detect_fs4(&app.root)),
    ];

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3); 5])
        .split(area);

    for (i, (label, status)) in items.into_iter().enumerate() {
        let (sym, color, pct) = match status {
            Status::Ok => ("✓", DRACULA_GREEN, 1000),
            Status::Missing => ("✗", DRACULA_RED, 0),
            Status::Unknown => ("?", DRACULA_YELLOW, 500),
        };

        let label_line = Line::from(vec![
            Span::styled(
                format!(" {sym}  {label}"),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
        ]);

        let gauge = Gauge::default()
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(Span::styled(
                        format!(" {label} "),
                        Style::default().fg(color).add_modifier(Modifier::BOLD),
                    )),
            )
            .gauge_style(Style::default().fg(color).bg(DRACULA_SELECTION))
            .ratio(pct as f64 / 1000.0);

        f.render_widget(Paragraph::new(label_line), chunks[i]);
        f.render_widget(gauge, chunks[i]);
    }
}

fn draw_setup_actions(f: &mut Frame<'_>, area: Rect, _app: &App) {
    let actions = [
        ("1", "setup", "Run ./setup.sh (deps, dlls, mesa, vkd3d, wine, prefix, victory)"),
        ("b", "build", "Run ./build.sh — cargo build --release"),
        ("f", "fsr4", "Run ./setup.sh fsr4 — install FSR4 dlls"),
    ];

    let items: Vec<ListItem> = actions
        .iter()
        .map(|(key, label, desc)| {
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" [{key}] "),
                    Style::default().fg(DRACULA_YELLOW).add_modifier(Modifier::BOLD),
                ),
                Span::raw(*label),
                Span::styled(" — ", Style::default().fg(DRACULA_COMMENT)),
                Span::styled(*desc, Style::default().fg(DRACULA_COMMENT)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled("Setup actions", Style::default().fg(DRACULA_CYAN))),
        )
        .style(Style::default().fg(DRACULA_FG));
    f.render_widget(list, area);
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
                    Style::default().fg(DRACULA_YELLOW).add_modifier(Modifier::BOLD),
                ),
                Span::raw(*label),
                Span::styled(" — ", Style::default().fg(DRACULA_COMMENT)),
                Span::styled(*desc, Style::default().fg(DRACULA_COMMENT)),
            ]))
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled("Run modes", Style::default().fg(DRACULA_CYAN))),
        )
        .style(Style::default().fg(DRACULA_FG));
    f.render_widget(list, chunks[0]);

    let ready = app.build_done == Status::Ok && app.game_configured == Status::Ok;
    let note_text = if !ready {
        "Not ready: build the game and configure your game folder first."
    } else {
        "Ready to play."
    };
    let note = Paragraph::new(Span::styled(
        note_text,
        Style::default().fg(if ready { DRACULA_GREEN } else { DRACULA_RED }),
    ));
    f.render_widget(note, chunks[1]);

    let back = Paragraph::new(Span::styled(
        "Esc: back to dashboard",
        Style::default().fg(DRACULA_COMMENT),
    ));
    f.render_widget(back, Rect {
        x: chunks[0].x,
        y: chunks[0].y.saturating_add(modes.len() as u16 + 3),
        width: chunks[0].width,
        height: 1,
    });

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
        Span::styled("s save", Style::default().fg(DRACULA_YELLOW).add_modifier(Modifier::BOLD)),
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
        Span::styled(dirty, Style::default().fg(DRACULA_YELLOW)),
    ]));
    f.render_widget(status, chunks[2]);

    let back = Paragraph::new(Span::styled(
        "Esc: back to dashboard",
        Style::default().fg(DRACULA_COMMENT),
    ));
    let back_area = Rect {
        x: chunks[0].x,
        y: chunks[2].y.saturating_add(1),
        width: chunks[0].width,
        height: 1,
    };
    f.render_widget(back, back_area);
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
        .style(Style::default().fg(DRACULA_FG));
    f.render_widget(list, area);
}
