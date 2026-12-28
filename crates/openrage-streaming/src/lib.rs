// The city loads on demand. Your brakes were on back order.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Asset streaming — sector grid + residency budgets.
//!
//! OpenRage-designed residency policy (independent of Rockstar heuristics).
//! Uses archetype `lod_dist` and world XZ for culling. Not a claim of GTA V
//! streaming parity.

#![forbid(unsafe_code)]

use openrage_math::Vec3;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// XY sector grid (Z ignored for cell index — Rage maps are Z-up).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct SectorGrid {
    /// Edge length of one sector in metres.
    pub cell_size: f32,
}

impl Default for SectorGrid {
    fn default() -> Self {
        Self { cell_size: 64.0 }
    }
}

impl SectorGrid {
    pub fn new(cell_size: f32) -> Self {
        Self {
            cell_size: cell_size.max(1.0),
        }
    }

    pub fn cell_of(self, p: Vec3) -> (i32, i32) {
        let s = self.cell_size;
        ((p.x / s).floor() as i32, (p.y / s).floor() as i32)
    }

    /// Chebyshev neighbourhood radius in cells (0 = only the camera cell).
    /// Cells beyond the i32 coordinate range are clipped rather than wrapped.
    pub fn cells_in_radius(self, p: Vec3, cell_radius: i32) -> Vec<(i32, i32)> {
        let (cx, cy) = self.cell_of(p);
        let r = cell_radius.max(0);
        let mut out = Vec::new();
        for y in cy.saturating_sub(r)..=cy.saturating_add(r) {
            for x in cx.saturating_sub(r)..=cx.saturating_add(r) {
                out.push((x, y));
            }
        }
        out
    }
}

/// Caps on how much can be resident at once.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct StreamingBudget {
    pub max_entities: usize,
    pub max_drawables: usize,
    pub max_texture_dictionaries: usize,
}

impl Default for StreamingBudget {
    fn default() -> Self {
        Self {
            max_entities: 256,
            max_drawables: 128,
            max_texture_dictionaries: 64,
        }
    }
}

/// One placeable the streamer can consider.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamCandidate {
    pub entity_index: usize,
    pub position: Vec3,
    /// From archetype `lodDist` (metres). 0 = always in range when sector matches.
    pub lod_dist: f32,
    /// YMAP `parentIndex` (−1 = none). Child→parent LOD link.
    #[serde(default = "default_parent_index")]
    pub parent_index: i32,
    pub wants_drawable: bool,
    pub wants_texture_dict: bool,
    pub label: String,
}

fn default_parent_index() -> i32 {
    -1
}

