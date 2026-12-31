use super::*;
use crossterm::{
    event::{self, Event as Input, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use std::{
    io::{self, IsTerminal},
    time::Duration,
};

struct ScreenGuard;
impl Drop for ScreenGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, crossterm::cursor::Show);
    }
}
#[derive(PartialEq, Eq)]
enum Focus {
    Search,
    Results,
    Bookmarks,
    Events,
}
struct Dashboard {
    query: String,
    results: Vec<Place>,
    result_index: usize,
    saved_index: usize,
    event_index: usize,
    focus: Focus,
    status: String,
}
impl Dashboard {
    fn selected<'a>(&'a self, state: &'a State) -> Option<&'a Place> {
        if self.focus == Focus::Bookmarks {
            state.bookmarks.get(self.saved_index)
        } else {
            self.results.get(self.result_index)
        }
    }
    fn refresh(&mut self, db: &[Place]) {
        self.results = search(db, &self.query, 100);
        self.result_index = 0;
    }
}
const ACCENT: Color = Color::Rgb(83, 224, 190);
const MUTED: Color = Color::Rgb(147, 161, 182);
fn panel(title: &str, active: bool) -> Block<'_> {
    Block::default()
        .title(format!(" {title} "))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if active { ACCENT } else { Color::DarkGray }))
}
fn draw(f: &mut Frame, a: &Dashboard, state: &State, home: Option<Tz>) {
    let now = Utc::now();
    let area = f.area();
    if area.width < 65 || area.height < 26 {
        f.render_widget(Paragraph::new("TimeSpot needs at least 65 columns x 26 rows. Resize your terminal. Ctrl+C or Esc to quit.").wrap(Wrap{trim:true}),area);
        return;
    }
    let v = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(3),
        ])
        .split(area);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                Span::styled(
                    " TIMESPOT ",
                    Style::default()
                        .fg(Color::Black)
                        .bg(ACCENT)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled("  WORLD CLOCK / EVENT TIME", Style::default().fg(MUTED)),
                Span::raw("   OFFLINE"),
            ]),
            Line::from(format!(" Home  {}", local_string(now, home))),
        ]),
        v[0],
    );
    let cursor = if a.focus == Focus::Search { "▌" } else { "" };
    f.render_widget(
        Paragraph::new(format!(" {}{} ", a.query, cursor))
            .block(panel("Search city or country", a.focus == Focus::Search)),
        v[1],
    );
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .split(v[2]);
    let right = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8),
            Constraint::Min(3),
            Constraint::Length(7),
        ])
        .split(cols[1]);
    let rows = a
        .results
        .iter()
        .map(|p| ListItem::new(p.label()))
        .collect::<Vec<_>>();
    let mut rs = ListState::default().with_selected(if rows.is_empty() {
        None
    } else {
        Some(a.result_index)
    });
    let count = if a.results.is_empty() {
        "No matches".to_owned()
    } else {
        format!("Showing {} locations", a.results.len())
    };
    f.render_stateful_widget(
        List::new(rows)
            .block(panel(
                &count,
                a.focus == Focus::Results || a.focus == Focus::Search,
            ))
            .highlight_style(
                Style::default()
                    .fg(Color::Black)
                    .bg(ACCENT)
                    .add_modifier(Modifier::BOLD),
            )
            .highlight_symbol("› "),
        cols[0],
        &mut rs,
    );
    let focus_event = if a.focus == Focus::Events {
        state.events.get(a.event_index)
    } else {
        None
    };
    let selected = focus_event.map(|e| &e.place).or_else(|| a.selected(state));
    let detail = if let Some(c) = selected.and_then(|p| clock(p, now, home).ok()) {
        vec![
            Line::from(Span::styled(
                c.location,
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                c.time,
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            )),
            Line::from(format!("{}  {}", c.date, c.abbreviation)),
            Line::from(format!("UTC{}  |  vs home {}", c.utc_offset, c.difference)),
            Line::from(Span::styled(c.timezone, Style::default().fg(MUTED))),
            Line::from(if let Some(e) = focus_event {
                countdown(e.start, now)
            } else {
                "Enter: pin and bookmark".into()
            }),
        ]
    } else {
        vec![Line::from("Search for a location.")]
    };
    f.render_widget(
        Paragraph::new(detail).block(panel("Local time", false)),
        right[0],
    );
    let saved = state
        .bookmarks
        .iter()
        .map(|p| {
            let t = clock(p, now, home)
                .map(|c| format!("{}  {}", c.time, c.difference))
                .unwrap_or_default();
            ListItem::new(format!("{:<15} {t}", p.city))
        })
        .collect::<Vec<_>>();
    let mut bs =
        ListState::default().with_selected(if a.focus == Focus::Bookmarks && !saved.is_empty() {
            Some(a.saved_index)
        } else {
            None
        });
    f.render_stateful_widget(
        List::new(if saved.is_empty() {
            vec![ListItem::new(" No bookmarks yet — Enter to add")]
        } else {
            saved
        })
        .block(panel("Bookmarks", a.focus == Focus::Bookmarks))
        .highlight_style(Style::default().bg(ACCENT).fg(Color::Black))
        .highlight_symbol("› "),
        right[1],
        &mut bs,
    );
    let events = state
        .events
        .iter()
        .map(|e| {
            ListItem::new(vec![
                Line::from(e.name.clone()),
                Line::from(Span::styled(
                    countdown(e.start, now),
                    Style::default().fg(MUTED),
                )),
            ])
        })
        .collect::<Vec<_>>();
    let mut es =
        ListState::default().with_selected(if a.focus == Focus::Events && !events.is_empty() {
            Some(a.event_index)
        } else {
            None
        });
    f.render_stateful_widget(
        List::new(if events.is_empty() {
            vec![ListItem::new(" No events. Use timespot event add")]
        } else {
            events
        })
        .block(panel("Events", a.focus == Focus::Events))
        .highlight_style(Style::default().bg(ACCENT).fg(Color::Black))
        .highlight_symbol("› "),
        right[2],
        &mut es,
    );
    let keys = if a.focus == Focus::Search {
        " Type to search   ↑↓ Select   Enter Bookmark   Tab Focus   Esc Quit"
    } else {
        " / Search   ↑↓ Move   Enter Bookmark   Del Remove   Tab Focus   q Quit"
    };
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(a.status.as_str(), Style::default().fg(ACCENT))),
            Line::from(Span::styled(keys, Style::default().fg(MUTED))),
        ])
        .wrap(Wrap { trim: true }),
        v[3],
    );
}
pub fn run(db: &[Place], state: &mut State, path: &PathBuf, home: Option<Tz>) -> Result<()> {
    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        bail!("Interactive dashboard requires a terminal. Try timespot --help.");
    }
    enable_raw_mode()?;
    let _guard = ScreenGuard;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let mut a = Dashboard {
        query: String::new(),
        results: search(db, "", 100),
        result_index: 0,
        saved_index: 0,
        event_index: 0,
        focus: Focus::Search,
        status: " Search anywhere. Your time zones stay on this device.".into(),
    };
    loop {
        terminal.draw(|f| draw(f, &a, state, home))?;
        if !event::poll(Duration::from_millis(250))? {
            continue;
        }
        if let Input::Key(k) = event::read()? {
            if k.kind == KeyEventKind::Release {
                continue;
            }
            if k.code == KeyCode::Esc
                || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL))
                || (a.focus != Focus::Search && k.code == KeyCode::Char('q'))
            {
                break;
            }
            match k.code {
                KeyCode::Tab => {
                    a.focus = match a.focus {
                        Focus::Search => Focus::Results,
                        Focus::Results => Focus::Bookmarks,
                        Focus::Bookmarks => Focus::Events,
                        Focus::Events => Focus::Search,
                    };
                }
                KeyCode::BackTab => {
                    a.focus = match a.focus {
                        Focus::Search => Focus::Events,
                        Focus::Results => Focus::Search,
                        Focus::Bookmarks => Focus::Results,
                        Focus::Events => Focus::Bookmarks,
                    };
                }
                KeyCode::Up | KeyCode::Down => {
                    let (i, len) = match a.focus {
                        Focus::Bookmarks => (&mut a.saved_index, state.bookmarks.len()),
                        Focus::Events => (&mut a.event_index, state.events.len()),
                        _ => (&mut a.result_index, a.results.len()),
                    };
                    if k.code == KeyCode::Up {
                        *i = i.saturating_sub(1);
                    } else {
                        *i = (*i + 1).min(len.saturating_sub(1));
                    }
                }
                KeyCode::Enter if a.focus != Focus::Events => {
                    if let Some(p) = a.selected(state).cloned() {
                        let label = p.label();
                        a.status = if state.add(p) {
                            state.save(path)?;
                            format!(" Bookmarked {label}")
                        } else {
                            format!(" Already bookmarked: {label}")
                        };
                    }
                }
                KeyCode::Delete if a.focus == Focus::Bookmarks => {
                    if a.saved_index < state.bookmarks.len() {
                        let p = state.bookmarks.remove(a.saved_index);
                        state.save(path)?;
                        a.saved_index = a.saved_index.min(state.bookmarks.len().saturating_sub(1));
                        a.status = format!(" Removed {}", p.label());
                    }
                }
                KeyCode::Delete if a.focus == Focus::Events => {
                    if a.event_index < state.events.len() {
                        let e = state.events.remove(a.event_index);
                        state.save(path)?;
                        a.event_index = a.event_index.min(state.events.len().saturating_sub(1));
                        a.status = format!(" Removed {}", e.name);
                    }
                }
                KeyCode::Backspace if a.focus == Focus::Search => {
                    a.query.pop();
                    a.refresh(db);
                }
                KeyCode::Char('u')
                    if a.focus == Focus::Search && k.modifiers.contains(KeyModifiers::CONTROL) =>
                {
                    a.query.clear();
                    a.refresh(db);
                }
                KeyCode::Char('/') if a.focus != Focus::Search => {
                    a.focus = Focus::Search;
                    a.query.clear();
                    a.refresh(db);
                }
                KeyCode::Char(c)
                    if a.focus == Focus::Search
                        && !k
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    a.query.push(c);
                    a.refresh(db);
                }
                _ => {}
            }
        }
    }
    Ok(())
}
