//! Compile-time and runtime zero-network privacy enforcement.
//!
//! If any build configuration disables `offline-only` or enables a hypothetical
//! `network` or `telemetry` feature, compilation halts immediately via
//! `compile_error!`.

#[cfg(not(feature = "offline-only"))]
compile_error!(
    "keyAmar privacy violation: `offline-only` feature must remain enabled in keymy-core."
);

#[cfg(any(feature = "network", feature = "telemetry", feature = "analytics"))]
compile_error!(
    "keyAmar privacy violation: network, telemetry, or analytics features are strictly forbidden."
);

/// Auditable privacy manifest embedded into every keyAmar binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivacyManifest {
    pub offline_only: bool,
    pub zero_telemetry: bool,
    pub zero_keylogging: bool,
    pub zero_network_deps: bool,
    pub policy_document: &'static str,
}

/// Token proving the crate compiled under strict offline privacy guarantees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PrivacyAssertion {
    _private: (),
}

/// Compile-time and startup privacy guard invoked by all platform targets.
pub struct PrivacyGuard;

impl PrivacyGuard {
    /// Compile-time constant assertion proving `offline-only` is active.
    pub const OFFLINE_TOKEN: PrivacyAssertion = Self::assert_offline_build();

    /// Verifies at compile time (`const fn`) that offline guarantees hold.
    #[must_use]
    pub const fn assert_offline_build() -> PrivacyAssertion {
        const { assert!(cfg!(feature = "offline-only")) };
        const { assert!(!cfg!(feature = "network")) };
        const { assert!(!cfg!(feature = "telemetry")) };
        PrivacyAssertion { _private: () }
    }

    /// Returns the static privacy declaration compiled into the binary.
    #[must_use]
    pub const fn manifest() -> PrivacyManifest {
        PrivacyManifest {
            offline_only: true,
            zero_telemetry: true,
            zero_keylogging: true,
            zero_network_deps: true,
            policy_document: "PRIVACY.md",
        }
    }
}
