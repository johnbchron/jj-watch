use std::{
  process::{ExitStatus, Output},
  sync::{
    Arc, RwLock,
    atomic::{AtomicU16, Ordering},
  },
};

use ansi_to_tui::IntoText;
use ratatui::{
  layout::Rect,
  prelude::*,
  widgets::{Block, Padding, Scrollbar, ScrollbarOrientation, ScrollbarState},
};
use tokio::{
  sync::Notify,
  time::{MissedTickBehavior, interval},
};

use crate::config::Config;

#[derive(Clone)]
pub struct JjLogWidget {
  state:         Arc<RwLock<JjLogState>>,
  reverse_lines: bool,
  padding:       Padding,
  scroll_offset: Arc<AtomicU16>,
  /// Height of the visible log area as of the last render.
  page_height:   Arc<AtomicU16>,
  /// Signalled whenever the output changes and needs to be redrawn.
  changed:       Arc<Notify>,
}

impl Default for JjLogWidget {
  fn default() -> Self {
    JjLogWidget {
      state:         Default::default(),
      reverse_lines: true,
      padding:       Padding::uniform(1),
      scroll_offset: Arc::new(AtomicU16::new(0)),
      page_height:   Arc::new(AtomicU16::new(0)),
      changed:       Arc::new(Notify::new()),
    }
  }
}

impl JjLogWidget {
  pub(super) fn scroll_up(&self, lines: u16) {
    let current = self.scroll_offset.load(Ordering::Relaxed);
    self
      .scroll_offset
      .store(current.saturating_sub(lines), Ordering::Relaxed);
  }

  pub(super) fn scroll_down(&self, lines: u16) {
    // saturate rather than wrap; rendering clamps to the real maximum
    let current = self.scroll_offset.load(Ordering::Relaxed);
    self
      .scroll_offset
      .store(current.saturating_add(lines), Ordering::Relaxed);
  }

  pub(super) fn scroll_to_top(&self) {
    self.scroll_offset.store(0, Ordering::Relaxed);
  }

  pub(super) fn scroll_to_bottom(&self) { self.scroll_down(u16::MAX); }

  /// The number of lines visible at once, for page-wise scrolling.
  pub(super) fn page_height(&self) -> u16 {
    self.page_height.load(Ordering::Relaxed).max(1)
  }
}

impl JjLogWidget {
  /// A handle that is notified whenever the output changes.
  pub(super) fn changed(&self) -> Arc<Notify> { self.changed.clone() }

  pub(super) fn run(&self, config: Config) {
    let this = self.clone();
    tokio::spawn(this.update_runner(config));
  }

  async fn update_runner(self, config: Config) {
    let mut interval = interval(config.log_command_duration());
    // if a run overruns the period, wait a full period before the next one
    // instead of firing the missed ticks back to back
    interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
      interval.tick().await;
      self.clone().update(config.clone()).await;
    }
  }

  async fn update(self, config: Config) {
    let result = match config.command().output().await {
      Ok(output) => Self::state_from_output(output),
      Err(error) => JjLogState::Error {
        message: Text::raw(format!("failed to run `jj log`: {error}")),
      },
    };

    let changed = {
      let mut lock = self
        .state
        .write()
        .expect("failed to lock `JjLogWidget` state");
      let changed = *lock != result;
      *lock = result;
      changed
    };
    if changed {
      self.changed.notify_one();
    }
  }

  fn state_from_output(output: Output) -> JjLogState {
    let stdout = text_from_ansi_bytes(&output.stdout);
    let stderr = text_from_ansi_bytes(&output.stderr);

    match output.status.success() {
      true => JjLogState::Success { stdout },
      false => JjLogState::Failure {
        _stdout: stdout,
        stderr,
        _exit_status: output.status,
      },
    }
  }
}

impl Widget for &JjLogWidget {
  fn render(self, area: Rect, buf: &mut Buffer)
  where
    Self: Sized,
  {
    let state = self
      .state
      .read()
      .expect("failed to lock `JjLogWidget` state");
    let placeholder;
    let content = match &*state {
      JjLogState::Success { stdout } => stdout,
      JjLogState::Failure { stderr, .. } => stderr,
      JjLogState::Error { message } => message,
      JjLogState::Unpopulated => {
        placeholder = Text::raw("No data yet");
        &placeholder
      }
    };

    let block = Block::new().padding(self.padding);
    let inner = block.inner(area);

    let line_count: u16 = content
      .lines
      .len()
      .try_into()
      .unwrap_or(u16::MAX);

    let scrollbar_area = inner;
    let mut content_area = inner;
    content_area.width = content_area.width.saturating_sub(1);

    self
      .page_height
      .store(content_area.height, Ordering::Relaxed);

    let max_scroll = line_count.saturating_sub(content_area.height);
    let scroll_offset = self
      .scroll_offset
      .load(Ordering::Relaxed)
      .min(max_scroll);
    self
      .scroll_offset
      .store(scroll_offset, Ordering::Relaxed);

    if self.reverse_lines && line_count < content_area.height {
      let shift = content_area.height - line_count;
      content_area.y += shift;
      content_area.height = line_count;
    }

    // render only the visible lines, borrowing them from the state
    let visible_lines = content
      .lines
      .iter()
      .skip(scroll_offset as usize)
      .take(content_area.height as usize);
    for (row, line) in (content_area.y..).zip(visible_lines) {
      let line_area = Rect {
        y: row,
        height: 1,
        ..content_area
      };
      line.render(line_area, buf);
    }

    if max_scroll > 0 {
      let mut scrollbar_state =
        ScrollbarState::new((max_scroll + 1) as usize)
          .position(scroll_offset as usize)
          .viewport_content_length(content_area.height as usize);
      Scrollbar::new(ScrollbarOrientation::VerticalRight).render(
        scrollbar_area,
        buf,
        &mut scrollbar_state,
      );
    }
  }
}

#[derive(Default, PartialEq)]
enum JjLogState {
  Success {
    stdout: Text<'static>,
  },
  Failure {
    _stdout:      Text<'static>,
    stderr:       Text<'static>,
    _exit_status: ExitStatus,
  },
  /// `jj log` could not be run at all, e.g. because `jj` is not on `PATH`.
  Error {
    message: Text<'static>,
  },
  #[default]
  Unpopulated,
}

fn text_from_ansi_bytes(data: &[u8]) -> Text<'static> {
  let string = data
    .utf8_chunks()
    .map(|c| c.valid())
    .filter(|c| !c.is_empty())
    .collect::<Vec<_>>()
    .join("");

  // fall back to the raw text rather than losing the output entirely
  string.into_text().unwrap_or_else(|_| Text::raw(string))
}
