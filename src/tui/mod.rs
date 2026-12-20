pub mod theme;

use crate::error::LifelineError;
use crate::policy::{all_profiles, SecurityPolicy};
use crate::project::{discover_project_root, load_status, StatusReport};
use crate::security::{read_audit_events, AuditEvent};
use crate::session::{list_sessions, SessionRecord};
use crate::snapshot::{list_checkpoints, Manifest};
use crate::storage_mgmt::{compute_storage_report, StorageReport};
use crate::workspace::{list_workspaces, WorkspaceRecord};
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, Paragraph, Tabs, Wrap};
use ratatui::{Frame, Terminal};
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::time::Duration;
use theme::{Theme, ThemeKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Overview,
    Timeline,
    Sessions,
    Experiments,
    Protection,
    Storage,
    Help,
}

impl Screen {
    pub const ALL: [Screen; 7] = [
        Screen::Overview,
        Screen::Timeline,
        Screen::Sessions,
        Screen::Experiments,
        Screen::Protection,
        Screen::Storage,
        Screen::Help,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Timeline => "Timeline",
            Self::Sessions => "Sessions",
            Self::Experiments => "Experiments",
            Self::Protection => "Protection",
            Self::Storage => "Storage",
            Self::Help => "Help",
        }
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap_or(0)
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

pub struct App {
    pub project_dir: PathBuf,
    pub screen: Screen,
    pub theme: Theme,
    pub should_quit: bool,
    pub status: StatusReport,
    pub checkpoints: Vec<Manifest>,
    pub sessions: Vec<SessionRecord>,
    pub workspaces: Vec<WorkspaceRecord>,
    pub profiles: Vec<SecurityPolicy>,
    pub storage: Option<StorageReport>,
    pub audit_events: Vec<AuditEvent>,
}

impl App {
    pub fn load(start_dir: &Path, theme_kind: ThemeKind) -> Result<Self, LifelineError> {
        let status = load_status(start_dir)?;
        let root = discover_project_root(start_dir);
        let (checkpoints, sessions, workspaces, storage, audit_events) = if let Some(ref r) = root {
            crate::store::check_layout(r)?;
            (
                list_checkpoints(r)?,
                list_sessions(r)?,
                list_workspaces(r)?,
                Some(compute_storage_report(r)?),
                read_audit_events(r)?,
            )
        } else {
            (Vec::new(), Vec::new(), Vec::new(), None, Vec::new())
        };

        Ok(Self {
            project_dir: start_dir.to_path_buf(),
            screen: Screen::Overview,
            theme: Theme::from_kind(theme_kind),
            should_quit: false,
            status,
            checkpoints,
            sessions,
            workspaces,
            profiles: all_profiles(),
            storage,
            audit_events,
        })
    }

    pub fn refresh(&mut self) -> Result<(), LifelineError> {
        let kind = self.theme.kind;
        let screen = self.screen;
        let mut next = Self::load(&self.project_dir, kind)?;
        next.screen = screen;
        *self = next;
        Ok(())
    }

    pub fn handle_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
            KeyCode::Tab | KeyCode::Right => self.screen = self.screen.next(),
            KeyCode::BackTab | KeyCode::Left => self.screen = self.screen.prev(),
            KeyCode::Char('t') => self.theme = Theme::from_kind(self.theme.kind.next()),
            KeyCode::Char('r') => {
                let _ = self.refresh();
            }
            KeyCode::Char('1') => self.screen = Screen::Overview,
            KeyCode::Char('2') => self.screen = Screen::Timeline,
            KeyCode::Char('3') => self.screen = Screen::Sessions,
            KeyCode::Char('4') => self.screen = Screen::Experiments,
            KeyCode::Char('5') => self.screen = Screen::Protection,
            KeyCode::Char('6') => self.screen = Screen::Storage,
            KeyCode::Char('7') | KeyCode::Char('?') => self.screen = Screen::Help,
            _ => {}
        }
    }
}

