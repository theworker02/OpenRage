//! Export numerical snapshots only. The browser never gets a second vote on who crashed.
use anyhow::{Context, Result, ensure};
use openrage_runtime::{LANE_WIDTH, TrafficSystem};
use std::{fmt::Write as _, fs::File, io::Write, path::Path};

pub struct Replay {
    file: File,
    data: String,
}
impl Replay {
    pub fn new(path: &Path, seconds: u16, traffic: &TrafficSystem) -> Result<Self> {
        ensure!(seconds <= 60, "HTML replay duration exceeds 60 seconds");
        let mut data = format!("{{width:{LANE_WIDTH},roads:[");
        for road in traffic.network().roads() {
            let a = traffic.network().position(road.from)?;
            let b = traffic.network().position(road.to)?;
            write!(data, "[{},{},{},{},{}],", a.x, a.y, b.x, b.y, road.lanes)?;
        }
        data.push_str("],cars:[");
        for car in traffic.drivers() {
            let role = match traffic.pursuit() {
                Some(p) if p.target == car.id => "Target",
                Some(p) if p.units.first() == Some(&car.id) => "Lead",
                Some(p) if p.units.contains(&car.id) => "Backup",
                _ => "Civilian",
            };
            write!(data, "[{},'{role}'],", car.id)?;
        }
        data.push_str("],frames:[");
        let file = File::create_new(path)
            .with_context(|| format!("creating new replay {}", path.display()))?;
        let mut replay = Self { file, data };
        replay.capture(traffic);
        Ok(replay)
    }
    pub fn capture(&mut self, traffic: &TrafficSystem) {
        self.data.push('[');
        for d in traffic.drivers() {
            let b = d.body;
            write!(
                self.data,
                "[{:.3},{:.3},{:.4},{:.2},'{:?}',{},'{:?}'],",
                b.position.x, b.position.y, b.yaw, b.speed, d.lane, d.overtakes, d.state
            )
            .unwrap();
        }
        self.data.push_str("],");
    }
    pub fn finish(mut self) -> Result<()> {
        self.data.push_str("]}");
        let (head, tail) = include_str!("traffic.html")
            .split_once("/*SCENE*/")
            .unwrap();
        self.file.write_all(head.as_bytes())?;
        self.file.write_all(self.data.as_bytes())?;
        self.file.write_all(tail.as_bytes())?;
        self.file.flush()?;
        Ok(())
    }
}
