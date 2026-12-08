//! rustedMemory TUI entry point.
//!
//! Runs a read-only Ratatui dashboard that polls the daemon's status over
//! its Unix domain socket and renders it until the user presses `q` or
//! `Esc`.

use anyhow::Result;
use crossterm::ExecutableCommand;
use crossterm::event::{self, Event, KeyCode};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::io::{self, stdout};
use std::path::PathBuf;

use rm_tui::{TuiApp, render};

type TuiBackend = CrosstermBackend<io::Stdout>;
type TuiTerminal = Terminal<TuiBackend>;

fn main() -> Result<()> {
    let socket_path = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(rm_tui::default_socket_path);

    let mut stdout = stdout();
    stdout.execute(EnterAlternateScreen)?;
    enable_raw_mode()?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = run(&mut terminal, socket_path);

    // Teardown always runs so the terminal is restored even on failure.
    // `stdout` was moved into the backend above, so obtain a fresh handle
    // for restoring the alternate screen and raw mode.
    let teardown = (|| -> Result<()> {
        disable_raw_mode()?;
        let mut stdout = io::stdout();
        stdout.execute(LeaveAlternateScreen)?;
        Ok(())
    })();

    if let Err(e) = teardown {
        eprintln!("teardown warning: {e}");
    }

    result
}

fn run(terminal: &mut TuiTerminal, socket_path: PathBuf) -> Result<()> {
    let mut app = TuiApp::new(socket_path);

    loop {
        terminal.draw(|f| render(f, &app))?;

        if event::poll(rm_tui::REFRESH_INTERVAL)?
            && let Event::Key(key) = event::read()?
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                _ => {}
            }
        }

        app.refresh()?;
    }

    Ok(())
}
