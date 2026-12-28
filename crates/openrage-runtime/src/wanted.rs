//! Local wanted levels and dispatch eligibility. See ORKB sys.wanted-dispatch.
// Five stars here get you a helicopter and a very short hotel stay.

/// Unambiguous police service IDs from the community dispatch reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum PoliceService {
    Patrol = 1,
    Helicopter = 2,
    SwatCar = 4,
    Riders = 6,
    Roadblock = 8,
    SwatHelicopter = 13,
    Boat = 14,
}

impl TryFrom<u8> for PoliceService {
    type Error = &'static str;

    fn try_from(id: u8) -> Result<Self, Self::Error> {
        Ok(match id {
            1 => Self::Patrol,
            2 => Self::Helicopter,
            4 => Self::SwatCar,
            6 => Self::Riders,
            8 => Self::Roadblock,
            13 => Self::SwatHelicopter,
            14 => Self::Boat,
            _ => return Err("unsupported police service (use 1, 2, 4, 6, 8, 13 or 14)"),
        })
    }
}

/// An instruction for an embedding host. No world entities are spawned here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DispatchRequest {
    pub level: u8,
    pub service: PoliceService,
}

#[derive(Debug, Clone, Copy)]
struct Report {
    level: u8,
    delayed: bool,
    service: PoliceService,
}

#[derive(Debug)]
pub struct WantedSystem {
    maximum: u8,
    active: u8,
    pending: Option<Report>,
    response: Option<(PoliceService, f64)>,
    player_enabled: bool,
    disabled: u16,
}

impl Default for WantedSystem {
    fn default() -> Self {
        Self {
            maximum: 5,
            active: 0,
            pending: None,
            response: None,
            player_enabled: true,
            disabled: 0,
        }
    }
}

impl WantedSystem {
    pub fn level(&self) -> u8 {
        self.active
    }

    pub fn pending_level(&self) -> Option<u8> {
        self.pending.map(|r| r.level)
    }

