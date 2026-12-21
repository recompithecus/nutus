//! Blocking, worker-thread interface. Memory in bytes, CPU/GPU/battery shares in
//! 0..=1 (one busy core out of eight = 0.125), temperatures in °C.
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
pub mod fake;
mod floor;
pub use floor::Floor;
mod totals;
pub use operation::Target;
pub use totals::{Totals, Usage, totals};
pub type Pid = u32;
pub type GroupId = String;
/// The one group of Android's own processes and of packages that neither
/// the launcher lists nor Denial shows a window for. It has no action targets.
pub const ANDROID_SYSTEM: &str = "android:system";
pub type SourceError = std::io::Error;
pub trait Source: Send + 'static {
    fn sample(&mut self) -> Result<Sample, SourceError>;
}
pub trait Actions {
    fn run(&mut self, a: Action) -> Result<Outcome, ActionError>;
}
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    pub at: Instant,
    pub system: System,
    pub groups: Vec<Group>,
    pub procs: Vec<Proc>,
    pub denial: DenialState,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct System {
    pub cpu: f32,
    pub cores: Vec<CoreLoad>,
    pub mem_used: u64,
    pub mem_cache: u64,
    pub mem_total: u64,
    pub swap_used: u64,
    pub swap_total: u64,
    pub gpu: Option<f32>,
    pub battery: Option<Battery>,
    pub temp_cpu: Option<f32>,
    pub load: [f32; 3],
    pub threads: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CoreLoad {
    pub cpu: u32,
    pub load: f32,
    pub khz: Option<u32>,
    pub max_khz: Option<u32>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Battery {
    /// 0..=100
    pub percent: f32,
    pub watts: Option<f32>,
    pub time_left: Option<Duration>,
    pub temp: Option<f32>,
    pub charging: bool,
    pub estimate_since: EstimateSince,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EstimateSince {
    #[default]
    TasksStarted,
    Unplugged,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub id: GroupId,
    pub kind: Kind,
    pub name: String,
    pub app_id: Option<String>,
    pub icon: Option<PathBuf>,
    /// The Denial window this row stands for. A row without one is not open.
    pub window: Option<OpenWindow>,
    /// Other windows in this sample report the same process counters.
    pub shared: bool,
    /// Display bucket identity only. Never use this as an action target.
    pub share_key: Target,
    /// Leader first.
    pub pids: Vec<Pid>,
    /// Confirmed action candidates, not attribution. Use Group::action.
    pub targets: Vec<Target>,
    pub manager: Manager,
    pub unit: Option<String>,
    pub user: String,
    pub cpu: f32,
    pub mem: u64,
    pub gpu: Option<f32>,
    pub battery_est: Option<f32>,
    pub facts: Facts,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OpenWindow {
    /// Denial's window id, stable while the window lives.
    pub id: String,
    /// None when the window has no title.
    pub title: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    App,
    Game,
    Android,
    Background,
    System,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    pub paused: bool,
    /// Why Denial keeps the screen on for it (`wayland`, `motion`) or,
    /// failing that, the system awake (`sound`, `recording`): the `why` of
    /// Denial's windows.get.
    pub keeps_awake: Option<String>,
    pub game_floor: Option<Floor>,
    pub korri: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Proc {
    pub pid: Pid,
    pub ppid: Pid,
    pub start_time: u64,
    pub user: String,
    pub uid: u32,
    pub nice: i32,
    pub state: char,
    pub cpu: f32,
    pub rss: u64,
    pub threads: u32,
    /// The kernel's name, truncated to 15 bytes.
    pub name: String,
    pub cmdline: Vec<String>,
    /// The executable, where /proc lets this user read it.
    pub exe: Option<PathBuf>,
    pub gpu: Option<f32>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DenialState {
    Available { windows: usize },
    Unavailable,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitTarget {
    pub unit: String,
    pub manager: Manager,
    pub targets: Vec<Target>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    System,
    User(u32),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Close(Target),
    ForceClose(Vec<Target>),
    EndGame(UnitTarget),
    StopUnit(UnitTarget),
    Signal(Target, Signal),
    Nice(Target, i32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Term,
    Kill,
    Stop,
    Cont,
    Hup,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Done,
    NeedsAuth,
}
#[derive(Debug, thiserror::Error)]
pub enum ActionError {
    #[error("Target no longer available")]
    Gone,
    #[error("Skipped changed or missing processes: {0:?}")]
    Skipped(Vec<Pid>),
    #[error("Invalid action")]
    Invalid,
    /// pkexec could not ask or was refused; the text is for the person.
    #[error("{0}")]
    Auth(AuthFailure),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Failed(String),
}
mod auth;
pub use auth::AuthFailure;
mod desktop;
mod groups;
mod linux;
mod names;
mod system;
mod windows;
pub use linux::ProcSource;
mod actions;
#[cfg(test)]
mod android_tests;
#[cfg(test)]
mod fixture;
mod operation;
#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod tests;
