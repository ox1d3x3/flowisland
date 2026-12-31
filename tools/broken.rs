// Stands in for a release that passes its check but can't run. See update_test.py.
fn main() {
    std::process::exit(!std::env::args().any(|a| a == "--check") as i32);
}
