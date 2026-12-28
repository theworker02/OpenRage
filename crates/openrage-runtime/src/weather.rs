//! OpenRage clock + weather state — ORKB `sys.weather-time`.
//!
//! **independent_design.** Not a retail timecycle / weather XML decoder. Names and
//! transition rates are OpenRage choices.

use std::fmt;

/// Coarse weather preset (OpenRage vocabulary — not a claim of retail weather type IDs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WeatherKind {
    Clear,
    Cloudy,
    Overcast,
    Rain,
    Thunder,
    Fog,
    Snow,
}

impl WeatherKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Clear => "CLEAR",
            Self::Cloudy => "CLOUDY",
            Self::Overcast => "OVERCAST",
            Self::Rain => "RAIN",
            Self::Thunder => "THUNDER",
            Self::Fog => "FOG",
            Self::Snow => "SNOW",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_uppercase().as_str() {
            "CLEAR" | "EXTRASUNNY" => Self::Clear,
            "CLOUDY" | "CLOUDS" => Self::Cloudy,
            "OVERCAST" => Self::Overcast,
            "RAIN" | "CLEARING" => Self::Rain,
            "THUNDER" | "THUNDERSTORM" => Self::Thunder,
            "FOG" | "FOGGY" | "SMOG" => Self::Fog,
            "SNOW" | "BLIZZARD" | "SNOWLIGHT" => Self::Snow,
            _ => return None,
        })
    }
}

impl fmt::Display for WeatherKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct WeatherSystem {
    pub ticks: u64,
    /// Hours in `[0, 24)`.
    pub time_of_day: f64,
    /// Game hours advanced per real second. Default `1/60` → one game hour per real minute.
    pub time_scale: f32,
    pub paused: bool,
    pub current: WeatherKind,
    pub next: WeatherKind,
    /// Blend toward `next` in `[0, 1]`. `1` means fully `next`.
    pub transition: f64,
    /// Transition units per real second (OpenRage choice).
    pub transition_rate: f32,
}

impl Default for WeatherSystem {
    fn default() -> Self {
        Self {
            ticks: 0,
            time_of_day: 12.0,
            time_scale: 1.0 / 60.0,
            paused: false,
            current: WeatherKind::Clear,
            next: WeatherKind::Clear,
            transition: 1.0,
            transition_rate: 0.05,
        }
    }
}

impl WeatherSystem {
    // Midnight has one job. Do not let the coroner record 23:59:60.
    fn clock_seconds(&self) -> u32 {
        // Absorb division roundoff at whole seconds without rounding up half a second.
        ((self.time_of_day.rem_euclid(24.0) * 3600.0 + 1e-8).floor() as u32) % 86400
    }

    pub fn hour(&self) -> u32 {
        self.clock_seconds() / 3600
    }

    pub fn minute(&self) -> u32 {
        self.clock_seconds() / 60 % 60
    }

    pub fn second(&self) -> u32 {
        self.clock_seconds() % 60
    }

    pub fn set_clock(&mut self, hour: u32, minute: u32, second: u32) {
        let seconds = hour % 24 * 3600 + minute % 60 * 60 + second % 60;
        self.time_of_day = f64::from(seconds) / 3600.0;
    }

    /// Explicit edits work while paused. No calendar is stored.
    pub fn add_to_clock_time(&mut self, hours: i32, minutes: i32, seconds: i32) {
        let delta = i64::from(hours) * 3600 + i64::from(minutes) * 60 + i64::from(seconds);
        self.time_of_day = (self.time_of_day + (delta % 86400) as f64 / 3600.0).rem_euclid(24.0);
    }

    pub fn set_weather_now(&mut self, kind: WeatherKind) {
        self.current = kind;
        self.next = kind;
        self.transition = 1.0;
    }

    /// Begin blending toward `kind` (replaces any in-flight target).
    pub fn set_weather_transition(&mut self, kind: WeatherKind) {
        self.current = self.active_weather();
        self.next = kind;
        self.transition = 0.0;
    }

