//! Free and total space of the volume that holds a path. Plain C calls, no crates.

#[cfg(windows)]
pub fn space(path: &std::path::Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            directory: *const u16,
            free_to_caller: *mut u64,
            total: *mut u64,
            free_total: *mut u64,
        ) -> i32;
    }

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    wide.push(0);

    let mut free_to_caller = 0u64;
    let mut total = 0u64;
    let mut free_total = 0u64;
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free_to_caller,
            &mut total,
            &mut free_total,
        )
    };
    if ok == 0 || total == 0 {
        None
    } else {
        Some((total, free_to_caller))
    }
}

#[cfg(unix)]
pub fn space(path: &std::path::Path) -> Option<(u64, u64)> {
    use std::os::unix::ffi::OsStrExt;

    #[repr(C)]
    struct Statvfs {
        block_size: u64,
        fragment_size: u64,
        blocks: u64,
        blocks_free: u64,
        blocks_available: u64,
        spare: [u64; 27],
    }

    extern "C" {
        fn statvfs(path: *const i8, buffer: *mut Statvfs) -> i32;
    }

    let name = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    let mut buffer: Statvfs = unsafe { std::mem::zeroed() };
    let result = unsafe { statvfs(name.as_ptr(), &mut buffer) };
    if result != 0 || buffer.blocks == 0 {
        return None;
    }
    let unit = if buffer.fragment_size > 0 {
        buffer.fragment_size
    } else {
        buffer.block_size
    };
    Some((buffer.blocks * unit, buffer.blocks_available * unit))
}
