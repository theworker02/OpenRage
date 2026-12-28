// One more pass, said the director at the fourth funeral.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrawMode {
    #[default]
    Shaded,
    Wireframe,
    Bounds,
}
