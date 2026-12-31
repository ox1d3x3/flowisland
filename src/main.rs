#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
fn main() {
    std::panic::set_hook(Box::new(|p| flowisland::win::log(&format!("crash: {p}"))));
    if let Err(e) = flowisland::win::app::run() {
        flowisland::win::log(&format!("stopped: {e}"));
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("FlowIsland runs on Windows 11.");
}
