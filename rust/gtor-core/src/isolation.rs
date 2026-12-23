//! Circuit isolation intent model (pure).
//!
//! IMPORTANT: This module cannot create circuits. Tor circuit isolation is enforced by the
//! Tor/Arti/Onionmasq backend, typically via stream isolation flags or SOCKS credentials.
//! The app can only *request* isolation; it must never claim per-app/per-request circuits
//! unless the backend confirms it. This model records the request and derives a stable,
//! non-identifying isolation key per app + request class.

/// What the app wants isolated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IsolationScope {
    /// Backend default (usually a shared circuit).
    Shared,
    /// One circuit per app package.
    PerApp,
    /// One circuit per app package per request class (strongest).
    PerAppRequestClass,
}

/// Coarse request class. We never key on destinations or content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RequestClass {
    General,
    Dns,
    Interactive,
}

impl RequestClass {
    pub fn tag(self) -> &'static str {
        match self {
            RequestClass::General => "general",
            RequestClass::Dns => "dns",
            RequestClass::Interactive => "interactive",
        }
    }
}

/// Stable, non-reversible 64-bit FNV-1a tag of an app identifier, as 16 hex digits.
///
/// Bucket labels use this tag instead of the raw package name so the app identity never
/// appears in a log, notification, or exported diagnostic. The tag is stable across runs and
/// devices, which is all the backend needs to separate apps.
pub fn app_tag(app_id: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in app_id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// A stable isolation key. `app_id` must be a non-sensitive identifier (e.g., package name hash
/// or UID), never user data, destination host, or content.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IsolationKey {
    pub scope: IsolationScope,
    pub app_id: String,
    pub request_class: RequestClass,
}

impl IsolationKey {
    /// Builds a key. `Shared` collapses everything to one bucket.
    pub fn new(scope: IsolationScope, app_id: &str, request_class: RequestClass) -> Self {
        match scope {
            IsolationScope::Shared => Self {
                scope,
                app_id: String::new(),
                request_class: RequestClass::General,
            },
            IsolationScope::PerApp => Self {
                scope,
                app_id: app_id.to_owned(),
                request_class: RequestClass::General,
            },
            IsolationScope::PerAppRequestClass => Self {
                scope,
                app_id: app_id.to_owned(),
                request_class,
            },
        }
    }

    /// A display string that is safe to log: no destination, no content, and no raw app id.
    pub fn bucket_label(&self) -> String {
        match self.scope {
            IsolationScope::Shared => "shared".to_string(),
            IsolationScope::PerApp => format!("app:{}", app_tag(&self.app_id)),
            IsolationScope::PerAppRequestClass => {
                format!("app:{}:{}", app_tag(&self.app_id), self.request_class.tag())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_scope_collapses_to_one_bucket() {
        let a = IsolationKey::new(IsolationScope::Shared, "com.a", RequestClass::Dns);
        let b = IsolationKey::new(IsolationScope::Shared, "com.b", RequestClass::Interactive);
        assert_eq!(a.bucket_label(), b.bucket_label());
        assert_eq!(a.bucket_label(), "shared");
    }

    #[test]
    fn per_app_ignores_request_class() {
        let a = IsolationKey::new(IsolationScope::PerApp, "com.a", RequestClass::Dns);
        let b = IsolationKey::new(IsolationScope::PerApp, "com.a", RequestClass::General);
        assert_eq!(a.bucket_label(), b.bucket_label());
        assert_eq!(a.bucket_label(), format!("app:{}", app_tag("com.a")));
    }

    #[test]
    fn per_app_request_class_separates_buckets() {
        let a = IsolationKey::new(
            IsolationScope::PerAppRequestClass,
            "com.a",
            RequestClass::Dns,
        );
        let b = IsolationKey::new(
            IsolationScope::PerAppRequestClass,
            "com.a",
            RequestClass::General,
        );
        assert_ne!(a.bucket_label(), b.bucket_label());
        assert_eq!(a.bucket_label(), format!("app:{}:dns", app_tag("com.a")));
        assert_eq!(
            b.bucket_label(),
            format!("app:{}:general", app_tag("com.a"))
        );
    }

    #[test]
    fn app_tag_matches_the_kotlin_mirror() {
        // Pinned cross-language vectors: IsolationPolicyTest.appTagMatchesTheRustCore.
        assert_eq!(app_tag("com.a"), "6e16978e1e7ceec3");
        assert_eq!(app_tag("com.b"), "6e16988e1e7cf076");
        assert_eq!(app_tag(""), "cbf29ce484222325");
    }

    #[test]
    fn app_tags_are_stable_distinct_and_hide_the_id() {
        assert_eq!(app_tag("com.example"), app_tag("com.example"));
        assert_ne!(app_tag("com.a"), app_tag("com.b"));
        assert_eq!(app_tag("").len(), 16);
        assert!(app_tag("com.a").chars().all(|c| c.is_ascii_hexdigit()));
        let key = IsolationKey::new(
            IsolationScope::PerApp,
            "com.secret.app",
            RequestClass::General,
        );
        assert!(!key.bucket_label().contains("secret"));
        assert!(!key.bucket_label().contains("com."));
    }

    #[test]
    fn bucket_labels_never_include_destinations() {
        let k = IsolationKey::new(
            IsolationScope::PerAppRequestClass,
            "com.a",
            RequestClass::Interactive,
        );
        // Only the hashed app tag and request class may appear; never a host, URL, or content.
        assert_eq!(
            k.bucket_label(),
            format!("app:{}:interactive", app_tag("com.a"))
        );
        assert!(!k.bucket_label().contains("://"));
        assert!(!k.bucket_label().contains("com.a"));
    }
}
