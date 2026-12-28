// We animate the deceased. Payroll calls it improving retention.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Animation — ORKB `fmt.ycd.legacy.gta5`, `beh.skeleton-evaluation`,
//! `beh.animation-sampling`.
//!
//! YCD sequence compression remains unsupported. Independent sampling is not
//! claimed as Rockstar-compatible clip playback.

#![forbid(unsafe_code)]

pub mod animal;
pub mod locomotion;
pub mod sampling;
pub mod skeleton_eval;
pub mod skin;
pub mod validate;
pub mod verify;

pub use animal::{AnimalGait, AnimalGaitOutput, AnimalGaitProfile, AnimalMotionInput};
pub use locomotion::{LocomotionClips, LocomotionPlayback, LocomotionState};
pub use openrage_assets::ClipDictionaryAsset;
pub use sampling::{IndependentClip, PlaybackState, TrsKey, sample_clip};
pub use skeleton_eval::{
    BoneSegment, EvaluatedPose, SkeletonEvalError, bind_locals, bone_segments, evaluate_bind_pose,
    evaluate_locals, local_from_trs, stored_local_deviation,
};
pub use skin::{SkinError, SkinMatrices, skin_matrices, skin_vertices};
pub use validate::{CONSISTENCY_TOLERANCE, Check, CheckStatus, SkinReport, validate_drawable_skin};
pub use verify::{
    BackendError, ComparisonOutcome, CpuReferenceBackend, ObserverBackend, PoseBackend, SkinCase,
    compare,
};

use openrage_assets::{AssembledCharacter, ParsedSkeleton};

#[derive(Debug, Default)]
pub struct AnimationSystem {
    pub ticks: u64,
    pub playback: PlaybackState,
    pub locomotion: LocomotionPlayback,
}

impl AnimationSystem {
    pub fn tick(&mut self, dt: f32) {
        self.ticks += 1;
        // Host clock only until a clip is bound by callers.
        let _ = dt;
    }

    pub fn tick_clip(&mut self, dt: f32, clip: &IndependentClip) {
        self.ticks += 1;
        self.playback.advance(dt, clip.duration);
    }

    /// Advances an OpenRage-authored locomotion state. Callers choose the semantic
    /// state from their own simulation; this crate intentionally has no AI dependency.
    pub fn tick_locomotion(&mut self, dt: f32, state: LocomotionState) {
        self.ticks += 1;
        self.locomotion.tick(dt, state);
    }
}

/// Evaluate an assembled character's bind pose when a skeleton is present.
/// `None` means the character has no skeleton; `Some(Err(_))` means the hierarchy is invalid.
pub fn character_bind_pose(
    character: &AssembledCharacter,
) -> Option<Result<EvaluatedPose, SkeletonEvalError>> {
    character.skeleton.as_ref().map(evaluate_bind_pose)
}

pub fn skeleton_bone_count(skeleton: &ParsedSkeleton) -> usize {
    skeleton.bones.len()
}
