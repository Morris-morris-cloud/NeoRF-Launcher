use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde_json::Value as Json;
use toml::Value as Toml;
use zip::ZipArchive;

use crate::api::crash::{
    NeoRFCrashAnalysis, NeoRFCrashFinding, NeoRFCrashSource, NeoRFCrashSuspect,
};

const NEORF_MAX_TEXT_BYTES: u64 = 8 * 1024 * 1024;
const NEORF_MAX_METADATA_BYTES: u64 = 2 * 1024 * 1024;
const NEORF_MAX_EVIDENCE_CHARS: usize = 420;

const NEORF_BUILTIN_MOD_IDS: &[&str] = &[
    "minecraft",
    "java",
    "fabricloader",
    "fabric-loader",
    "quilt_loader",
    "quilt-loader",
    "forge",
    "neoforge",
    "javafml",
    "lowcodefml",
    "mcp",
];

struct NeoRFModEntry {
    file_name: String,
    file_path: PathBuf,
    id: String,
    name: String,
    version: String,
    provides: Vec<String>,
}

struct NeoRFSuspectAccum {
    index: Option<usize>,
    name: String,
    mod_id: String,
    version: String,
    file_name: String,
    file_path: String,
    rank: u8,
    reasons: Vec<String>,
}

struct NeoRFAnalyzer<'a> {
    mods: &'a [NeoRFModEntry],
    suspects: Vec<NeoRFSuspectAccum>,
    findings: Vec<NeoRFCrashFinding>,
    explicit_mod: bool,
}

fn neorf_rx(pattern: &str) -> Regex {
    Regex::new(pattern).expect("invalid crash analysis regex")
}

fn neorf_strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for code in chars.by_ref() {
                    if ('@'..='~').contains(&code) {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(ch);
    }
    out
}

fn neorf_read_text_bounded(path: &Path, max_bytes: u64) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let length = file.metadata().ok()?.len();
    if length > max_bytes {
        file.seek(SeekFrom::Start(length - max_bytes)).ok()?;
    }
    let mut bytes = Vec::with_capacity(length.min(max_bytes) as usize);
    file.take(max_bytes).read_to_end(&mut bytes).ok()?;
    let decoded = String::from_utf8_lossy(&bytes);
    let normalized = decoded.replace("\r\n", "\n").replace('\r', "\n");
    Some(neorf_strip_ansi(&normalized))
}

fn neorf_shorten(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars).collect();
    out.push_str("...");
    out
}

fn neorf_is_builtin_dep(id: &str) -> bool {
    let lower = id.trim().to_lowercase();
    NEORF_BUILTIN_MOD_IDS.contains(&lower.as_str())
}

fn neorf_rank_of(confidence: &str) -> u8 {
    match confidence {
        "confirmed" => 3,
        "likely" => 2,
        _ => 1,
    }
}

fn neorf_confidence_of(rank: u8) -> &'static str {
    match rank {
        3 => "confirmed",
        2 => "likely",
        _ => "suspected",
    }
}

fn neorf_clean_ref(raw: &str) -> String {
    let mut text = raw
        .trim()
        .trim_end_matches([',', ';', '.'])
        .trim()
        .to_string();
    loop {
        let current = text.trim();
        let chars: Vec<char> = current.chars().collect();
        if chars.len() < 2 {
            break;
        }
        let first = chars[0];
        let last = chars[chars.len() - 1];
        let wrapped = (first == '{' && last == '}')
            || (first == '\'' && last == '\'')
            || (first == '"' && last == '"')
            || (first == '`' && last == '`');
        if !wrapped {
            break;
        }
        text = chars[1..chars.len() - 1].iter().collect::<String>();
        text = text.trim().to_string();
    }
    if let Some(position) = text.find(" @ ") {
        text = text[..position].trim().to_string();
    }
    text.trim().to_string()
}

fn neorf_ref_version(raw: &str) -> String {
    let cleaned = raw
        .trim()
        .trim_matches(|ch| ch == '{' || ch == '}')
        .trim()
        .to_string();
    if let Some((_, version)) = cleaned.split_once(" @ ") {
        return version.trim().to_string();
    }
    String::new()
}

fn neorf_line_containing(text: &str, needle_lower: &str) -> Option<String> {
    text.lines()
        .find(|line| line.to_lowercase().contains(needle_lower))
        .map(|line| neorf_shorten(line.trim(), NEORF_MAX_EVIDENCE_CHARS))
}

fn neorf_line_containing_any(text: &str, needles_lower: &[&str]) -> Option<String> {
    text.lines()
        .find(|line| {
            let lower = line.to_lowercase();
            needles_lower.iter().any(|needle| lower.contains(needle))
        })
        .map(|line| neorf_shorten(line.trim(), NEORF_MAX_EVIDENCE_CHARS))
}

fn neorf_block_between<'a>(text: &'a str, start: &str, end: &str) -> Option<&'a str> {
    let position = text.find(start)?;
    let after = &text[position + start.len()..];
    let finish = after.find(end).unwrap_or(after.len().min(4000));
    Some(&after[..finish])
}

