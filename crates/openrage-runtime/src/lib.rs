// Keeping the world running until someone closes the window.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! OpenRage runtime — independent clean-room engine host.
//!
//! Composes subsystem crates. See `docs/ROADMAP.md` and `research/`.

#![forbid(unsafe_code)]

pub mod bridge;
mod camera_probe;
pub use camera_probe::StaticCameraProbe;
pub mod cinematic;
pub mod engine;
pub mod host;
mod incident;
mod incident_route;
pub use incident::{Incident, IncidentError, IncidentId, IncidentTarget};
pub use incident_route::RouteState;
pub mod live_edit;
mod roads;
mod traffic;
pub mod wanted;
pub mod weather;
pub use roads::{Road, RoadError, RoadNetwork};
pub use traffic::{
    Behavior, Building, Contact, Crossing, Driver, DrivingState, LANE_WIDTH, LaneState, Light,
    Pedestrian, Pursuit, TrafficSystem, WalkState,
};
pub use wanted::{DispatchRequest, PoliceService, WantedSystem};

pub use bridge::{
    BridgeSession, EntityBinding, FrameReport, FrameTiming, RuntimeMode, TransformAuthority,
};
pub use cinematic::{
    AutoCruiseIntent, CameraShot, CinematicCollisionProbe, CinematicConfig, CinematicContext,
    CinematicDirector, CinematicFrame, CinematicState, CinematicTarget, ShotKind,
};
pub use engine::{Engine, EngineConfig, EngineError};
pub use host::{
    AudioBackend, AudioCommand, FileSystem, HostEntityId, InputSnapshot, InputSource, LightCommand,
    LightSink, MeshCommand, MeshSink, TransformProvider, TransformSink,
};
pub use live_edit::{
    LIVE_EDIT_PRESET_VERSION, LiveEditChangeSet, LiveEditEvent, LiveEditHistory, LiveEditPreset,
    LiveEditRegistry, LiveEditSnapshot, OverlayState, TuneError, TuneProperty, TuneRule, TuneValue,
};
pub use weather::{WeatherKind, WeatherSystem};
