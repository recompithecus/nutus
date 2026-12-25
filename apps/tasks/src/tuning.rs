//! Live settings. Durations are milliseconds, thresholds in whole percent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub tick: u32,
    pub resort: u32,
    pub hold: u32,
    pub grace: u32,
    pub edge: u32,
    pub reveal: u32,
    pub commit: u32,
    pub touch: u32,
    pub pointer: u32,
    pub seconds: u32,
    pub table: u32,
    pub inline: u32,
    pub alpha: u32,
    pub mark: Mark,
    pub contract: bool,
    pub top: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Meter,
    Fill,
    None,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            tick: 1000,
            resort: 3000,
            hold: 2000,
            grace: 5000,
            edge: 32,
            reveal: 35,
            commit: 70,
            touch: 60,
            pointer: 30,
            seconds: 90,
            table: 720,
            inline: 1100,
            alpha: 20,
            mark: Mark::Meter,
            contract: false,
            top: false,
        }
    }
}
impl Settings {
    pub fn history(&self) -> usize {
        (self.seconds * 1000).div_ceil(self.tick) as usize
    }
    pub fn reveal(&self) -> f32 {
        self.reveal as f32 / 100.
    }
    pub fn commit(&self) -> f32 {
        self.commit as f32 / 100.
    }
}
