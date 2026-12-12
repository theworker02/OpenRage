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
    pub time_of_day: f32,
    /// Game hours advanced per real second. Default `1/60` → one game hour per real minute.
    pub time_scale: f32,
    pub paused: bool,
    pub current: WeatherKind,
    pub next: WeatherKind,
    /// Blend toward `next` in `[0, 1]`. `1` means fully `next`.
    pub transition: f32,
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
    pub fn hour(&self) -> u32 {
        self.time_of_day.floor().rem_euclid(24.0) as u32
    }

    pub fn minute(&self) -> u32 {
        ((self.time_of_day.fract().abs()) * 60.0).floor() as u32 % 60
    }

    pub fn second(&self) -> u32 {
        let secs = (self.time_of_day.fract().abs() * 3600.0) as u32;
        secs % 60
    }

    pub fn set_clock(&mut self, hour: u32, minute: u32, second: u32) {
        let h = (hour % 24) as f32;
        let m = (minute % 60) as f32;
        let s = (second % 60) as f32;
        self.time_of_day = (h + m / 60.0 + s / 3600.0) % 24.0;
    }

    pub fn set_weather_now(&mut self, kind: WeatherKind) {
        self.current = kind;
        self.next = kind;
        self.transition = 1.0;
    }

    /// Begin blending toward `kind` (replaces any in-flight target).
    pub fn set_weather_transition(&mut self, kind: WeatherKind) {
        if self.transition >= 1.0 - f32::EPSILON {
            self.current = self.next;
        }
        // Start a fresh blend from whatever is currently displayed.
        if self.transition < 1.0 {
            // Snap display weather to the interpolated side for a clean restart.
            self.current = if self.transition < 0.5 {
                self.current
            } else {
                self.next
            };
        }
        self.next = kind;
        self.transition = 0.0;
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
        self.ticks += 1;
        let dt = dt.max(0.0);
        if !self.paused {
            self.time_of_day = (self.time_of_day + dt * self.time_scale) % 24.0;
        }
        if self.transition < 1.0 {
            self.transition = (self.transition + dt * self.transition_rate).min(1.0);
            if self.transition >= 1.0 {
                self.current = self.next;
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
}
