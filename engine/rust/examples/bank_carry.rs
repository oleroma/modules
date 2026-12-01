//! Prints a bank as saved (v1 or v2) as bank v2 JSON: `cargo run --example bank_carry -- <file>`.
fn main() {
    let path = std::env::args().nth(1).expect("a bank file");
    let text = std::fs::read_to_string(path).expect("readable");
    let b = engine::bank::Bank::from_json(&text).expect("a sound bank");
    println!("{}", b.to_json());
}
