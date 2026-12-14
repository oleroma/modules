//! Makes the goo's shader for each app from the one source, engine/shader/goo.look:
//!   engine/rust/src/look/goo.agsl  for swipely (Android)
//!   engine/rust/src/look/goo.hlsl  for oryx-win (Windows)
//!   engine/rust/src/look/goo.rs    the same in Rust, for drawing on the processor and the tests
//!   engine/rust/src/look/goo.wgsl  for WebGPU (the playground in the browser)
//! `cargo run` writes them; `cargo run -- --check` only says whether they are up to date.

mod ast;
mod lex;
mod rust;
mod shade;
mod wgsl;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    let check = std::env::args().any(|a| a == "--check");
    let shader = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let out_dir = shader.parent().unwrap().join("rust/src/look");
    match make(&shader.join("goo.look")) {
        Err(e) => {
            eprintln!("goo.look: {e}");
            ExitCode::FAILURE
        }
        Ok(files) => {
            let mut stale = Vec::new();
            for (name, text) in files {
                let path: PathBuf = out_dir.join(name);
                // A Windows checkout may have \r\n line ends (core.autocrlf): they don't count.
                let now = std::fs::read_to_string(&path)
                    .unwrap_or_default()
                    .replace("\r\n", "\n");
                if now == text {
                    continue;
                }
                if check {
                    stale.push(name);
                } else {
                    std::fs::write(&path, text).expect("write");
                    println!("wrote {}", path.display());
                }
            }
            if !stale.is_empty() {
                eprintln!(
                    "Out of date with engine/shader/goo.look: {}. Run `cargo run --manifest-path engine/shader/gen/Cargo.toml`.",
                    stale.join(", ")
                );
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
    }
}

fn make(src_path: &Path) -> Result<Vec<(&'static str, String)>, String> {
    let src = std::fs::read_to_string(src_path)
        .map_err(|e| e.to_string())?
        .replace("\r\n", "\n");
    let toks = lex::lex(&src)?;
    let tree = ast::parse(&toks)?;
    let note = |c: &str| {
        format!(
            "{c} Made by engine/shader/gen from engine/shader/goo.look (oleroma/modules): don't edit it, edit that\n\
             {c} and run the generator. The app splices it in where its own shader says \"// @look\".\n"
        )
    };
    Ok(vec![
        (
            "goo.agsl",
            note("//")
                + &shade::declare(&tree.host.uniforms, &tree.host.optional)
                + &shade::stubs(&tree.host.funcs, &tree.host.optional_funcs)
                + &shade::agsl(&toks),
        ),
        ("goo.hlsl", note("//") + &shade::hlsl(&toks)?),
        ("goo.rs", rust::rust(&tree, "Goo", "engine/shader/goo.look")),
        ("goo.wgsl", note("//") + &wgsl::wgsl(&tree)),
    ])
}
