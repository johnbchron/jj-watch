use std::{
  ops::Deref,
  sync::{Arc, RwLock},
  time::Duration,
};

use miette::Result;
use tokio::process::Command;

use crate::args::Args;

#[derive(Clone, Debug)]
pub struct Config {
  inner: Arc<RwLock<ConfigInner>>,
}

#[derive(Debug)]
struct ConfigInner {
  log_command_period: Duration,
  no_snapshot:        bool,
}

impl Config {
  pub fn from_args_and_env(args: &Args) -> Result<Self> {
    Ok(Config {
      inner: Arc::new(RwLock::new(ConfigInner {
        log_command_period: Duration::from_secs(1),
        no_snapshot:        args.no_snapshot,
      })),
    })
  }

  fn read(&self) -> impl Deref<Target = ConfigInner> {
    self
      .inner
      .read()
      .expect("failed to get read lock on config")
  }

  /// Builds the `jj log` command. `width` is the width of the pane the
  /// output is shown in, or 0 if not yet known.
  pub fn command(&self, width: u16) -> Command {
    let mut command = Command::new("jj");
    // jj can't see the terminal size through a pipe, but honours `COLUMNS`
    // when wrapping (e.g. with `ui.log-word-wrap`)
    if width > 0 {
      command.env("COLUMNS", width.to_string());
    }

    let config = self.read();

    let mut args = vec!["log"];
    if config.no_snapshot {
      args.push("--ignore-working-copy");
    }
    args.extend(["--color", "always"]);
    args.push("--no-pager");
    args.push("--quiet");

    command.args(args);

    command
  }

  pub fn log_command_duration(&self) -> Duration {
    self.read().log_command_period
  }
}
