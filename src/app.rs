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
    frame.render_widget(StatusLineWidget, page_splits[1]);
  }

  /// Handles an input event, returning whether a redraw is needed.
  fn handle_event(&mut self, event: &Event) -> bool {
    if let Some(key) = event.as_key_press_event() {
      match key.code {
        KeyCode::Char('q') | KeyCode::Esc => self.should_quit = true,
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
          self.should_quit = true
        }
        _ => {}
      }
      return false;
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
