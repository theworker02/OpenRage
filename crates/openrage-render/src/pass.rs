#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    #[default]
    Shaded,
    Wireframe,
    Bounds,
}
