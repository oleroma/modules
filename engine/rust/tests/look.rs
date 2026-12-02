//! The goo's look (engine/shader/goo.look): what the generator made from it is up to date, and it
//! splices into an app's shader.

use std::path::Path;
use std::process::Command;

#[test]
fn the_made_shaders_are_up_to_date_with_the_source() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let gen_dir = here.join("../shader/gen");
    // Its own target folder: this test's cargo holds the shared one.
    let target = std::env::var("CARGO_TARGET_DIR")
        .map(|t| Path::new(&t).join("lookgen"))
        .unwrap_or_else(|_| here.join("target/lookgen"));
    let out = Command::new(env!("CARGO"))
        .args(["run", "--quiet", "--manifest-path"])
        .arg(gen_dir.join("Cargo.toml"))
        .args(["--", "--check"])
        .env("CARGO_TARGET_DIR", target)
        .output()
        .expect("run the generator");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn the_look_goes_in_at_the_apps_marker() {
    let app = "uniform float k;\n    // @look\nhalf4 main(float2 p) { return half4(look()); }\n";
    let s = engine::look::splice(app, "float4 look() { return float4(1.0); }");
    assert_eq!(s, "uniform float k;\nfloat4 look() { return float4(1.0); }\nhalf4 main(float2 p) { return half4(look()); }\n");
    assert!(engine::look::AGSL.contains("float4 look(float2 p, float4 o,"));
    assert!(engine::look::HLSL.contains("static const float AC_MIN"));
    assert!(engine::look::WGSL.contains("const AC_MIN: f32"));
    let u = engine::look::wgsl_uniforms();
    assert_eq!(u.first(), Some(&"lightCol"));
    assert!(u.contains(&"glowOver") && u.contains(&"mapSmooth"));
}
