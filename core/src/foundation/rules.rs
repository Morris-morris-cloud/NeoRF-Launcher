use std::cmp::Ordering;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::os::{NeoRFArch, NeoRFPlatform, neorf_windows_version};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFRule {
    #[serde(default)]
    pub action: NeoRFAction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub os: Option<NeoRFOsRule>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NeoRFAction {
    #[default]
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFOsRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    #[serde(
        rename = "versionRange",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub version_range: Option<NeoRFVersionRange>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NeoRFVersionRange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<String>,
}

pub fn neorf_os_version(platform: NeoRFPlatform) -> Option<String> {
    match platform {
        NeoRFPlatform::Windows => {
            Some(neorf_windows_version().unwrap_or_else(|| "10.0".to_owned()))
        }
        _ => None,
    }
}

fn neorf_compare_versions(left: &str, right: &str) -> Ordering {
    let mut left = left.split('.');
    let mut right = right.split('.');
    loop {
        let (a, b) = (left.next(), right.next());
        if a.is_none() && b.is_none() {
            return Ordering::Equal;
        }
        let a = a.and_then(|part| part.parse::<u64>().ok()).unwrap_or(0);
        let b = b.and_then(|part| part.parse::<u64>().ok()).unwrap_or(0);
        if a != b {
            return a.cmp(&b);
        }
    }
}

fn neorf_range_matches(range: &NeoRFVersionRange, os_version: Option<&str>) -> bool {
    let Some(os_version) = os_version else {
        return false;
    };
    if let Some(min) = &range.min
        && neorf_compare_versions(os_version, min) == Ordering::Less
    {
        return false;
    }
    if let Some(max) = &range.max
        && neorf_compare_versions(os_version, max) != Ordering::Less
    {
        return false;
    }
    true
}

pub fn neorf_evaluate_node(rules: &[NeoRFRule], platform: NeoRFPlatform) -> bool {
    let version = neorf_os_version(platform);
    for rule in rules {
        let mut matches = true;
        if let Some(os) = &rule.os {
            if let Some(name) = &os.name
                && name != platform.mojang_name()
            {
                matches = false;
            }
            if matches
                && let Some(range) = &os.version_range
                && !neorf_range_matches(range, version.as_deref())
            {
                matches = false;
            }
        }
        let allow = rule.action == NeoRFAction::Allow;
        if (allow && !matches) || (!allow && matches) {
            return false;
        }
    }
    true
}

pub fn neorf_skip_library_node(rules: Option<&[NeoRFRule]>, platform: NeoRFPlatform) -> bool {
    let Some(rules) = rules else {
        return false;
    };
    let mut should_skip = true;
    for rule in rules {
        if rule.features.is_some() {
            continue;
        }
        let os_matches = match &rule.os {
            Some(os) => os.name.as_deref() == Some(platform.mojang_name()),
            None => true,
        };
        if rule.action == NeoRFAction::Allow && os_matches {
            should_skip = false;
        } else if rule.action == NeoRFAction::Disallow && os_matches {
            should_skip = true;
        }
    }
    should_skip
}

#[derive(Debug, Clone)]
pub struct NeoRFRuleContext {
    pub platform: NeoRFPlatform,
    pub arch: NeoRFArch,
    pub os_version: Option<String>,
    pub features: HashMap<String, bool>,
}

impl NeoRFRuleContext {
    pub fn current() -> Self {
        Self::new(NeoRFPlatform::current(), NeoRFArch::current())
    }

    pub fn new(platform: NeoRFPlatform, arch: NeoRFArch) -> Self {
        Self {
            platform,
            arch,
            os_version: neorf_os_version(platform),
            features: HashMap::new(),
        }
    }

    pub fn with_feature(mut self, name: impl Into<String>, enabled: bool) -> Self {
        self.features.insert(name.into(), enabled);
        self
    }

    pub fn with_os_version(mut self, version: impl Into<String>) -> Self {
        self.os_version = Some(version.into());
        self
    }

    fn feature(&self, name: &str) -> bool {
        self.features.get(name).copied().unwrap_or(false)
    }
}

impl NeoRFRule {
    pub fn matches(&self, ctx: &NeoRFRuleContext) -> bool {
        if let Some(os) = &self.os {
            if let Some(name) = &os.name
                && name != ctx.platform.mojang_name()
            {
                return false;
            }
            if let Some(arch) = &os.arch
                && !neorf_arch_matches(arch, ctx.arch)
            {
                return false;
            }
            if let Some(pattern) = &os.version
                && !neorf_version_matches(pattern, ctx.os_version.as_deref())
            {
                return false;
            }
            if let Some(range) = &os.version_range
                && !neorf_range_matches(range, ctx.os_version.as_deref())
            {
                return false;
            }
        }
        if let Some(features) = &self.features {
            for (name, expected) in features {
                if ctx.feature(name) != *expected {
                    return false;
                }
            }
        }
        true
    }
}

fn neorf_version_matches(pattern: &str, os_version: Option<&str>) -> bool {
    let Some(os_version) = os_version else {
        return false;
    };
    let anchored = pattern.starts_with('^');
    let literal = pattern
        .trim_start_matches('^')
        .trim_end_matches('$')
        .replace("\\.", ".");
    if anchored {
        os_version.starts_with(&literal)
    } else {
        os_version.contains(&literal)
    }
}

fn neorf_arch_matches(rule_arch: &str, arch: NeoRFArch) -> bool {
    match rule_arch {
        "x86" => arch == NeoRFArch::X86,
        "x64" | "x86_64" => arch == NeoRFArch::X64,
        "arm64" | "aarch64" => arch == NeoRFArch::Arm64,
        "arm32" | "arm" => arch == NeoRFArch::Arm,
        _ => false,
    }
}

pub fn neorf_allowed(rules: &[NeoRFRule], ctx: &NeoRFRuleContext) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut result = false;
    for rule in rules {
        if rule.matches(ctx) {
            result = rule.action == NeoRFAction::Allow;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(platform: NeoRFPlatform, arch: NeoRFArch) -> NeoRFRuleContext {
        NeoRFRuleContext::new(platform, arch)
    }

    #[test]
    fn windows_version_rule_matches_windows_10_only() {
        let rules = vec![NeoRFRule {
            action: NeoRFAction::Allow,
            os: Some(NeoRFOsRule {
                name: Some("windows".into()),
                version: Some("^10\\.".into()),
                ..NeoRFOsRule::default()
            }),
            features: None,
        }];
        assert!(neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Windows, NeoRFArch::X64)
        ));
        assert!(!neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Linux, NeoRFArch::X64)
        ));
        assert!(!neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::MacOs, NeoRFArch::Arm64)
        ));
        assert!(neorf_version_matches("^10\\.", Some("10.0")));
        assert!(!neorf_version_matches("^10\\.", Some("6.1")));
        assert!(!neorf_version_matches("^10\\.", None));
    }

    #[test]
    fn version_range_is_inclusive_min_and_exclusive_max() {
        let range = |min: Option<&str>, max: Option<&str>| {
            vec![NeoRFRule {
                action: NeoRFAction::Allow,
                os: Some(NeoRFOsRule {
                    name: Some("windows".into()),
                    version_range: Some(NeoRFVersionRange {
                        min: min.map(str::to_owned),
                        max: max.map(str::to_owned),
                    }),
                    ..NeoRFOsRule::default()
                }),
                features: None,
            }]
        };
        let windows = |version: &str| {
            ctx(NeoRFPlatform::Windows, NeoRFArch::X64).with_os_version(version.to_owned())
        };
        let min = range(Some("10.0.17134"), None);
        let max = range(None, Some("10.0.17134"));

        assert!(neorf_allowed(&min, &windows("10.0.17134")));
        assert!(!neorf_allowed(&max, &windows("10.0.17134")));
        assert!(neorf_allowed(&min, &windows("10.0.19045")));
        assert!(!neorf_allowed(&max, &windows("10.0.19045")));
        assert!(!neorf_allowed(&min, &windows("10.0.16299")));
        assert!(neorf_allowed(&max, &windows("10.0.16299")));
        assert!(!neorf_allowed(&min, &windows("6.1.7601")));
        assert!(neorf_allowed(&max, &windows("6.1.7601")));
        assert!(neorf_allowed(&min, &windows("11.0")));
        assert!(!neorf_allowed(
            &min,
            &ctx(NeoRFPlatform::MacOs, NeoRFArch::Arm64)
        ));
        assert!(!neorf_allowed(
            &max,
            &ctx(NeoRFPlatform::Linux, NeoRFArch::X64)
        ));
    }

    #[test]
    fn versions_compare_component_wise() {
        assert_eq!(neorf_compare_versions("10.0", "10.0.0"), Ordering::Equal);
        assert_eq!(
            neorf_compare_versions("10.0.17134", "10.0.9600"),
            Ordering::Greater
        );
        assert_eq!(neorf_compare_versions("6.3", "10.0"), Ordering::Less);
        assert_eq!(
            neorf_compare_versions("10.0.22631", "10.0.22631"),
            Ordering::Equal
        );
    }

    fn os(name: &str) -> Option<NeoRFOsRule> {
        Some(NeoRFOsRule {
            name: Some(name.into()),
            ..NeoRFOsRule::default()
        })
    }

    #[test]
    fn no_rules_allows() {
        assert!(neorf_allowed(
            &[],
            &ctx(NeoRFPlatform::Linux, NeoRFArch::X64)
        ));
    }

    #[test]
    fn allow_then_disallow_for_os() {
        let rules = vec![
            NeoRFRule {
                action: NeoRFAction::Allow,
                os: None,
                features: None,
            },
            NeoRFRule {
                action: NeoRFAction::Disallow,
                os: os("osx"),
                features: None,
            },
        ];
        assert!(neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Linux, NeoRFArch::X64)
        ));
        assert!(!neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::MacOs, NeoRFArch::Arm64)
        ));
    }

    #[test]
    fn allow_only_for_os() {
        let rules = vec![NeoRFRule {
            action: NeoRFAction::Allow,
            os: os("windows"),
            features: None,
        }];
        assert!(neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Windows, NeoRFArch::X64)
        ));
        assert!(!neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Linux, NeoRFArch::X64)
        ));
    }

    #[test]
    fn features_must_match() {
        let mut features = HashMap::new();
        features.insert("has_custom_resolution".to_owned(), true);
        let rules = vec![NeoRFRule {
            action: NeoRFAction::Allow,
            os: None,
            features: Some(features),
        }];
        assert!(!neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Linux, NeoRFArch::X64)
        ));
        let enabled =
            ctx(NeoRFPlatform::Linux, NeoRFArch::X64).with_feature("has_custom_resolution", true);
        assert!(neorf_allowed(&rules, &enabled));
    }

    #[test]
    fn arch_rule() {
        let rules = vec![NeoRFRule {
            action: NeoRFAction::Allow,
            os: Some(NeoRFOsRule {
                arch: Some("x86".into()),
                ..NeoRFOsRule::default()
            }),
            features: None,
        }];
        assert!(neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Windows, NeoRFArch::X86)
        ));
        assert!(!neorf_allowed(
            &rules,
            &ctx(NeoRFPlatform::Windows, NeoRFArch::X64)
        ));
    }

    #[test]
    fn node_evaluate_requires_every_rule_to_match() {
        let rules = vec![
            NeoRFRule {
                action: NeoRFAction::Allow,
                os: os("osx"),
                features: None,
            },
            NeoRFRule {
                action: NeoRFAction::Allow,
                os: os("linux"),
                features: None,
            },
        ];
        assert!(!neorf_evaluate_node(&rules, NeoRFPlatform::MacOs));
        assert!(neorf_evaluate_node(&rules[..1], NeoRFPlatform::MacOs));
        assert!(neorf_evaluate_node(&[], NeoRFPlatform::Windows));
        let windows_range = vec![NeoRFRule {
            action: NeoRFAction::Allow,
            os: Some(NeoRFOsRule {
                name: Some("windows".into()),
                version_range: Some(NeoRFVersionRange {
                    min: Some("10.0".into()),
                    max: None,
                }),
                ..NeoRFOsRule::default()
            }),
            features: None,
        }];
        assert!(neorf_evaluate_node(&windows_range, NeoRFPlatform::Windows));
        assert!(!neorf_evaluate_node(&windows_range, NeoRFPlatform::Linux));
    }

    #[test]
    fn node_skip_library_semantics() {
        assert!(!neorf_skip_library_node(None, NeoRFPlatform::MacOs));
        let allow_all_disallow_osx = vec![
            NeoRFRule {
                action: NeoRFAction::Allow,
                os: None,
                features: None,
            },
            NeoRFRule {
                action: NeoRFAction::Disallow,
                os: os("osx"),
                features: None,
            },
        ];
        assert!(neorf_skip_library_node(
            Some(&allow_all_disallow_osx),
            NeoRFPlatform::MacOs
        ));
        assert!(!neorf_skip_library_node(
            Some(&allow_all_disallow_osx),
            NeoRFPlatform::Linux
        ));
        let allow_windows = vec![NeoRFRule {
            action: NeoRFAction::Allow,
            os: os("windows"),
            features: None,
        }];
        assert!(neorf_skip_library_node(
            Some(&allow_windows),
            NeoRFPlatform::MacOs
        ));
        assert!(!neorf_skip_library_node(
            Some(&allow_windows),
            NeoRFPlatform::Windows
        ));
        let mut features = HashMap::new();
        features.insert("x".to_owned(), true);
        let only_features = vec![NeoRFRule {
            action: NeoRFAction::Allow,
            os: None,
            features: Some(features),
        }];
        assert!(neorf_skip_library_node(
            Some(&only_features),
            NeoRFPlatform::Linux
        ));
    }
}
