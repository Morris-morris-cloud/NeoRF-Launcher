use std::time::{SystemTime, UNIX_EPOCH};

pub fn neorf_unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn neorf_unix_now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn neorf_expires_at(expires_in: u64) -> u64 {
    neorf_unix_now().saturating_add(expires_in)
}

pub fn neorf_expires_at_millis(expires_in_secs: u64) -> u64 {
    neorf_unix_now_millis().saturating_add(expires_in_secs.saturating_mul(1000))
}

pub fn neorf_is_expired(expires_at: u64, margin_secs: u64) -> bool {
    neorf_unix_now().saturating_add(margin_secs) >= expires_at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_is_in_the_future() {
        let at = neorf_expires_at(3600);
        assert!(at > neorf_unix_now());
        assert!(!neorf_is_expired(at, 60));
        assert!(neorf_is_expired(at, 3600));
    }

    #[test]
    fn millis_expiry_is_in_the_future() {
        let at = neorf_expires_at_millis(60);
        assert!(at > neorf_unix_now_millis());
        assert!(at - neorf_unix_now_millis() <= 60_000);
    }

    #[test]
    fn past_timestamp_is_expired() {
        assert!(neorf_is_expired(0, 0));
    }
}
