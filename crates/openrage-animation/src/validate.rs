// A bad clip is cheaper to bury before the premiere.
//! Structural skin/skeleton checks for a parsed drawable — used on user-supplied files.
//!
//! Every check is internal consistency of the file under OpenRAGE's documented reading
//! (`fmt.skeleton.gta5`, `fmt.skin-streams.gta5`, `beh.skinning-cpu-reference`). A clean
//! report does not show engine parity; that comparison stays pending
//! (`exp.observer-skin-bind-pose`).

use crate::skeleton_eval::{evaluate_bind_pose, stored_local_deviation};
use crate::skin::{skin_matrices, skin_vertices};
use glam::Mat4;
use openrage_assets::ParsedDrawable;
use std::fmt;

/// Matrix/position tolerance for consistency checks (file data is f32).
pub const CONSISTENCY_TOLERANCE: f32 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Pass,
    Fail,
    /// Recorded fact that is not a pass/fail criterion.
    Note,
    NotApplicable,
}

impl fmt::Display for CheckStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Pass => "PASS",
            Self::Fail => "FAIL",
            Self::Note => "NOTE",
            Self::NotApplicable => "N/A",
        })
    }
}

#[derive(Debug, Clone)]
pub struct Check {
    pub id: &'static str,
    pub status: CheckStatus,
    pub detail: String,
}

#[derive(Debug, Clone, Default)]
pub struct SkinReport {
    pub checks: Vec<Check>,
}

impl SkinReport {
    pub fn failures(&self) -> usize {
        self.checks
            .iter()
            .filter(|c| c.status == CheckStatus::Fail)
            .count()
    }

    pub fn get(&self, id: &str) -> Option<&Check> {
        self.checks.iter().find(|c| c.id == id)
    }

    fn push(&mut self, id: &'static str, status: CheckStatus, detail: impl Into<String>) {
        self.checks.push(Check {
            id,
            status,
            detail: detail.into(),
        });
    }
}

fn pass_if(ok: bool) -> CheckStatus {
    if ok {
        CheckStatus::Pass
    } else {
        CheckStatus::Fail
    }
}

