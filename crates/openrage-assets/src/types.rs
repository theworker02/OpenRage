// Name the body before sending it to the wrong department.
//! Asset kind classification by filename extension.

/// High-level asset category inferred from a file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetKind {
    Drawable,
    DrawableDictionary,
    Fragment,
    TextureDictionary,
    CollisionBounds,
    MapData,
    ArchetypeDefinitions,
    ClipDictionary,
    NavigationMesh,
    Meta,
    Script,
    Audio,
    Archive,
    Unknown,
}

impl AssetKind {
    /// Classify by path extension (case-insensitive).
    pub fn from_path(path: &str) -> Self {
        let ext = path
            .rsplit(['/', '\\'])
            .next()
            .and_then(|name| name.rsplit_once('.'))
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default();

        match ext.as_str() {
            "ydr" => Self::Drawable,
            "ydd" => Self::DrawableDictionary,
            "yft" => Self::Fragment,
            "ytd" => Self::TextureDictionary,
            "ybn" => Self::CollisionBounds,
            "ymap" => Self::MapData,
            "ytyp" => Self::ArchetypeDefinitions,
            "ycd" => Self::ClipDictionary,
            "ynv" => Self::NavigationMesh,
            "ymf" | "pso" | "meta" | "xml" => Self::Meta,
            "ysc" | "sco" => Self::Script,
            "rel" | "awc" | "nametable" => Self::Audio,
            "rpf" => Self::Archive,
            _ => Self::Unknown,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Drawable => "drawable",
            Self::DrawableDictionary => "drawable_dictionary",
            Self::Fragment => "fragment",
            Self::TextureDictionary => "texture_dictionary",
            Self::CollisionBounds => "collision_bounds",
            Self::MapData => "map_data",
            Self::ArchetypeDefinitions => "archetype_definitions",
            Self::ClipDictionary => "clip_dictionary",
            Self::NavigationMesh => "navigation_mesh",
            Self::Meta => "meta",
            Self::Script => "script",
            Self::Audio => "audio",
            Self::Archive => "archive",
            Self::Unknown => "unknown",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_common_extensions() {
        assert_eq!(AssetKind::from_path("foo/bar.YDR"), AssetKind::Drawable);
        assert_eq!(AssetKind::from_path("a.ytd"), AssetKind::TextureDictionary);
        assert_eq!(AssetKind::from_path("x.rpf"), AssetKind::Archive);
        assert_eq!(AssetKind::from_path("noext"), AssetKind::Unknown);
    }
}
