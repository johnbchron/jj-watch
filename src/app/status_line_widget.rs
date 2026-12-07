use ratatui::{
  layout::{Constraint, Layout},
  prelude::*,
  widgets::{Block, Padding},
};

use super::log_widget::RefreshStatus;

pub struct StatusLineWidget {
  pub status: RefreshStatus,
}

impl StatusLineWidget {
  fn refresh_line(&self) -> Line<'static> {
    let mut spans = Vec::new();
    if self.status.in_progress {
      spans.push(Span::from("refreshing… ").fg(Color::Yellow));
    }
    if let Some(failure) = &self.status.failure {
      spans.push(Span::from(format!("✗ {failure} ")).fg(Color::Red).bold());
    }
    match &self.status.last_refresh {
      Some(time) => spans.push(
        Span::from(format!("updated {}", time.strftime("%H:%M:%S")))
          .fg(Color::Gray),
      ),
      None => spans.push(Span::from("waiting for jj log").fg(Color::Gray)),
    }
    Line::from(spans).right_aligned()
  }
}

impl Widget for StatusLineWidget {
  fn render(self, area: Rect, buf: &mut Buffer)
  where
    Self: Sized,
  {
    let block = Block::new()
      .bg(Color::Black)
      .padding(Padding::horizontal(1));
    (&block).render(area, buf);

    let help = Line::from("q quit · j/k scroll");
    let title = Line::from("jj-watch").bold().centered().fg(Color::Red);
    let refresh = self.refresh_line();

    // equal-width sides keep the title centered
    let side_width = help.width().max(refresh.width()) as u16;
    let status_line_splits = Layout::horizontal([
      Constraint::Length(side_width),
      Constraint::Fill(1),
      Constraint::Length(side_width),
    ])
    .split(block.inner(area));

    help.render(status_line_splits[0], buf);
    title.render(status_line_splits[1], buf);
    refresh.render(status_line_splits[2], buf);
  }
}