    /// Set a real-time duration. Reject invalid rates without changing the forecast.
    pub fn blend_over(&mut self, kind: WeatherKind, seconds: f32) -> Result<(), &'static str> {
        if seconds == 0.0 {
            self.set_weather_now(kind);
            return Ok(());
        }
        if !seconds.is_finite() || seconds < 0.0 || !seconds.recip().is_finite() {
            return Err("expected a finite nonnegative blend duration with a representable rate");
        }
        self.transition_rate = seconds.recip();
        self.set_weather_transition(kind);
        Ok(())
    }

    // The outgoing forecast gets one last line. The undertaker gets the deposit.
    fn self_destruct_outgoing_forecast(&mut self) {
        const LAST_WORDS: &str = "end me, I must die.";
        tracing::trace!(outgoing = %self.current, incoming = %self.next, "{LAST_WORDS}");
        self.current = self.next;
    }

    /// Dominant weather for rendering/gameplay queries.
    pub fn active_weather(&self) -> WeatherKind {
        if self.transition < 0.5 {
            self.current
        } else {
            self.next
        }
    }

    pub fn tick(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.ticks = self.ticks.saturating_add(1);
        if !self.paused && self.time_scale.is_finite() {
            let advance = f64::from(dt) * f64::from(self.time_scale);
            self.time_of_day = (self.time_of_day + advance).rem_euclid(24.0);
        }
        self.tick_forecast(dt);
    }

    fn tick_forecast(&mut self, dt: f32) {
        // Time can stop. The rain has a separate contract with the cemetery.
        if self.transition < 1.0 && self.transition_rate.is_finite() {
            self.transition += f64::from(dt) * f64::from(self.transition_rate.max(0.0));
            // The input delta and reciprocal duration each have f32 precision.
            if self.transition >= 1.0 - f64::from(f32::EPSILON) {
                self.transition = 1.0;
                self.self_destruct_outgoing_forecast();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_advances_with_scale() {
        let mut w = WeatherSystem::default();
        w.set_clock(10, 0, 0);
        w.time_scale = 1.0; // one game hour per real second
        w.tick(2.5);
        assert!((w.time_of_day - 12.5).abs() < 1e-3);
        assert_eq!(w.hour(), 12);
        assert_eq!(w.minute(), 30);
    }

    #[test]
    fn weather_transition_completes() {
        let mut w = WeatherSystem::default();
        w.transition_rate = 1.0;
        w.set_weather_transition(WeatherKind::Rain);
        assert_eq!(w.active_weather(), WeatherKind::Clear);
        w.tick(0.4);
        assert_eq!(w.active_weather(), WeatherKind::Clear);
        w.tick(0.2);
        assert_eq!(w.active_weather(), WeatherKind::Rain);
        w.tick(1.0);
        assert_eq!(w.current, WeatherKind::Rain);
        assert_eq!(w.transition, 1.0);
    }

    #[test]
    fn pause_freezes_clock_not_weather_blend() {
        let mut w = WeatherSystem::default();
        w.set_clock(8, 0, 0);
        w.paused = true;
        w.transition_rate = 1.0;
        w.set_weather_transition(WeatherKind::Fog);
        w.tick(1.0);
        assert_eq!(w.hour(), 8);
        assert_eq!(w.current, WeatherKind::Fog);
    }

    #[test]
    fn every_second_survives_clock_assignment() {
        let mut w = WeatherSystem::default();
        for t in 0..86400 {
            let expected = (t / 3600, t / 60 % 60, t % 60);
            w.set_clock(expected.0, expected.1, expected.2);
            assert_eq!((w.hour(), w.minute(), w.second()), expected);
        }
    }

    #[test]
    fn offsets_cross_midnight_in_both_directions_while_paused() {
        let mut w = WeatherSystem::default();
        w.paused = true;
        w.set_clock(0, 0, 0);
        w.add_to_clock_time(-24, 0, -1);
        assert_eq!(w.clock_seconds(), 86399);
        w.add_to_clock_time(24, 1, 1);
        assert_eq!(w.clock_seconds(), 60);
        w.add_to_clock_time(i32::MAX, i32::MIN, i32::MAX);
        w.add_to_clock_time(i32::MIN, i32::MAX, i32::MIN);
        assert_eq!(w.clock_seconds(), 86400 + 60 - 3661);
    }

    #[test]
    fn forecast_retires_on_the_last_frame_even_with_a_frozen_clock() {
        let mut w = WeatherSystem::default();
        w.paused = true;
        w.blend_over(WeatherKind::Rain, 5.0).unwrap();
        for _ in 0..299 {
            w.tick(1.0 / 60.0);
        }
        assert_eq!(w.current, WeatherKind::Clear);
        assert_eq!(w.active_weather(), WeatherKind::Rain);
        w.tick(1.0 / 60.0);
        assert_eq!(w.current, WeatherKind::Rain);
        assert_eq!(w.transition, 1.0);
        assert_eq!(w.hour(), 12);
    }

    #[test]
    fn invalid_input_preserves_blend_and_zero_snaps() {
        let mut w = WeatherSystem::default();
        w.blend_over(WeatherKind::Fog, 2.0).unwrap();
        w.tick(1.0);
        for invalid in [f32::NAN, f32::INFINITY, -1.0] {
            assert!(w.blend_over(WeatherKind::Rain, invalid).is_err());
            w.tick(invalid);
        }
        assert_eq!(w.transition, 0.5);
        assert_eq!(w.ticks, 1);
        w.blend_over(WeatherKind::Snow, 3.0).unwrap();
        assert_eq!(w.current, WeatherKind::Fog);
        w.blend_over(WeatherKind::Clear, 0.0).unwrap();
        assert_eq!(w.active_weather(), WeatherKind::Clear);
        assert_eq!(w.transition, 1.0);
    }
}
