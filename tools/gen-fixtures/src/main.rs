// We manufacture evidence here. It is clearly labeled synthetic.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

use openrage_assets::{
    ClipDictionaryAsset, DrawableAsset, DrawableDictionaryAsset, FixtureAsset, FixtureScene,
    FragmentAsset, Material, Mesh, TextureDictionaryAsset, TextureImage,
};
use openrage_rpf::{build_flat_archive, Encryption};

fn main() {
    let fix = FixtureAsset::demo_complex_prop();
    fix.scene.mesh.assert_not_simple_geometry();
    fix.write_path("tests/fixtures/demo.orasset.json")
        .expect("write orasset");
    let ydr = DrawableAsset::build_rsc_fixture(&fix).expect("ydr");
    std::fs::write("tests/fixtures/demo.ydr", &ydr).expect("write ydr");
    let pack = DrawableAsset::build_rsc_vertex_pack_fixture().expect("vertex-pack");
    std::fs::write("tests/fixtures/complex_prop.ydr", &pack).expect("write complex ydr");
    let legacy = DrawableAsset::build_synthetic_legacy_fixture().expect("legacy");
    std::fs::write("tests/fixtures/legacy_drawable.ydr", &legacy).expect("write legacy ydr");
    let ytd = TextureDictionaryAsset::build_rsc_fixture(vec![
        TextureImage::checker("prop_albedo", 64),
        TextureImage::checker("knob_albedo", 32),
    ])
    .expect("ytd");
    std::fs::write("tests/fixtures/demo.ytd", &ytd).expect("write ytd");
    let legacy_ytd = TextureDictionaryAsset::build_synthetic_legacy_fixture().expect("legacy ytd");
    std::fs::write("tests/fixtures/legacy_textures.ytd", &legacy_ytd).expect("write legacy ytd");
    let gen9_ytd = TextureDictionaryAsset::build_synthetic_gen9_fixture().expect("gen9 ytd");
    std::fs::write("tests/fixtures/gen9_textures.ytd", &gen9_ytd).expect("write gen9 ytd");
    let ydd = DrawableDictionaryAsset::build_synthetic_fixture().expect("ydd");
    std::fs::write("tests/fixtures/legacy_dict.ydd", &ydd).expect("write ydd");
    let yft = FragmentAsset::build_synthetic_fixture().expect("yft");
    std::fs::write("tests/fixtures/legacy_frag.yft", &yft).expect("write yft");
    let ycd = ClipDictionaryAsset::build_synthetic_fixture().expect("ycd");
    std::fs::write("tests/fixtures/legacy_clips.ycd", &ycd).expect("write ycd");

    write_world_block_drawables();
    write_world_block_open_rpf();

    println!(
        "wrote demo.{{orasset.json,ydr,ytd}} + complex_prop.ydr + legacy_drawable.ydr + legacy_textures.ytd + gen9_textures.ytd + legacy_dict.ydd + legacy_frag.yft + legacy_clips.ycd + world/drawables + world/openrage_block.rpf (OPEN; gitignored) (verts={} tris≈{})",
        fix.scene.mesh.vertices.len(),
        fix.scene.mesh.indices.len() / 3
    );
}

/// Independently authored drawable pack for `openrage_block` placements.
fn write_world_block_drawables() {
    let dir = "tests/fixtures/world/drawables";
    std::fs::create_dir_all(dir).expect("mkdir world/drawables");

    // or_prop_crate.ydr — ORAF scene (decoded via fmt.ydr.legacy.gta5 / ORAF path).
    let tex = TextureImage::checker("crate_albedo", 64);
    let mut mat = Material::default();
    mat.name = "crate".into();
    mat.diffuse_texture = Some(tex.name.clone());
    let mut mesh = Mesh::complex_prop_assembly();
    mesh.name = "or_prop_crate".into();
    for v in &mut mesh.vertices {
        v.color = [0.95, 0.55, 0.2, 1.0];
    }
    let crate_fix = FixtureAsset {
        magic: FixtureAsset::MAGIC.into(),
        version: 1,
        scene: FixtureScene {
            name: "or_prop_crate".into(),
            mesh,
            materials: vec![mat],
            textures: vec![tex],
            orkb_ids: vec![
                "norm.mesh".into(),
                "norm.texture".into(),
                "norm.material".into(),
                "fmt.ydr.legacy.gta5".into(),
            ],
        },
    };
    let crate_ydr = DrawableAsset::build_rsc_fixture(&crate_fix).expect("crate ydr");
    std::fs::write(format!("{dir}/or_prop_crate.ydr"), &crate_ydr).expect("write crate ydr");

    // or_ped_heads.ydd — synthetic legacy dict with entry or_head_001.
    let heads = DrawableDictionaryAsset::build_synthetic_fixture_with_names(&["or_head_001"])
        .expect("heads ydd");
    std::fs::write(format!("{dir}/or_ped_heads.ydd"), &heads).expect("write heads ydd");
}

/// Pack world block drawables into a synthetic OPEN RPF7 (local CLI / `--vfs-rpf`).
/// Kept gitignored (`*.rpf`); regenerate with `cargo run -p gen-fixtures`.
fn write_world_block_open_rpf() {
    let dir = "tests/fixtures/world/drawables";
    let crate_ydr = std::fs::read(format!("{dir}/or_prop_crate.ydr")).expect("read crate ydr");
    let heads_ydd = std::fs::read(format!("{dir}/or_ped_heads.ydd")).expect("read heads ydd");
    let rpf = build_flat_archive(
        &[
            ("or_prop_crate.ydr", crate_ydr.as_slice()),
            ("or_ped_heads.ydd", heads_ydd.as_slice()),
        ],
        Encryption::Open,
    )
    .expect("build OPEN rpf");
    std::fs::write("tests/fixtures/world/openrage_block.rpf", &rpf).expect("write open rpf");
}
