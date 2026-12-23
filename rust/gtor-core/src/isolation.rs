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

    /// A display string that is safe to log (no destination, no content).
    pub fn bucket_label(&self) -> String {
        match self.scope {
            IsolationScope::Shared => "shared".to_string(),
            IsolationScope::PerApp => format!("app:{}", self.app_id),
            IsolationScope::PerAppRequestClass => {
                format!("app:{}:{}", self.app_id, self.request_class.tag())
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
        assert_eq!(a.bucket_label(), "app:com.a");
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
        assert_eq!(a.bucket_label(), "app:com.a:dns");
        assert_eq!(b.bucket_label(), "app:com.a:general");
    }

    #[test]
    fn bucket_labels_never_include_destinations() {
        let k = IsolationKey::new(
            IsolationScope::PerAppRequestClass,
            "com.a",
            RequestClass::Interactive,
        );
        // Only the app id and request class may appear; never a host, URL, or content.
        assert_eq!(k.bucket_label(), "app:com.a:interactive");
        assert!(!k.bucket_label().contains("://"));
    }
}
