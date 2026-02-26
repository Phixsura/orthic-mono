//! Security hardening for the decryption sidecar.
//!
//! Provides defense-in-depth against memory dump attacks with cross-platform support:
//!
//! # Supported Platforms
//!
//! | Platform | PR_SET_DUMPABLE | mlock | Core dump disable |
//! |----------|-----------------|-------|-------------------|
//! | Linux (x86_64, aarch64, x86) | ✓ | ✓ | ✓ |
//! | Linux (国产系统: 麒麟, UOS, openEuler) | ✓ | ✓ | ✓ |
//! | macOS/Darwin | ✗ | ✓ | ✓ |
//! | FreeBSD/OpenBSD | ✗ | ✓ | ✓ |
//! | Windows | ✗ | ✓ (VirtualLock) | ✗ |
//!
//! # Security Model
//!
//! Even if an attacker gains code execution inside the container:
//! - Cannot read /proc/1/environ (ENCRYPTION_KEY is cleared)
//! - Cannot read /proc/1/mem (PR_SET_DUMPABLE=0 on Linux)
//! - Cannot use ptrace/gdb (no CAP_SYS_PTRACE, seccomp blocks it)
//! - Cannot write malware (read-only filesystem)
//! - Cannot escalate privileges (no capabilities, no setuid)
//!
//! The master key exists only in:
//! - Process heap (mlocked where supported, not swappable)
//! - Requires kernel-level exploit to extract

use tracing::{debug, info, warn};

/// Apply all security hardening measures.
///
/// Should be called early in process startup, before loading sensitive data.
/// Returns Ok(()) if critical measures succeed. Non-critical failures are logged but don't fail.
///
/// # Platform Support
///
/// - Linux: Full support (PR_SET_DUMPABLE, mlock, RLIMIT_CORE)
/// - macOS: Partial support (mlock, RLIMIT_CORE)
/// - Windows: Partial support (VirtualLock)
/// - Other Unix: Best effort
pub fn harden_process() -> Result<(), String> {
    let mut warnings = Vec::new();

    // 1. Set PR_SET_DUMPABLE=0 to prevent memory/environ dumps (Linux only)
    match set_not_dumpable() {
        Ok(applied) => {
            if applied {
                debug!("PR_SET_DUMPABLE=0 applied successfully");
            }
        }
        Err(e) => {
            // On Linux, this is critical. On other platforms, it's expected to not be available.
            if cfg!(target_os = "linux") {
                return Err(format!("Critical: Failed to set PR_SET_DUMPABLE: {}", e));
            } else {
                warnings.push(format!("PR_SET_DUMPABLE: {}", e));
            }
        }
    }

    // 2. Disable core dumps via resource limits (Unix)
    if let Err(e) = disable_core_dumps() {
        warnings.push(format!("Core dump disable: {}", e));
    }

    // Log any warnings
    for warning in warnings {
        warn!("Security hardening: {}", warning);
    }

    info!("Process security hardening applied");
    Ok(())
}

/// Set PR_SET_DUMPABLE=0 to prevent /proc/[pid]/mem and /proc/[pid]/environ access.
///
/// Linux-specific. Returns Ok(true) if applied, Ok(false) if not applicable.
#[cfg(target_os = "linux")]
fn set_not_dumpable() -> Result<bool, String> {
    // PR_SET_DUMPABLE is available on all Linux versions and architectures
    // including x86, x86_64, aarch64, and Chinese domestic systems (Kylin, UOS, openEuler)
    use libc::{prctl, PR_SET_DUMPABLE};

    // QUAL (QUAL-H004 fix): Detailed SAFETY comment for unsafe block
    //
    // SAFETY: This call is safe because:
    // 1. `prctl(PR_SET_DUMPABLE, 0, ...)` is a well-documented Linux syscall
    // 2. PR_SET_DUMPABLE with argument 0 only affects the current process's dumpable flag
    // 3. The remaining arguments (0, 0, 0) are ignored for PR_SET_DUMPABLE
    // 4. No memory is accessed through pointers - all arguments are plain integers
    // 5. This syscall cannot corrupt memory or cause undefined behavior
    // 6. The syscall is signal-safe and thread-safe
    // 7. Failure returns -1 and sets errno; success returns 0
    let result = unsafe { prctl(PR_SET_DUMPABLE, 0, 0, 0, 0) };

    if result == 0 {
        debug!("PR_SET_DUMPABLE=0 set successfully");
        Ok(true)
    } else {
        let errno = std::io::Error::last_os_error();
        Err(format!("prctl(PR_SET_DUMPABLE) failed: {}", errno))
    }
}

