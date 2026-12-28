// Identity theft gets awkward when both lampposts report for work.
//! Original OpenRage live-entity runtime model.
//!
//! Format-level archetypes describe static assets. This module separates them from
//! spawned, mutable world instances. It does not parse vehicle metadata, fragments,
//! bounds, seat layouts, or attachment points from commercial-game files.

use crate::AssetType;
use openrage_math::Mat34;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntityId(pub u64);

/// Immutable, OpenRage-authored runtime definition registered before spawning.
#[derive(Debug, Clone, PartialEq)]
pub struct RuntimeArchetype {
    pub name: String,
    pub asset_type: AssetType,
    /// Opaque application-defined bits. Their meanings are owned by OpenRage callers.
    pub behavior_flags: u64,
    /// Named attachment anchors authored by the application (for example, a seat or door).
    pub attachment_points: BTreeSet<String>,
    pub default_health: f32,
}

impl RuntimeArchetype {
    pub fn new(name: impl Into<String>, asset_type: AssetType) -> Self {
        Self {
            name: name.into(),
            asset_type,
            behavior_flags: 0,
            attachment_points: BTreeSet::new(),
            default_health: 100.0,
        }
    }

    pub fn with_attachment_point(mut self, name: impl Into<String>) -> Self {
        self.attachment_points.insert(name.into());
        self
    }
}

/// Mutable data that belongs to one live instance rather than its archetype.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveEntity {
    pub id: EntityId,
    pub archetype_name: String,
    pub transform: Mat34,
    pub health: f32,
    pub damage: f32,
    /// Opaque, application-owned runtime bits. These do not alter the archetype.
    pub runtime_flags: u64,
    /// A future physics host may resolve this key into a body; no body is created here.
    pub physics_body: Option<u64>,
    pub attachment: Option<EntityAttachment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EntityAttachment {
    pub parent: EntityId,
    pub point: String,
    pub local_offset: Mat34,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityError {
    DuplicateArchetype(String),
    UnknownArchetype(String),
    MissingEntity(EntityId),
    MissingAttachmentPoint { parent: EntityId, point: String },
    SelfAttachment(EntityId),
}

impl std::fmt::Display for EntityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DuplicateArchetype(name) => write!(f, "archetype `{name}` is already registered"),
            Self::UnknownArchetype(name) => write!(f, "unknown archetype `{name}`"),
            Self::MissingEntity(id) => write!(f, "entity {} does not exist", id.0),
            Self::MissingAttachmentPoint { parent, point } => {
                write!(f, "entity {} has no attachment point `{point}`", parent.0)
            }
            Self::SelfAttachment(id) => write!(f, "entity {} cannot attach to itself", id.0),
        }
    }
}

impl std::error::Error for EntityError {}

/// Registry of immutable archetypes plus independently mutable world instances.
#[derive(Debug, Default)]
pub struct EntityStore {
    archetypes: BTreeMap<String, RuntimeArchetype>,
    entities: BTreeMap<EntityId, LiveEntity>,
    next_id: u64,
}

impl EntityStore {
    pub fn register_archetype(&mut self, archetype: RuntimeArchetype) -> Result<(), EntityError> {
        if self.archetypes.contains_key(&archetype.name) {
            return Err(EntityError::DuplicateArchetype(archetype.name));
        }
        self.archetypes.insert(archetype.name.clone(), archetype);
        Ok(())
    }

    pub fn archetype(&self, name: &str) -> Option<&RuntimeArchetype> {
        self.archetypes.get(name)
    }

    pub fn spawn(
        &mut self,
        archetype_name: &str,
        transform: Mat34,
    ) -> Result<EntityId, EntityError> {
        let archetype = self
            .archetypes
            .get(archetype_name)
            .ok_or_else(|| EntityError::UnknownArchetype(archetype_name.to_string()))?;
        let id = EntityId(self.next_id);
        self.next_id += 1;
        self.entities.insert(
            id,
            LiveEntity {
                id,
                archetype_name: archetype.name.clone(),
                transform,
                health: archetype.default_health.max(0.0),
                damage: 0.0,
                runtime_flags: 0,
                physics_body: None,
                attachment: None,
            },
        );
        Ok(id)
    }

