pub mod background;
pub mod power;
pub mod threads;
#[cfg(windows)]
mod windows;

#[cfg(windows)]
pub fn process_memory() -> Option<u64> {
    windows::process_memory()
}

#[cfg(windows)]
pub fn total_memory() -> Option<u64> {
    windows::total_memory()
}

#[cfg(not(windows))]
pub fn process_memory() -> Option<u64> {
    None
}

#[cfg(not(windows))]
pub fn total_memory() -> Option<u64> {
    None
}