#[cfg(not(target_os = "linux"))]
fn set_not_dumpable() -> Result<bool, String> {
    // PR_SET_DUMPABLE is Linux-specific
    // On macOS, FreeBSD, Windows etc., we rely on other mechanisms
    debug!("PR_SET_DUMPABLE not available (non-Linux platform)");
    Ok(false)
}

/// Disable core dumps via RLIMIT_CORE.
///
/// Supported on Unix-like systems (Linux, macOS, FreeBSD, etc.)
#[cfg(unix)]
fn disable_core_dumps() -> Result<(), String> {
    use libc::{rlimit, setrlimit, RLIMIT_CORE};

    let limit = rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };

    // QUAL (QUAL-H004 fix): Detailed SAFETY comment for unsafe block
    //
    // SAFETY: This call is safe because:
    // 1. `setrlimit(RLIMIT_CORE, &limit)` is a POSIX-standard syscall
    // 2. `limit` is a valid, stack-allocated `rlimit` struct with initialized fields
    // 3. The pointer &limit is valid for the duration of the syscall
    // 4. RLIMIT_CORE only affects core dump generation, not memory safety
    // 5. Setting both rlim_cur and rlim_max to 0 is a valid configuration
    // 6. This syscall is thread-safe and signal-safe
    // 7. Failure returns -1 with errno set; success returns 0
    let result = unsafe { setrlimit(RLIMIT_CORE, &limit) };

    if result == 0 {
        debug!("Core dumps disabled via RLIMIT_CORE");
        Ok(())
    } else {
        let errno = std::io::Error::last_os_error();
        Err(format!("setrlimit(RLIMIT_CORE) failed: {}", errno))
    }
}

#[cfg(windows)]
fn disable_core_dumps() -> Result<(), String> {
    // Windows doesn't use core dumps in the same way
    // Minidumps are controlled by Windows Error Reporting
    debug!("Core dump control not applicable on Windows");
    Ok(())
}

#[cfg(not(any(unix, windows)))]
fn disable_core_dumps() -> Result<(), String> {
    warn!("Core dump control not implemented for this platform");
    Ok(())
}

/// Clear a sensitive environment variable after reading its value.
///
/// This removes the variable from `/proc/<pid>/environ` on Linux,
/// reducing the window where it could be read by an attacker.
///
/// Cross-platform: Works on all platforms that support std::env.
pub fn clear_env_var(name: &str) {
    std::env::remove_var(name);
    debug!(var = %name, "Cleared sensitive environment variable");
}

/// Lock memory containing sensitive data to prevent swapping.
///
/// Uses platform-specific APIs:
/// - Linux/Unix: mlock()
/// - Windows: VirtualLock()
/// - macOS: mlock()
#[cfg(unix)]
pub fn mlock_key(key: &[u8]) -> Result<(), String> {
    use libc::mlock;

    if key.is_empty() {
        return Ok(());
    }

    // QUAL (QUAL-H004 fix): Detailed SAFETY comment for unsafe block
    //
    // SAFETY: This call is safe because:
    // 1. `mlock(addr, len)` is a POSIX-standard syscall for locking memory pages
    // 2. `key.as_ptr()` returns a valid pointer to the start of the slice
    // 3. `key.len()` returns the exact number of bytes in the slice
    // 4. The memory region [key.as_ptr(), key.as_ptr() + key.len()) is valid
    // 5. mlock only prevents the kernel from swapping these pages; it doesn't modify them
    // 6. The slice `key` must remain valid while locked (Rust borrow checker ensures this)
    // 7. We cast to *const c_void which is the expected type for mlock
    // 8. mlock is thread-safe and can be called on overlapping regions
    // 9. Failure returns -1 with errno set; success returns 0
    let result = unsafe { mlock(key.as_ptr() as *const libc::c_void, key.len()) };

    if result == 0 {
        debug!(size = key.len(), "Key memory locked (mlock)");
        Ok(())
    } else {
        let errno = std::io::Error::last_os_error();
        // mlock can fail if RLIMIT_MEMLOCK is too low - this is non-critical
        // Common on containers without elevated privileges
        Err(format!(
            "mlock failed (may need higher RLIMIT_MEMLOCK): {}",
            errno
        ))
    }
}

