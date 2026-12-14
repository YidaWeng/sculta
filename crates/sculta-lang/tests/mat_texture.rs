use sculta_core::Scene;
use sculta_lang::{eval_script, Dialect};
use std::path::{Path, PathBuf};

/// A 2x2 RGB PNG (red and blue columns), enough for a glTF image without decoding it.
const TINY_PNG: [u8; 73] = [
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x02, 0x00, 0x00, 0x00, 0x02, 0x08, 0x02, 0x00, 0x00, 0x00, 0xFD, 0xD4, 0x9A,
    0x73, 0x00, 0x00, 0x00, 0x10, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xCF, 0x00, 0x04,
    0xFF, 0x19, 0x20, 0x14, 0x00, 0x1B, 0xF2, 0x03, 0xFD, 0xD6, 0x96, 0xF2, 0x2B, 0x00, 0x00, 0x00,
    0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
];

fn temp_dir(label: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("sculta_mat_texture_{label}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn parse_glb(bytes: &[u8]) -> (serde_json::Value, &[u8]) {
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().expect("4-byte json len")) as usize;
    let json: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("valid glb json");
    let bin_hdr = 20 + json_len;
    let bin_len = u32::from_le_bytes(
        bytes[bin_hdr..bin_hdr + 4]
            .try_into()
            .expect("4-byte bin len"),
    ) as usize;
    let bin = &bytes[bin_hdr + 8..bin_hdr + 8 + bin_len];
    (json, bin)
}

fn script_path(path: &Path) -> String {
    format!("{:?}", path.to_string_lossy())
}

#[test]
fn mat_texture_attaches_a_png_and_exports_it_in_the_glb() {
    let dir = temp_dir("export");
    let png = dir.join("label.png");
    std::fs::write(&png, TINY_PNG).expect("write png");

    let code = format!(
        "p = box(1, 1, 1) | unwrap() | mat(\"ink\", texture={})",
        script_path(&png)
    );
    let mut scene = Scene::new();
    eval_script(&mut scene, Dialect::Pipe, &code).expect("eval mat texture");

    let part = scene.get_part("p").expect("part p");
    let mat = part
        .materials
        .iter()
        .find(|m| m.name == "ink")
        .expect("ink material");
    let tex = mat.base_color_tex.as_ref().expect("base-colour texture");
    assert_eq!(tex.mime, "image/png");
    assert_eq!(&*tex.data, &TINY_PNG);
    assert_eq!(tex.name, "label");

    let glb = scene.export_part_glb_bytes(Some("p")).expect("export glb");
    let (json, bin) = parse_glb(&glb);
    assert_eq!(json["images"][0]["mimeType"], "image/png");
    assert_eq!(json["images"][0]["name"], "label");
    assert_eq!(json["textures"][0]["source"], 0);
    assert_eq!(
        json["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"]["index"],
        0
    );
    assert!(json["meshes"][0]["primitives"][0]["attributes"]
        .get("TEXCOORD_0")
        .is_some());
    let view = &json["bufferViews"][json["images"][0]["bufferView"].as_u64().unwrap() as usize];
    let off = view["byteOffset"].as_u64().unwrap_or(0) as usize;
    let len = view["byteLength"].as_u64().unwrap() as usize;
    assert_eq!(&bin[off..off + len], &TINY_PNG);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mat_texture_accepts_map_alias() {
    let dir = temp_dir("alias");
    let png = dir.join("label.png");
    std::fs::write(&png, TINY_PNG).expect("write png");

    let code = format!("p = box(1) | mat(\"ink\", map={})", script_path(&png));
    let mut scene = Scene::new();
    eval_script(&mut scene, Dialect::Pipe, &code).expect("eval map alias");
    assert!(scene
        .get_part("p")
        .expect("part p")
        .materials
        .iter()
        .any(|m| m.base_color_tex.is_some()));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mat_texture_reports_sandbox_format_and_root_errors() {
    let dir = temp_dir("errors");
    let png = dir.join("label.png");
    std::fs::write(&png, TINY_PNG).expect("write png");
    let text = dir.join("label.txt");
    std::fs::write(&text, b"not an image").expect("write text");
    let webp = dir.join("label.webp");
    std::fs::write(&webp, b"RIFF\x00\x00\x00\x00WEBP").expect("write webp");

    let mut sandboxed = Scene::new();
    sandboxed.allow_fs_import = false;
    let err = eval_script(
        &mut sandboxed,
        Dialect::Pipe,
        &format!("p = box(1) | mat(\"ink\", texture={})", script_path(&png)),
    )
    .expect_err("sandboxed texture must fail");
    assert!(err.contains("filesystem import disabled"), "{err}");

    let mut scene = Scene::new();
    let err = eval_script(
        &mut scene,
        Dialect::Pipe,
        &format!("p = box(1) | mat(\"ink\", texture={})", script_path(&text)),
    )
    .expect_err("text bytes must fail");
    assert!(err.contains("not PNG or JPEG"), "{err}");

    let mut scene = Scene::new();
    let err = eval_script(
        &mut scene,
        Dialect::Pipe,
        &format!("p = box(1) | mat(\"ink\", texture={})", script_path(&webp)),
    )
    .expect_err("webp must fail");
    assert!(err.contains("WebP"), "{err}");

    let root = dir.join("root");
    std::fs::create_dir_all(&root).expect("root");
    let outside = dir.join("outside.png");
    std::fs::write(&outside, TINY_PNG).expect("outside png");
    let mut scene = Scene::new();
    scene.fs_import_root = Some(root.clone());
    let err = eval_script(
        &mut scene,
        Dialect::Pipe,
        &format!(
            "p = box(1) | mat(\"ink\", texture={})",
            script_path(&outside)
        ),
    )
    .expect_err("outside texture must fail");
    assert!(
        err.contains("escapes allowed directory") || err.contains("outside the allowed"),
        "{err}"
    );

    let inside = root.join("inside.png");
    std::fs::write(&inside, TINY_PNG).expect("inside png");
    let mut scene = Scene::new();
    scene.fs_import_root = Some(root);
    eval_script(
        &mut scene,
        Dialect::Pipe,
        &format!(
            "p = box(1) | mat(\"ink\", texture={})",
            script_path(&inside)
        ),
    )
    .expect("inside texture must load");

    let _ = std::fs::remove_dir_all(&dir);
}
