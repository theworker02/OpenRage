// Everybody wants a skyline. Nobody wants to store the buildings twice.
//! Resolve archetype drawable deps from a directory or VFS mount.
//!
//! Loads OpenRage fixture / synthetic / OPEN-archive `.ydr` / `.ydd` / `.yft`
//! through the normal asset decoders. Async prefetch uses `tokio::fs` (dir) or
//! `spawn_blocking` VFS reads; decode always runs on `spawn_blocking`.

use crate::ResolveError;
use crate::resolve::{AssetDepKind, ResolvedEntity};
use crate::ytyp::AssetType;
use openrage_assets::{DrawableAsset, DrawableDictionaryAsset, FragmentAsset, Mesh, TextureImage};
use openrage_vfs::VirtualFs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeshSource {
    /// Decoded from a `.ydr` under the asset root.
    Ydr,
    /// Entry inside a `.ydd` under the asset root.
    YddEntry,
    /// Primary drawable from a `.yft`.
    Yft,
    /// OpenRage AssetType stand-in (no file).
    Placeholder,
}

#[derive(Debug, Clone)]
pub struct LoadedDrawableMesh {
    pub mesh: Mesh,
    pub textures: Vec<TextureImage>,
    pub source: MeshSource,
    pub asset_path: Option<PathBuf>,
    pub orkb_ids: Vec<String>,
}

/// Which on-disk drawable container to fetch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawableFileKind {
    Ydr,
    Ydd,
    Yft,
}

/// One file the library may need to read (async-prefetch unit).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DrawableFileRequest {
    pub kind: DrawableFileKind,
    /// Stem used for `{name}.ydr` / `.ydd` / `.yft`.
    pub name: String,
}

impl DrawableFileRequest {
    pub fn file_name(&self) -> String {
        match self.kind {
            DrawableFileKind::Ydr => format!("{}.ydr", self.name),
            DrawableFileKind::Ydd => format!("{}.ydd", self.name),
            DrawableFileKind::Yft => format!("{}.yft", self.name),
        }
    }

    pub fn cache_key(&self) -> String {
        self.name.to_ascii_lowercase()
    }
}

/// Where drawable bytes are read from during prefetch / load.
#[derive(Debug, Clone)]
pub enum AssetByteSource {
    /// Loose directory of `{name}.ydr` / `.ydd` / `.yft`.
    Directory(PathBuf),
    /// VFS mounts (loose dirs and/or unencrypted OPEN RPFs). Paths searched as
    /// the bare file name across mounts (see [`VirtualFs::read`]).
    Vfs(Arc<VirtualFs>),
}

impl AssetByteSource {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Directory(_) => "directory",
            Self::Vfs(_) => "vfs",
        }
    }

    pub fn directory(&self) -> Option<&Path> {
        match self {
            Self::Directory(p) => Some(p.as_path()),
            Self::Vfs(_) => None,
        }
    }
}

/// Cached drawable fixtures backed by a directory or VFS.
#[derive(Debug)]
pub struct DrawableLibrary {
    pub source: AssetByteSource,
    cache_ydr: HashMap<String, DrawableAsset>,
    cache_ydd: HashMap<String, DrawableDictionaryAsset>,
    cache_yft: HashMap<String, FragmentAsset>,
}

enum DecodedDrawable {
    Ydr(DrawableAsset),
    Ydd(DrawableDictionaryAsset),
    Yft(FragmentAsset),
}

fn decode_drawable_bytes(
    req: &DrawableFileRequest,
    data: &[u8],
) -> Result<DecodedDrawable, ResolveError> {
    match req.kind {
        DrawableFileKind::Ydr => Ok(DecodedDrawable::Ydr(
            DrawableAsset::from_bytes(&req.name, data)
                .map_err(|e| ResolveError::Message(format!("decode {}.ydr: {e}", req.name)))?,
        )),
        DrawableFileKind::Ydd => Ok(DecodedDrawable::Ydd(
            DrawableDictionaryAsset::from_bytes(&req.name, data)
                .map_err(|e| ResolveError::Message(format!("decode {}.ydd: {e}", req.name)))?,
        )),
        DrawableFileKind::Yft => Ok(DecodedDrawable::Yft(
            FragmentAsset::from_bytes(&req.name, data)
                .map_err(|e| ResolveError::Message(format!("decode {}.yft: {e}", req.name)))?,
        )),
    }
}