fn neorf_without_chat_lines(text: &str) -> String {
    text.lines()
        .filter(|line| !line.to_ascii_lowercase().contains("[chat]"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn neorf_fresh_crash_reports(text: &str) -> Vec<PathBuf> {
    let re = neorf_rx(
        r"(?i)(?:this crash report has been saved to|crash report saved to|could not save crash report to)\s*:?\s*([^\r\n]+)",
    );
    let mut paths = Vec::new();
    for capture in re.captures_iter(text) {
        let raw = capture[1]
            .trim()
            .trim_matches(|ch| ch == '"' || ch == '\'')
            .trim();
        if raw.is_empty() {
            continue;
        }
        let path = PathBuf::from(raw);
        if path.is_file() && !paths.contains(&path) {
            paths.push(path);
        }
    }
    paths
}

fn neorf_newest_fresh_file<F>(dir: &Path, since: SystemTime, matches: F) -> Option<PathBuf>
where
    F: Fn(&str) -> bool,
{
    let mut best: Option<(SystemTime, PathBuf)> = None;
    let Ok(entries) = fs::read_dir(dir) else {
        return None;
    };
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if !matches(&name) {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else {
            continue;
        };
        if modified < since {
            continue;
        }
        if best
            .as_ref()
            .map_or(true, |(best_time, _)| modified > *best_time)
        {
            best = Some((modified, entry.path()));
        }
    }
    best.map(|(_, path)| path)
}

fn neorf_find_hs_err(game_dir: &Path, since: SystemTime, pid: Option<u32>) -> Option<PathBuf> {
    if let Some(pid) = pid {
        let exact = game_dir.join(format!("hs_err_pid{pid}.log"));
        if exact.is_file() {
            return Some(exact);
        }
    }
    neorf_newest_fresh_file(game_dir, since, |name| {
        let lower = name.to_lowercase();
        lower.starts_with("hs_err_pid") && lower.ends_with(".log")
    })
}

fn neorf_collect_jars(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 2 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name().to_string_lossy().to_lowercase());
    for entry in entries {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            neorf_collect_jars(&path, depth + 1, out);
        } else if file_type.is_file()
            && entry
                .file_name()
                .to_string_lossy()
                .to_lowercase()
                .ends_with(".jar")
        {
            out.push(path);
        }
    }
}

fn neorf_scan_mods(game_dir: &Path) -> Vec<NeoRFModEntry> {
    let mut jars = Vec::new();
    neorf_collect_jars(&game_dir.join("mods"), 0, &mut jars);
    let mut mods = Vec::new();
    for path in jars {
        mods.extend(neorf_parse_jar(&path));
    }
    mods.sort_by_key(|entry| entry.file_name.to_lowercase());
    mods
}

fn neorf_read_zip_entry(zip: &mut ZipArchive<File>, wanted: &str, limit: u64) -> Option<String> {
    let mut index = None;
    for candidate in 0..zip.len() {
        if let Ok(entry) = zip.by_index(candidate)
            && entry.name().eq_ignore_ascii_case(wanted)
        {
            index = Some(candidate);
            break;
        }
    }
    let mut entry = zip.by_index(index?).ok()?;
    if entry.size() > limit {
        return None;
    }
    let mut text = String::new();
    entry.by_ref().take(limit).read_to_string(&mut text).ok()?;
    Some(text)
}

fn neorf_json_text(value: &Json) -> Option<String> {
    match value {
        Json::String(text) => Some(text.clone()),
        Json::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

fn neorf_parse_fabric_json(text: &str, path: &Path, file_name: &str) -> Option<NeoRFModEntry> {
    let value: Json = serde_json::from_str(text).ok()?;
    let id = value.get("id")?.as_str()?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let name = value
        .get("name")
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(&id)
        .to_string();
    let version = value
        .get("version")
        .and_then(neorf_json_text)
        .unwrap_or_default();
    let provides = value
        .get("provides")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some(NeoRFModEntry {
        file_name: file_name.to_string(),
        file_path: path.to_path_buf(),
        id,
        name,
        version,
        provides,
    })
}

fn neorf_parse_quilt_json(text: &str, path: &Path, file_name: &str) -> Option<NeoRFModEntry> {
    let value: Json = serde_json::from_str(text).ok()?;
    let loader = value.get("quilt_loader")?;
    let id = loader.get("id")?.as_str()?.trim().to_string();
    if id.is_empty() {
        return None;
    }
    let name = loader
        .get("metadata")
        .and_then(|meta| meta.get("name"))
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(&id)
        .to_string();
    let version = loader
        .get("version")
        .and_then(neorf_json_text)
        .unwrap_or_default();
    let provides = loader
        .get("provides")
        .and_then(Json::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Json::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some(NeoRFModEntry {
        file_name: file_name.to_string(),
        file_path: path.to_path_buf(),
        id,
        name,
        version,
        provides,
    })
}

fn neorf_parse_forge_toml(text: &str, path: &Path, file_name: &str) -> Vec<NeoRFModEntry> {
    let Ok(value) = text.parse::<Toml>() else {
        return Vec::new();
    };
    let Some(mods) = value.get("mods").and_then(Toml::as_array) else {
        return Vec::new();
    };
    let mut result = Vec::new();
    for item in mods {
        let Some(table) = item.as_table() else {
            continue;
        };
        let Some(id) = table.get("modId").and_then(Toml::as_str) else {
            continue;
        };
        let id = id.trim().to_string();
        if id.is_empty() {
            continue;
        }
        let name = table
            .get("displayName")
            .and_then(Toml::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&id)
            .to_string();
        let raw_version = table
            .get("version")
            .and_then(Toml::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        let version = if raw_version.contains("${") {
            String::new()
        } else {
            raw_version
        };
        result.push(NeoRFModEntry {
            file_name: file_name.to_string(),
            file_path: path.to_path_buf(),
            id,
            name,
            version,
            provides: Vec::new(),
        });
    }
    result
}

fn neorf_parse_mcmod_info(text: &str, path: &Path, file_name: &str) -> Vec<NeoRFModEntry> {
    let Ok(value) = serde_json::from_str::<Json>(text) else {
        return Vec::new();
    };
    let list = value
        .as_array()
        .cloned()
        .or_else(|| value.get("modList").and_then(Json::as_array).cloned())
        .unwrap_or_default();
    let mut result = Vec::new();
    for item in list {
        let Some(id) = item.get("modid").and_then(Json::as_str) else {
            continue;
        };
        let id = id.trim().to_string();
        if id.is_empty() {
            continue;
        }
        let name = item
            .get("name")
            .and_then(Json::as_str)
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or(&id)
            .to_string();
        let version = item
            .get("version")
            .and_then(neorf_json_text)
            .unwrap_or_default();
        result.push(NeoRFModEntry {
            file_name: file_name.to_string(),
            file_path: path.to_path_buf(),
            id,
            name,
            version,
            provides: Vec::new(),
        });
    }
    result
}

fn neorf_parse_jar(path: &Path) -> Vec<NeoRFModEntry> {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let stem = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_name.clone());
    let Ok(file) = File::open(path) else {
        return Vec::new();
    };
    let Ok(mut zip) = ZipArchive::new(file) else {
        return Vec::new();
    };
    if let Some(text) = neorf_read_zip_entry(&mut zip, "fabric.mod.json", NEORF_MAX_METADATA_BYTES)
        && let Some(entry) = neorf_parse_fabric_json(&text, path, &file_name)
    {
        return vec![entry];
    }
    if let Some(text) = neorf_read_zip_entry(&mut zip, "quilt.mod.json", NEORF_MAX_METADATA_BYTES)
        && let Some(entry) = neorf_parse_quilt_json(&text, path, &file_name)
    {
        return vec![entry];
    }
    for candidate in ["META-INF/neoforge.mods.toml", "META-INF/mods.toml"] {
        if let Some(text) = neorf_read_zip_entry(&mut zip, candidate, NEORF_MAX_METADATA_BYTES) {
            let entries = neorf_parse_forge_toml(&text, path, &file_name);
            if !entries.is_empty() {
                return entries;
            }
        }
    }
    if let Some(text) = neorf_read_zip_entry(&mut zip, "mcmod.info", NEORF_MAX_METADATA_BYTES) {
        let entries = neorf_parse_mcmod_info(&text, path, &file_name);
        if !entries.is_empty() {
            return entries;
        }
    }
    vec![NeoRFModEntry {
        file_name,
        file_path: path.to_path_buf(),
        id: stem.clone(),
        name: stem,
        version: String::new(),
        provides: Vec::new(),
    }]
}

fn neorf_is_framework_class(class_name: &str) -> bool {
    const NEORF_PREFIXES: &[&str] = &[
        "java.",
        "javax.",
        "jdk.",
        "sun.",
        "com.sun.",
        "org.lwjgl.",
        "org.spongepowered.",
        "net.fabricmc.",
        "net.minecraft.",
        "net.minecraftforge.",
        "net.neoforged.",
        "cpw.mods.",
        "com.mojang.",
        "org.apache.",
        "com.google.",
        "io.netty.",
        "org.slf4j.",
        "org.jetbrains.",
        "kotlin.",
        "scala.",
        "it.unimi.",
        "oshi.",
        "org.objectweb.asm.",
        "org.quiltmc.",
        "com.llamalad7.",
        "org.joml.",
    ];
    let lower = class_name.to_lowercase();
    NEORF_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

fn neorf_stack_classes(text: &str) -> Vec<String> {
    let re = neorf_rx(r"(?m)^\s*at\s+([A-Za-z_$][A-Za-z0-9_$.]*)\.[A-Za-z_$<][A-Za-z0-9_$<>]*\(");
    let mut seen = HashSet::new();
    let mut result = Vec::new();
    for capture in re.captures_iter(text) {
        let class_name = capture[1].trim().to_string();
        if class_name.contains('.')
            && !neorf_is_framework_class(&class_name)
            && seen.insert(class_name.clone())
        {
            result.push(class_name);
        }
    }
    result
}

impl<'a> NeoRFAnalyzer<'a> {
    fn new(mods: &'a [NeoRFModEntry]) -> Self {
        Self {
            mods,
            suspects: Vec::new(),
            findings: Vec::new(),
            explicit_mod: false,
        }
    }

    fn has_kind(&self, kind: &str) -> bool {
        self.findings.iter().any(|finding| finding.kind == kind)
    }

    fn has_any(&self, kinds: &[&str]) -> bool {
        kinds.iter().any(|kind| self.has_kind(kind))
    }

    fn add_finding(
        &mut self,
        kind: &str,
        title: &str,
        detail: &str,
        suggestion: &str,
        confidence: &str,
        evidence: Vec<String>,
    ) {
        let clean_evidence: Vec<String> = evidence
            .into_iter()
            .map(|item| neorf_shorten(item.trim(), NEORF_MAX_EVIDENCE_CHARS))
            .filter(|item| !item.is_empty())
            .collect();
        if let Some(existing) = self
            .findings
            .iter_mut()
            .find(|finding| finding.kind == kind)
        {
            if !detail.trim().is_empty() && !existing.detail.contains(detail.trim()) {
                if !existing.detail.is_empty() {
                    existing.detail.push('\n');
                }
                existing.detail.push_str(detail.trim());
            }
            if existing.suggestion.is_empty() {
                existing.suggestion = suggestion.to_string();
            }
            for item in clean_evidence {
                if existing.evidence.len() >= 8 {
                    break;
                }
                if !existing.evidence.contains(&item) {
                    existing.evidence.push(item);
                }
            }
            return;
        }
        self.findings.push(NeoRFCrashFinding {
            kind: kind.to_string(),
            title: title.to_string(),
            detail: detail.trim().to_string(),
            suggestion: suggestion.to_string(),
            confidence: confidence.to_string(),
            evidence: clean_evidence.into_iter().take(8).collect(),
        });
    }

    fn resolve_mod(&self, raw: &str) -> Option<usize> {
        let cleaned = neorf_clean_ref(raw);
        if cleaned.is_empty() {
            return None;
        }
        let lower = cleaned.to_lowercase();
        let path_part = Path::new(&cleaned)
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let stem_part = Path::new(&cleaned)
            .file_stem()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        for (index, entry) in self.mods.iter().enumerate() {
            if entry.id.to_lowercase() == lower
                || entry.name.trim().to_lowercase() == lower
                || entry.file_name.to_lowercase() == lower
                || entry.file_name.to_lowercase() == path_part
                || Path::new(&entry.file_name)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_lowercase())
                    == Some(stem_part.clone())
                || entry
                    .provides
                    .iter()
                    .any(|provided| provided.to_lowercase() == lower)
            {
                return Some(index);
            }
        }
        if let Some(open) = cleaned.rfind('(')
            && cleaned.ends_with(')')
            && open + 1 < cleaned.len() - 1
        {
            let inner = cleaned[open + 1..cleaned.len() - 1].trim();
            if inner.to_lowercase() != lower && !inner.is_empty() {
                return self.resolve_mod(inner);
            }
        }
        None
    }

    fn label(&self, raw: &str) -> String {
        let cleaned = neorf_clean_ref(raw);
        if let Some(index) = self.resolve_mod(&cleaned) {
            let entry = &self.mods[index];
            if entry.name.eq_ignore_ascii_case(&entry.id) {
                return entry.name.clone();
            }
            return format!("{} ({})", entry.name, entry.id);
        }
        if cleaned.is_empty() {
            raw.trim().to_string()
        } else {
            cleaned
        }
    }

    fn merge_reason(existing: &mut Vec<String>, reason: &str) {
        if !existing.iter().any(|item| item == reason) {
            existing.push(reason.to_string());
        }
    }

    fn add_mod_index(&mut self, index: usize, confidence: &str, reason: &str) {
        let Some(entry) = self.mods.get(index) else {
            return;
        };
        let new_rank = neorf_rank_of(confidence);
        if let Some(existing) = self
            .suspects
            .iter_mut()
            .find(|item| item.index == Some(index))
        {
            existing.rank = existing.rank.max(new_rank);
            Self::merge_reason(&mut existing.reasons, reason);
            return;
        }
        self.suspects.push(NeoRFSuspectAccum {
            index: Some(index),
            name: entry.name.clone(),
            mod_id: entry.id.clone(),
            version: entry.version.clone(),
            file_name: entry.file_name.clone(),
            file_path: entry.file_path.display().to_string(),
            rank: new_rank,
            reasons: vec![reason.to_string()],
        });
    }

    fn add_named_suspect(
        &mut self,
        token: &str,
        display: Option<&str>,
        confidence: &str,
        reason: &str,
    ) {
        let cleaned = neorf_clean_ref(token);
        let display_clean = display.map(neorf_clean_ref);
        if cleaned.is_empty() {
            return;
        }
        if let Some(index) = self.resolve_mod(&cleaned) {
            self.add_mod_index(index, confidence, reason);
            return;
        }
        if let Some(name) = display_clean.as_deref()
            && let Some(index) = self.resolve_mod(name)
        {
            self.add_mod_index(index, confidence, reason);
            return;
        }
        if neorf_is_builtin_dep(&cleaned) {
            return;
        }
        let new_rank = neorf_rank_of(confidence);
        let name = display_clean
            .as_deref()
            .filter(|name| !name.is_empty())
            .unwrap_or(cleaned.as_str());
        if let Some(existing) = self
            .suspects
            .iter_mut()
            .find(|item| item.index.is_none() && item.mod_id.eq_ignore_ascii_case(&cleaned))
        {
            existing.rank = existing.rank.max(new_rank);
            Self::merge_reason(&mut existing.reasons, reason);
            return;
        }
        self.suspects.push(NeoRFSuspectAccum {
            index: None,
            name: name.to_string(),
            mod_id: cleaned,
            version: String::new(),
            file_name: String::new(),
            file_path: String::new(),
            rank: new_rank,
            reasons: vec![reason.to_string()],
        });
    }

    fn add_suspect(&mut self, token: &str, confidence: &str, reason: &str) {
        self.add_named_suspect(token, None, confidence, reason);
    }

    fn detect_old_fabric_resolution(&mut self, text: &str) {
        let conflict = neorf_rx(
            r"(?i)ModResolutionException:\s*Found conflicting mods:\s*([^\r\n]+?)\s+conflicts with\s+([^\r\n]+)",
        );
        if let Some(capture) = conflict.captures(text) {
            let left = neorf_clean_ref(&capture[1]);
            let right = neorf_clean_ref(&capture[2]);
            if !left.is_empty() && !right.is_empty() {
                let left_label = self.label(&left);
                let right_label = self.label(&right);
                let evidence = neorf_line_containing(text, "found conflicting mods")
                    .unwrap_or_else(|| {
                        format!("{} conflicts with {}", capture[1].trim(), capture[2].trim())
                    });
                self.add_finding(
                    "mod_conflict",
                    "模组冲突",
                    &format!("加载器报告：{} 与 {} 不能同时加载。", left_label, right_label),
                    "先备份存档，再在实例的 mods 目录中暂时移出其中一个模组后重试；确认能启动后再逐个换回并检查版本兼容性。",
                    "confirmed",
                    vec![evidence],
                );
                if !neorf_is_builtin_dep(&left) {
                    self.add_suspect(
                        &left,
                        "confirmed",
                        &format!("与 {} 被 Fabric 判定为冲突", right_label),
                    );
                }
                if !neorf_is_builtin_dep(&right) {
                    self.add_suspect(
                        &right,
                        "confirmed",
                        &format!("与 {} 被 Fabric 判定为冲突", left_label),
                    );
                }
                self.explicit_mod = true;
            }
        }
        let missing = neorf_rx(
            r"(?i)ModResolutionException:\s*Could not find required mod:\s*([^\r\n]+?)\s+requires\s+(\{[^\r\n]+\}|[^\r\n]+)",
        );
        if let Some(capture) = missing.captures(text) {
            let source = neorf_clean_ref(&capture[1]);
            let target = neorf_clean_ref(&capture[2]);
            if !source.is_empty() && !target.is_empty() {
                let source_label = self.label(&source);
                let target_label = self.label(&target);
                let expected = neorf_ref_version(&capture[2]);
                let evidence = neorf_line_containing(text, "could not find required mod")
                    .unwrap_or_else(|| capture[0].to_string());
                if target.eq_ignore_ascii_case("minecraft") {
                    let detail = if expected.is_empty() {
                        format!("{} 需要另一个版本的 Minecraft。", source_label)
                    } else {
                        format!("{} 需要 Minecraft {}。", source_label, expected)
                    };
                    self.add_finding(
                        "minecraft_version",
                        "模组要求的 Minecraft 版本不匹配",
                        &detail,
                        "安装与当前实例游戏版本匹配的模组版本，或切换到该模组支持的游戏版本。",
                        "confirmed",
                        vec![evidence],
                    );
                } else if target.eq_ignore_ascii_case("java") {
                    let detail = if expected.is_empty() {
                        format!("{} 需要另一个版本的 Java。", source_label)
                    } else {
                        format!("{} 需要 Java {}。", source_label, expected)
                    };
                    self.add_finding(
                        "java_version",
                        "模组要求的 Java 版本不匹配",
                        &detail,
                        "在实例设置中改用该模组要求的 64 位 Java。",
                        "confirmed",
                        vec![evidence],
                    );
                } else if neorf_is_builtin_dep(&target) {
                    self.add_finding(
                        "mod_dependency",
                        "加载器版本不满足模组要求",
                        &format!("{} 需要的 {} 版本不满足。", source_label, target_label),
                        "更新加载器到模组要求的版本，或改用支持当前加载器版本的模组。",
                        "confirmed",
                        vec![evidence],
                    );
                } else {
                    let detail = if expected.is_empty() {
                        format!(
                            "{} 需要前置模组 {}，但当前没有安装。",
                            source_label, target_label
                        )
                    } else {
                        format!(
                            "{} 需要前置模组 {}（版本 {}），但当前没有找到满足要求的版本。",
                            source_label, target_label, expected
                        )
                    };
                    self.add_finding(
                        "missing_mod",
                        "缺少前置模组",
                        &detail,
                        "安装缺失的前置模组，或把已安装的前置更新到提示要求的版本，然后重新启动。",
                        "confirmed",
                        vec![evidence],
                    );
                    if !neorf_is_builtin_dep(&target) {
                        self.add_suspect(
                            &target,
                            "confirmed",
                            &format!("被 {} 依赖，但当前缺失或版本不满足", source_label),
                        );
                    }
                }
                self.add_suspect(
                    &source,
                    "confirmed",
                    &format!("加载器报告此模组需要 {}", target_label),
                );
                self.explicit_mod = true;
            }
        }
        let collection = neorf_rx(
            r"(?i)ModResolutionException:\s*Could not resolve valid mod collection\s*\(at:\s*([^\r\n]+?)\s+requires\s+([^\r\n)]+)\)",
        );
        if let Some(capture) = collection.captures(text) {
            let source = neorf_clean_ref(&capture[1]);
            let target = neorf_clean_ref(&capture[2]);
            if !source.is_empty() && !target.is_empty() && !self.has_kind("missing_mod") {
                let source_label = self.label(&source);
                let target_label = self.label(&target);
                let expected = neorf_ref_version(&capture[2]);
                let evidence =
                    neorf_line_containing(text, "could not resolve valid mod collection")
                        .unwrap_or_else(|| capture[0].to_string());
                let title = if target.eq_ignore_ascii_case("minecraft") {
                    "Minecraft 版本不满足模组要求"
                } else if neorf_is_builtin_dep(&target) {
                    "加载器版本不满足模组要求"
                } else {
                    "前置模组版本不匹配"
                };
                let requirement = if expected.is_empty() {
                    String::new()
                } else {
                    format!("（要求 {}）", expected)
                };
                self.add_finding(
                    "mod_dependency",
                    title,
                    &format!(
                        "{} 需要 {} {}，当前版本无法满足该约束。",
                        source_label, target_label, requirement
                    ),
                    "更新或更换前置模组到满足约束的版本；如果是加载器或游戏版本要求，请匹配对应版本。",
                    "confirmed",
                    vec![evidence],
                );
                self.add_suspect(
                    &source,
                    "confirmed",
                    &format!("加载器报告此模组需要 {} 的匹配版本", target_label),
                );
                if !neorf_is_builtin_dep(&target) {
                    self.add_suspect(
                        &target,
                        "confirmed",
                        &format!("{} 所需的前置版本不满足", source_label),
                    );
                }
                self.explicit_mod = true;
            }
        }
    }

    fn fabric_block(text: &str, marker: &str) -> Option<String> {
        let position = text.find(marker)?;
        let after = &text[position + marker.len()..];
        let line_end = after.find('\n').unwrap_or(after.len());
        let rest = &after[line_end..];
        let mut block = String::new();
        for line in rest.lines() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("at ") || trimmed.starts_with("Caused by:") {
                break;
            }
            if block.len() > 3600 {
                break;
            }
            block.push_str(line.trim_end());
            block.push('\n');
        }
        let block = block.trim();
        if block.is_empty() {
            None
        } else {
            Some(neorf_shorten(block, 3600))
        }
    }

    fn detect_modern_fabric_resolution(&mut self, text: &str) {
        if self.has_any(&[
            "mod_conflict",
            "mod_dependency",
            "missing_mod",
            "minecraft_version",
            "mod_resolution",
        ]) {
            return;
        }
        let markers = [
            ("Incompatible mods found!", true),
            ("Incompatible mod set!", true),
            ("Warnings were found!", false),
        ];
        let mut selected = None;
        for (marker, fatal) in markers {
            if let Some(block) = Self::fabric_block(text, marker) {
                selected = Some((marker, fatal, block));
                break;
            }
        }
        let Some((marker, fatal, block)) = selected else {
            return;
        };
        let lower = block.to_lowercase();
        let missing = lower.contains("missing")
            || lower.contains("requires")
            || block.contains("没有安装")
            || block.contains("需要");
        let incompatible = lower.contains("incompatible") || block.contains("不兼容");
        let (title, kind, suggestion) = if !fatal {
            (
                "Fabric 报告模组警告",
                "mod_warning",
                "这是加载器的警告信息，不一定是崩溃的直接原因。请同时查看其他分析项，并核对所列模组的版本。",
            )
        } else if missing {
            (
                "模组缺失前置或版本不满足",
                "mod_dependency",
                "按 Fabric 给出的提示安装或升级缺失的前置模组；提示中列出的模组是受影响的一方，若提示了具体前置，请优先补齐该前置。",
            )
        } else if incompatible {
            (
                "模组不兼容",
                "mod_conflict",
                "先备份存档，再按提示暂时移出其中一方并重新启动；确认冲突方后再决定保留哪个版本。",
            )
        } else {
            (
                "Fabric 报告模组加载异常",
                "mod_dependency",
                "查看 Fabric 给出的原始提示，按提示安装缺失依赖或调整模组版本。",
            )
        };
        let evidence = vec![
            block
                .lines()
                .find(|line| !line.trim().is_empty())
                .unwrap_or(marker)
                .trim()
                .to_string(),
        ];
        self.add_finding(
            kind,
            title,
            &block,
            suggestion,
            if fatal { "confirmed" } else { "suspected" },
            evidence,
        );
        let pattern = neorf_rx(r"(?i)(?:mod|模组)\s*'([^']+)'\s*\(([^)]+)\)");
        let mut involved = Vec::new();
        for capture in pattern.captures_iter(&block) {
            let display = capture[1].trim().to_string();
            let id = capture[2].trim().to_string();
            if id.is_empty() || involved.iter().any(|(_, existing)| existing == &id) {
                continue;
            }
            involved.push((display, id));
        }
        for (display, id) in &involved {
            if neorf_is_builtin_dep(id) {
                continue;
            }
            self.add_named_suspect(
                id,
                Some(display),
                if fatal { "likely" } else { "suspected" },
                "Fabric 的兼容性报告列出了此模组",
            );
        }
        if fatal {
            self.explicit_mod = !involved.is_empty() || self.explicit_mod;
        }
    }

    fn detect_mod_resolution_fallback(&mut self, text: &str) {
        if self.has_any(&[
            "mod_conflict",
            "mod_dependency",
            "missing_mod",
            "minecraft_version",
            "mod_resolution",
        ]) {
            return;
        }
        let Some(line) = neorf_line_containing(text, "modresolutionexception") else {
            return;
        };
        self.add_finding(
            "mod_resolution",
            "模组解析失败",
            &format!("加载器在解析模组时失败：{}", line),
            "查看日志里加载器给出的完整提示，按提示补齐前置、处理重复模组或调整版本。",
            "likely",
            vec![line],
        );
    }

    fn detect_forge_dependencies(&mut self, text: &str) {
        let pattern = neorf_rx(
            r"Mod ID:\s*'([^']+)',\s*Requested by:\s*'([^']+)',\s*Expected range:\s*'([^']*)',\s*Actual version:\s*'([^']*)'",
        );
        let mut lines = Vec::new();
        let mut evidence = Vec::new();
        for capture in pattern.captures_iter(text) {
            let target = capture[1].trim().to_string();
            let requester = capture[2].trim().to_string();
            let expected = capture[3].trim().to_string();
            let actual = capture[4].trim().to_string();
            let target_label = self.label(&target);
            let requester_label = self.label(&requester);
            lines.push(format!(
                "{} 需要 {}（版本 {}），当前实际版本：{}。",
                requester_label, target_label, expected, actual
            ));
            evidence.push(neorf_shorten(&capture[0], NEORF_MAX_EVIDENCE_CHARS));
            if !neorf_is_builtin_dep(&requester) {
                self.add_suspect(
                    &requester,
                    "confirmed",
                    &format!("加载器报告此模组需要 {} 的匹配版本", target_label),
                );
            }
            if !neorf_is_builtin_dep(&target) {
                self.add_suspect(
                    &target,
                    "confirmed",
                    &format!("{} 所需的前置，当前版本不满足要求", requester_label),
                );
            }
        }
        if !lines.is_empty() {
            let title = if lines
                .iter()
                .any(|line| line.contains("minecraft") || line.contains("Minecraft"))
            {
                "Minecraft 版本或前置依赖不满足"
            } else {
                "缺失前置或依赖版本不满足"
            };
            self.add_finding(
                "mod_dependency",
                title,
                &lines.join("\n"),
                "安装或更新提示中缺失的前置模组到要求版本；如果是加载器或游戏版本要求，请调整对应版本。",
                "confirmed",
                evidence,
            );
            self.explicit_mod = true;
            return;
        }
        let Some(position) = text.find("Missing or unsupported mandatory dependencies:") else {
            return;
        };
        let tail = &text[position..];
        let mut block = String::new();
        for line in tail.lines().skip(1).take(10) {
            if line.trim().is_empty() {
                break;
            }
            if !line.starts_with(char::is_whitespace) {
                break;
            }
            block.push_str(line.trim_end());
            block.push('\n');
        }
        let block = block.trim();
        if !block.is_empty() {
            let detail = format!("Forge/NeoForge 报告了缺失或不支持的必需依赖：\n{}", block);
            self.add_finding(
                "mod_dependency",
                "缺失前置或依赖版本不满足",
                &detail,
                "安装或更新提示中缺失的前置模组到要求版本。",
                "confirmed",
                vec![neorf_shorten(block, NEORF_MAX_EVIDENCE_CHARS)],
            );
            self.explicit_mod = true;
        }
    }

    fn detect_duplicates(&mut self, text: &str) {
        let forge_block = neorf_rx(
            r"(?i)Found duplicate mods:\s*(?:[ \t]*\n)?[ \t]*Mod ID:\s*'([^']+)' from mod files:\s*([^\r\n]+)",
        );
        for capture in forge_block.captures_iter(text) {
            let id = capture[1].trim().to_string();
            let files_raw = capture[2].trim();
            let files: Vec<String> = files_raw
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect();
            let detail = format!(
                "模组 ID '{}' 被以下文件重复提供：{}。",
                id,
                files.join("、")
            );
            self.add_finding(
                "duplicate_mods",
                "模组重复安装",
                &detail,
                "在实例的 mods 目录中只保留一个提供该模组 ID 的文件。",
                "confirmed",
                vec![neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS)],
            );
            for file in &files {
                let reason = format!("与另一份模组文件重复提供模组 ID '{}'", id);
                let mut added = false;
                if let Some(index) = self.resolve_mod(file) {
                    self.add_mod_index(index, "confirmed", &reason);
                    added = true;
                }
                if !added {
                    self.add_named_suspect(file, None, "confirmed", &reason);
                }
            }
            self.explicit_mod = true;
        }
        let single = neorf_rx(r"Found a duplicate mod\s+(.+?)\s+at\s+([^\r\n]+)");
        for capture in single.captures_iter(text) {
            let name = capture[1].trim().to_string();
            let path = capture[2].trim().to_string();
            let detail = format!("模组 {} 重复安装，位置：{}。", name, path);
            self.add_finding(
                "duplicate_mods",
                "模组重复安装",
                &detail,
                "在实例的 mods 目录中只保留一个该模组文件。",
                "confirmed",
                vec![neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS)],
            );
            let mut added = false;
            if let Some(index) = self.resolve_mod(&path) {
                self.add_mod_index(index, "confirmed", &format!("模组 {} 被重复安装", name));
                added = true;
            }
            if !added {
                self.add_named_suspect(&path, Some(&name), "confirmed", "模组被重复安装");
            }
            self.explicit_mod = true;
        }
        if self.has_kind("duplicate_mods") {
            return;
        }
        let lower = text.to_lowercase();
        if lower.contains("duplicatemodsfoundexception")
            || lower.contains("duplicate mods found")
            || lower.contains("modresolutionexception: duplicate")
        {
            let evidence = neorf_line_containing_any(
                text,
                &[
                    "duplicatemodsfoundexception",
                    "duplicate mods found",
                    "modresolutionexception: duplicate",
                ],
            );
            self.add_finding(
                "duplicate_mods",
                "模组重复安装",
                "加载器报告存在重复的模组文件，请检查提示中的模组文件名或模组 ID。",
                "在实例的 mods 目录中只保留一个该模组文件。",
                "confirmed",
                evidence.into_iter().collect(),
            );
            self.explicit_mod = true;
        }
    }

    fn detect_loader_crashes(&mut self, text: &str) {
        let specific = neorf_rx(
            r"LoaderExceptionModCrash:\s*Caught exception from\s+([^\r\n(]+?)\s*\(([^)\r\n]+)\)",
        );
        if let Some(capture) = specific.captures(text) {
            let name = capture[1].trim().to_string();
            let id = capture[2].trim().to_string();
            let label = self.label(&id);
            self.add_finding(
                "mod_crash",
                "模组加载时崩溃",
                &format!("加载器把异常归因到模组 {}：{}。", label, name),
                "尝试更新或移除该模组；如果最近更新过，先回退到上一版本。",
                "confirmed",
                vec![neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS)],
            );
            self.add_named_suspect(
                &id,
                Some(&name),
                "confirmed",
                "加载器报告该模组加载时抛出异常",
            );
            self.explicit_mod = true;
            return;
        }
        let generic = neorf_rx(r"Caught exception from\s+([^\r\n]+)");
        if let Some(capture) = generic.captures(text) {
            let raw = capture[1].trim().to_string();
            if raw.contains("Caught exception from") {
                return;
            }
            let (display, token) = if let Some(open) = raw.rfind('(')
                && raw.ends_with(')')
            {
                (
                    Some(raw[..open].trim().to_string()),
                    raw[open + 1..raw.len() - 1].trim().to_string(),
                )
            } else {
                (None, raw.clone())
            };
            let label = self.label(&token);
            self.add_finding(
                "mod_crash",
                "模组加载时崩溃",
                &format!("加载器把异常归因到模组 {}。", label),
                "尝试更新或移除该模组；如果最近更新过，先回退到上一版本。",
                "confirmed",
                vec![neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS)],
            );
            self.add_named_suspect(
                &token,
                display.as_deref(),
                "confirmed",
                "加载器报告该模组加载时抛出异常",
            );
            self.explicit_mod = true;
        }
    }

    fn detect_entrypoint_failures(&mut self, text: &str) {
        let pattern = neorf_rx(r#"(?i)due to errors,\s*provided by\s+['"]([^'"]+)['"]"#);
        if let Some(capture) = pattern.captures(text) {
            let id = capture[1].trim().to_string();
            let label = self.label(&id);
            self.add_finding(
                "mod_entrypoint",
                "模组初始化失败",
                &format!("模组 {} 在执行入口代码时抛出异常。", label),
                "查看该模组的崩溃堆栈并尝试更新或移除它；如果刚更新过，先回退版本。",
                "confirmed",
                vec![neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS)],
            );
            self.add_suspect(&id, "confirmed", "加载器报告该模组的入口代码抛出异常");
            self.explicit_mod = true;
        }
        let init = neorf_rx(
            r"(?m)Failed to create mod instance\.\s*ModI[Dd]\s*:?\s*([^,\r\n]+?)(?:\s+for\s+|\s*$)",
        );
        if let Some(capture) = init.captures(text) {
            let token = capture[1].trim().to_string();
            let label = self.label(&token);
            self.add_finding(
                "mod_init",
                "模组初始化失败",
                &format!("模组 {} 在创建实例时失败。", label),
                "尝试更新或移除该模组；如果刚更新过，先回退版本。",
                "confirmed",
                vec![neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS)],
            );
            self.add_suspect(&token, "confirmed", "加载器报告该模组创建实例时失败");
            self.explicit_mod = true;
        }
    }

    fn detect_mixin_failures(&mut self, text: &str) {
        let lower = text.to_lowercase();
        let is_mixin = lower.contains("mixinapplyerror")
            || lower.contains("mixintransformerror")
            || lower.contains("invalidmixinexception")
            || lower.contains("mixin apply for mod ")
            || lower.contains("mixin prepare failed")
            || lower.contains("mixin apply failed")
            || lower.contains("mixin.injection.throwables.")
            || lower.contains(".mixins.json] failed during");
        if !is_mixin {
            return;
        }
        let mut ids: Vec<String> = Vec::new();
        let patterns = [
            r"(?i)Mixin apply for mod\s+([^\s]+?)\s+failed",
            r"(?i)\bfrom mod\s+([^.\s/\]\[]+)",
            r"(?i)\bfor mod\s+([^.\s/\]\[]+)\s+failed",
        ];
        for pattern in patterns {
            let re = neorf_rx(pattern);
            for capture in re.captures_iter(text) {
                let id = capture[1].trim().to_string();
                if !id.is_empty()
                    && !ids
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(&id))
                {
                    ids.push(id);
                }
            }
        }
        if ids.is_empty()
            && let Some(capture) = neorf_rx(r"([A-Za-z0-9_\-]+)\.mixins\.json").captures(text)
        {
            let raw = capture[1].trim().to_string();
            if !raw.is_empty() {
                ids.push(raw);
            }
        }
        if ids.is_empty() {
            let evidence = neorf_line_containing_any(
                text,
                &[
                    "mixinapplyerror",
                    "mixintransformerror",
                    "invalidmixinexception",
                    "mixin apply for mod ",
                    "mixin prepare failed",
                    "mixin apply failed",
                    "mixin.injection.throwables.",
                    ".mixins.json] failed during",
                ],
            );
            self.add_finding(
                "mixin_failure",
                "Mixin 注入失败",
                "检测到 Mixin 注入失败，但日志中未能确定具体是哪个模组。",
                "Mixin 失败通常来自模组版本不兼容。请更新相关模组，并确认它与当前游戏和加载器版本匹配。",
                "suspected",
                evidence.into_iter().collect(),
            );
            return;
        }
        let labels: Vec<String> = ids.iter().map(|id| self.label(id)).collect();
        let detail = format!(
            "Mixin 在应用以下模组的注入时失败：{}。这通常说明该模组与当前游戏、加载器或其他模组的版本不兼容。",
            labels.join("、")
        );
        let evidence = neorf_line_containing_any(
            text,
            &[
                "mixinapplyerror",
                "mixintransformerror",
                "invalidmixinexception",
                "mixin apply for mod ",
                "mixin prepare failed",
                "mixin apply failed",
                "mixin.injection.throwables.",
                ".mixins.json] failed during",
            ],
        );
        self.add_finding(
            "mixin_failure",
            "Mixin 注入失败",
            &detail,
            "尝试更新或移除被点名的模组，并确认它与当前游戏和加载器版本兼容。",
            "likely",
            evidence.into_iter().collect(),
        );
        for id in &ids {
            self.add_suspect(id, "likely", "加载器报告 Mixin 应用于此模组时失败");
        }
        self.explicit_mod = true;
    }

    fn detect_suspected_mods_block(&mut self, crash_report: &str) {
        let Some(block) = neorf_block_between(crash_report, "Suspected Mods", "Stacktrace") else {
            return;
        };
        let trimmed = block.trim().trim_start_matches(':').trim();
        if trimmed.eq_ignore_ascii_case("None") || trimmed.is_empty() {
            return;
        }
        let pattern = neorf_rx(r"(?m)^[ \t]+([^\r\n(]+?)\s*\(([^)\r\n]+)\)\s*$");
        let mut involved = Vec::new();
        for capture in pattern.captures_iter(block) {
            let display = capture[1].trim().to_string();
            let id = capture[2].trim().to_string();
            if id.is_empty() || involved.iter().any(|(_, existing)| existing == &id) {
                continue;
            }
            involved.push((display, id));
        }
        if involved.is_empty() {
            return;
        }
        let mut labels = Vec::new();
        for (display, id) in &involved {
            if neorf_is_builtin_dep(id) {
                continue;
            }
            self.add_named_suspect(
                id,
                Some(display),
                "likely",
                "崩溃报告的 Suspected Mods 段落列出了此模组",
            );
            labels.push(self.label(id));
        }
        if !labels.is_empty() && self.findings.is_empty() {
            self.add_finding(
                "suspected_mods",
                "崩溃报告列出的怀疑模组",
                &format!("崩溃报告的 Suspected Mods 段落列出了：{}。", labels.join("、")),
                "这是崩溃报告给出的怀疑对象，不一定是唯一原因。请先备份存档，再逐个禁用这些模组验证。",
                "likely",
                vec![neorf_shorten(trimmed, NEORF_MAX_EVIDENCE_CHARS)],
            );
        }
    }

    fn detect_memory(&mut self, text: &str, lower: &str) {
        let oom = lower.contains("outofmemoryerror")
            || lower.contains("the system is out of physical ram or swap space")
            || lower.contains("out of memory error")
            || lower.contains(
                "there is insufficient memory for the java runtime environment to continue",
            )
            || lower.contains("too small maximum heap");
        if oom {
            let evidence = neorf_line_containing_any(
                text,
                &[
                    "outofmemoryerror",
                    "the system is out of physical ram or swap space",
                    "out of memory error",
                    "there is insufficient memory for the java runtime environment",
                    "too small maximum heap",
                ],
            );
            self.add_finding(
                "out_of_memory",
                "内存不足",
                "游戏或 Java 运行时报告了内存不足。这通常是实例分配的最大内存不足、系统可用内存不足，或加载的模组占用了过多内存。",
                "关闭占用内存较多的程序，在实例设置中适当调整最大内存；如果仍然失败，减少同时加载的模组并确认使用 64 位 Java。",
                "confirmed",
                evidence.into_iter().collect(),
            );
        }
        let heap = lower.contains("could not reserve enough space for")
            || lower.contains("invalid maximum heap size")
            || lower.contains("the specified size exceeds the maximum representable size");
        if heap {
            let evidence = neorf_line_containing_any(
                text,
                &[
                    "could not reserve enough space for",
                    "invalid maximum heap size",
                    "the specified size exceeds the maximum representable size",
                ],
            );
            self.add_finding(
                "out_of_memory",
                "内存不足",
                "Java 虚拟机无法分配所设置的最大堆内存。可能是分配值过大、系统内存不足，或使用了 32 位 Java。",
                "先把实例最大内存调低到合理范围，并确认使用的是 64 位 Java；再逐步试探可用的最大内存。",
                "confirmed",
                evidence.into_iter().collect(),
            );
        }
    }

    fn detect_java_version(&mut self, text: &str, lower: &str) {
        let mut details = Vec::new();
        let mut evidence: Vec<String> = Vec::new();
        let mut major: Option<u32> = None;
        if let Some(capture) =
            neorf_rx(r"Unsupported class file major version\s+(\d+)").captures(text)
            && let Ok(value) = capture[1].parse::<u32>()
        {
            major = Some(value);
            details.push(format!(
                "检测到不支持或过高版本号的 class 文件（主版本 {}）。",
                value
            ));
            evidence.push(neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS));
        }
        if let Some(capture) =
            neorf_rx(r"UnsupportedClassVersionError:[^\r\n]*?version\s+(\d+)\.0").captures(text)
            && let Ok(value) = capture[1].parse::<u32>()
        {
            major = Some(value);
            details.push(format!(
                "游戏运行时无法加载由更高版本 Java 编译的类（class 文件主版本 {}），通常说明当前使用的 Java 版本过低。",
                value
            ));
            evidence.push(neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS));
        }
        if let Some(capture) =
            neorf_rx(r"Unsupported major\.minor version\s+(\d+)\.(\d+)").captures(text)
            && let Ok(value) = capture[1].parse::<u32>()
        {
            major = Some(value);
            details.push(format!(
                "检测到 Unsupported major.minor version（主版本 {}）。",
                value
            ));
            evidence.push(neorf_shorten(capture[0].trim(), NEORF_MAX_EVIDENCE_CHARS));
        }
        if let Some(value) = major {
            let java_version = if value >= 46 { value - 44 } else { 0 };
            if java_version > 0 {
                details.push(format!("该 class 文件主版本对应 Java {}。", java_version));
            }
        }
        let too_new = lower.contains(
            "unable to make protected final java.lang.class java.lang.classloader.defineclass",
        ) || lower.contains("java.lang.nosuchfieldexception: ucp")
            || lower.contains("because module java.base does not export")
            || lower.contains("nashornscriptenginefactory")
            || lower.contains("lambdametafactory");
        if too_new {
            details.push(
                "还检测到旧版加载器或模组与当前 Java 不兼容的典型特征（如反射访问受限或缺少旧 JDK API）。"
                    .to_string(),
            );
            if let Some(line) = neorf_line_containing_any(
                text,
                &[
                    "java.lang.nosuchfieldexception: ucp",
                    "does not export",
                    "nashornscriptenginefactory",
                    "lambdametafactory",
                    "defineclass",
                ],
            ) {
                evidence.push(line);
            }
        }
        if details.is_empty() {
            return;
        }
        self.add_finding(
            "java_version",
            "Java 版本不兼容",
            &details.join("\n"),
            "确认游戏版本和加载器所需的 Java 版本（例如较新的 Minecraft 需要 Java 21，旧版本可能只能用 Java 8/17），在实例设置中改用对应的 64 位 Java。",
            "confirmed",
            evidence,
        );
    }

    fn detect_native_crash(&mut self, hs_err: &str, hs_path: Option<&Path>) {
        if hs_err.trim().is_empty() {
            return;
        }
        let lower = hs_err.to_lowercase();
        let access = lower.contains("exception_access_violation");
        let mut frame = String::new();
        if let Some(position) = hs_err.find("Problematic frame:") {
            let after = &hs_err[position..];
            let mut lines = after.lines();
            lines.next();
            if let Some(line) = lines.next() {
                frame = line.trim().trim_start_matches('#').trim().to_string();
            }
        }
        let driver_like = [
            "nvoglv", "atio", "amdvlk", "ig7icd", "ig9icd", "ig11", "opengl32", "vulkan",
        ]
        .iter()
        .any(|name| lower.contains(name));
        let title = if driver_like {
            "显卡驱动或图形库导致 JVM 原生崩溃"
        } else if access {
            "JVM 发生原生崩溃（访问违例）"
        } else {
            "JVM 发生原生崩溃"
        };
        let mut detail = String::from(
            "Java 虚拟机生成了 hs_err 崩溃日志。这属于 JVM 或本地库级别的崩溃，不是普通的 Java 异常。",
        );
        if access {
            detail.push_str(" 错误类型为 EXCEPTION_ACCESS_VIOLATION。");
        }
        if !frame.is_empty() {
            detail.push_str(&format!(" 问题帧：{}。", frame));
        }
        let mut evidence = Vec::new();
        if let Some(line) = hs_err.lines().find(|line| {
            line.to_lowercase().contains("exception_access_violation")
                || line.contains("Problematic frame")
        }) {
            evidence.push(neorf_shorten(line.trim(), NEORF_MAX_EVIDENCE_CHARS));
        }
        if !frame.is_empty() {
            evidence.push(neorf_shorten(&frame, NEORF_MAX_EVIDENCE_CHARS));
        }
        if let Some(path) = hs_path {
            evidence.push(path.display().to_string());
        }
        self.add_finding(
            "native_crash",
            title,
            &detail,
            "更新或回退显卡驱动，暂时关闭光影、渲染优化模组或覆盖层后重试；保留 hs_err 日志供进一步排查。",
            "confirmed",
            evidence,
        );
    }

    fn detect_graphics(&mut self, text: &str, lower: &str) {
        let bad = lower.contains("glfw error")
            || lower.contains("failed to create opengl context")
            || lower.contains("opengl context creation failed")
            || lower.contains("pixel format not accelerated")
            || (lower.contains("wgl:") && lower.contains("failed"));
        if !bad {
            return;
        }
        let evidence = neorf_line_containing_any(
            text,
            &[
                "glfw error",
                "failed to create opengl context",
                "opengl context creation failed",
                "pixel format not accelerated",
                "wgl:",
            ],
        );
        self.add_finding(
            "graphics_driver",
            "图形驱动或 OpenGL 初始化失败",
            "游戏在创建图形上下文时报告错误，可能与显卡驱动、远程桌面或 OpenGL 支持情况有关。",
            "更新或回退显卡驱动，确认没有强制使用不支持的 OpenGL 版本，并尝试关闭光影后重试。",
            "likely",
            evidence.into_iter().collect(),
        );
    }

    fn detect_class_errors(&mut self, text: &str, lower: &str) {
        if self.has_any(&[
            "out_of_memory",
            "java_version",
            "native_crash",
            "graphics_driver",
        ]) {
            return;
        }
        let needles = [
            "nosuchmethoderror",
            "noclassdeffounderror",
            "classnotfoundexception",
            "nosuchfielderror",
            "incompatibleclasschangeerror",
            "illegalaccesserror",
        ];
        let Some(evidence) = neorf_line_containing_any(text, &needles) else {
            return;
        };
        if !needles.iter().any(|needle| lower.contains(needle)) {
            return;
        }
        self.add_finding(
            "class_error",
            "类缺失或模组版本不兼容",
            "崩溃堆栈包含类或方法缺失、访问错误，常见原因是模组版本与当前游戏、加载器或其他模组不匹配。",
            "尝试更新或移除最近添加的模组，确认前置模组齐全；如果只有一个模组报错，先回退到上一版本。",
            "likely",
            vec![evidence],
        );
    }

    fn stack_suspects(&self, text: &str) -> Vec<(usize, String)> {
        let candidates = neorf_stack_classes(text);
        if candidates.is_empty() || self.mods.is_empty() {
            return Vec::new();
        }
        let limited: Vec<String> = candidates.into_iter().take(80).collect();
        let wanted: HashMap<String, String> = limited
            .iter()
            .map(|class_name| {
                (
                    format!("{}.class", class_name.replace('.', "/")),
                    class_name.clone(),
                )
            })
            .collect();
        let mut class_to_mods: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, entry) in self.mods.iter().enumerate() {
            let Ok(file) = File::open(&entry.file_path) else {
                continue;
            };
            let Ok(mut zip) = ZipArchive::new(file) else {
                continue;
            };
            for candidate in 0..zip.len() {
                let Ok(archive_entry) = zip.by_index(candidate) else {
                    continue;
                };
                if let Some(class_name) = wanted.get(archive_entry.name()) {
                    class_to_mods
                        .entry(class_name.clone())
                        .or_default()
                        .push(index);
                }
            }
        }
        let mut result = Vec::new();
        for class_name in &limited {
            if let Some(indices) = class_to_mods.get(class_name) {
                for index in indices {
                    if !result.iter().any(|(existing, _)| existing == index) {
                        result.push((*index, class_name.clone()));
                    }
                }
            }
        }
        result
    }

    fn run(&mut self, text: &str, crash_report: &str, hs_err: &str, hs_path: Option<&Path>) {
        let lower = text.to_lowercase();
        self.detect_old_fabric_resolution(text);
        self.detect_forge_dependencies(text);
        self.detect_modern_fabric_resolution(text);
        self.detect_duplicates(text);
        self.detect_mod_resolution_fallback(text);
        self.detect_loader_crashes(text);
        self.detect_entrypoint_failures(text);
        self.detect_mixin_failures(text);
        self.detect_memory(text, &lower);
        self.detect_java_version(text, &lower);
        self.detect_native_crash(hs_err, hs_path);
        self.detect_graphics(text, &lower);
        self.detect_class_errors(text, &lower);
        self.detect_suspected_mods_block(crash_report);
        let allow_stack = !self.explicit_mod
            && self.findings.iter().all(|finding| {
                matches!(
                    finding.kind.as_str(),
                    "class_error" | "mixin_failure" | "mod_warning" | "suspected_mods"
                )
            });
        if allow_stack {
            let scanned: Vec<(usize, String)> =
                self.stack_suspects(text).into_iter().take(8).collect();
            let mut matches = Vec::new();
            for (index, class_name) in &scanned {
                let reason = format!("崩溃堆栈中的类 {} 来自此模组文件", class_name);
                self.add_mod_index(*index, "suspected", &reason);
                matches.push(self.label(&self.mods[*index].id));
            }
            if !matches.is_empty() && self.findings.is_empty() {
                self.add_finding(
                    "stack_suspect",
                    "堆栈指向的可能模组",
                    &format!(
                        "没有命中明确的加载器错误规则，但崩溃堆栈中出现了这些模组的类：{}。",
                        matches.join("、")
                    ),
                    "这是根据堆栈得到的低置信度线索。建议先备份存档，再逐个禁用这些模组验证。",
                    "suspected",
                    Vec::new(),
                );
            }
        }
        if self.findings.is_empty() {
            self.add_finding(
                "unknown",
                "未找到明确的崩溃原因",
                "日志中没有命中已知的崩溃特征，堆栈也没有匹配到本地模组文件。",
                "请查看完整日志和崩溃报告，重点检查最近更新的模组、加载器版本、Java 版本和内存设置。",
                "suspected",
                Vec::new(),
            );
        }
    }

    fn finish_suspects(&mut self) -> Vec<NeoRFCrashSuspect> {
        self.suspects.sort_by(|left, right| {
            right
                .rank
                .cmp(&left.rank)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        self.suspects
            .drain(..)
            .map(|item| NeoRFCrashSuspect {
                name: item.name,
                mod_id: item.mod_id,
                version: item.version,
                file_name: item.file_name,
                file_path: item.file_path,
                confidence: neorf_confidence_of(item.rank).to_string(),
                reasons: item.reasons,
            })
            .collect()
    }
}

pub(crate) fn neorf_analyze(
    log_path: &str,
    exit_code: Option<i32>,
    pid: Option<u32>,
) -> Result<NeoRFCrashAnalysis, String> {
    let log_path = PathBuf::from(log_path.trim());
    let metadata = fs::metadata(&log_path).map_err(|error| format!("无法读取游戏日志：{error}"))?;
    if !metadata.is_file() {
        return Err("游戏日志路径不是文件".to_string());
    }
    let started = metadata
        .created()
        .or_else(|_| metadata.modified())
        .map_err(|error| format!("无法读取游戏日志时间：{error}"))?;
    let cutoff = started
        .checked_sub(Duration::from_secs(3))
        .unwrap_or(UNIX_EPOCH);
    let session_log = neorf_read_text_bounded(&log_path, NEORF_MAX_TEXT_BYTES)
        .ok_or_else(|| "读取游戏日志失败".to_string())?;
    let logs_dir = log_path
        .parent()
        .ok_or_else(|| "游戏日志路径无效".to_string())?;
    let game_dir = logs_dir
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| logs_dir.to_path_buf());
    let mut sources = vec![NeoRFCrashSource {
        kind: "session_log".to_string(),
        path: log_path.display().to_string(),
    }];
    let latest_path = logs_dir.join("latest.log");
    let mut latest_log = String::new();
    if latest_path != log_path {
        let fresh = fs::metadata(&latest_path)
            .and_then(|meta| meta.modified())
            .map(|modified| modified >= cutoff)
            .unwrap_or(false);
        if fresh && let Some(text) = neorf_read_text_bounded(&latest_path, NEORF_MAX_TEXT_BYTES) {
            latest_log = text;
            sources.push(NeoRFCrashSource {
                kind: "latest_log".to_string(),
                path: latest_path.display().to_string(),
            });
        }
    }
    let mut crash_path: Option<PathBuf> = None;
    for candidate in neorf_fresh_crash_reports(&session_log)
        .into_iter()
        .chain(neorf_fresh_crash_reports(&latest_log))
    {
        if candidate.is_file() {
            crash_path = Some(candidate);
            break;
        }
    }
    if crash_path.is_none() {
        crash_path = neorf_newest_fresh_file(&game_dir.join("crash-reports"), cutoff, |name| {
            let lower = name.to_lowercase();
            lower.ends_with(".txt") || lower.ends_with(".log")
        });
    }
    let crash_report = if let Some(path) = &crash_path {
        let text = neorf_read_text_bounded(path, NEORF_MAX_TEXT_BYTES).unwrap_or_default();
        sources.push(NeoRFCrashSource {
            kind: "crash_report".to_string(),
            path: path.display().to_string(),
        });
        text
    } else {
        String::new()
    };
    let hs_path = neorf_find_hs_err(&game_dir, cutoff, pid);
    let hs_err = if let Some(path) = &hs_path {
        let text = neorf_read_text_bounded(path, NEORF_MAX_TEXT_BYTES).unwrap_or_default();
        sources.push(NeoRFCrashSource {
            kind: "hs_err".to_string(),
            path: path.display().to_string(),
        });
        text
    } else {
        String::new()
    };
    let mods = neorf_scan_mods(&game_dir);
    let combined = neorf_without_chat_lines(&format!(
        "{}\n{}\n{}\n{}",
        session_log, latest_log, crash_report, hs_err
    ));
    let mut analyzer = NeoRFAnalyzer::new(&mods);
    analyzer.run(&combined, &crash_report, &hs_err, hs_path.as_deref());
    let mut findings = std::mem::take(&mut analyzer.findings);
    findings.sort_by_key(|finding| match finding.kind.as_str() {
        "mod_conflict" | "missing_mod" | "duplicate_mods" | "mod_crash" | "mod_entrypoint"
        | "mod_init" => 0,
        "mod_dependency" | "minecraft_version" | "java_version" | "mod_resolution" => 1,
        "mixin_failure" | "suspected_mods" => 2,
        "out_of_memory" | "native_crash" | "graphics_driver" | "class_error" => 3,
        "stack_suspect" | "mod_warning" => 4,
        _ => 5,
    });
    let suspects = analyzer.finish_suspects();
    let summary = match findings.first() {
        None => "未找到明确的崩溃原因".to_string(),
        Some(first) if findings.len() == 1 => first.title.clone(),
        Some(first) => format!("{} 等 {} 项问题", first.title, findings.len()),
    };
    Ok(NeoRFCrashAnalysis {
        exit_code,
        summary,
        findings,
        suspects,
        sources,
        installed_mod_count: mods.len() as u32,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU64, Ordering};
    use zip::ZipWriter;
    use zip::write::SimpleFileOptions;

    static NEORF_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn temp_root(label: &str) -> PathBuf {
        let sequence = NEORF_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "neorf-crash-{}-{}-{}",
            label,
            std::process::id(),
            sequence
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(path.join("logs")).unwrap();
        path
    }

    fn write_log(root: &Path, text: &str) -> PathBuf {
        let path = root.join("logs").join("neorf-1-1.log");
        fs::write(&path, text).unwrap();
        path
    }

    fn run(_root: &Path, log: &Path, pid: Option<u32>) -> NeoRFCrashAnalysis {
        neorf_analyze(&log.to_string_lossy(), Some(1), pid).unwrap()
    }

    fn write_jar(
        root: &Path,
        file_name: &str,
        metadata_name: &str,
        metadata: &str,
        classes: &[&str],
    ) {
        let mods = root.join("mods");
        fs::create_dir_all(&mods).unwrap();
        let file = File::create(mods.join(file_name)).unwrap();
        let mut writer = ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        writer.start_file(metadata_name, options).unwrap();
        writer.write_all(metadata.as_bytes()).unwrap();
        for class_name in classes {
            writer
                .start_file(format!("{}.class", class_name.replace('.', "/")), options)
                .unwrap();
            writer.write_all(b"class").unwrap();
        }
        writer.finish().unwrap();
    }

    fn fabric_jar(root: &Path, file_name: &str, id: &str, name: &str, version: &str) {
        let metadata = format!(
            r#"{{"schemaVersion":1,"id":"{}","name":"{}","version":"{}"}}"#,
            id, name, version
        );
        write_jar(
            root,
            file_name,
            "fabric.mod.json",
            &metadata,
            &[&format!("com.example.{}", id.replace('-', "_"))],
        );
    }

    #[test]
    fn fabric_conflict_names_both_mods() {
        let root = temp_root("conflict");
        fabric_jar(&root, "phosphor.jar", "phosphor", "Phosphor", "0.8.1");
        fabric_jar(&root, "starlight.jar", "starlight", "Starlight", "1.0.0");
        let log = write_log(
            &root,
            "[18:27:37] [main/FATAL]: A critical error occurred\nnet.fabricmc.loader.discovery.ModResolutionException: Found conflicting mods: phosphor conflicts with {starlight @ [*]}\n\tat net.fabricmc.loader.discovery.ModResolver.findCompatibleSet(ModResolver.java:219)\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "mod_conflict")
            .unwrap();
        assert!(finding.detail.contains("Phosphor"));
        assert!(finding.detail.contains("Starlight"));
        assert_eq!(finding.confidence, "confirmed");
        assert_eq!(result.suspects.len(), 2);
        assert!(
            result
                .suspects
                .iter()
                .all(|item| item.confidence == "confirmed")
        );
        assert!(
            result
                .suspects
                .iter()
                .any(|item| item.file_name == "phosphor.jar")
        );
        assert!(
            result
                .suspects
                .iter()
                .any(|item| item.file_name == "starlight.jar")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn old_fabric_missing_dependency_is_explained() {
        let root = temp_root("missing");
        let log = write_log(
            &root,
            "[16:18:55] [main/FATAL]: A critical error occurred\nnet.fabricmc.loader.discovery.ModResolutionException: Could not find required mod: pca requires {fabric @ [>=0.39.2]}\n\tat net.fabricmc.loader.discovery.ModResolver.findCompatibleSet(ModResolver.java:198)\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "missing_mod")
            .unwrap();
        assert!(finding.detail.contains("pca"));
        assert!(finding.detail.contains("fabric"));
        assert!(finding.detail.contains(">=0.39.2"));
        let requester = result
            .suspects
            .iter()
            .find(|item| item.mod_id == "pca")
            .unwrap();
        let missing = result
            .suspects
            .iter()
            .find(|item| item.mod_id == "fabric")
            .unwrap();
        assert_eq!(requester.confidence, "confirmed");
        assert_eq!(missing.confidence, "confirmed");
        assert!(missing.file_name.is_empty());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn old_fabric_minecraft_version_requirement_is_not_reported_as_missing_mod() {
        let root = temp_root("minecraft");
        let log = write_log(
            &root,
            "net.fabricmc.loader.discovery.ModResolutionException: Could not find required mod: fabric requires {minecraft @ [~1.16.2-alpha.20.28.a]}\n",
        );
        let result = run(&root, &log, None);
        assert!(
            result
                .findings
                .iter()
                .any(|item| item.kind == "minecraft_version")
        );
        assert!(
            !result
                .findings
                .iter()
                .any(|item| item.kind == "missing_mod")
        );
        assert!(
            result
                .suspects
                .iter()
                .all(|item| item.mod_id != "minecraft")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn modern_fabric_incompatible_report_extracts_chinese_mod_names() {
        let root = temp_root("modern");
        let log = write_log(
            &root,
            "[01:27:17] [main/ERROR]: Incompatible mods found!\nnet.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\n确定了一种可能的解决方法，这样做可能会解决你的问题：\n\t - 安装 fabric-api，任意版本。\n\t - 安装 sodium，0.5.6 及以上版本。\n更多信息：\n\t - 模组 'Sodium Extra' (sodium-extra) 0.5.4+mc1.20.4-build.116 需要 fabric-api 的 任意版本，但没有安装它！\n\t - 模组 'Sodium Extra' (sodium-extra) 0.5.4+mc1.20.4-build.116 需要 sodium 的 0.5.6 及以上版本，但没有安装它！\n\tat net.fabricmc.loader.impl.FormattedException.ofLocalized(FormattedException.java:51)\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "mod_dependency")
            .unwrap();
        assert!(finding.detail.contains("Sodium Extra"));
        assert!(finding.detail.contains("没有安装"));
        let suspect = result
            .suspects
            .iter()
            .find(|item| item.mod_id == "sodium-extra");
        if suspect.is_none() {
            let names: Vec<_> = result
                .suspects
                .iter()
                .map(|item| item.mod_id.clone())
                .collect();
            let details: Vec<_> = result
                .findings
                .iter()
                .map(|item| item.detail.clone())
                .collect();
            panic!("missing suspect sodium-extra: {:?} {:?}", names, details);
        }
        assert_eq!(suspect.unwrap().name, "Sodium Extra");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn forge_missing_dependency_records_both_mods() {
        let root = temp_root("forge-missing");
        let log = write_log(
            &root,
            "[08:45:14] [main/ERROR]: Missing or unsupported mandatory dependencies:\n\tMod ID: 'vampirism', Requested by: 'werewolves', Expected range: '[1.9.0-beta.1,)', Actual version: '[MISSING]'\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "mod_dependency")
            .unwrap();
        assert!(finding.detail.contains("werewolves"));
        assert!(finding.detail.contains("vampirism"));
        assert!(finding.detail.contains("[1.9.0-beta.1,)"));
        assert!(
            result
                .suspects
                .iter()
                .any(|item| item.mod_id == "werewolves")
        );
        assert!(
            result
                .suspects
                .iter()
                .any(|item| item.mod_id == "vampirism")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn forge_duplicate_mods_lists_conflicting_files() {
        let root = temp_root("duplicate");
        fabric_jar(&root, "first.jar", "jei", "First", "1.0");
        fabric_jar(&root, "second.jar", "other", "Other", "1.0");
        let log = write_log(
            &root,
            "[10:41:21] [main/ERROR]: Found duplicate mods:\n\tMod ID: 'jei' from mod files: REIPluginCompatibilities-forge-12.0.93.jar, jei-1.20.1-forge-15.2.0.27.jar\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "duplicate_mods")
            .unwrap();
        assert!(finding.detail.contains("jei"));
        assert!(
            finding
                .detail
                .contains("REIPluginCompatibilities-forge-12.0.93.jar")
        );
        assert!(finding.detail.contains("jei-1.20.1-forge-15.2.0.27.jar"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn mixin_failure_points_to_the_named_mod() {
        let root = temp_root("mixin");
        fabric_jar(
            &root,
            "enhancedblockentities.jar",
            "enhancedblockentities",
            "Enhanced Block Entities",
            "0.9",
        );
        let log = write_log(
            &root,
            "[12:16:24] [Render thread/ERROR]: Mixin apply for mod enhancedblockentities failed #enhancedblockentities:enhancedblockentities.mixins.json:BuiltinModelItemRendererMixin\norg.spongepowered.asm.mixin.transformer.throwables.InvalidMixinException: Unexpecteded ClassMetadataNotFoundException\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "mixin_failure")
            .unwrap();
        assert!(finding.detail.contains("Enhanced Block Entities"));
        let suspect = result
            .suspects
            .iter()
            .find(|item| item.mod_id == "enhancedblockentities")
            .unwrap();
        assert_eq!(suspect.file_name, "enhancedblockentities.jar");
        assert_eq!(suspect.confidence, "likely");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn loader_crash_uses_installed_mod_metadata() {
        let root = temp_root("loader-crash");
        let toml_text = "modLoader=\"javafml\"\nloaderVersion=\"[47,)\"\n[[mods]]\nmodId=\"jei\"\nversion=\"15.2.0.27\"\ndisplayName=\"Just Enough Items\"\n";
        write_jar(&root, "jei.jar", "META-INF/mods.toml", toml_text, &[]);
        let log = write_log(
            &root,
            "net.minecraftforge.fml.common.LoaderExceptionModCrash: Caught exception from Just Enough Items (jei)\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "mod_crash")
            .unwrap();
        assert!(finding.detail.contains("Just Enough Items"));
        let suspect = result
            .suspects
            .iter()
            .find(|item| item.mod_id == "jei")
            .unwrap();
        assert_eq!(suspect.file_name, "jei.jar");
        assert_eq!(suspect.version, "15.2.0.27");
        assert_eq!(suspect.confidence, "confirmed");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn memory_heap_and_java_errors_are_classified() {
        let root = temp_root("environment");
        let log = write_log(
            &root,
            "java.lang.OutOfMemoryError: Java heap space\nCould not reserve enough space for 3571712KB object heap\n",
        );
        let memory = run(&root, &log, None);
        let finding = memory
            .findings
            .iter()
            .find(|item| item.kind == "out_of_memory")
            .unwrap();
        assert!(finding.detail.contains("最大堆内存"));
        assert!(finding.detail.contains("32 位 Java"));

        let java_log = write_log(
            &root,
            "java.lang.UnsupportedClassVersionError: net/minecraft/client/main/Main has been compiled by a more recent version of the Java Runtime (class file version 65.0), this version of the Java Runtime only recognizes class file versions up to 61.0\n",
        );
        let java = run(&root, &java_log, None);
        let finding = java
            .findings
            .iter()
            .find(|item| item.kind == "java_version")
            .unwrap();
        assert!(finding.detail.contains("Java 21"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn hs_err_native_crash_is_recognized() {
        let root = temp_root("hs-err");
        let log = write_log(&root, "some output\n");
        let hs = root.join("hs_err_pid4242.log");
        fs::write(
            &hs,
            "#\n# A fatal error has been detected by the Java Runtime Environment:\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ffb1234, pid=4242, tid=1\n#\n# Problematic frame:\n# C  [nvoglv64.dll+0x1234]\n#\n",
        )
        .unwrap();
        let result = run(&root, &log, Some(4242));
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "native_crash")
            .unwrap();
        assert!(finding.title.contains("显卡驱动"));
        assert!(finding.detail.contains("nvoglv64.dll"));
        assert!(result.sources.iter().any(|source| source.kind == "hs_err"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn fresh_crash_report_is_read_and_stale_report_is_ignored() {
        let root = temp_root("crash-report");
        let reports = root.join("crash-reports");
        fs::create_dir_all(&reports).unwrap();
        let old = reports.join("crash-old.txt");
        fs::write(&old, "java.lang.OutOfMemoryError: old data").unwrap();
        let old_file = File::options().write(true).open(&old).unwrap();
        old_file
            .set_modified(SystemTime::now() - Duration::from_secs(3600))
            .unwrap();
        drop(old_file);
        let log = write_log(&root, "game still running\n");
        let before = run(&root, &log, None);
        assert!(before.findings.iter().any(|item| item.kind == "unknown"));
        let fresh = reports.join("crash-fresh.txt");
        fs::write(&fresh, "java.lang.OutOfMemoryError: fresh data").unwrap();
        let after = run(&root, &log, None);
        assert!(
            after
                .findings
                .iter()
                .any(|item| item.kind == "out_of_memory")
        );
        assert!(
            after
                .sources
                .iter()
                .any(|source| source.kind == "crash_report")
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn stack_frame_is_mapped_to_mod_jar() {
        let root = temp_root("stack");
        let metadata =
            r#"{"schemaVersion":1,"id":"examplemod","name":"Example Mod","version":"1.2.3"}"#;
        write_jar(
            &root,
            "examplemod.jar",
            "fabric.mod.json",
            metadata,
            &["com.example.ExampleMod"],
        );
        let log = write_log(
            &root,
            "[12:00:00] [main/FATAL]: boom\njava.lang.RuntimeException: boom\n\tat com.example.ExampleMod.onInitialize(ExampleMod.java:14)\n\tat net.fabricmc.loader.impl.Foo.bar(Foo.java:1)\n",
        );
        let result = run(&root, &log, None);
        let finding = result
            .findings
            .iter()
            .find(|item| item.kind == "stack_suspect")
            .unwrap();
        assert!(finding.detail.contains("Example Mod"));
        let suspect = result
            .suspects
            .iter()
            .find(|item| item.mod_id == "examplemod")
            .unwrap();
        assert_eq!(suspect.name, "Example Mod");
        assert_eq!(suspect.version, "1.2.3");
        assert_eq!(suspect.file_name, "examplemod.jar");
        assert_eq!(suspect.confidence, "suspected");
        assert!(
            suspect
                .reasons
                .iter()
                .any(|reason| reason.contains("com.example.ExampleMod"))
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn crash_report_path_in_log_is_used() {
        let root = temp_root("explicit-report");
        let custom = root.join("elsewhere");
        fs::create_dir_all(&custom).unwrap();
        let report = custom.join("crash-custom.txt");
        fs::write(&report, "java.lang.OutOfMemoryError: custom").unwrap();
        let log = write_log(
            &root,
            &format!(
                "[12:00:00] [main/ERROR]: This crash report has been saved to: {}\n",
                report.display()
            ),
        );
        let result = run(&root, &log, None);
        assert!(
            result
                .findings
                .iter()
                .any(|item| item.kind == "out_of_memory")
        );
        assert!(result.sources.iter().any(|source| {
            source.kind == "crash_report" && source.path == report.display().to_string()
        }));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn chat_lines_do_not_trigger_crash_rules() {
        let root = temp_root("chat");
        let log = write_log(
            &root,
            "[12:00:00] [Render thread/INFO]: [CHAT] java.lang.OutOfMemoryError: just a message\n[12:00:01] [Render thread/INFO]: [CHAT] ModResolutionException: Found conflicting mods: a conflicts with b\n",
        );
        let result = run(&root, &log, None);
        assert!(result.findings.iter().any(|item| item.kind == "unknown"));
        assert!(
            !result
                .findings
                .iter()
                .any(|item| item.kind == "out_of_memory")
        );
        assert!(
            !result
                .findings
                .iter()
                .any(|item| item.kind == "mod_conflict")
        );
        let _ = fs::remove_dir_all(root);
    }
}
