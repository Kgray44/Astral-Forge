//! Read-only evidence for a host admission decision. No session is started.
//! A visible descriptor is only one input to the Windows access decision.
use super::*;
use std::collections::BTreeMap;

pub const EXCLUSIVE: &str = "AstralForge.Sentinel.T5";

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub enum Privilege {
    Absent,
    Disabled,
    Enabled,
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Serialize)]
pub enum Permission {
    DescriptorAllows,
    DescriptorDenies,
    Unknown { api: &'static str, win32: u32 },
}

/// One snapshot for the calling security context. Keys are public control
/// GUIDs only. The fresh session GUID, user identity and DACL are never exported.
#[derive(Debug, Serialize)]
pub struct Permissions {
    pub profile: Profile,
    pub max_ms: u32,
    pub system_logger: bool,
    pub discovery: Discovery,
    pub elevated: Option<bool>,
    pub system_profile_privilege: Option<Privilege>,
    pub session_rights: BTreeMap<&'static str, Permission>,
    pub provider_enable: BTreeMap<String, Permission>,
    pub session_conflict_check: Result<(), Fault>,
}

impl Profile {
    pub fn max_ms(self) -> u32 {
        match self {
            Self::Lifecycle | Self::MemoryInfo => 15000,
            Self::Disk | Self::Network | Self::Memory => 5000,
            _ => 2000,
        }
    }
    /// System event classes are payload GUIDs. They aren't enabled individually.
    #[cfg(any(windows, test))]
    fn controls(self) -> impl Iterator<Item = u128> {
        const SYSTEM: u128 = 0x9e814aad_3204_11d2_9a82_006008a86939;
        self.system().then_some(SYSTEM).into_iter().chain(
            self.sources()
                .iter()
                .filter(|s| !s.classic())
                .map(|s| s.guid()),
        )
    }
}

pub fn permissions(profile: Profile) -> Permissions {
    let report = Permissions {
        profile,
        max_ms: profile.max_ms(),
        system_logger: profile.system(),
        discovery: discover(profile),
        elevated: None,
        system_profile_privilege: None,
        session_rights: BTreeMap::new(),
        provider_enable: BTreeMap::new(),
        session_conflict_check: Err(Fault::Unsupported),
    };
    #[cfg(windows)]
    {
        windows::inspect(report, profile.controls())
    }
    #[cfg(not(windows))]
    {
        report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_rights_and_limits_for_all_profiles() {
        for p in PROFILES {
            let ids: Vec<_> = p.controls().collect();
            let system = 0x9e814aad_3204_11d2_9a82_006008a86939;
            let expected = match p {
                Profile::Memory | Profile::MemoryInfo => vec![Source::Memory.guid()],
                Profile::Lifecycle => vec![Source::Process.guid()],
                Profile::File => vec![Source::File.guid()],
                Profile::Network => vec![Source::Network.guid()],
                Profile::Disk => vec![Source::Disk.guid()],
                Profile::Interrupts => vec![system],
                _ => vec![system, Source::Process.guid()],
            };
            assert_eq!(ids, expected);
            let mut c = Config {
                profile: p,
                duration_ms: p.max_ms(),
                ..Default::default()
            };
            assert!(c.validate().is_ok());
            c.duration_ms += 1;
            assert_eq!(c.validate(), Err(Fault::Invalid));
        }
    }

    #[cfg(not(windows))]
    #[test]
    fn unsupported_is_not_an_allow() {
        let r = permissions(Profile::Memory);
        assert_eq!(r.session_conflict_check, Err(Fault::Unsupported));
        assert!(r.elevated.is_none() && r.provider_enable.is_empty());
        assert!(r
            .discovery
            .sources
            .values()
            .all(|v| *v == Capability::Unsupported));
    }
}
