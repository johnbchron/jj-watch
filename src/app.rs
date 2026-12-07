mod log_widget;
mod status_line_widget;

use crossterm::event::{
  Event, EventStream, KeyCode, KeyModifiers, MouseEventKind,
};
use miette::{Context, IntoDiagnostic, Result};
use ratatui::{
  DefaultTerminal,
  layout::{Constraint, Layout},
  prelude::*,
};
use tokio_stream::StreamExt;

use self::{log_widget::JjLogWidget, status_line_widget::StatusLineWidget};
use crate::config::Config;

pub struct App {
  should_quit: bool,
  log_widget:  JjLogWidget,
  config:      Config,
}

impl App {
  pub fn new(config: Config) -> Self {
    App {
      should_quit: false,
      log_widget: Default::default(),
      config,
    }
  }

  pub async fn run(mut self, mut terminal: DefaultTerminal) -> Result<()> {
    self.log_widget.run(self.config.clone());

    let log_changed = self.log_widget.changed();
    let mut events = EventStream::new();

    // only redraw when something visible may have changed
    let mut needs_redraw = true;
    while !self.should_quit {
      if needs_redraw {
        terminal
          .draw(|frame| self.render(frame))
          .into_diagnostic()
          .context("failed to draw frame")?;
      }
      needs_redraw = tokio::select! {
          _ = log_changed.notified() => true,
          Some(Ok(event)) = events.next() => self.handle_event(&event),
      };
    }
    Ok(())
  }

  fn render(&self, frame: &mut Frame) {
    let page_splits =
      Layout::vertical([Constraint::Fill(1), Constraint::Length(1)])
        .split(frame.area());

    frame.render_widget(&self.log_widget, page_splits[0]);
    frame.render_widget(
      StatusLineWidget {
        status: self.log_widget.status(),
      },
      page_splits[1],
    );
  }

  /// Handles an input event, returning whether a redraw is needed.
  fn handle_event(&mut self, event: &Event) -> bool {
    if let Some(key) = event.as_key_press_event() {
      let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
      let log = &self.log_widget;
      let page = log.page_height();
      match key.code {
        KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
        KeyCode::Char('c') if ctrl => self.should_quit = true,
        KeyCode::Char('d') if ctrl => log.scroll_down(page / 2),
        KeyCode::Char('u') if ctrl => log.scroll_up(page / 2),
        KeyCode::Char('j') | KeyCode::Down => log.scroll_down(1),
        KeyCode::Char('k') | KeyCode::Up => log.scroll_up(1),
        KeyCode::PageDown | KeyCode::Char(' ') => log.scroll_down(page),
        KeyCode::PageUp => log.scroll_up(page),
        KeyCode::Char('g') | KeyCode::Home => log.scroll_to_top(),
        KeyCode::Char('G') | KeyCode::End => log.scroll_to_bottom(),
        _ => return false,
      }
      return !self.should_quit;
    }
    match event {
      Event::Mouse(mouse) => match mouse.kind {
        MouseEventKind::ScrollUp => self.log_widget.scroll_up(3),
        MouseEventKind::ScrollDown => self.log_widget.scroll_down(3),
        _ => return false,
      },
      Event::Resize(..) => {}
      _ => return false,
    }
    true
  }
}