    /// Remove one instance without reusing its ID. Children retain their world transforms.
    pub fn despawn(&mut self, id: EntityId) -> Option<LiveEntity> {
        let removed = self.entities.remove(&id)?;
        // The tow truck gets the car. It does not get custody of the passengers.
        for child in self.entities.values_mut() {
            if child.attachment.as_ref().is_some_and(|a| a.parent == id) {
                child.attachment = None;
            }
        }
        Some(removed)
    }

    pub fn entity(&self, id: EntityId) -> Option<&LiveEntity> {
        self.entities.get(&id)
    }

    pub fn entity_mut(&mut self, id: EntityId) -> Option<&mut LiveEntity> {
        self.entities.get_mut(&id)
    }

    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    pub fn entities(&self) -> impl Iterator<Item = &LiveEntity> {
        self.entities.values()
    }

    /// Damage only mutates the live instance and is clamped at zero health.
    pub fn apply_damage(&mut self, id: EntityId, amount: f32) -> Result<f32, EntityError> {
        let entity = self
            .entities
            .get_mut(&id)
            .ok_or(EntityError::MissingEntity(id))?;
        let amount = if amount.is_finite() {
            amount.max(0.0)
        } else {
            0.0
        };
        let actual = amount.min(entity.health);
        entity.health -= actual;
        entity.damage += actual;
        Ok(entity.health)
    }

    pub fn attach(
        &mut self,
        child: EntityId,
        parent: EntityId,
        point: &str,
        local_offset: Mat34,
    ) -> Result<(), EntityError> {
        if child == parent {
            return Err(EntityError::SelfAttachment(child));
        }
        let parent_entity = self
            .entities
            .get(&parent)
            .ok_or(EntityError::MissingEntity(parent))?;
        let archetype = self
            .archetypes
            .get(&parent_entity.archetype_name)
            .expect("live entities are spawned from registered archetypes");
        if !archetype.attachment_points.contains(point) {
            return Err(EntityError::MissingAttachmentPoint {
                parent,
                point: point.into(),
            });
        }
        let child_entity = self
            .entities
            .get_mut(&child)
            .ok_or(EntityError::MissingEntity(child))?;
        child_entity.attachment = Some(EntityAttachment {
            parent,
            point: point.into(),
            local_offset,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vehicle() -> RuntimeArchetype {
        RuntimeArchetype::new("or_vehicle", AssetType::Fragment)
            .with_attachment_point("seat_driver")
    }

    #[test]
    fn archetype_is_shared_while_damage_and_flags_are_instance_local() {
        let mut store = EntityStore::default();
        store.register_archetype(vehicle()).expect("register");
        let first = store.spawn("or_vehicle", Mat34::identity()).expect("spawn");
        let second = store.spawn("or_vehicle", Mat34::identity()).expect("spawn");

        store.entity_mut(first).expect("entity").runtime_flags = 0b10;
        assert_eq!(store.apply_damage(first, 40.0), Ok(60.0));
        assert_eq!(store.entity(second).expect("entity").health, 100.0);
        assert_eq!(store.entity(second).expect("entity").runtime_flags, 0);
        assert_eq!(
            store
                .archetype("or_vehicle")
                .expect("archetype")
                .default_health,
            100.0
        );
    }

    #[test]
    fn attachment_requires_an_authored_parent_anchor() {
        let mut store = EntityStore::default();
        store.register_archetype(vehicle()).expect("vehicle");
        store
            .register_archetype(RuntimeArchetype::new("or_ped", AssetType::Drawable))
            .expect("ped");
        let car = store.spawn("or_vehicle", Mat34::identity()).expect("car");
        let ped = store.spawn("or_ped", Mat34::identity()).expect("ped");

        store
            .attach(ped, car, "seat_driver", Mat34::identity())
            .expect("attach");
        assert_eq!(
            store
                .entity(ped)
                .expect("ped")
                .attachment
                .as_ref()
                .expect("attachment")
                .parent,
            car
        );
        assert!(matches!(
            store.attach(ped, car, "missing", Mat34::identity()),
            Err(EntityError::MissingAttachmentPoint { .. })
        ));
    }
}
