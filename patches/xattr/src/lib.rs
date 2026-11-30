//! Minimal compatibility surface for xattr 0.2.3.
//!
//! GPUI's `zed-async-tar` dependency only needs the path-based `set` API.
//! Upstream xattr 0.2.3 does not compile with current Linux libc because it
//! references macOS's `ENOATTR` constant.

use std::{
    ffi::{CString, OsStr},
    io,
    os::unix::ffi::OsStrExt,
    path::Path,
};

/// Set an extended attribute without following symlinks.
pub fn set<N, P>(path: P, name: N, value: &[u8]) -> io::Result<()>
where
    P: AsRef<Path>,
    N: AsRef<OsStr>,
{
    let path = CString::new(path.as_ref().as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::NotFound, "file not found"))?;
    let name = CString::new(name.as_ref().as_bytes()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "extended-attribute names cannot contain null bytes",
        )
    })?;

    #[cfg(any(target_os = "linux", target_os = "android"))]
    let result = unsafe {
        libc::lsetxattr(
            path.as_ptr(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
        )
    };

    #[cfg(target_os = "macos")]
    let result = unsafe {
        macos_lsetxattr(
            path.as_ptr(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            1,
        )
    };

    #[cfg(not(any(target_os = "linux", target_os = "android", target_os = "macos")))]
    let result = -1;

    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    #[link_name = "lsetxattr"]
    fn macos_lsetxattr(
        path: *const libc::c_char,
        name: *const libc::c_char,
        value: *const libc::c_void,
        size: libc::size_t,
        position: u32,
        options: i32,
    ) -> libc::c_int;
}