#[cfg(windows)]
pub fn mlock_key(key: &[u8]) -> Result<(), String> {
    if key.is_empty() {
        return Ok(());
    }

    // Windows uses VirtualLock to prevent memory from being paged
    // Link to kernel32.dll for VirtualLock
    #[link(name = "kernel32")]
    extern "system" {
        fn VirtualLock(lpAddress: *const std::ffi::c_void, dwSize: usize) -> i32;
    }

    // QUAL (QUAL-H004 fix): Detailed SAFETY comment for unsafe block
    //
    // SAFETY: This call is safe because:
    // 1. `VirtualLock` is a Windows API function for locking memory pages
    // 2. `key.as_ptr()` returns a valid pointer to the start of the slice
    // 3. `key.len()` returns the exact number of bytes in the slice
    // 4. The memory region is valid for the lifetime of the slice
    // 5. VirtualLock only prevents paging; it doesn't modify memory
    // 6. We cast to *const c_void which is the expected type for VirtualLock
    // 7. VirtualLock returns non-zero on success, 0 on failure
    // 8. Failure sets the Windows last error code
    let result = unsafe { VirtualLock(key.as_ptr() as *const std::ffi::c_void, key.len()) };

    if result != 0 {
        debug!(size = key.len(), "Key memory locked (VirtualLock)");
        Ok(())
    } else {
        let error = std::io::Error::last_os_error();
        Err(format!("VirtualLock failed: {}", error))
    }
}

#[cfg(not(any(unix, windows)))]
pub fn mlock_key(_key: &[u8]) -> Result<(), String> {
    warn!("Memory locking not available on this platform");
    Ok(())
}

/// Verify that security hardening is in effect.
///
/// On Linux, checks if /proc/self/environ is readable (should not be if PR_SET_DUMPABLE=0).
/// On other platforms, returns true (no verification available).
#[cfg(target_os = "linux")]
pub fn verify_hardening() -> bool {
    use std::fs::File;
    use std::io::Read;

    // Try to read our own environ - should fail if PR_SET_DUMPABLE=0
    match File::open("/proc/self/environ") {
        Ok(mut f) => {
            let mut buf = [0u8; 1];
            match f.read(&mut buf) {
                Ok(0) | Err(_) => {
                    debug!("Security hardening verified: /proc/self/environ not readable");
                    true
                }
                Ok(_) => {
                    warn!(
                        "Security hardening may not be effective: /proc/self/environ is readable"
                    );
                    false
                }
            }
        }
        Err(_) => {
            debug!("Security hardening verified: /proc/self/environ not accessible");
            true
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn verify_hardening() -> bool {
    // On non-Linux platforms, /proc doesn't exist in the same way
    // We can't verify, but the other measures (env clearing, mlock) still apply
    debug!("Security hardening verification skipped (non-Linux platform)");
    true
}

/// Get a description of security features available on this platform.
///
/// Useful for logging at startup.
pub fn platform_security_info() -> &'static str {
    #[cfg(target_os = "linux")]
    {
        "Linux (PR_SET_DUMPABLE, mlock, RLIMIT_CORE)"
    }
    #[cfg(target_os = "macos")]
    {
        "macOS (mlock, RLIMIT_CORE)"
    }
    #[cfg(target_os = "freebsd")]
    {
        "FreeBSD (mlock, RLIMIT_CORE)"
    }
    #[cfg(target_os = "openbsd")]
    {
        "OpenBSD (mlock, RLIMIT_CORE)"
    }
    #[cfg(windows)]
    {
        "Windows (VirtualLock)"
    }
    #[cfg(not(any(
        target_os = "linux",
        target_os = "macos",
        target_os = "freebsd",
        target_os = "openbsd",
        windows
    )))]
    {
        "Unknown platform (limited security features)"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clear_env_var() {
        std::env::set_var("TEST_SECRET_KEY", "secret_value");
        assert!(std::env::var("TEST_SECRET_KEY").is_ok());

        clear_env_var("TEST_SECRET_KEY");
        assert!(std::env::var("TEST_SECRET_KEY").is_err());
    }

    #[test]
    fn test_platform_security_info() {
        let info = platform_security_info();
        assert!(!info.is_empty());
        println!("Platform security info: {}", info);
    }

    #[test]
    fn test_mlock_empty_key() {
        // Should not fail on empty slice
        assert!(mlock_key(&[]).is_ok());
    }
}