impl DrawableLibrary {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            source: AssetByteSource::Directory(root.into()),
            cache_ydr: HashMap::new(),
            cache_ydd: HashMap::new(),
            cache_yft: HashMap::new(),
        }
    }

    pub fn from_vfs(vfs: Arc<VirtualFs>) -> Self {
        Self {
            source: AssetByteSource::Vfs(vfs),
            cache_ydr: HashMap::new(),
            cache_ydd: HashMap::new(),
            cache_yft: HashMap::new(),
        }
    }

    pub fn source(&self) -> &AssetByteSource {
        &self.source
    }

    /// Directory root when sourced from a loose folder.
    pub fn root(&self) -> Option<&Path> {
        self.source.directory()
    }

    pub fn cached_ydr_count(&self) -> usize {
        self.cache_ydr.len()
    }

    pub fn cached_ydd_count(&self) -> usize {
        self.cache_ydd.len()
    }

    pub fn cached_yft_count(&self) -> usize {
        self.cache_yft.len()
    }

    pub fn cached_total(&self) -> usize {
        self.cached_ydr_count() + self.cached_ydd_count() + self.cached_yft_count()
    }

    /// Drop any cached assets whose lowercase stem is not in `keep`.
    pub fn retain_names(&mut self, keep: &std::collections::BTreeSet<String>) {
        self.cache_ydr.retain(|k, _| keep.contains(k));
        self.cache_ydd.retain(|k, _| keep.contains(k));
        self.cache_yft.retain(|k, _| keep.contains(k));
    }

    pub fn clear_cache(&mut self) {
        self.cache_ydr.clear();
        self.cache_ydd.clear();
        self.cache_yft.clear();
    }

    /// Lowercase stems that should stay resident for this entity's deps.
    pub fn retain_keys_for_entity(entity: &ResolvedEntity) -> Vec<String> {
        let mut keys = Vec::new();
        for d in &entity.dependencies {
            match d.kind {
                AssetDepKind::Drawable | AssetDepKind::Fragment => {
                    keys.push(d.name.to_ascii_lowercase());
                }
                AssetDepKind::DrawableDictionary => {
                    keys.push(d.name.to_ascii_lowercase());
                }
                _ => {}
            }
        }
        keys
    }

    /// File requests implied by an entity (dedupe later across the set).
    pub fn requests_for_entity(entity: &ResolvedEntity) -> Vec<DrawableFileRequest> {
        match entity.asset_type {
            AssetType::Assetless | AssetType::Uninitialized => Vec::new(),
            AssetType::Drawable => dep_name(entity, AssetDepKind::Drawable)
                .map(|n| {
                    vec![DrawableFileRequest {
                        kind: DrawableFileKind::Ydr,
                        name: n.to_string(),
                    }]
                })
                .unwrap_or_default(),
            AssetType::DrawableDictionary => dep_name(entity, AssetDepKind::DrawableDictionary)
                .map(|n| {
                    vec![DrawableFileRequest {
                        kind: DrawableFileKind::Ydd,
                        name: n.to_string(),
                    }]
                })
                .unwrap_or_default(),
            AssetType::Fragment => dep_name(entity, AssetDepKind::Fragment)
                .map(|n| {
                    vec![DrawableFileRequest {
                        kind: DrawableFileKind::Yft,
                        name: n.to_string(),
                    }]
                })
                .unwrap_or_default(),
        }
    }

    pub fn is_cached(&self, req: &DrawableFileRequest) -> bool {
        let key = req.cache_key();
        match req.kind {
            DrawableFileKind::Ydr => self.cache_ydr.contains_key(&key),
            DrawableFileKind::Ydd => self.cache_ydd.contains_key(&key),
            DrawableFileKind::Yft => self.cache_yft.contains_key(&key),
        }
    }

    /// Requests among `reqs` that are not yet in cache (unique by kind+name).
    pub fn missing_requests(&self, reqs: &[DrawableFileRequest]) -> Vec<DrawableFileRequest> {
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();
        for r in reqs {
            let id = (r.kind, r.cache_key());
            if seen.insert(id) && !self.is_cached(r) {
                out.push(r.clone());
            }
        }
        out
    }

    fn read_file_sync(&self, file_name: &str) -> Result<Vec<u8>, ResolveError> {
        match &self.source {
            AssetByteSource::Directory(root) => {
                let path = root.join(file_name);
                std::fs::read(&path).map_err(|e| {
                    ResolveError::Io(format!("reading drawable {} ({e})", path.display()))
                })
            }
            AssetByteSource::Vfs(vfs) => vfs
                .read(file_name)
                .map_err(|e| ResolveError::Io(format!("vfs reading drawable {file_name} ({e})"))),
        }
    }

    fn asset_path_for(&self, file_name: &str) -> Option<PathBuf> {
        match &self.source {
            AssetByteSource::Directory(root) => Some(root.join(file_name)),
            AssetByteSource::Vfs(_) => Some(PathBuf::from(format!("vfs:{file_name}"))),
        }
    }

    fn insert_decoded_value(&mut self, req: &DrawableFileRequest, decoded: DecodedDrawable) {
        let key = req.cache_key();
        match decoded {
            DecodedDrawable::Ydr(a) => {
                self.cache_ydr.insert(key, a);
            }
            DecodedDrawable::Ydd(a) => {
                self.cache_ydd.insert(key, a);
            }
            DecodedDrawable::Yft(a) => {
                self.cache_yft.insert(key, a);
            }
        }
    }

    fn insert_decoded(
        &mut self,
        req: &DrawableFileRequest,
        data: &[u8],
    ) -> Result<(), ResolveError> {
        let decoded = decode_drawable_bytes(req, data)?;
        self.insert_decoded_value(req, decoded);
        Ok(())
    }

    /// Parallel async reads + `spawn_blocking` decode for missing requests.
    ///
    /// Returns how many files were newly fetched.
    pub async fn prefetch_async(
        &mut self,
        reqs: &[DrawableFileRequest],
    ) -> Result<usize, ResolveError> {
        let missing = self.missing_requests(reqs);
        if missing.is_empty() {
            return Ok(0);
        }
        let source = self.source.clone();
        let mut handles = Vec::with_capacity(missing.len());
        for req in missing {
            let source = source.clone();
            let req_clone = req.clone();
            handles.push(tokio::spawn(async move {
                let file_name = req_clone.file_name();
                let data = match &source {
                    AssetByteSource::Directory(root) => {
                        let path = root.join(&file_name);
                        tokio::fs::read(&path).await.map_err(|e| {
                            ResolveError::Io(format!("async reading {} ({e})", path.display()))
                        })?
                    }
                    AssetByteSource::Vfs(vfs) => {
                        let vfs = Arc::clone(vfs);
                        let name = file_name.clone();
                        tokio::task::spawn_blocking(move || {
                            vfs.read(&name).map_err(|e| {
                                ResolveError::Io(format!("async vfs reading {name} ({e})"))
                            })
                        })
                        .await
                        .map_err(|e| ResolveError::Message(format!("vfs join: {e}")))??
                    }
                };
                let req_for_decode = req_clone.clone();
                let decoded = tokio::task::spawn_blocking(move || {
                    decode_drawable_bytes(&req_for_decode, &data)
                })
                .await
                .map_err(|e| ResolveError::Message(format!("decode join: {e}")))??;
                Ok::<_, ResolveError>((req_clone, decoded))
            }));
        }
        let mut fetched = 0usize;
        for h in handles {
            let (req, decoded) = h
                .await
                .map_err(|e| ResolveError::Message(format!("async join: {e}")))??;
            self.insert_decoded_value(&req, decoded);
            fetched += 1;
        }
        Ok(fetched)
    }

    pub fn load_ydr(&mut self, name: &str) -> Result<&DrawableAsset, ResolveError> {
        let key = name.to_ascii_lowercase();
        if !self.cache_ydr.contains_key(&key) {
            let data = self.read_file_sync(&format!("{name}.ydr"))?;
            self.insert_decoded(
                &DrawableFileRequest {
                    kind: DrawableFileKind::Ydr,
                    name: name.to_string(),
                },
                &data,
            )?;
        }
        Ok(self.cache_ydr.get(&key).unwrap())
    }

    pub fn load_ydd(&mut self, name: &str) -> Result<&DrawableDictionaryAsset, ResolveError> {
        let key = name.to_ascii_lowercase();
        if !self.cache_ydd.contains_key(&key) {
            let data = self.read_file_sync(&format!("{name}.ydd"))?;
            self.insert_decoded(
                &DrawableFileRequest {
                    kind: DrawableFileKind::Ydd,
                    name: name.to_string(),
                },
                &data,
            )?;
        }
        Ok(self.cache_ydd.get(&key).unwrap())
    }

    pub fn load_yft(&mut self, name: &str) -> Result<&FragmentAsset, ResolveError> {
        let key = name.to_ascii_lowercase();
        if !self.cache_yft.contains_key(&key) {
            let data = self.read_file_sync(&format!("{name}.yft"))?;
            self.insert_decoded(
                &DrawableFileRequest {
                    kind: DrawableFileKind::Yft,
                    name: name.to_string(),
                },
                &data,
            )?;
        }
        Ok(self.cache_yft.get(&key).unwrap())
    }

    /// Resolve a mesh for a placed entity from its typed dependencies.
    pub fn mesh_for_entity(
        &mut self,
        entity: &ResolvedEntity,
    ) -> Result<Option<LoadedDrawableMesh>, ResolveError> {
        match entity.asset_type {
            AssetType::Assetless | AssetType::Uninitialized => Ok(None),
            AssetType::Drawable => {
                let name = dep_name(entity, AssetDepKind::Drawable).ok_or_else(|| {
                    ResolveError::Message(format!(
                        "entity {} drawable has no Drawable dependency",
                        entity.archetype_name
                    ))
                })?;
                let path = self.asset_path_for(&format!("{name}.ydr"));
                let asset = self.load_ydr(name)?;
                let mut mesh = asset.mesh.clone();
                mesh.name = name.to_string();
                Ok(Some(LoadedDrawableMesh {
                    mesh,
                    textures: asset.textures.clone(),
                    source: MeshSource::Ydr,
                    asset_path: path,
                    orkb_ids: asset.orkb_ids.clone(),
                }))
            }
            AssetType::DrawableDictionary => {
                let dict = dep_name(entity, AssetDepKind::DrawableDictionary).ok_or_else(|| {
                    ResolveError::Message(format!(
                        "entity {} missing DrawableDictionary dep",
                        entity.archetype_name
                    ))
                })?;
                let entry = dep_name(entity, AssetDepKind::DrawableEntry).unwrap_or(dict);
                let path = self.asset_path_for(&format!("{dict}.ydd"));
                let ydd = self.load_ydd(dict)?;
                let slot = ydd.find_entry(entry).ok_or_else(|| {
                    ResolveError::Message(format!(
                        "YDD '{dict}' has no entry '{entry}' (known: {})",
                        ydd.entries
                            .iter()
                            .map(|e| e.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ))
                })?;
                let mesh = slot.drawable.merged_mesh().ok_or_else(|| {
                    ResolveError::Message(format!("YDD entry '{entry}' in '{dict}' has no mesh"))
                })?;
                Ok(Some(LoadedDrawableMesh {
                    mesh,
                    textures: slot.drawable.embedded_textures(),
                    source: MeshSource::YddEntry,
                    asset_path: path,
                    orkb_ids: ydd.orkb_ids.clone(),
                }))
            }
            AssetType::Fragment => {
                let name = dep_name(entity, AssetDepKind::Fragment).ok_or_else(|| {
                    ResolveError::Message(format!(
                        "entity {} fragment has no Fragment dependency",
                        entity.archetype_name
                    ))
                })?;
                let path = self.asset_path_for(&format!("{name}.yft"));
                let frag = self.load_yft(name)?;
                let mesh = frag.primary_mesh().ok_or_else(|| {
                    ResolveError::Message(format!("YFT '{name}' has no primary mesh"))
                })?;
                Ok(Some(LoadedDrawableMesh {
                    mesh,
                    textures: frag
                        .drawable
                        .as_ref()
                        .map(|d| d.embedded_textures())
                        .unwrap_or_default(),
                    source: MeshSource::Yft,
                    asset_path: path,
                    orkb_ids: frag.orkb_ids.clone(),
                }))
            }
        }
    }
}

fn dep_name<'a>(entity: &'a ResolvedEntity, kind: AssetDepKind) -> Option<&'a str> {
    entity
        .dependencies
        .iter()
        .find(|d| d.kind == kind)
        .map(|d| d.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::PlacementOptions;
    use crate::place::placement_scene_from_path_with_options;
    use std::path::PathBuf;

    #[test]
    fn world_drawables_load_through_decoders() {
        let root =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/world/drawables");
        let block = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/world/openrage_block.json");
        let opts = PlacementOptions {
            asset_root: Some(root),
            allow_placeholder_fallback: false,
        };
        let placed = placement_scene_from_path_with_options(&block, &opts).unwrap();
        assert_eq!(placed.instances.iter().filter(|i| i.drew_mesh).count(), 2);
        assert!(
            placed
                .instances
                .iter()
                .any(|i| i.mesh_source == Some(MeshSource::Ydr))
        );
        assert!(
            placed
                .instances
                .iter()
                .any(|i| i.mesh_source == Some(MeshSource::YddEntry))
        );
        assert!(
            placed
                .scene
                .orkb_ids
                .iter()
                .any(|id| id == "fmt.ydr.legacy.gta5" || id == "fmt.ydd.legacy.gta5")
        );
    }
}
