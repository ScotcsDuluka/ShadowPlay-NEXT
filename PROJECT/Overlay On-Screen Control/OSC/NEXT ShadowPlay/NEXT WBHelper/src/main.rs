#![windows_subsystem = "windows"]
// Host of the Node service (NvNode.exe index.js, loopback 59011). The per-user
// chain owner starts it from the folder that holds index.js; it has no window.
mod host;
mod paths;
mod web_helper;
const VERSION: &str = env!("SPN_BUILD_VERSION");
fn main() {
    std::process::exit(web_helper::run())
}
