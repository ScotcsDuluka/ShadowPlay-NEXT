#[path = "NEXT Container/core/mod.rs"]
pub mod core;
pub const VERSION: &str = env!("SPN_BUILD_VERSION");
pub fn run_container() -> Result<(), Box<dyn std::error::Error>> {
    core::runtime::run()
}
pub fn run_container_user() -> Result<(), Box<dyn std::error::Error>> {
    core::runtime::run_user()
}
