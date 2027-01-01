use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

const NEORF_DATA: &str = include_str!("../../data/mod_aliases.jsonl");

#[derive(Deserialize)]
struct NeoRFAliasRecord {
    slug: String,
    #[serde(default)]
    main: String,
    #[serde(default)]
    names: Vec<String>,
    #[serde(default)]
    english: Vec<String>,
}

struct NeoRFAliasEntry {
    slug: String,
    main: Option<String>,
    names: Vec<String>,
    english: Vec<String>,
}

struct NeoRFAliasIndex {
    entries: Vec<NeoRFAliasEntry>,
    by_slug: HashMap<String, usize>,
}

#[derive(Debug, Clone)]
pub(crate) struct NeoRFAliasHit {
    pub slug: String,
    pub relevance: f32,
    pub english: Vec<String>,
}

static NEORF_INDEX: OnceLock<NeoRFAliasIndex> = OnceLock::new();

pub(crate) fn neorf_contains_han(value: &str) -> bool {
    value.chars().any(neorf_is_han)
}

fn neorf_is_han(value: char) -> bool {
    matches!(
        value,
        '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}'
    )
}

fn neorf_normalize(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|value| value.is_alphanumeric())
        .collect()
}

fn neorf_lcs_length(left: &[char], right: &[char]) -> usize {
    let mut previous = vec![0usize; right.len() + 1];
    let mut current = vec![0usize; right.len() + 1];
    for left_char in left {
        for (index, right_char) in right.iter().enumerate() {
            current[index + 1] = if left_char == right_char {
                previous[index] + 1
            } else {
                previous[index + 1].max(current[index])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

fn neorf_score_alias(query: &str, query_chars: &[char], alias: &str) -> Option<f32> {
    let candidate = neorf_normalize(alias);
    if candidate.is_empty() {
        return None;
    }
    if candidate == query {
        return Some(1.0);
    }
    let candidate_chars: Vec<char> = candidate.chars().collect();
    let query_len = query_chars.len();
    let candidate_len = candidate_chars.len();
    if candidate.contains(query) {
        return Some(0.8 + 0.15 * query_len as f32 / candidate_len as f32);
    }
    if query.contains(&candidate) {
        return Some(0.62 + 0.23 * candidate_len as f32 / query_len as f32);
    }
    let common = neorf_lcs_length(query_chars, &candidate_chars);
    let minimum = if query_len <= 3 {
        query_len.div_ceil(2)
    } else {
        query_len.saturating_sub(2).max(2)
    };
    if common == 0 || common < minimum {
        return None;
    }
    let coverage = common as f32 / query_len as f32;
    let target = common as f32 / candidate_len as f32;
    Some(0.55 * coverage + 0.2 * target)
}

fn neorf_index() -> &'static NeoRFAliasIndex {
    NEORF_INDEX.get_or_init(|| {
        let mut entries = Vec::new();
        let mut by_slug = HashMap::new();
        for line in NEORF_DATA.lines() {
            let Ok(record) = serde_json::from_str::<NeoRFAliasRecord>(line) else {
                continue;
            };
            let mut names = Vec::new();
            for name in record.names {
                let normalized = neorf_normalize(&name);
                if !normalized.is_empty() && !names.contains(&normalized) {
                    names.push(normalized);
                }
            }
            if names.is_empty() {
                continue;
            }
            let main = (!record.main.is_empty() && neorf_contains_han(&record.main))
                .then_some(record.main);
            let position = entries.len();
            by_slug.entry(record.slug.clone()).or_insert(position);
            entries.push(NeoRFAliasEntry {
                slug: record.slug,
                main,
                names,
                english: record.english,
            });
        }
        NeoRFAliasIndex { entries, by_slug }
    })
}

pub(crate) fn neorf_search(query: &str, limit: usize) -> Vec<NeoRFAliasHit> {
    let normalized = neorf_normalize(query);
    if normalized.is_empty() || limit == 0 {
        return Vec::new();
    }
    let query_chars: Vec<char> = normalized.chars().collect();
    let mut matches = Vec::new();
    for entry in &neorf_index().entries {
        let mut best: Option<f32> = None;
        for name in &entry.names {
            if let Some(score) = neorf_score_alias(&normalized, &query_chars, name)
                && best.is_none_or(|current| score > current)
            {
                best = Some(score);
            }
        }
        if let Some(relevance) = best {
            matches.push(NeoRFAliasHit {
                slug: entry.slug.clone(),
                relevance,
                english: entry.english.clone(),
            });
        }
    }
    matches.sort_by(|left, right| {
        right
            .relevance
            .total_cmp(&left.relevance)
            .then_with(|| left.slug.cmp(&right.slug))
    });
    matches.truncate(limit);
    matches
}

pub(crate) fn neorf_localized_title(slug: &str) -> Option<String> {
    let index = neorf_index();
    let position = *index.by_slug.get(slug)?;
    index.entries[position].main.clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_alias_matches_related_projects() {
        let hits = neorf_search("输入法", 20);
        let slugs: Vec<&str> = hits.iter().map(|hit| hit.slug.as_str()).collect();
        assert!(slugs.contains(&"contingameime"));
        assert!(slugs.contains(&"imblocker"));
        assert!(slugs.contains(&"imblocker-original"));
        assert_eq!(
            neorf_localized_title("contingameime").as_deref(),
            Some("游戏内输入法续更版")
        );
        assert_eq!(neorf_localized_title("sodium").as_deref(), Some("钠"));
        assert_eq!(neorf_localized_title("not-a-real-project"), None);
    }

    #[test]
    fn alias_search_handles_spacing_and_fuzzy_input() {
        assert!(!neorf_search("  输 入 法  ", 20).is_empty());
        assert!(
            neorf_search("输入发", 100)
                .iter()
                .any(|hit| hit.slug == "contingameime")
        );
        assert!(neorf_search("龘靐齉爩", 20).is_empty());
    }

    #[test]
    fn alias_coverage_is_loaded_once() {
        let first = neorf_search("钠", 5).len();
        let second = neorf_search("钠", 5).len();
        assert!(first > 0);
        assert_eq!(first, second);
    }
}
