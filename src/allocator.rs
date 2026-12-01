#[cfg(target_env = "gnu")]
pub fn return_freed_memory() {
    const M_MMAP_THRESHOLD: i32 = -3;
    const LARGE_ALLOCATION: i32 = 128 * 1024;
    unsafe extern "C" {
        fn mallopt(param: i32, value: i32) -> i32;
    }
    // SAFETY: mallopt only changes a tuning value of glibc malloc, and the value is in its range.
    unsafe { mallopt(M_MMAP_THRESHOLD, LARGE_ALLOCATION) };
}

#[cfg(not(target_env = "gnu"))]
pub fn return_freed_memory() {}
