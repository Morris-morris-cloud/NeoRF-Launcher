use crate::foundation::maven::NeoRFMavenCoordinate;
use crate::foundation::os::NeoRFPlatform;
use crate::providers::launchermeta::{NeoRFArtifact, NeoRFLibrary, NeoRFLibraryDownloads};

const NEORF_JNA_MIN_VERSION: [u64; 3] = [5, 13, 0];

struct NeoRFReplacement {
    name: &'static str,
    path: &'static str,
    sha1: &'static str,
    size: u64,
    url: &'static str,
}

const NEORF_JNA: NeoRFReplacement = NeoRFReplacement {
    name: "net.java.dev.jna:jna:5.13.0",
    path: "net/java/dev/jna/jna/5.13.0/jna-5.13.0.jar",
    sha1: "1200e7ebeedbe0d10062093f32925a912020e747",
    size: 1879325,
    url: "https://libraries.minecraft.net/net/java/dev/jna/jna/5.13.0/jna-5.13.0.jar",
};

const NEORF_JNA_PLATFORM: NeoRFReplacement = NeoRFReplacement {
    name: "net.java.dev.jna:jna-platform:5.13.0",
    path: "net/java/dev/jna/jna-platform/5.13.0/jna-platform-5.13.0.jar",
    sha1: "88e9a306715e9379f3122415ef4ae759a352640d",
    size: 1363209,
    url: "https://libraries.minecraft.net/net/java/dev/jna/jna-platform/5.13.0/jna-platform-5.13.0.jar",
};

pub fn neorf_patch_argument(argument: &str, platform: NeoRFPlatform) -> String {
    if platform != NeoRFPlatform::MacOs {
        return argument.to_owned();
    }
    let mut result = argument.to_owned();
    for (prefix, replacement) in [
        ("jna-platform-", "jna-platform-5.13.0.jar"),
        ("jna-", "jna-5.13.0.jar"),
    ] {
        let mut search_from = 0;
        while let Some(found) = result[search_from..].find(prefix) {
            let start = search_from + found;
            let version_start = start + prefix.len();
            let version_end = result[version_start..]
                .find(".jar")
                .map(|offset| version_start + offset);
            let Some(version_end) = version_end else {
                break;
            };
            let version = &result[version_start..version_end];
            let is_version =
                !version.is_empty() && version.chars().all(|c| c.is_ascii_digit() || c == '.');
            let token_end = version_end + ".jar".len();
            let bounded_start = start == 0
                || !result[..start]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            if is_version && bounded_start && neorf_version_below(version, NEORF_JNA_MIN_VERSION) {
                result.replace_range(start..token_end, replacement);
                search_from = start + replacement.len();
            } else {
                search_from = token_end.min(result.len());
            }
        }
    }
    result
}

pub fn neorf_apply(libraries: &[NeoRFLibrary], platform: NeoRFPlatform) -> Vec<NeoRFLibrary> {
    libraries
        .iter()
        .map(|library| neorf_patch(library, platform))
        .collect()
}

fn neorf_patch(library: &NeoRFLibrary, platform: NeoRFPlatform) -> NeoRFLibrary {
    if platform != NeoRFPlatform::MacOs {
        return library.clone();
    }
    let Ok(coordinate) = library.name.parse::<NeoRFMavenCoordinate>() else {
        return library.clone();
    };
    if coordinate.group != "net.java.dev.jna" || coordinate.classifier.is_some() {
        return library.clone();
    }
    let replacement = match coordinate.artifact.as_str() {
        "jna" => NEORF_JNA,
        "jna-platform" => NEORF_JNA_PLATFORM,
        _ => return library.clone(),
    };
    if !neorf_version_below(&coordinate.version, NEORF_JNA_MIN_VERSION) {
        return library.clone();
    }
    NeoRFLibrary {
        name: replacement.name.to_owned(),
        sha1: None,
        size: None,
        downloads: Some(NeoRFLibraryDownloads {
            artifact: Some(NeoRFArtifact {
                path: Some(replacement.path.to_owned()),
                sha1: replacement.sha1.to_owned(),
                size: replacement.size,
                url: replacement.url.to_owned(),
            }),
            classifiers: None,
        }),
        natives: None,
        rules: library.rules.clone(),
        extract: None,
        url: None,
    }
}