    /// Reducing the cap cannot leave a higher report waiting in the queue.
    pub fn set_maximum(&mut self, maximum: u8) -> Result<(), &'static str> {
        if maximum > 5 {
            return Err("wanted cap must be 0..=5");
        }
        self.maximum = maximum;
        if maximum == 0 {
            self.clear();
        } else {
            self.active = self.active.min(maximum);
            if let Some(report) = &mut self.pending {
                report.level = report.level.min(maximum);
            }
        }
        Ok(())
    }

    /// Stage the newest report until the next gameplay update or apply_now.
    pub fn report(
        &mut self,
        level: u8,
        delayed: bool,
        service: PoliceService,
    ) -> Result<(), &'static str> {
        if !(1..=5).contains(&level) {
            return Err("wanted level must be 1..=5");
        }
        if self.maximum > 0 {
            self.pending = Some(Report {
                level: level.min(self.maximum),
                delayed,
                service,
            });
        }
        Ok(())
    }

    pub fn apply_now(&mut self) {
        if let Some(report) = self.pending.take() {
            self.active = report.level;
            // Midpoints make replays deterministic. Applying stars does not teleport a cruiser.
            self.response = Some((report.service, if report.delayed { 15.0 } else { 5.0 }));
        }
    }

    pub fn clear(&mut self) {
        // Bury the paperwork too, or the case crawls out of its grave next frame.
        self.pending = None;
        self.response = None;
        self.active = 0;
    }

    pub(crate) fn patrol_enabled(&self) -> bool {
        self.player_enabled && self.service_enabled(PoliceService::Patrol)
    }
    pub fn enable_player_dispatch(&mut self, enabled: bool) {
        self.player_enabled = enabled;
    }

    pub fn enable_service(&mut self, service: PoliceService, enabled: bool) {
        let bit = 1u16 << service as u8;
        if enabled {
            self.disabled &= !bit;
        } else {
            self.disabled |= bit;
        }
    }

    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.apply_now();
        if let Some((_, remaining)) = &mut self.response {
            *remaining = (*remaining - f64::from(dt)).max(0.0);
        }
    }

    /// Disabled requests stay eligible until delivered, cleared or replaced.
    pub fn take_dispatch(&mut self) -> Option<DispatchRequest> {
        // One report, one dispatch. Polling twice is how you accidentally fund a parade.
        let request = self.ready_dispatch()?;
        self.response = None;
        Some(request)
    }

    pub fn service_enabled(&self, service: PoliceService) -> bool {
        self.disabled & (1 << service as u8) == 0
    }

    pub(crate) fn ready_dispatch(&self) -> Option<DispatchRequest> {
        let (service, remaining) = self.response?;
        if remaining > 1e-6 || !self.player_enabled || !self.service_enabled(service) {
            return None;
        }
        Some(DispatchRequest {
            service,
            level: self.active,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{PoliceService::*, *};

    #[test]
    fn gameplay_advances_dispatch_independently_of_clock_and_scripts() {
        let mut engine = crate::Engine::new(Default::default());
        engine.weather.paused = true;
        engine.wanted.report(3, false, Patrol).unwrap();
        engine.tick_scripts(5.0);
        assert_eq!(engine.wanted.level(), 0);
        engine.tick_gameplay(4.75);
        assert_eq!(engine.wanted.level(), 3);
        assert_eq!(engine.wanted.take_dispatch(), None);
        engine.tick_gameplay(0.25);
        assert_eq!(
            engine.wanted.take_dispatch(),
            Some(DispatchRequest {
                level: 3,
                service: Patrol
            })
        );
        engine.tick_gameplay(5.0);
        assert_eq!(engine.wanted.take_dispatch(), None);
    }

    #[test]
    fn immediate_stars_do_not_bypass_delayed_dispatch() {
        let mut w = WantedSystem::default();
        w.report(4, true, Helicopter).unwrap();
        w.apply_now();
        assert_eq!(w.level(), 4);
        w.tick(14.5);
        w.apply_now();
        assert_eq!(w.take_dispatch(), None);
        w.tick(0.5);
        assert_eq!(w.take_dispatch().unwrap().service, Helicopter);
    }

    #[test]
    fn clear_cancels_both_staged_and_ready_work() {
        let mut w = WantedSystem::default();
        w.report(2, false, Riders).unwrap();
        w.tick(6.0);
        w.report(5, true, Boat).unwrap();
        w.clear();
        w.tick(30.0);
        assert_eq!(
            (w.level(), w.pending_level(), w.take_dispatch()),
            (0, None, None)
        );
    }

    #[test]
    fn gates_are_independent_and_never_duplicate_a_call() {
        let mut w = WantedSystem::default();
        w.enable_player_dispatch(false);
        w.enable_service(Boat, false);
        w.report(2, false, Boat).unwrap();
        w.tick(5.0);
        assert_eq!(w.take_dispatch(), None);
        w.enable_player_dispatch(true);
        w.enable_service(Patrol, true);
        assert_eq!(w.take_dispatch(), None);
        w.enable_service(Boat, true);
        assert_eq!(w.take_dispatch().unwrap().service, Boat);
        assert_eq!(w.take_dispatch(), None);
    }

    #[test]
    fn cap_applies_to_pending_active_and_ready_reports() {
        let mut w = WantedSystem::default();
        w.report(5, false, Patrol).unwrap();
        w.set_maximum(3).unwrap();
        assert_eq!(w.pending_level(), Some(3));
        w.tick(5.0);
        w.set_maximum(1).unwrap();
        assert_eq!(w.take_dispatch().unwrap().level, 1);
        w.set_maximum(0).unwrap();
        w.report(2, false, Boat).unwrap();
        w.set_maximum(5).unwrap();
        w.tick(30.0);
        assert_eq!(w.level(), 0);
    }

    #[test]
    fn newest_valid_report_wins() {
        let mut w = WantedSystem::default();
        w.report(1, true, Patrol).unwrap();
        w.report(4, false, Roadblock).unwrap();
        assert!(w.report(0, false, Boat).is_err());
        assert!(w.report(6, false, Boat).is_err());
        assert!(w.set_maximum(6).is_err());
        for dt in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            w.tick(dt);
        }
        assert_eq!(w.pending_level(), Some(4));
        w.tick(5.0);
        assert_eq!(w.take_dispatch().unwrap().service, Roadblock);
        for id in [0, 3, 12, 15, 255] {
            assert!(PoliceService::try_from(id).is_err());
        }
    }
}
