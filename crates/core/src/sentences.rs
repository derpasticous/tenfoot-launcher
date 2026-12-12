//! Sentences the daemon says and the UI's offline link says the same way, so the offline mode the UI
//! tests run against never words a result differently from the real daemon.

/// Wi-Fi: the network is not in reach.
pub fn wifi_out_of_reach(ssid: &str) -> String {
    format!("{ssid} is out of reach. Scan again and choose it from the list.")
}

/// Wi-Fi: a secure network was chosen with no password.
pub fn wifi_needs_password(ssid: &str) -> String {
    format!("{ssid} needs a password.")
}

/// Wi-Fi: the password was refused.
pub fn wifi_wrong_password() -> String {
    "The password is not right. Try again.".into()
}

/// Wi-Fi: joined.
pub fn wifi_connected(ssid: &str) -> String {
    format!("Connected to {ssid}.")
}

/// The library: an app that was added.
pub fn catalog_added(name: &str) -> String {
    format!("{name} is on the home screen now.")
}

/// The library: an app that is not installed on this PC.
pub fn catalog_not_on_this_pc(name: &str) -> String {
    format!("{name} is not on this PC. Install it first, then add it here.")
}

/// The library: Install, which Tenfoot does not do yet.
pub fn catalog_no_installs(name: &str) -> String {
    format!("Tenfoot does not install apps yet. Install {name} on this PC, then add it here.")
}

/// Close for an app that is not in front (only the app in front closes today).
pub fn close_not_in_front() -> String {
    "Closing an app kept in the background is not built yet.".into()
}
