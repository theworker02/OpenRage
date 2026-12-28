// Intake desk for objects found wandering without a renderer.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Asset formats and normalized GPU-ready types.
//!
//! ORKB: `norm.mesh`, `norm.texture`, `norm.material`, `norm.character`,
//! `fmt.ydr.legacy.gta5`, `fmt.ytd.legacy.gta5`, `fmt.ydd.legacy.gta5`,
//! `fmt.yft.legacy.gta5`, `fmt.ycd.legacy.gta5`, `fmt.skeleton.gta5`,
//! `fmt.shader-group.gta5`, `fmt.texture.gen9`.

#![forbid(unsafe_code)]

pub mod character;
pub mod drawable;
pub mod error;
pub mod fixture;
pub mod material;
pub mod mesh;
pub mod shader;
pub mod skeleton;
pub mod skin;
pub mod texture;
pub mod texture_gen9;
pub mod types;
pub mod vertex;
pub mod ycd;
pub mod ydd;
pub mod ydr;
pub mod yft;
pub mod ytd;

pub use character::{AssembledCharacter, CharacterComponent};
pub use drawable::{
    build_synthetic_legacy_ydr, parse_drawable, parse_drawable_at, LodLevel, ParsedDrawable,
    ParsedGeometry, DRAWABLE_NAME_OFFSET, FIXTURE_TRANSFORM_UNK, FRAG_DRAWABLE_NAME_OFFSET,
};
pub use skeleton::{ParsedBone, ParsedSkeleton};
pub use skin::{check_palette, decode_skin_streams, SkinStreams, SKIN_WEIGHT_SUM};
pub use error::{AssetError, Result};
pub use fixture::{FixtureAsset, FixtureScene};
pub use material::Material;
pub use mesh::{
    Aabb, Mesh, SubMesh, Vertex, SIMPLE_GEOM_MAX_SUBMESHES, SIMPLE_GEOM_MAX_TRIANGLES,
    SIMPLE_GEOM_MAX_VERTICES,
};
pub use shader::{
    materials_from_shaders, ParsedShaderFx, ShaderLayout, BUMPINESS, BUMP_SAMPLER,
    DIFFUSE_SAMPLER, EMISSIVE_MULTIPLIER, HARD_ALPHA_BLEND, MAT_MATERIAL_COLOR_SCALE,
    SPECULAR_FALLOFF_MULT, SPECULAR_FRESNEL, SPECULAR_INTENSITY_MULT, SPEC_SAMPLER,
    TEXTURE_SAMPLER, USE_TESSELLATION, WETNESS_MULTIPLIER,
};
pub use texture::{level_byte_size, split_mip_chain, PixelFormat, TextureImage};
pub use types::AssetKind;
pub use vertex::{VertexDeclaration, VertexSemantic, FLAGS_PNCT, FLAGS_PNCTX, TYPES_GTAV1};
pub use ycd::ClipDictionaryAsset;
pub use ydd::DrawableDictionaryAsset;
pub use ydr::DrawableAsset;
pub use yft::FragmentAsset;
pub use ytd::TextureDictionaryAsset;
