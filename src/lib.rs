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

/// Run the interactive TUI until the user quits.
pub fn run(config: Config) -> io::Result<()> {
    let mut app = App::new(config);
    let mut terminal = ratatui::init();

    if let Err(error) = execute!(io::stdout(), EnableMouseCapture) {
        ratatui::restore();
        return Err(error);
    }

    let result = run_loop(&mut terminal, &mut app);

    let _ = execute!(io::stdout(), DisableMouseCapture);
    ratatui::restore();
    result
}

fn run_loop(terminal: &mut ratatui::DefaultTerminal, app: &mut App) -> io::Result<()> {
    loop {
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
        }

        if app.should_quit {
            break Ok(());
        }
    }
}
