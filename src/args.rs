use clap::Parser;

#[derive(Parser, Debug)]
pub struct Args {
  /// Snapshot the working copy on each run, so working-copy changes show
  /// up. Off by default because snapshotting can race with jj commands
  /// you run concurrently.
  #[arg(long, default_value_t = false)]
  pub snapshot: bool,
}