pub fn render(frame: &mut Frame<'_>, app: &App) {
    let area = frame.area();
    if area.width < 40 || area.height < 12 {
        let msg = Paragraph::new("Terminal too small for Lifeline UI. Resize to at least 40x12.")
            .wrap(Wrap { trim: true });
        frame.render_widget(msg, area);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(2),
        ])
        .split(area);

    // Header Tabs
    let titles: Vec<Line<'_>> = Screen::ALL
        .iter()
        .map(|s| Line::from(Span::raw(s.title())))
        .collect();
    let tabs = Tabs::new(titles)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(app.theme.border))
                .title(Span::styled(
                    format!(
                        " LIFELINE v{} [{}] ",
                        env!("CARGO_PKG_VERSION"),
                        app.theme.kind.name()
                    ),
                    Style::default()
                        .fg(app.theme.accent)
                        .add_modifier(Modifier::BOLD),
                )),
        )
        .select(app.screen.index())
        .style(Style::default().fg(app.theme.text_muted))
        .highlight_style(
            Style::default()
                .fg(app.theme.selection)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_widget(tabs, chunks[0]);

    // Body
    let body_block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(app.theme.border))
        .title(format!(" {} ", app.screen.title()));

    match app.screen {
        Screen::Overview => {
            let text = if !app.status.initialized {
                vec![
                    Line::from("Lifeline is not initialized in this directory."),
                    Line::from(""),
                    Line::from("Run `lifeline init` to set up local recovery metadata."),
                    Line::from("Nothing has been modified or captured automatically."),
                ]
            } else {
                vec![
                    Line::from(format!(
                        "Project root:  {}",
                        app.status.project_root.display()
                    )),
                    Line::from(format!(
                        "Recovery:      {} checkpoint(s)",
                        app.checkpoints.len()
                    )),
                    Line::from(format!("Sessions:      {} recorded", app.sessions.len())),
                    Line::from(format!(
                        "Experiments:   {} workspace(s)",
                        app.workspaces.len()
                    )),
                    Line::from("Protection:    OS isolation unavailable (fail-closed)"),
                ]
            };
            frame.render_widget(
                Paragraph::new(text)
                    .block(body_block)
                    .wrap(Wrap { trim: true }),
                chunks[1],
            );
        }
        Screen::Timeline => {
            if app.checkpoints.is_empty() {
                let p = Paragraph::new(
                    "No checkpoints yet. Run: lifeline checkpoint \"My first safe point\"",
                )
                .block(body_block)
                .wrap(Wrap { trim: true });
                frame.render_widget(p, chunks[1]);
            } else {
                let items: Vec<ListItem<'_>> = app
                    .checkpoints
                    .iter()
                    .rev()
                    .map(|c| {
                        ListItem::new(format!(
                            "{}  {}  ({} files, {} B)",
                            c.id,
                            c.label,
                            c.files.len(),
                            c.total_bytes
                        ))
                    })
                    .collect();
                frame.render_widget(List::new(items).block(body_block), chunks[1]);
            }
        }
        Screen::Sessions => {
            if app.sessions.is_empty() {
                let p = Paragraph::new("No sessions yet. Run: lifeline run <executable>")
                    .block(body_block)
                    .wrap(Wrap { trim: true });
                frame.render_widget(p, chunks[1]);
            } else {
                let items: Vec<ListItem<'_>> = app
                    .sessions
                    .iter()
                    .rev()
                    .map(|s| {
                        ListItem::new(format!(
                            "{}  {}  ({:?}, {} ms, +{}/~{}/-{})",
                            s.id,
                            s.executable,
                            s.status,
                            s.duration_ms,
                            s.files_added,
                            s.files_modified,
                            s.files_deleted
                        ))
                    })
                    .collect();
                frame.render_widget(List::new(items).block(body_block), chunks[1]);
            }
        }
        Screen::Experiments => {
            if app.workspaces.is_empty() {
                let p = Paragraph::new("No experiments yet. Run: lifeline fork <name>")
                    .block(body_block)
                    .wrap(Wrap { trim: true });
                frame.render_widget(p, chunks[1]);
            } else {
                let items: Vec<ListItem<'_>> = app
                    .workspaces
                    .iter()
                    .map(|w| {
                        ListItem::new(format!(
                            "{}  ({:?}, baseline={})",
                            w.name, w.status, w.baseline_checkpoint
                        ))
                    })
                    .collect();
                frame.render_widget(List::new(items).block(body_block), chunks[1]);
            }
        }
        Screen::Protection => {
            let mut lines = vec![
                Line::from("Status: OS isolation unavailable on this host (fail-closed)."),
                Line::from("Workspace separation is NOT a security sandbox."),
                Line::from(""),
            ];
            for p in &app.profiles {
                lines.push(Line::from(format!(
                    "- {:<14}  writes={}  network={:?}  enforce={}",
                    p.profile.as_str(),
                    p.project_write,
                    p.network,
                    p.require_enforcement
                )));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(format!(
                "Recorded audit events: {}",
                app.audit_events.len()
            )));
            frame.render_widget(
                Paragraph::new(lines)
                    .block(body_block)
                    .wrap(Wrap { trim: true }),
                chunks[1],
            );
        }
        Screen::Storage => {
            let lines = match &app.storage {
                Some(s) => vec![
                    Line::from(format!("Checkpoints:      {}", s.checkpoint_count)),
                    Line::from(format!("Sessions:         {}", s.session_count)),
                    Line::from(format!("Logical bytes:    {}", s.logical_bytes)),
                    Line::from(format!(
                        "Physical blobs:   {} ({} B)",
                        s.blob_count, s.physical_blob_bytes
                    )),
                    Line::from(format!(
                        "Dedup savings:    {} B",
                        s.deduplicated_savings_bytes
                    )),
                    Line::from(format!("Orphaned blobs:   {}", s.orphaned_blob_count)),
                ],
                None => vec![Line::from(
                    "Initialize Lifeline to view storage accounting.",
                )],
            };
            frame.render_widget(
                Paragraph::new(lines)
                    .block(body_block)
                    .wrap(Wrap { trim: true }),
                chunks[1],
            );
        }
        Screen::Help => {
            let lines = vec![
                Line::from("Navigation: Tab/Shift+Tab or Left/Right or keys 1-7"),
                Line::from("Theme:      t (cycle dark / light / mono)"),
                Line::from("Refresh:    r"),
                Line::from("Quit:       q or Esc"),
                Line::from(""),
                Line::from("CLI equivalents: init, checkpoint, history, diff, restore, undo, run, fork, compare, accept, discard, policy, audit, storage, gc"),
            ];
            frame.render_widget(
                Paragraph::new(lines)
                    .block(body_block)
                    .wrap(Wrap { trim: true }),
                chunks[1],
            );
        }
    }

    // Footer
    let footer = Paragraph::new(" Tab/1-7: Switch  |  t: Theme  |  r: Refresh  |  q: Quit ")
        .style(Style::default().fg(app.theme.text_muted));
    frame.render_widget(footer, chunks[2]);
}

