//! LogId generation.
//!
//! Format: `yyyyMMddHHmmss` + `IP(12位)` + `毫秒(3位)` + `随机hex(3位)`
//! Example: `20170111104055010006131078058EAC`

use std::fmt;
use std::net::Ipv4Addr;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

static LOCAL_IP: OnceLock<String> = OnceLock::new();

/// LogId for request tracing.
/// Format: timestamp(14) + ip(12) + millis(3) + random(3) = 32 chars
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct LogId(String);

impl LogId {
    /// Generate a new LogId.
    pub fn new() -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("time went backwards");

        let secs = now.as_secs();
        let millis = now.subsec_millis();

        // Convert timestamp to yyyyMMddHHmmss
        let timestamp = format_timestamp(secs);

        // Get IP part (12 digits)
        let ip_part = get_ip_part();

        // Millis part (3 digits, 0-999)
        let millis_part = format!("{:03}", millis % 1000);

        // Random hex (3 chars)
        let random_part = format!("{:03X}", rand_u16() & 0xFFF);

        Self(format!(
            "{}{}{}{}",
            timestamp, ip_part, millis_part, random_part
        ))
    }

    /// Get the LogId as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for LogId {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for LogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl fmt::Debug for LogId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "LogId({})", self.0)
    }
}

/// Format unix timestamp to yyyyMMddHHmmss.
fn format_timestamp(secs: u64) -> String {
    // Simple calculation without external crate
    const SECS_PER_DAY: u64 = 86400;
    const SECS_PER_HOUR: u64 = 3600;
    const SECS_PER_MIN: u64 = 60;

    let days = secs / SECS_PER_DAY;
    let time_of_day = secs % SECS_PER_DAY;

    let hour = time_of_day / SECS_PER_HOUR;
    let minute = (time_of_day % SECS_PER_HOUR) / SECS_PER_MIN;
    let second = time_of_day % SECS_PER_MIN;

    // Calculate year/month/day from days since epoch (1970-01-01)
    let (year, month, day) = days_to_ymd(days);

    format!(
        "{:04}{:02}{:02}{:02}{:02}{:02}",
        year, month, day, hour, minute, second
    )
}

/// Convert days since epoch to (year, month, day).
fn days_to_ymd(days: u64) -> (u32, u32, u32) {
    // Algorithm from Howard Hinnant
    let z = days as i64 + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };

    (y as u32, m, d)
}

/// Get IP part as 12 digits (each octet as 3 digits).
fn get_ip_part() -> &'static str {
    LOCAL_IP.get_or_init(|| {
        let ip = get_local_ip().unwrap_or(Ipv4Addr::new(127, 0, 0, 1));
        let octets = ip.octets();
        format!(
            "{:03}{:03}{:03}{:03}",
            octets[0], octets[1], octets[2], octets[3]
        )
    })
}

/// Get local IP address.
fn get_local_ip() -> Option<Ipv4Addr> {
    // Try to get a non-loopback IP
    #[cfg(unix)]
    {
        use std::net::UdpSocket;
        // Connect to a public IP to determine local interface
        if let Ok(socket) = UdpSocket::bind("0.0.0.0:0") {
            if socket.connect("8.8.8.8:80").is_ok() {
                if let Ok(std::net::SocketAddr::V4(v4)) = socket.local_addr() {
                    return Some(*v4.ip());
                }
            }
        }
    }
    None
}

/// Random u16 using thread-local counter and time.
fn rand_u16() -> u16 {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU32, Ordering};

    // Global counter for uniqueness across threads
    static COUNTER: AtomicU32 = AtomicU32::new(0);

    // Thread-local state for faster access
    thread_local! {
        static LOCAL_STATE: Cell<u32> = const { Cell::new(0) };
    }

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time went backwards");

    let nanos = now.subsec_nanos();
    let counter = COUNTER.fetch_add(1, Ordering::Relaxed);

    // Mix multiple sources: nanos, global counter, thread-local state
    LOCAL_STATE.with(|state| {
        let local = state.get().wrapping_add(1);
        state.set(local);

        let hash = nanos
            .wrapping_mul(2654435761)
            .wrapping_add(counter.wrapping_mul(1664525))
            .wrapping_add(local.wrapping_mul(22695477));
        (hash >> 16) as u16
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logid_format() {
        let logid = LogId::new();
        let s = logid.as_str();

        // Should be 32 characters
        assert_eq!(s.len(), 32, "logid should be 32 chars: {}", s);

        // First 14 chars should be digits (timestamp)
        assert!(
            s[..14].chars().all(|c| c.is_ascii_digit()),
            "timestamp should be digits"
        );

        // Next 12 chars should be digits (IP)
        assert!(
            s[14..26].chars().all(|c| c.is_ascii_digit()),
            "IP should be digits"
        );

        // Next 3 chars should be digits (millis)
        assert!(
            s[26..29].chars().all(|c| c.is_ascii_digit()),
            "millis should be digits"
        );

        // Last 3 chars should be hex
        assert!(
            s[29..].chars().all(|c| c.is_ascii_hexdigit()),
            "random should be hex"
        );
    }

    #[test]
    fn test_logid_unique() {
        let ids: Vec<LogId> = (0..100).map(|_| LogId::new()).collect();
        let unique: std::collections::HashSet<_> = ids.iter().map(|id| id.as_str()).collect();
        assert_eq!(unique.len(), 100, "all logids should be unique");
    }

    #[test]
    fn test_timestamp_format() {
        // 2025-01-01 00:00:00 UTC
        let ts = format_timestamp(1735689600);
        assert_eq!(&ts[..4], "2025", "year");
        assert_eq!(&ts[4..6], "01", "month");
        assert_eq!(&ts[6..8], "01", "day");
    }
}