/// Run all skin/skeleton consistency checks on a parsed drawable.
pub fn validate_drawable_skin(d: &ParsedDrawable) -> SkinReport {
    let mut r = SkinReport::default();
    let Some(sk) = &d.skeleton else {
        r.push(
            "skeleton.present",
            CheckStatus::NotApplicable,
            "no skeleton in this drawable (it may live in another resource)",
        );
        return r;
    };
    let n = sk.bones.len();
    r.push("skeleton.present", CheckStatus::Pass, format!("{n} bones"));

    let index2 = sk
        .diagnostics
        .iter()
        .filter(|m| m.contains("Index2="))
        .count();
    r.push(
        "skeleton.index2-equals-index",
        pass_if(index2 == 0),
        format!("{index2} bone(s) with Index2 != Index"),
    );

    let off_position = sk
        .bones
        .iter()
        .enumerate()
        .filter(|(i, b)| i64::from(b.index) != *i as i64)
        .count();
    r.push(
        "skeleton.index-is-array-position",
        CheckStatus::Note,
        format!("{off_position} bone(s) whose Index differs from array position"),
    );

    let pose = match evaluate_bind_pose(sk) {
        Ok(p) => {
            r.push(
                "skeleton.hierarchy",
                CheckStatus::Pass,
                "parents resolve, no cycles",
            );
            Some(p)
        }
        Err(e) => {
            r.push("skeleton.hierarchy", CheckStatus::Fail, e.to_string());
            None
        }
    };

    match stored_local_deviation(sk) {
        Some(dev) => r.push(
            "skeleton.stored-locals-match-trs",
            pass_if(dev <= CONSISTENCY_TOLERANCE),
            format!("max element deviation {dev:.6}"),
        ),
        None => r.push(
            "skeleton.stored-locals-match-trs",
            CheckStatus::NotApplicable,
            "no stored local transforms",
        ),
    }

    let inverse: Vec<Mat4> = sk.inverse_binds.iter().map(Mat4::from_cols_array).collect();
    match (&pose, inverse.len() == n) {
        (Some(p), true) => {
            let mut max = 0f32;
            for (m, inv) in p.model_matrices.iter().zip(&inverse) {
                let prod = (*m * *inv).to_cols_array();
                for (a, b) in prod.iter().zip(Mat4::IDENTITY.to_cols_array()) {
                    max = max.max((a - b).abs());
                }
            }
            r.push(
                "skeleton.bind-times-inverse-is-identity",
                pass_if(max <= CONSISTENCY_TOLERANCE),
                format!("max element deviation {max:.6}"),
            );
        }
        _ => r.push(
            "skeleton.bind-times-inverse-is-identity",
            CheckStatus::NotApplicable,
            format!(
                "inverse binds {} for {n} bones, or hierarchy failed",
                inverse.len()
            ),
        ),
    }

    let mut unk: Vec<[u32; 4]> = sk
        .transform_unk
        .iter()
        .map(|v| v.map(f32::to_bits))
        .collect();
    unk.sort_unstable();
    unk.dedup();
    let examples: Vec<[f32; 4]> = unk.iter().take(3).map(|v| v.map(f32::from_bits)).collect();
    r.push(
        "skeleton.transform-unk",
        CheckStatus::Note,
        format!("{} distinct value(s); first: {examples:?}", unk.len()),
    );

    let mut geoms = 0usize;
    let mut palette_bad = 0usize;
    let mut skinned = 0usize;
    let mut skin_rejected = 0usize;
    let mut max_disp = 0f32;
    let mut skin_errors = Vec::new();
    for lod in &d.lods {
        for model in &lod.models {
            for g in &model.geometries {
                geoms += 1;
                if g.bone_palette.iter().any(|&b| usize::from(b) >= n) {
                    palette_bad += 1;
                }
                if g.skin.is_none()
                    && g.diagnostics
                        .iter()
                        .any(|m| m.contains("skin") || m.contains("palette"))
                {
                    skin_rejected += 1;
                }
                let (Some(streams), Some(mesh), Some(p)) = (&g.skin, &g.mesh, &pose) else {
                    continue;
                };
                skinned += 1;
                if inverse.len() != n {
                    continue;
                }
                let positions: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.position).collect();
                let normals: Vec<[f32; 3]> = mesh.vertices.iter().map(|v| v.normal).collect();
                let result = skin_matrices(&p.model_matrices, &inverse, &g.bone_palette)
                    .and_then(|m| skin_vertices(&positions, &normals, streams, &m));
                match result {
                    Ok((out, _)) => {
                        for (a, b) in out.iter().zip(&positions) {
                            let d = ((a[0] - b[0]).powi(2)
                                + (a[1] - b[1]).powi(2)
                                + (a[2] - b[2]).powi(2))
                            .sqrt();
                            max_disp = max_disp.max(d);
                        }
                    }
                    Err(e) => skin_errors.push(e.to_string()),
                }
            }
        }
    }

    r.push(
        "geometry.palette-in-range",
        pass_if(palette_bad == 0),
        format!("{palette_bad} of {geoms} geometries reference bones outside 0..{n}"),
    );
    r.push(
        "geometry.skin-streams-accepted",
        pass_if(skin_rejected == 0),
        format!("{skinned} skinned, {skin_rejected} rejected by the stream/palette contract"),
    );
    if skinned == 0 {
        r.push(
            "geometry.bind-skin-is-identity",
            CheckStatus::NotApplicable,
            "no skinned geometry decoded",
        );
    } else {
        r.push(
            "geometry.bind-skin-is-identity",
            pass_if(skin_errors.is_empty() && max_disp <= CONSISTENCY_TOLERANCE),
            if skin_errors.is_empty() {
                format!("max vertex displacement at bind pose {max_disp:.6}")
            } else {
                format!("skinning errors: {}", skin_errors.join("; "))
            },
        );
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use openrage_assets::{SkinStreams, build_synthetic_legacy_ydr, parse_drawable};

    fn fixture() -> ParsedDrawable {
        let bytes = build_synthetic_legacy_ydr().unwrap();
        parse_drawable(&openrage_rsc::ResourceFile::parse(&bytes).unwrap()).unwrap()
    }

    fn with_rigid_skin(mut d: ParsedDrawable, slot: u8) -> ParsedDrawable {
        let g = &mut d.lods[0].models[0].geometries[0];
        let count = g.mesh.as_ref().unwrap().vertices.len();
        g.skin = Some(SkinStreams {
            indices: vec![[slot, 0, 0, 0]; count],
            weights: vec![[255, 0, 0, 0]; count],
        });
        d
    }

    #[test]
    fn fixture_passes_every_check() {
        let r = validate_drawable_skin(&with_rigid_skin(fixture(), 1));
        assert_eq!(r.failures(), 0, "{r:#?}");
        assert_eq!(
            r.get("geometry.bind-skin-is-identity").unwrap().status,
            CheckStatus::Pass
        );
        assert_eq!(
            r.get("skeleton.bind-times-inverse-is-identity")
                .unwrap()
                .status,
            CheckStatus::Pass
        );
    }

    #[test]
    fn inconsistent_inverse_bind_fails_two_checks() {
        let mut d = with_rigid_skin(fixture(), 1);
        // Inverse bind of bone 1 no longer undoes its +1 Y global translation.
        d.skeleton.as_mut().unwrap().inverse_binds[1][13] = 0.0;
        let r = validate_drawable_skin(&d);
        assert_eq!(
            r.get("skeleton.bind-times-inverse-is-identity")
                .unwrap()
                .status,
            CheckStatus::Fail
        );
        assert_eq!(
            r.get("geometry.bind-skin-is-identity").unwrap().status,
            CheckStatus::Fail
        );
    }

    #[test]
    fn no_skeleton_is_not_applicable() {
        let mut d = fixture();
        d.skeleton = None;
        let r = validate_drawable_skin(&d);
        assert_eq!(r.checks.len(), 1);
        assert_eq!(r.checks[0].status, CheckStatus::NotApplicable);
    }
}