fn neorf_version_below(version: &str, minimum: [u64; 3]) -> bool {
    let mut parts = version.split('.').map(|part| {
        part.chars()
            .take_while(char::is_ascii_digit)
            .collect::<String>()
            .parse::<u64>()
            .unwrap_or(0)
    });
    let parsed = [
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    ];
    parsed < minimum
}

#[cfg(test)]
mod tests {
    use super::*;

    fn library(name: &str) -> NeoRFLibrary {
        NeoRFLibrary {
            name: name.to_owned(),
            sha1: None,
            size: None,
            downloads: Some(NeoRFLibraryDownloads {
                artifact: Some(NeoRFArtifact {
                    path: Some("old".into()),
                    sha1: "old".into(),
                    size: 1,
                    url: "old".into(),
                }),
                classifiers: None,
            }),
            natives: None,
            rules: None,
            extract: None,
            url: None,
        }
    }

    #[test]
    fn upgrades_old_jna_on_macos() {
        let patched = neorf_apply(
            &[
                library("net.java.dev.jna:jna:5.8.0"),
                library("net.java.dev.jna:jna-platform:5.12.1"),
                library("com.mojang:text2speech:1.11.3"),
            ],
            NeoRFPlatform::MacOs,
        );
        assert_eq!(patched[0].name, "net.java.dev.jna:jna:5.13.0");
        assert_eq!(patched[1].name, "net.java.dev.jna:jna-platform:5.13.0");
        assert_eq!(patched[2].name, "com.mojang:text2speech:1.11.3");
        let artifact = patched[0]
            .downloads
            .as_ref()
            .unwrap()
            .artifact
            .as_ref()
            .unwrap();
        assert_eq!(artifact.sha1, NEORF_JNA.sha1);
    }

    #[test]
    fn keeps_recent_jna_and_other_platforms() {
        let recent = neorf_apply(
            &[library("net.java.dev.jna:jna:5.13.0")],
            NeoRFPlatform::MacOs,
        );
        assert_eq!(recent[0].name, "net.java.dev.jna:jna:5.13.0");
        assert_eq!(
            recent[0]
                .downloads
                .as_ref()
                .unwrap()
                .artifact
                .as_ref()
                .unwrap()
                .sha1,
            "old"
        );
        let newer = neorf_apply(
            &[library("net.java.dev.jna:jna:5.17.0")],
            NeoRFPlatform::MacOs,
        );
        assert_eq!(newer[0].name, "net.java.dev.jna:jna:5.17.0");
        let windows = neorf_apply(
            &[library("net.java.dev.jna:jna:5.8.0")],
            NeoRFPlatform::Windows,
        );
        assert_eq!(windows[0].name, "net.java.dev.jna:jna:5.8.0");
    }

    #[test]
    fn rewrites_merge_modules_jar_names_on_macos() {
        let arg = "-DmergeModules=jna-5.10.0.jar,jna-platform-5.10.0.jar";
        assert_eq!(
            neorf_patch_argument(arg, NeoRFPlatform::MacOs),
            "-DmergeModules=jna-5.13.0.jar,jna-platform-5.13.0.jar"
        );
        assert_eq!(neorf_patch_argument(arg, NeoRFPlatform::Windows), arg);
        let recent = "-DmergeModules=jna-5.14.0.jar,jna-platform-5.14.0.jar";
        assert_eq!(neorf_patch_argument(recent, NeoRFPlatform::MacOs), recent);
        let ignore = "-DignoreList=bootstraplauncher,securejarhandler,1.20.1.jar";
        assert_eq!(neorf_patch_argument(ignore, NeoRFPlatform::MacOs), ignore);
    }

    #[test]
    fn compares_versions() {
        assert!(neorf_version_below("5.8.0", NEORF_JNA_MIN_VERSION));
        assert!(neorf_version_below("5.12.1", NEORF_JNA_MIN_VERSION));
        assert!(!neorf_version_below("5.13.0", NEORF_JNA_MIN_VERSION));
        assert!(!neorf_version_below("5.17.0", NEORF_JNA_MIN_VERSION));
        assert!(neorf_version_below("4.4.0", NEORF_JNA_MIN_VERSION));
    }
}
