use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoRFPlatform {
    Windows,
    MacOs,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NeoRFArch {
    X64,
    X86,
    Arm64,
    Arm,
}

impl NeoRFPlatform {
    pub fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }

    pub fn mojang_name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::MacOs => "osx",
            Self::Linux => "linux",
        }
    }

    pub fn node_name(self) -> &'static str {
        match self {
            Self::Windows => "win32",
            Self::MacOs => "darwin",
            Self::Linux => "linux",
        }
    }

    pub fn classpath_separator(self) -> char {
        match self {
            Self::Windows => ';',
            _ => ':',
        }
    }

    pub fn java_executable(self) -> &'static str {
        match self {
            Self::Windows => "bin/javaw.exe",
            _ => "bin/java",
        }
    }
}

impl NeoRFArch {
    pub fn current() -> Self {
        if cfg!(target_arch = "x86_64") {
            Self::X64
        } else if cfg!(target_arch = "x86") {
            Self::X86
        } else if cfg!(target_arch = "aarch64") {
            Self::Arm64
        } else {
            Self::Arm
        }
    }

    pub fn bits(self) -> &'static str {
        match self {
            Self::X64 | Self::Arm64 => "64",
            Self::X86 | Self::Arm => "32",
        }
    }

    pub fn mojang_name(self) -> &'static str {
        match self {
            Self::X64 => "x86_64",
            Self::X86 => "x86",
            Self::Arm64 => "arm64",
            Self::Arm => "arm32",
        }
    }
}

#[cfg(target_os = "windows")]
pub fn neorf_windows_version() -> Option<String> {
    #[repr(C)]
    struct NeoRFOsVersionInfoW {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform_id: u32,
        csd_version: [u16; 128],
    }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut NeoRFOsVersionInfoW) -> i32;
    }

    let mut info: NeoRFOsVersionInfoW = unsafe { std::mem::zeroed() };
    info.size = std::mem::size_of::<NeoRFOsVersionInfoW>() as u32;
    if unsafe { RtlGetVersion(&mut info) } != 0 {
        return None;
    }
    Some(format!("{}.{}.{}", info.major, info.minor, info.build))
}

#[cfg(not(target_os = "windows"))]
pub fn neorf_windows_version() -> Option<String> {
    None
}

pub fn neorf_effective_arch(
    platform: NeoRFPlatform,
    arch: NeoRFArch,
    intel_enabled_mac: bool,
) -> NeoRFArch {
    if intel_enabled_mac && platform == NeoRFPlatform::MacOs && arch == NeoRFArch::Arm64 {
        NeoRFArch::X64
    } else {
        arch
    }
}

pub fn neorf_native_classifier(
    natives: &HashMap<String, String>,
    platform: NeoRFPlatform,
) -> Option<&str> {
    [platform.mojang_name(), platform.node_name()]
        .into_iter()
        .filter_map(|key| natives.get(key))
        .map(String::as_str)
        .find(|value| !value.is_empty())
}

pub fn neorf_java_runtime_platform(
    platform: NeoRFPlatform,
    arch: NeoRFArch,
) -> Option<&'static str> {
    match (platform, arch) {
        (NeoRFPlatform::Windows, NeoRFArch::X64) => Some("windows-x64"),
        (NeoRFPlatform::Windows, NeoRFArch::X86) => Some("windows-x86"),
        (NeoRFPlatform::Windows, NeoRFArch::Arm64) => Some("windows-arm64"),
        (NeoRFPlatform::MacOs, NeoRFArch::X64) => Some("mac-os"),
        (NeoRFPlatform::MacOs, NeoRFArch::Arm64) => Some("mac-os-arm64"),
        (NeoRFPlatform::Linux, NeoRFArch::X64) => Some("linux"),
        (NeoRFPlatform::Linux, NeoRFArch::X86) => Some("linux-i386"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_java_runtime_platforms() {
        assert_eq!(
            neorf_java_runtime_platform(NeoRFPlatform::MacOs, NeoRFArch::Arm64),
            Some("mac-os-arm64")
        );
        assert_eq!(
            neorf_java_runtime_platform(NeoRFPlatform::Windows, NeoRFArch::X64),
            Some("windows-x64")
        );
        assert_eq!(
            neorf_java_runtime_platform(NeoRFPlatform::Linux, NeoRFArch::Arm64),
            None
        );
    }

    #[test]
    fn intel_mode_only_affects_apple_silicon() {
        assert_eq!(
            neorf_effective_arch(NeoRFPlatform::MacOs, NeoRFArch::Arm64, true),
            NeoRFArch::X64
        );
        assert_eq!(
            neorf_effective_arch(NeoRFPlatform::MacOs, NeoRFArch::Arm64, false),
            NeoRFArch::Arm64
        );
        assert_eq!(
            neorf_effective_arch(NeoRFPlatform::Linux, NeoRFArch::Arm64, true),
            NeoRFArch::Arm64
        );
        assert_eq!(
            neorf_effective_arch(NeoRFPlatform::MacOs, NeoRFArch::X64, true),
            NeoRFArch::X64
        );
    }

    #[test]
    fn native_classifier_falls_back_to_node_platform_names() {
        let mut natives = HashMap::new();
        natives.insert("darwin".to_owned(), "natives-macos".to_owned());
        natives.insert("windows".to_owned(), String::new());
        natives.insert("win32".to_owned(), "natives-windows".to_owned());
        assert_eq!(
            neorf_native_classifier(&natives, NeoRFPlatform::MacOs),
            Some("natives-macos")
        );
        assert_eq!(
            neorf_native_classifier(&natives, NeoRFPlatform::Windows),
            Some("natives-windows")
        );
        assert_eq!(
            neorf_native_classifier(&natives, NeoRFPlatform::Linux),
            None
        );
    }

    #[test]
    fn current_platform_is_consistent() {
        let platform = NeoRFPlatform::current();
        assert!(!platform.mojang_name().is_empty());
        assert!(!NeoRFArch::current().bits().is_empty());
    }
}
