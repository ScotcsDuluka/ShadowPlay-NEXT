#![windows_subsystem = "windows"]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    nvcontainer_rust::run_container()
}
