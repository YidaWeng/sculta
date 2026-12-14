//! The GLB over-limit errors must name the face budget they actually enforce.

use serde_json::json;

fn assemble_glb(json: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
    let mut json_bytes = serde_json::to_vec(json).expect("serialize test GLB JSON");
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }
    let total = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(
        &u32::try_from(total)
            .expect("GLB size fits u32")
            .to_le_bytes(),
    );
    glb.extend_from_slice(
        &u32::try_from(json_bytes.len())
            .expect("JSON size fits u32")
            .to_le_bytes(),
    );
    glb.extend_from_slice(b"JSON");
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(
        &u32::try_from(bin.len())
            .expect("BIN size fits u32")
            .to_le_bytes(),
    );
    glb.extend_from_slice(b"BIN\0");
    glb.extend_from_slice(bin);
    glb
}

#[test]
fn glb_over_the_face_budget_names_the_face_budget() {
    // `MAX_IMPORT_FACES` is 200_000. The importer derives a three-vertices-per-triangle
    // position budget from it; 600_003 positions is just over that derived limit.
    let positions = 200_001 * 3;
    let bin = vec![0u8; positions * 12];
    let glb = assemble_glb(
        &json!({
            "asset": {"version": "2.0"},
            "buffers": [{"byteLength": bin.len()}],
            "bufferViews": [{
                "buffer": 0,
                "byteOffset": 0,
                "byteLength": bin.len(),
                "target": 34962
            }],
            "accessors": [{
                "bufferView": 0,
                "componentType": 5126,
                "count": positions,
                "type": "VEC3",
                "min": [0.0, 0.0, 0.0],
                "max": [0.0, 0.0, 0.0]
            }],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "mode": 4}]}],
            "nodes": [{"mesh": 0}],
            "scenes": [{"nodes": [0]}],
            "scene": 0
        }),
        &bin,
    );
    let err =
        sculta_core::import::read_glb_bytes(&glb).expect_err("over-budget GLB must be rejected");
    assert!(
        err.contains("max face budget (200000 faces)"),
        "error must name the face budget: {err}"
    );
    assert!(
        err.contains("POSITION vertex count (600003)"),
        "error must report the actual position count: {err}"
    );
    assert!(
        err.contains("exceeds 600000"),
        "error must report the derived position budget: {err}"
    );
}

#[test]
fn glb_scene_over_the_face_budget_names_the_face_budget() {
    // Two parts, each under the per-primitive 600_000-position cap, while the
    // scene total (600_002) exceeds the cumulative budget.
    let positions_per_part = 300_001;
    let bin = vec![0u8; positions_per_part * 12 * 2];
    let glb = assemble_glb(
        &json!({
            "asset": {"version": "2.0"},
            "buffers": [{"byteLength": bin.len()}],
            "bufferViews": [{
                "buffer": 0,
                "byteOffset": 0,
                "byteLength": positions_per_part * 12,
                "target": 34962
            }, {
                "buffer": 0,
                "byteOffset": positions_per_part * 12,
                "byteLength": positions_per_part * 12,
                "target": 34962
            }],
            "accessors": [{
                "bufferView": 0,
                "componentType": 5126,
                "count": positions_per_part,
                "type": "VEC3",
                "min": [0.0, 0.0, 0.0],
                "max": [0.0, 0.0, 0.0]
            }, {
                "bufferView": 1,
                "componentType": 5126,
                "count": positions_per_part,
                "type": "VEC3",
                "min": [0.0, 0.0, 0.0],
                "max": [0.0, 0.0, 0.0]
            }],
            "meshes": [
                {"primitives": [{"attributes": {"POSITION": 0}, "mode": 4}]},
                {"primitives": [{"attributes": {"POSITION": 1}, "mode": 4}]}
            ],
            "nodes": [
                {"mesh": 0, "name": "a"},
                {"mesh": 1, "name": "b", "translation": [1.0, 0.0, 0.0]}
            ],
            "scenes": [{"nodes": [0, 1]}],
            "scene": 0
        }),
        &bin,
    );
    let err = sculta_core::import::read_glb_parts(&glb, None)
        .expect_err("over-budget GLB scene must be rejected");
    assert!(
        err.contains("GLB scene exceeds max face budget (200000 faces)"),
        "error must name the scene face budget: {err}"
    );
    assert!(
        err.contains("total POSITION vertex count (600002)"),
        "error must report the cumulative position count: {err}"
    );
    assert!(
        err.contains("exceeds 600000"),
        "error must report the derived position budget: {err}"
    );
}
