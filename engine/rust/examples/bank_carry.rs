//! Prints a bank as saved (v1 or v2) as bank v2 JSON, or the default bank with `--presets`:
//! `cargo run --example bank_carry -- <file> | --presets`.
fn main() {
    let arg = std::env::args().nth(1).expect("a bank file, or --presets");
    let b = if arg == "--presets" {
        engine::bank::Bank::presets()
    } else {
        let text = std::fs::read_to_string(arg).expect("readable");
        engine::bank::Bank::from_json(&text).expect("a sound bank")
    };
    println!("{}", b.to_json());
}
