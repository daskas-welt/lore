//! Lore — a read-aloud companion for Dungeon Masters.

pub mod app;
pub mod config;
pub mod content;
pub mod editor;
pub mod loader;
pub mod markdown;
pub mod model;
pub mod theme;
pub mod ui;

use std::io;
use std::time::Duration;

use ratatui::crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind,
};
use ratatui::crossterm::execute;

use crate::app::App;
use crate::config::Config;

/// Owns terminal cleanup so normal exits, errors, and unwinds all restore state.
struct TerminalSession {
    active: bool,
}

impl TerminalSession {
    fn start() -> io::Result<(Self, ratatui::DefaultTerminal)> {
        // `try_init` enters the alternate screen, enables raw mode, and installs
        // Ratatui's panic hook that restores the terminal before unwinding.
        let terminal = ratatui::try_init()?;

        // Run before Ratatui's hook so mouse capture is released on panic too.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = execute!(io::stdout(), DisableMouseCapture);
            previous(info);
        }));

        if let Err(error) = execute!(io::stdout(), EnableMouseCapture) {
            ratatui::try_restore()?;
            return Err(error);
        }

        Ok((Self { active: true }, terminal))
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        if self.active {
            let _ = execute!(io::stdout(), DisableMouseCapture);
            let _ = ratatui::try_restore();
            self.active = false;
        }
    }
}

/// Run the interactive TUI until the user quits.
pub fn run(config: Config) -> io::Result<()> {
    let (session, mut terminal) = TerminalSession::start()?;
    let mut app = App::new_loading(config);

    let result = run_loop(&mut terminal, &mut app);

    drop(session);
    result
}

fn run_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    loop {
        app.poll_background();
        terminal.draw(|frame| ui::draw(frame, app))?;

        if event::poll(Duration::from_millis(250))? {
            match event::read()? {
                Event::Key(key)
                    if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
                {
                    app.handle_key(key);
                }
                Event::Mouse(mouse) => app.handle_mouse(mouse),
                _ => {}
            }
        } else {
            app.advance_tick();
        }

        if app.should_quit {
            break Ok(());
        }
    }
}
