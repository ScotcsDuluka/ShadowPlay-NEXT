#![windows_subsystem = "windows"]
// Per-user owner of the OSC chain; started by the Launcher in the desktop session.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    nvcontainer_rust::run_container_user()
}
