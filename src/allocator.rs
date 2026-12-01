#[cfg(target_env = "gnu")]
mod glibc {
    unsafe extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
        fn malloc_trim(pad: usize) -> i32;
    }

    pub fn return_freed_memory() {
        const M_MMAP_THRESHOLD: i32 = -3;
        const LARGE_ALLOCATION: i32 = 128 * 1024;
        // SAFETY: mallopt only changes a tuning value of glibc malloc, and the value is in its range.
        unsafe { mallopt(M_MMAP_THRESHOLD, LARGE_ALLOCATION) };
    }

    pub fn trim() {
        // SAFETY: malloc_trim only gives the free pages of the malloc heaps back to the system.
        unsafe { malloc_trim(0) };
    }
}

#[cfg(target_env = "gnu")]
pub use glibc::return_freed_memory;
#[cfg(target_env = "gnu")]
use glibc::trim;

#[cfg(not(target_env = "gnu"))]
pub fn return_freed_memory() {}

#[cfg(not(target_env = "gnu"))]
fn trim() {}

pub struct TrimOnDrop;

impl Drop for TrimOnDrop {
    fn drop(&mut self) {
        trim();
    }
}
