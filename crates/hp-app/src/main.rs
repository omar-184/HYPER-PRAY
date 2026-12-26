//! HYPER-PRAY on a computer.

// No black console window beside the app.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(not(target_os = "android"))]
    hp_app::desktop::main()?;
    Ok(())
}
