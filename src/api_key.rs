//! The API keys of the services that rewrite, in the system's store. The key of the user's own server is kept with the
//! address it was given for, and is never sent to another.

use crate::cloud::{Service, Target};
use crate::platform;
use crate::tr::tr;

/// The key for calling this service. It can take long, or make the system ask the user.
pub fn read(of: &Target) -> Option<String> {
    let kept = platform::secret(of.service.key())?;
    match of.service {
        Service::Server => kept_for(&kept, &of.origin()?).map(String::from),
        _ => Some(kept),
    }
}

/// Keeps the key, or removes it. There is one for each service.
pub fn save(of: &Target, key: Option<&str>) -> Result<(), String> {
    let kept = match (key, of.service) {
        (Some(key), Service::Server) => {
            let origin = of.origin().ok_or_else(|| tr("Give the server's address first, as the key is kept only for it").to_string())?;
            Some(format!("{origin} {key}"))
        }
        (key, _) => key.map(String::from),
    };
    platform::set_secret(of.service.key(), kept.as_deref())
}

/// The key in "origin key", if it is for this origin.
fn kept_for<'a>(kept: &'a str, origin: &str) -> Option<&'a str> {
    kept.split_once(' ').filter(|k| k.0 == origin).map(|k| k.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server(address: &str) -> Target {
        Target { service: Service::Server, address: address.into(), model: "m".into() }
    }

    #[test]
    fn a_servers_key_goes_nowhere_else() {
        let origin = |a: &str| server(a).origin();
        let kept = format!("{} secret", origin("https://Example.com/v1").unwrap());
        let read = |a: &str| origin(a).and_then(|o| kept_for(&kept, &o));
        assert_eq!(read("https://example.com/v1"), Some("secret"));
        assert_eq!(read("example.com/other/chat/completions"), Some("secret"));
        for other in ["https://example.org/v1", "https://example.com:8443/v1", "https://example.com.evil.net", "http://localhost:1234", "", "nonsense://x"] {
            assert_eq!(read(other), None, "{other}");
        }
        // The same computer, but no longer encrypted.
        let kept = format!("{} secret", origin("https://192.168.1.5/v1").unwrap());
        assert_eq!(kept_for(&kept, &origin("http://192.168.1.5/v1").unwrap()), None);
        // One that says no address isn't guessed about.
        assert_eq!(kept_for("secret", "https://example.com"), None);
    }

    #[test]
    fn a_key_without_an_address_is_not_kept() {
        assert!(save(&server(""), Some("secret")).unwrap_err().contains("address"));
    }
}
