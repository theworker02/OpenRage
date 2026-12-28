// Change gravity live and watch the insurance premiums update first.
//! Original local live-tuning registry for OpenRage hosts.
//!
//! It is transport-free: a desktop UI, CLI, or test harness may expose it, but no
//! network listener, game attachment, devkit connection, or hidden mutation exists.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TuneValue {
    Bool(bool),
    Float(f32),
    Choice(String),
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TuneRule {
    Bool,
    Float { min: f32, max: f32 },
    Choice { options: Vec<String> },
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TuneProperty {
    pub id: String,
    pub group: String,
    pub label: String,
    pub value: TuneValue,
    pub rule: TuneRule,
    pub live_safe: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveEditSnapshot {
    pub revision: u64,
    pub properties: Vec<TuneProperty>,
    pub overlays: OverlayState,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveEditEvent {
    pub revision: u64,
    pub id: String,
    pub value: TuneValue,
}
#[derive(Debug, Clone, PartialEq)]
pub struct LiveEditChangeSet {
    pub label: String,
    pub before: Vec<(String, TuneValue)>,
    pub after: Vec<(String, TuneValue)>,
}
#[derive(Debug, Default)]
pub struct LiveEditHistory {
    undo: Vec<LiveEditChangeSet>,
    redo: Vec<LiveEditChangeSet>,
}
impl LiveEditHistory {
    pub fn record(&mut self, change: LiveEditChangeSet) {
        self.undo.push(change);
        self.redo.clear();
    }
    pub fn take_undo(&mut self) -> Option<LiveEditChangeSet> {
        let change = self.undo.pop()?;
        self.redo.push(change.clone());
        Some(change)
    }
    pub fn take_redo(&mut self) -> Option<LiveEditChangeSet> {
        let change = self.redo.pop()?;
        self.undo.push(change.clone());
        Some(change)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct OverlayState {
    pub show_collision: bool,
    pub show_streaming: bool,
    pub show_entities: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuneError {
    Duplicate(String),
    Unknown(String),
    ReadOnly(String),
    Invalid { id: String, detail: String },
    Preset(String),
}
impl std::fmt::Display for TuneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Duplicate(id) => write!(f, "duplicate property `{id}`"),
            Self::Unknown(id) => write!(f, "unknown property `{id}`"),
            Self::ReadOnly(id) => write!(f, "property `{id}` is not safe to edit while running"),
            Self::Invalid { id, detail } => write!(f, "invalid `{id}`: {detail}"),
            Self::Preset(detail) => write!(f, "preset: {detail}"),
        }
    }
}

pub const LIVE_EDIT_PRESET_VERSION: u32 = 1;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveEditPreset {
    pub version: u32,
    pub name: String,
    pub values: BTreeMap<String, TuneValue>,
    pub overlays: OverlayState,
}
impl std::error::Error for TuneError {}

#[derive(Debug, Default)]
pub struct LiveEditRegistry {
    properties: BTreeMap<String, TuneProperty>,
    overlays: OverlayState,
    revision: u64,
    audit: Vec<LiveEditEvent>,
}
impl LiveEditRegistry {
    pub fn register(&mut self, property: TuneProperty) -> Result<(), TuneError> {
        if self.properties.contains_key(&property.id) {
            return Err(TuneError::Duplicate(property.id));
        }
        validate(&property.id, &property.value, &property.rule)?;
        self.properties.insert(property.id.clone(), property);
        self.revision += 1;
        Ok(())
    }
    pub fn set(&mut self, id: &str, value: TuneValue) -> Result<(), TuneError> {
        self.validate_change(id, &value)?;
        let property = self
            .properties
            .get_mut(id)
            .ok_or_else(|| TuneError::Unknown(id.into()))?;
        property.value = value;
        self.revision += 1;
        self.audit.push(LiveEditEvent {
            revision: self.revision,
            id: id.into(),
            value: property.value.clone(),
        });
        Ok(())
    }
    pub fn validate_change(&self, id: &str, value: &TuneValue) -> Result<(), TuneError> {
        let property = self
            .properties
            .get(id)
            .ok_or_else(|| TuneError::Unknown(id.into()))?;
        if !property.live_safe {
            return Err(TuneError::ReadOnly(id.into()));
        }
        validate(id, value, &property.rule)
    }
    pub fn set_overlays(&mut self, overlays: OverlayState) {
        self.overlays = overlays;
        self.revision += 1;
    }
    pub fn snapshot(&self) -> LiveEditSnapshot {
        LiveEditSnapshot {
            revision: self.revision,
            properties: self.properties.values().cloned().collect(),
            overlays: self.overlays,
        }
    }
    pub fn property(&self, id: &str) -> Option<&TuneProperty> {
        self.properties.get(id)
    }
    pub fn value(&self, id: &str) -> Option<&TuneValue> {
        self.properties.get(id).map(|property| &property.value)
    }
    pub fn audit(&self) -> &[LiveEditEvent] {
        &self.audit
    }
    pub fn preset(&self, name: impl Into<String>) -> LiveEditPreset {
        LiveEditPreset {
            version: LIVE_EDIT_PRESET_VERSION,
            name: name.into(),
            values: self
                .properties
                .iter()
                .map(|(id, property)| (id.clone(), property.value.clone()))
                .collect(),
            overlays: self.overlays,
        }
    }
    pub fn validate_preset(&self, preset: &LiveEditPreset) -> Result<(), TuneError> {
        if preset.version != LIVE_EDIT_PRESET_VERSION {
            return Err(TuneError::Preset(format!(
                "unsupported version {}",
                preset.version
            )));
        }
        for (id, value) in &preset.values {
            self.validate_change(id, value)?;
        }
        Ok(())
    }
    pub fn read_preset(path: impl AsRef<Path>) -> Result<LiveEditPreset, TuneError> {
        let contents =
            std::fs::read_to_string(path).map_err(|error| TuneError::Preset(error.to_string()))?;
        serde_json::from_str(&contents).map_err(|error| TuneError::Preset(error.to_string()))
    }
    pub fn write_preset(path: impl AsRef<Path>, preset: &LiveEditPreset) -> Result<(), TuneError> {
        let contents = serde_json::to_string_pretty(preset)
            .map_err(|error| TuneError::Preset(error.to_string()))?;
        std::fs::write(path, contents).map_err(|error| TuneError::Preset(error.to_string()))
    }
}
fn validate(id: &str, value: &TuneValue, rule: &TuneRule) -> Result<(), TuneError> {
    match (value, rule) {
        (TuneValue::Bool(_), TuneRule::Bool) => Ok(()),
        (TuneValue::Float(value), TuneRule::Float { min, max })
            if value.is_finite() && value >= min && value <= max =>
        {
            Ok(())
        }
        (TuneValue::Choice(value), TuneRule::Choice { options })
            if options.iter().any(|option| option == value) =>
        {
            Ok(())
        }
        _ => Err(TuneError::Invalid {
            id: id.into(),
            detail: "value violates its declared type or bounds".into(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fog() -> TuneProperty {
        TuneProperty {
            id: "weather.fog".into(),
            group: "weather".into(),
            label: "Fog density".into(),
            value: TuneValue::Float(0.1),
            rule: TuneRule::Float { min: 0.0, max: 1.0 },
            live_safe: true,
        }
    }
    #[test]
    fn validates_and_snapshots_live_edits() {
        let mut registry = LiveEditRegistry::default();
        registry.register(fog()).unwrap();
        registry.set("weather.fog", TuneValue::Float(0.6)).unwrap();
        registry.set_overlays(OverlayState {
            show_collision: true,
            ..Default::default()
        });
        let snapshot = registry.snapshot();
        assert_eq!(snapshot.revision, 3);
        assert_eq!(snapshot.properties[0].value, TuneValue::Float(0.6));
        assert!(snapshot.overlays.show_collision);
    }
    #[test]
    fn rejects_unsafe_or_out_of_range_mutation() {
        let mut registry = LiveEditRegistry::default();
        let mut property = fog();
        property.live_safe = false;
        registry.register(property).unwrap();
        assert!(matches!(
            registry.set("weather.fog", TuneValue::Float(0.2)),
            Err(TuneError::ReadOnly(_))
        ));
    }
    #[test]
    fn preset_retains_current_values() {
        let mut registry = LiveEditRegistry::default();
        registry.register(fog()).unwrap();
        registry.set("weather.fog", TuneValue::Float(0.4)).unwrap();
        let preset = registry.preset("storm");
        assert_eq!(preset.version, LIVE_EDIT_PRESET_VERSION);
        assert_eq!(preset.values["weather.fog"], TuneValue::Float(0.4));
    }
}