/// Renders a deterministic plain-text snapshot using `TestBackend` (for `--snapshot` and tests).
pub fn render_snapshot(
    start_dir: &Path,
    width: u16,
    height: u16,
    theme_kind: ThemeKind,
    screen: Screen,
) -> Result<String, LifelineError> {
    let mut app = App::load(start_dir, theme_kind)?;
    app.screen = screen;
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend)
        .map_err(|e| LifelineError::Internal(format!("failed to init test backend: {e}")))?;
    terminal
        .draw(|f| render(f, &app))
        .map_err(|e| LifelineError::Internal(format!("failed to render frame: {e}")))?;

    let buf = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buf.area.height {
        let mut line = String::new();
        for x in 0..buf.area.width {
            line.push_str(buf[(x, y)].symbol());
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    Ok(out)
}

/// Runs the interactive terminal dashboard with scoped terminal cleanup.
pub fn run_dashboard(
    start_dir: &Path,
    kind: ThemeKind,
    no_color: bool,
) -> Result<(), LifelineError> {
    if !io::stdout().is_terminal() {
        return Err(LifelineError::UnsupportedCapability(
            "stdout is not an interactive terminal. Use `lifeline ui --snapshot` or CLI commands with --json.".to_string(),
        ));
    }

    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = disable_raw_mode();
            let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
        }
    }
    let mut app = App::load(start_dir, kind)?;

    enable_raw_mode()
        .map_err(|e| LifelineError::Internal(format!("failed to enable raw mode: {e}")))?;
    let _cleanup = Cleanup;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)
        .map_err(|e| LifelineError::Internal(format!("failed to enter alternate screen: {e}")))?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)
        .map_err(|e| LifelineError::Internal(format!("failed to init terminal: {e}")))?;

    let loop_res = (|| -> Result<(), LifelineError> {
        while !app.should_quit {
            terminal
                .draw(|f| render(f, &app))
                .map_err(|e| LifelineError::Internal(format!("render error: {e}")))?;
            if event::poll(Duration::from_millis(200))
                .map_err(|e| LifelineError::Internal(format!("event poll error: {e}")))?
            {
                if let Event::Key(key) = event::read()
                    .map_err(|e| LifelineError::Internal(format!("event read error: {e}")))?
                {
                    if key.kind == KeyEventKind::Press {
                        if key.code == KeyCode::Char('c')
                            && key.modifiers.contains(event::KeyModifiers::CONTROL)
                        {
                            break;
                        }
                        if key.code == KeyCode::Char('r') {
                            app.refresh()?;
                        } else if !no_color || key.code != KeyCode::Char('t') {
                            app.handle_key(key.code);
                        }
                    }
                }
            }
        }
        Ok(())
    })();

    loop_res
}