/// Entity indices that are `parent_index` of at least one other entity.
///
/// Used by static placement (always prefer the child) and as the LOD-link
/// graph for streaming (which additionally gates on child eligibility).
pub fn lod_parent_indices<'a>(
    entities: impl IntoIterator<Item = (usize, i32)>,
) -> BTreeSet<usize> {
    let mut parents = BTreeSet::new();
    for (entity_index, parent_index) in entities {
        if parent_index < 0 {
            continue;
        }
        let parent = parent_index as usize;
        if parent != entity_index {
            parents.insert(parent);
        }
    }
    parents
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RejectReason {
    OutsideSectorRing,
    OutsideLodDistance,
    /// Parent LOD suppressed because a child is provisionally resident.
    SuppressedByLodChild,
    EntityBudget,
    DrawableBudget,
    TextureBudget,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResidencyDecision {
    pub entity_index: usize,
    pub label: String,
    pub resident: bool,
    pub reject: Option<RejectReason>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResidencyReport {
    pub camera: [f32; 3],
    pub sector: (i32, i32),
    pub decisions: Vec<ResidencyDecision>,
    pub resident_entities: usize,
    pub resident_drawables: usize,
    pub resident_texture_dicts: usize,
    pub orkb_ids: Vec<String>,
}

#[derive(Debug)]
pub struct StreamingSystem {
    pub packages_mounted: usize,
    pub entries_indexed: usize,
    pub ticks: u64,
    pub grid: SectorGrid,
    pub budget: StreamingBudget,
    /// How many sector rings around the camera cell are active.
    pub sector_ring: i32,
    pub last_report: Option<ResidencyReport>,
}

impl Default for StreamingSystem {
    fn default() -> Self {
        Self {
            packages_mounted: 0,
            entries_indexed: 0,
            ticks: 0,
            grid: SectorGrid::default(),
            budget: StreamingBudget::default(),
            sector_ring: 1,
            last_report: None,
        }
    }
}

impl StreamingSystem {
    pub fn register_package(&mut self, entry_count: usize) {
        self.packages_mounted += 1;
        self.entries_indexed += entry_count;
    }

    pub fn tick(&mut self, _dt: f32) {
        self.ticks += 1;
    }

    /// Update residency from camera position and candidates (stable entity_index order).
    ///
    /// LOD parent walk (OpenRage policy, not Rockstar parity): after sector +
    /// `lod_dist` eligibility, any entity that is the `parent_index` of an
    /// eligible child is suppressed (`SuppressedByLodChild`) so the child
    /// replaces the coarser parent. Budgets apply only to non-suppressed
    /// candidates.
    pub fn update_residency(
        &mut self,
        camera: Vec3,
        candidates: &[StreamCandidate],
    ) -> &ResidencyReport {
        let active: BTreeSet<(i32, i32)> = self
            .grid
            .cells_in_radius(camera, self.sector_ring)
            .into_iter()
            .collect();
        let sector = self.grid.cell_of(camera);

        // Pass 1: sector + lod distance → provisional eligibility.
        let mut provisional: Vec<Option<RejectReason>> = Vec::with_capacity(candidates.len());
        for c in candidates {
            let cell = self.grid.cell_of(c.position);
            if !active.contains(&cell) {
                provisional.push(Some(RejectReason::OutsideSectorRing));
                continue;
            }
            if c.lod_dist > 0.0 {
                let dx = c.position.x - camera.x;
                let dy = c.position.y - camera.y;
                let dz = c.position.z - camera.z;
                let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                if dist > c.lod_dist {
                    provisional.push(Some(RejectReason::OutsideLodDistance));
                    continue;
                }
            }
            provisional.push(None);
        }

        // Pass 2: suppress parents of provisionally eligible children.
        let mut suppressed_parents: BTreeSet<usize> = BTreeSet::new();
        for (i, c) in candidates.iter().enumerate() {
            if provisional[i].is_some() {
                continue;
            }
            if c.parent_index < 0 {
                continue;
            }
            let parent = c.parent_index as usize;
            if parent < candidates.len() && parent != c.entity_index {
                suppressed_parents.insert(parent);
            }
        }
        for &p in &suppressed_parents {
            if let Some(slot) = provisional.get_mut(p) {
                if slot.is_none() {
                    *slot = Some(RejectReason::SuppressedByLodChild);
                }
            }
        }

        // Pass 3: budgets on remaining eligible candidates (stable order).
        let mut decisions = Vec::with_capacity(candidates.len());
        let mut resident_entities = 0usize;
        let mut resident_drawables = 0usize;
        let mut resident_texture_dicts = 0usize;

        for (i, c) in candidates.iter().enumerate() {
            if let Some(reason) = provisional[i] {
                decisions.push(ResidencyDecision {
                    entity_index: c.entity_index,
                    label: c.label.clone(),
                    resident: false,
                    reject: Some(reason),
                });
                continue;
            }
            if resident_entities >= self.budget.max_entities {
                decisions.push(ResidencyDecision {
                    entity_index: c.entity_index,
                    label: c.label.clone(),
                    resident: false,
                    reject: Some(RejectReason::EntityBudget),
                });
                continue;
            }
            if c.wants_drawable && resident_drawables >= self.budget.max_drawables {
                decisions.push(ResidencyDecision {
                    entity_index: c.entity_index,
                    label: c.label.clone(),
                    resident: false,
                    reject: Some(RejectReason::DrawableBudget),
                });
                continue;
            }
            if c.wants_texture_dict && resident_texture_dicts >= self.budget.max_texture_dictionaries
            {
                decisions.push(ResidencyDecision {
                    entity_index: c.entity_index,
                    label: c.label.clone(),
                    resident: false,
                    reject: Some(RejectReason::TextureBudget),
                });
                continue;
            }

            resident_entities += 1;
            if c.wants_drawable {
                resident_drawables += 1;
            }
            if c.wants_texture_dict {
                resident_texture_dicts += 1;
            }
            decisions.push(ResidencyDecision {
                entity_index: c.entity_index,
                label: c.label.clone(),
                resident: true,
                reject: None,
            });
        }

        self.last_report = Some(ResidencyReport {
            camera: [camera.x, camera.y, camera.z],
            sector,
            decisions,
            resident_entities,
            resident_drawables,
            resident_texture_dicts,
            orkb_ids: vec!["sys.streaming-budgets".into()],
        });
        self.last_report.as_ref().unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cand(i: usize, x: f32, y: f32, lod: f32) -> StreamCandidate {
        StreamCandidate {
            entity_index: i,
            position: Vec3::new(x, y, 0.0),
            lod_dist: lod,
            parent_index: -1,
            wants_drawable: true,
            wants_texture_dict: true,
            label: format!("e{i}"),
        }
    }

    fn cand_child(i: usize, x: f32, y: f32, lod: f32, parent: i32) -> StreamCandidate {
        let mut c = cand(i, x, y, lod);
        c.parent_index = parent;
        c
    }

    #[test]
    fn sector_grid_indexes_xz() {
        let g = SectorGrid::new(64.0);
        assert_eq!(g.cell_of(Vec3::new(0.0, 0.0, 0.0)), (0, 0));
        assert_eq!(g.cell_of(Vec3::new(65.0, -10.0, 0.0)), (1, -1));
        assert_eq!(g.cells_in_radius(Vec3::ZERO, 1).len(), 9);
    }

    #[test]
    fn lod_and_budget_gate_residency() {
        let mut s = StreamingSystem::default();
        s.grid = SectorGrid::new(100.0);
        s.sector_ring = 0; // only camera cell
        s.budget.max_entities = 2;
        s.budget.max_drawables = 2;
        s.budget.max_texture_dictionaries = 2;

        let cams = Vec3::new(10.0, 10.0, 0.0);
        let list = vec![
            cand(0, 10.0, 10.0, 50.0),
            cand(1, 40.0, 10.0, 10.0), // dist 30 > 10 → lod reject
            cand(2, 250.0, 10.0, 500.0),
            cand(3, 15.0, 10.0, 50.0),
            cand(4, 16.0, 10.0, 50.0), // entity budget after 0 and 3
        ];
        let report = s.update_residency(cams, &list);
        let by = |i| {
            report
                .decisions
                .iter()
                .find(|d| d.entity_index == i)
                .unwrap()
        };
        assert!(by(0).resident);
        assert_eq!(by(1).reject, Some(RejectReason::OutsideLodDistance));
        assert_eq!(by(2).reject, Some(RejectReason::OutsideSectorRing));
        assert!(by(3).resident);
        assert_eq!(by(4).reject, Some(RejectReason::EntityBudget));
        assert_eq!(report.resident_entities, 2);
    }

    #[test]
    fn lod_parent_suppressed_when_child_resident() {
        let mut s = StreamingSystem::default();
        s.grid = SectorGrid::new(100.0);
        s.sector_ring = 0;
        s.budget.max_entities = 8;
        s.budget.max_drawables = 8;
        s.budget.max_texture_dictionaries = 8;

        // Parent (far LOD) + HD child at same spot; orphan for control.
        let list = vec![
            cand(0, 10.0, 10.0, 200.0),           // parent LOD
            cand_child(1, 10.0, 10.0, 50.0, 0),   // HD child → parent 0
            cand(2, 12.0, 10.0, 50.0),            // orphan
        ];

        // Near: child + orphan resident; parent suppressed.
        let near = s.update_residency(Vec3::new(10.0, 10.0, 0.0), &list);
        let by = |report: &ResidencyReport, i| {
            report
                .decisions
                .iter()
                .find(|d| d.entity_index == i)
                .unwrap()
                .clone()
        };
        assert_eq!(
            by(near, 0).reject,
            Some(RejectReason::SuppressedByLodChild)
        );
        assert!(by(near, 1).resident);
        assert!(by(near, 2).resident);
        assert_eq!(near.resident_entities, 2);

        // Mid-range: child out of HD lod, parent stays.
        let mid = s.update_residency(Vec3::new(10.0, 80.0, 0.0), &list);
        assert!(by(mid, 0).resident);
        assert_eq!(by(mid, 1).reject, Some(RejectReason::OutsideLodDistance));
        assert_eq!(by(mid, 2).reject, Some(RejectReason::OutsideLodDistance));
        assert_eq!(mid.resident_entities, 1);
    }
    
    #[test]
    fn sector_grid_clips_at_integer_limits() {
        let grid = SectorGrid::new(1.0);
        let cells = grid.cells_in_radius(Vec3::new(f32::MAX, -f32::MAX, 0.0), 1);
        assert_eq!(
            cells,
            vec![
                (i32::MAX - 1, i32::MIN),
                (i32::MAX, i32::MIN),
                (i32::MAX - 1, i32::MIN + 1),
                (i32::MAX, i32::MIN + 1),
            ],
        );
        let cells = grid.cells_in_radius(Vec3::new(-f32::MAX, f32::MAX, 0.0), 1);
        assert_eq!(
            cells,
            vec![
                (i32::MIN, i32::MAX - 1),
                (i32::MIN + 1, i32::MAX - 1),
                (i32::MIN, i32::MAX),
                (i32::MIN + 1, i32::MAX),
            ],
        );
    }
}

