// Only stable, allowlisted codes may leave the backend. Library errors can
// include paths, credentials, identifiers, HTTP bodies, and certificate names.
pub fn classify(message: &str, fallback: &'static str) -> &'static str {
    let s = message.to_lowercase();
    let has = |terms: &[&str]| terms.iter().any(|t| s.contains(t));
    if has(&["-20209", "locked for security", "account has been locked"]) {
        "ACCOUNT_LOCKED"
    } else if has(&["-29004", "environment mismatch"]) {
        "APPLE_ENVIRONMENT"
    } else if has(&["sha-256 mismatch", "checksum mismatch"]) {
        "CHECKSUM"
    } else if has(&["too many requests", "http 429", "429 too many"]) {
        "RATE_LIMIT"
    } else if has(&[
        "503 service",
        "http 503",
        "status 503",
        "502 bad gateway",
        "temporarily unavailable",
    ]) {
        "SERVICE_UNAVAILABLE"
    } else if has(&[
        "incorrect password",
        "password is incorrect",
        "invalid credentials",
        "password you entered is not correct",
    ]) {
        "CREDENTIALS"
    } else if has(&[
        "verification code is incorrect",
        "invalid verification code",
        "invalid security code",
    ]) {
        "BAD_CODE"
    } else if has(&[
        "no space left",
        "disk full",
        "os error 112",
        "insufficient storage",
    ]) {
        "STORAGE"
    } else if has(&["multiple usb"]) {
        "MULTIPLE_USB"
    } else if has(&["no ios usb", "device disconnected", "device not found"]) {
        "NO_DEVICE"
    } else if has(&[
        "pairing",
        "lockdown",
        "trust this computer",
        "device is locked",
    ]) {
        "TRUST"
    } else if has(&["usbmux", "list usb devices"]) {
        "USB_SERVICE"
    } else if has(&["developer mode"]) {
        "DEVELOPER_MODE"
    } else if has(&[
        "maximum number of registered",
        "app id limit",
        "maximum number of apps",
        "3 apps",
        "7460",
    ]) || (has(&["app id"]) && has(&["limit"]))
    {
        "APP_LIMIT"
    } else if has(&[
        "maximum number of certificates",
        "maximum number of development certificates",
        "max certs",
    ]) {
        "CERT_LIMIT"
    } else if has(&["no developer teams", "developer agreement"]) {
        "DEVELOPER"
    } else if has(&[
        "timed out",
        "timeout",
        "dns error",
        "connection refused",
        "network is unreachable",
        "connection reset",
    ]) {
        "NETWORK"
    } else if has(&["anisette", "x-apple-i-md"]) {
        "ANISETTE"
    } else if has(&["apple id login failed", "grandslam"]) {
        "SIGN_IN"
    } else if has(&["developer session failed"]) {
        "DEVELOPER"
    } else if has(&["failed to install app on device"]) {
        "TRANSFER"
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostic_context_never_reaches_the_user() {
        let err = r"Apple ID login failed: C:\Users\runneradmin\apple_account.rs:168 GrandSlam error: Auth error -20209: This Apple Account has been locked for security reasons.";
        assert_eq!(classify(err, "SIGN"), "ACCOUNT_LOCKED");
        assert_eq!(
            classify("secret@example.org 123456 C:/private", "SIGN"),
            "SIGN"
        );
    }
    #[test]
    fn specific_errors_override_wrappers() {
        for (err, code) in [
            ("Apple ID login failed: HTTP 503", "SERVICE_UNAVAILABLE"),
            ("Apple ID login failed: -29004", "APPLE_ENVIRONMENT"),
            ("GrandSlam: X-Apple-I-MD-M", "ANISETTE"),
            (
                "Apple ID login failed: invalid verification code",
                "BAD_CODE",
            ),
            ("SHA-256 mismatch! expected aaa, got bbb", "CHECKSUM"),
            ("No iOS USB device found", "NO_DEVICE"),
            (
                "Sideload failed: maximum number of registered App IDs",
                "APP_LIMIT",
            ),
            ("Failed to install app on device: Device is locked", "TRUST"),
        ] {
            assert_eq!(classify(err, "SIGN"), code);
        }
    }
}
