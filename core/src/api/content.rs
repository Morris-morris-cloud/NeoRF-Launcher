use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use crate::network::{NeoRFDownloadItem, NeoRFDownloader, NeoRFHttpClient};
use flutter_rust_bridge::frb;
use serde::{Deserialize, Serialize};
use url::Url;
use zip::ZipArchive;

use super::types::NeoRFLaunchEventView;
use crate::frb_generated::StreamSink;
use crate::neorf::chinese_aliases;

const NEORF_API_ROOT: &str = "https://api.modrinth.com/v2";
const NEORF_CURSEFORGE_API_ROOT: &str = "https://mod.mcimirror.top/curseforge";
const NEORF_MAX_PACK_FILES: usize = 4000;
const NEORF_MAX_OVERRIDE_BYTES: u64 = 512 * 1024 * 1024;

type NeoRFContentEventSink = Arc<dyn Fn(NeoRFLaunchEventView) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NeoRFContentKind {
    Mod,
    Modpack,
    Shader,
    ResourcePack,
}

impl NeoRFContentKind {
    fn api_name(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Modpack => "modpack",
            Self::Shader => "shader",
            Self::ResourcePack => "resourcepack",
        }
    }

    fn folder(self) -> &'static str {
        match self {
            Self::Mod => "mods",
            Self::Modpack => "modpacks",
            Self::Shader => "shaderpacks",
            Self::ResourcePack => "resourcepacks",
        }
    }

    fn curseforge_class_id(self) -> u32 {
        match self {
            Self::Mod => 6,
            Self::Modpack => 4471,
            Self::Shader => 6552,
            Self::ResourcePack => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NeoRFContentSource {
    Modrinth,
    CurseForge,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFContentProject {
    pub id: String,
    pub source: NeoRFContentSource,
    pub slug: String,
    pub title: String,
    pub localized_title: Option<String>,
    pub description: String,
    pub author: String,
    pub project_type: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub follows: u64,
    pub categories: Vec<String>,
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFContentSearchPage {
    pub hits: Vec<NeoRFContentProject>,
    pub total_hits: u64,
    pub offset: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFContentDownloadFile {
    pub filename: String,
    pub url: String,
    pub sha1: Option<String>,
    pub sha512: Option<String>,
    pub size: Option<u64>,
    pub primary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFContentDependency {
    pub version_id: Option<String>,
    pub project_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFContentVersionInfo {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub version_number: String,
    pub version_type: String,
    pub game_versions: Vec<String>,
    pub loaders: Vec<String>,
    pub downloads: u64,
    pub date_published: String,
    pub files: Vec<NeoRFContentDownloadFile>,
    pub dependencies: Vec<NeoRFContentDependency>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFContentInstallRequest {
    pub root: String,
    pub instance: Option<String>,
    pub project_id: String,
    pub version_id: String,
    pub kind: NeoRFContentKind,
    pub game_version: Option<String>,
    pub loader: Option<String>,
    pub download_concurrency: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeoRFContentInstallResult {
    pub project_id: String,
    pub version_id: String,
    pub title: String,
    pub installed_paths: Vec<String>,
    pub bytes: u64,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NeoRFContentStreamEvent {
    Event { event: NeoRFLaunchEventView },
    Completed { result: NeoRFContentInstallResult },
    Failed { message: String },
}

#[derive(Debug, Deserialize)]
struct NeoRFSearchResponse {
    hits: Vec<NeoRFSearchHit>,
    #[serde(default)]
    offset: u32,
    #[serde(default)]
    total_hits: u64,
}

#[derive(Debug, Deserialize)]
struct NeoRFSearchHit {
    project_id: String,
    project_type: String,
    slug: String,
    author: String,
    title: String,
    description: String,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    follows: u64,
    #[serde(default)]
    icon_url: Option<String>,
    #[serde(default)]
    versions: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawProject {
    id: String,
    slug: String,
    title: String,
    #[serde(default)]
    description: String,
    project_type: String,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    followers: u64,
    #[serde(default)]
    icon_url: Option<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawCompatibilityVersion {
    project_id: String,
    #[serde(default)]
    loaders: Vec<String>,
}

struct NeoRFSearchCandidate {
    project: NeoRFContentProject,
    loaders: HashSet<String>,
    local_relevance: f32,
    keyword_rank: Option<f32>,
}

impl From<NeoRFSearchHit> for NeoRFContentProject {
    fn from(hit: NeoRFSearchHit) -> Self {
        Self {
            id: hit.project_id,
            source: NeoRFContentSource::Modrinth,
            slug: hit.slug,
            title: hit.title,
            localized_title: None,
            description: hit.description,
            author: hit.author,
            project_type: hit.project_type,
            icon_url: hit.icon_url,
            downloads: hit.downloads,
            follows: hit.follows,
            categories: hit.categories,
            versions: hit.versions,
        }
    }
}

#[derive(Debug, Deserialize)]
struct NeoRFProjectInfo {
    id: String,
    title: String,
    project_type: String,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawVersion {
    id: String,
    project_id: String,
    name: String,
    version_number: String,
    version_type: String,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    date_published: String,
    #[serde(default)]
    files: Vec<NeoRFRawFile>,
    #[serde(default)]
    dependencies: Vec<NeoRFRawDependency>,
}

#[derive(Debug, Clone, Deserialize)]
struct NeoRFRawFile {
    url: String,
    filename: String,
    primary: bool,
    #[serde(default)]
    size: Option<u64>,
    #[serde(default)]
    hashes: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
struct NeoRFRawDependency {
    #[serde(default)]
    version_id: Option<String>,
    #[serde(default)]
    project_id: Option<String>,
    #[serde(default)]
    dependency_type: String,
}

impl From<NeoRFRawVersion> for NeoRFContentVersionInfo {
    fn from(version: NeoRFRawVersion) -> Self {
        Self {
            id: version.id,
            project_id: version.project_id,
            name: version.name,
            version_number: version.version_number,
            version_type: version.version_type,
            game_versions: version.game_versions,
            loaders: version.loaders,
            downloads: version.downloads,
            date_published: version.date_published,
            files: version
                .files
                .into_iter()
                .map(|file| NeoRFContentDownloadFile {
                    filename: file.filename,
                    url: file.url,
                    sha1: file.hashes.get("sha1").cloned(),
                    sha512: file.hashes.get("sha512").cloned(),
                    size: file.size,
                    primary: file.primary,
                })
                .collect(),
            dependencies: version
                .dependencies
                .into_iter()
                .map(|dependency| NeoRFContentDependency {
                    version_id: dependency.version_id,
                    project_id: dependency.project_id,
                    dependency_type: dependency.dependency_type,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
#[frb(ignore)]
struct NeoRFCurseForgePagination {
    #[serde(default)]
    total_count: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeCategory {
    id: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeLogo {
    #[serde(default)]
    thumbnail_url: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeAuthor {
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeFileIndex {
    #[serde(default)]
    game_version: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeMod {
    id: u64,
    #[serde(default)]
    name: String,
    #[serde(default)]
    slug: String,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    download_count: u64,
    #[serde(default)]
    favorite_count: u64,
    #[serde(default)]
    class_id: u32,
    #[serde(default)]
    categories: Vec<NeoRFCurseForgeCategory>,
    #[serde(default)]
    latest_files_indexes: Vec<NeoRFCurseForgeFileIndex>,
    #[serde(default)]
    logo: Option<NeoRFCurseForgeLogo>,
    #[serde(default)]
    authors: Vec<NeoRFCurseForgeAuthor>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeSearchResponse {
    #[serde(default)]
    data: Vec<NeoRFCurseForgeMod>,
    #[serde(default)]
    pagination: NeoRFCurseForgePagination,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeModResponse {
    data: NeoRFCurseForgeMod,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeHash {
    value: String,
    algo: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeDependency {
    #[serde(default)]
    mod_id: u64,
    #[serde(default)]
    relation_type: u32,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeFile {
    id: u64,
    mod_id: u64,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    file_name: String,
    #[serde(default)]
    release_type: u32,
    #[serde(default)]
    file_date: String,
    #[serde(default)]
    file_length: u64,
    #[serde(default)]
    download_count: u64,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    hashes: Vec<NeoRFCurseForgeHash>,
    #[serde(default)]
    dependencies: Vec<NeoRFCurseForgeDependency>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeFilesResponse {
    #[serde(default)]
    data: Vec<NeoRFCurseForgeFile>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFCurseForgeFileResponse {
    data: NeoRFCurseForgeFile,
}

fn neorf_curseforge_game_versions(values: &[String]) -> Vec<String> {
    values
        .iter()
        .filter(|value| {
            value
                .chars()
                .next()
                .is_some_and(|value| value.is_ascii_digit())
        })
        .cloned()
        .collect()
}

fn neorf_curseforge_loaders(values: &[String]) -> Vec<String> {
    let mut loaders = Vec::new();
    for value in values {
        let loader = match value.to_ascii_lowercase().as_str() {
            "forge" => "forge",
            "neoforge" => "neoforge",
            "fabric" => "fabric",
            "quilt" => "quilt",
            "liteloader" => "liteloader",
            "iris" => "iris",
            "optifine" => "optifine",
            _ => continue,
        };
        if !loaders.iter().any(|item| item == loader) {
            loaders.push(loader.to_owned());
        }
    }
    loaders
}

fn neorf_curseforge_version_type(release_type: u32) -> &'static str {
    match release_type {
        2 => "beta",
        3 => "alpha",
        _ => "release",
    }
}

fn neorf_curseforge_file_version(file: NeoRFCurseForgeFile) -> NeoRFContentVersionInfo {
    let loaders = neorf_curseforge_loaders(&file.game_versions);
    let game_versions = neorf_curseforge_game_versions(&file.game_versions);
    let name = if file.display_name.trim().is_empty() {
        file.file_name.clone()
    } else {
        file.display_name.clone()
    };
    let files = file
        .download_url
        .clone()
        .filter(|value| !value.trim().is_empty())
        .map(|url| NeoRFContentDownloadFile {
            filename: file.file_name.clone(),
            url,
            sha1: file
                .hashes
                .iter()
                .find(|hash| hash.algo == 1)
                .map(|hash| hash.value.clone()),
            sha512: None,
            size: Some(file.file_length),
            primary: true,
        })
        .into_iter()
        .collect();
    NeoRFContentVersionInfo {
        id: file.id.to_string(),
        project_id: file.mod_id.to_string(),
        name,
        version_number: file.file_name,
        version_type: neorf_curseforge_version_type(file.release_type).to_owned(),
        game_versions,
        loaders,
        downloads: file.download_count,
        date_published: file.file_date,
        files,
        dependencies: file
            .dependencies
            .into_iter()
            .map(|dependency| NeoRFContentDependency {
                version_id: None,
                project_id: (dependency.mod_id != 0).then(|| dependency.mod_id.to_string()),
                dependency_type: match dependency.relation_type {
                    3 => "required".to_owned(),
                    2 => "optional".to_owned(),
                    5 => "incompatible".to_owned(),
                    _ => "embedded".to_owned(),
                },
            })
            .collect(),
    }
}

fn neorf_curseforge_project(
    raw: NeoRFCurseForgeMod,
    kind: NeoRFContentKind,
) -> NeoRFContentProject {
    let mut versions = Vec::new();
    for version in raw.latest_files_indexes {
        let value = version.game_version;
        if !value.trim().is_empty() && !versions.contains(&value) {
            versions.push(value);
        }
    }
    let icon_url = raw.logo.and_then(|logo| logo.thumbnail_url.or(logo.url));
    NeoRFContentProject {
        id: raw.id.to_string(),
        source: NeoRFContentSource::CurseForge,
        slug: raw.slug,
        title: raw.name,
        localized_title: None,
        description: raw.summary,
        author: raw
            .authors
            .into_iter()
            .find(|author| !author.name.trim().is_empty())
            .map(|author| author.name)
            .unwrap_or_default(),
        project_type: kind.api_name().to_owned(),
        icon_url,
        downloads: raw.download_count,
        follows: raw.favorite_count,
        categories: raw
            .categories
            .into_iter()
            .map(|category| category.id.to_string())
            .collect(),
        versions,
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFPackIndex {
    format_version: u32,
    game: String,
    version_id: String,
    name: String,
    #[serde(default)]
    files: Vec<NeoRFPackFile>,
    #[serde(default)]
    dependencies: HashMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFPackFile {
    path: String,
    hashes: HashMap<String, String>,
    #[serde(default)]
    downloads: Vec<String>,
    file_size: u64,
    #[serde(default)]
    env: Option<NeoRFPackEnvironment>,
}

#[derive(Debug, Deserialize)]
struct NeoRFPackEnvironment {
    #[serde(default)]
    client: Option<String>,
}

fn neorf_api_url(path: &[&str]) -> Result<Url, String> {
    let mut url = Url::parse(NEORF_API_ROOT).map_err(|error| error.to_string())?;
    url.path_segments_mut()
        .map_err(|_| "Invalid API URL".to_owned())?
        .extend(path);
    Ok(url)
}

async fn neorf_get_json<T: serde::de::DeserializeOwned>(
    http: &NeoRFHttpClient,
    url: &Url,
) -> Result<T, String> {
    let response = http
        .get(url.as_str(), None)
        .await
        .map_err(|error| format!("无法连接 Modrinth：{error}"))?;
    if !response.is_success() {
        return Err(format!(
            "Modrinth 返回状态 {}：{}",
            response.status,
            response.body.chars().take(160).collect::<String>()
        ));
    }
    serde_json::from_str(&response.body).map_err(|error| format!("Modrinth 数据格式异常：{error}"))
}

fn neorf_modrinth_search_url(
    query: &str,
    kind: NeoRFContentKind,
    game_version: Option<&str>,
    loader: Option<&str>,
    category: Option<&str>,
    offset: u32,
    limit: u32,
) -> Result<Url, String> {
    let mut url = neorf_api_url(&["search"])?;
    let mut facets = vec![vec![format!("project_type:{}", kind.api_name())]];
    if let Some(version) = game_version.filter(|value| !value.trim().is_empty()) {
        facets.push(vec![format!("versions:{}", version.trim())]);
    }
    if matches!(kind, NeoRFContentKind::Mod | NeoRFContentKind::Modpack)
        && let Some(loader) = loader.filter(|value| !value.trim().is_empty())
    {
        facets.push(vec![format!(
            "categories:{}",
            loader.trim().to_ascii_lowercase()
        )]);
    }
    if let Some(category) = category.filter(|value| !value.trim().is_empty()) {
        facets.push(vec![format!("categories:{}", category.trim())]);
    }
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("query", query.trim());
        pairs.append_pair("limit", &limit.to_string());
        pairs.append_pair("offset", &offset.to_string());
        pairs.append_pair(
            "facets",
            &serde_json::to_string(&facets).map_err(|error| error.to_string())?,
        );
    }
    Ok(url)
}

async fn neorf_search_modrinth(
    http: &NeoRFHttpClient,
    query: &str,
    kind: NeoRFContentKind,
    game_version: Option<&str>,
    loader: Option<&str>,
    category: Option<&str>,
    offset: u32,
    limit: u32,
) -> Result<NeoRFContentSearchPage, String> {
    let url =
        neorf_modrinth_search_url(query, kind, game_version, loader, category, offset, limit)?;
    let response: NeoRFSearchResponse = neorf_get_json(http, &url).await?;
    Ok(NeoRFContentSearchPage {
        hits: response
            .hits
            .into_iter()
            .map(NeoRFContentProject::from)
            .collect(),
        total_hits: response.total_hits,
        offset: response.offset,
    })
}

pub async fn neorf_search_content(
    query: String,
    kind: NeoRFContentKind,
    game_version: Option<String>,
    loader: Option<String>,
    offset: u32,
) -> Result<NeoRFContentSearchPage, String> {
    neorf_search_content_ext(
        query,
        kind,
        game_version,
        loader,
        offset,
        NeoRFContentSource::Modrinth,
        None,
    )
    .await
}

#[derive(Default)]
#[frb(ignore)]
struct NeoRFContentCategoryFilter {
    curseforge: Option<u32>,
    modrinth: Option<String>,
    curseforge_disabled: bool,
    modrinth_disabled: bool,
}

fn neorf_parse_content_category(value: Option<&str>) -> NeoRFContentCategoryFilter {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return NeoRFContentCategoryFilter::default();
    };
    let (curseforge, modrinth) = value.split_once('/').unwrap_or(("", value));
    let curseforge = curseforge
        .trim()
        .parse::<u32>()
        .ok()
        .filter(|value| *value != 0);
    let modrinth = Some(modrinth.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_owned);
    NeoRFContentCategoryFilter {
        curseforge_disabled: curseforge.is_none(),
        modrinth_disabled: modrinth.is_none(),
        curseforge,
        modrinth,
    }
}

fn neorf_empty_content_page(offset: u32) -> NeoRFContentSearchPage {
    NeoRFContentSearchPage {
        hits: Vec::new(),
        total_hits: 0,
        offset,
    }
}

fn neorf_curseforge_url(path: &[&str]) -> Result<Url, String> {
    let mut url = Url::parse(NEORF_CURSEFORGE_API_ROOT).map_err(|error| error.to_string())?;
    url.path_segments_mut()
        .map_err(|_| "Invalid CurseForge API URL".to_owned())?
        .extend(path);
    Ok(url)
}

async fn neorf_curseforge_get_json<T: serde::de::DeserializeOwned>(
    http: &NeoRFHttpClient,
    url: &Url,
) -> Result<T, String> {
    let mut last_error = String::new();
    for attempt in 0..4 {
        match http.get(url.as_str(), None).await {
            Ok(response) if response.is_success() => {
                return serde_json::from_str(&response.body)
                    .map_err(|error| format!("CurseForge 数据格式异常：{error}"));
            }
            Ok(response) => {
                last_error = format!("CurseForge 镜像返回状态 {}", response.status);
                if response.status < 500 {
                    return Err(last_error);
                }
            }
            Err(_) => {
                last_error = "无法连接 CurseForge 镜像，请稍后重试".to_owned();
            }
        }
        if attempt < 3 {
            tokio::time::sleep(std::time::Duration::from_millis(250 << attempt)).await;
        }
    }
    Err(last_error)
}

fn neorf_curseforge_loader_id(loader: &str) -> Option<u32> {
    match loader.trim().to_ascii_lowercase().as_str() {
        "forge" => Some(1),
        "liteloader" => Some(2),
        "fabric" | "legacyfabric" => Some(4),
        "quilt" => Some(5),
        "neoforge" => Some(6),
        _ => None,
    }
}

fn neorf_curseforge_search_url(
    query: &str,
    kind: NeoRFContentKind,
    game_version: Option<&str>,
    loader: Option<&str>,
    category_id: Option<u32>,
    offset: u32,
    limit: u32,
) -> Result<Url, String> {
    let mut url = neorf_curseforge_url(&["v1", "mods", "search"])?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("gameId", "432");
        pairs.append_pair("classId", &kind.curseforge_class_id().to_string());
        pairs.append_pair("sortField", "2");
        pairs.append_pair("sortOrder", "desc");
        pairs.append_pair("pageSize", &limit.to_string());
        pairs.append_pair("index", &offset.to_string());
        if !query.trim().is_empty() {
            pairs.append_pair("searchFilter", query.trim());
        }
        if let Some(version) = game_version.filter(|value| !value.trim().is_empty()) {
            pairs.append_pair("gameVersion", version.trim());
        }
        if matches!(kind, NeoRFContentKind::Mod | NeoRFContentKind::Modpack)
            && let Some(loader) = loader.and_then(neorf_curseforge_loader_id)
        {
            pairs.append_pair("modLoaderType", &loader.to_string());
        }
        if let Some(category_id) = category_id {
            pairs.append_pair("categoryId", &category_id.to_string());
        }
    }
    Ok(url)
}

async fn neorf_search_curseforge(
    http: &NeoRFHttpClient,
    query: &str,
    kind: NeoRFContentKind,
    game_version: Option<&str>,
    loader: Option<&str>,
    category_id: Option<u32>,
    offset: u32,
    limit: u32,
) -> Result<NeoRFContentSearchPage, String> {
    let url = neorf_curseforge_search_url(
        query,
        kind,
        game_version,
        loader,
        category_id,
        offset,
        limit,
    )?;
    let response: NeoRFCurseForgeSearchResponse = neorf_curseforge_get_json(http, &url).await?;
    Ok(NeoRFContentSearchPage {
        hits: response
            .data
            .into_iter()
            .map(|project| neorf_curseforge_project(project, kind))
            .collect(),
        total_hits: response.pagination.total_count,
        offset,
    })
}

pub async fn neorf_search_content_ext(
    query: String,
    kind: NeoRFContentKind,
    game_version: Option<String>,
    loader: Option<String>,
    offset: u32,
    source: NeoRFContentSource,
    category: Option<String>,
) -> Result<NeoRFContentSearchPage, String> {
    let http = NeoRFHttpClient::new().map_err(|error| error.to_string())?;
    let query = query.trim();
    let filter = neorf_parse_content_category(category.as_deref());
    match source {
        NeoRFContentSource::Modrinth => {
            if filter.modrinth_disabled {
                return Ok(neorf_empty_content_page(offset));
            }
            if kind == NeoRFContentKind::Mod
                && filter.modrinth.is_none()
                && chinese_aliases::neorf_contains_han(query)
            {
                return neorf_search_chinese_mods(
                    &http,
                    query,
                    kind,
                    game_version.as_deref(),
                    loader.as_deref(),
                    offset,
                )
                .await;
            }
            neorf_search_modrinth(
                &http,
                query,
                kind,
                game_version.as_deref(),
                loader.as_deref(),
                filter.modrinth.as_deref(),
                offset,
                20,
            )
            .await
        }
        NeoRFContentSource::CurseForge => {
            if filter.curseforge_disabled {
                return Ok(neorf_empty_content_page(offset));
            }
            neorf_search_curseforge(
                &http,
                query,
                kind,
                game_version.as_deref(),
                loader.as_deref(),
                filter.curseforge,
                offset,
                20,
            )
            .await
        }
    }
}

fn neorf_project_from_raw(raw: NeoRFRawProject) -> (NeoRFContentProject, HashSet<String>) {
    let local_title = chinese_aliases::neorf_localized_title(&raw.slug)
        .or_else(|| chinese_aliases::neorf_localized_title(&raw.id));
    let mut categories = raw.categories;
    for loader in &raw.loaders {
        if !categories.contains(loader) {
            categories.push(loader.clone());
        }
    }
    let loaders = raw
        .loaders
        .into_iter()
        .map(|loader| loader.to_ascii_lowercase())
        .collect();
    (
        NeoRFContentProject {
            id: raw.id,
            source: NeoRFContentSource::Modrinth,
            slug: raw.slug,
            title: raw.title,
            localized_title: local_title,
            description: raw.description,
            author: String::new(),
            project_type: raw.project_type,
            icon_url: raw.icon_url,
            downloads: raw.downloads,
            follows: raw.followers,
            categories,
            versions: raw.game_versions,
        },
        loaders,
    )
}

async fn neorf_fetch_projects(
    http: &NeoRFHttpClient,
    slugs: &[String],
) -> Result<Vec<NeoRFRawProject>, String> {
    let mut url = neorf_api_url(&["projects"])?;
    url.query_pairs_mut().append_pair(
        "ids",
        &serde_json::to_string(slugs).map_err(|error| error.to_string())?,
    );
    neorf_get_json(http, &url).await
}

async fn neorf_fetch_compatible_loaders(
    http: &NeoRFHttpClient,
    project_ids: &[String],
    game_version: &str,
) -> Result<HashMap<String, HashSet<String>>, String> {
    let mut result: HashMap<String, HashSet<String>> = HashMap::new();
    for chunk in project_ids.chunks(100) {
        let mut url = neorf_api_url(&["versions"])?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair(
                "project_ids",
                &serde_json::to_string(chunk).map_err(|error| error.to_string())?,
            );
            pairs.append_pair(
                "game_versions",
                &serde_json::to_string(&[game_version]).map_err(|error| error.to_string())?,
            );
            pairs.append_pair("include_changelog", "false");
        }
        let versions: Vec<NeoRFRawCompatibilityVersion> = neorf_get_json(http, &url).await?;
        for version in versions {
            let loaders = result.entry(version.project_id).or_default();
            loaders.extend(
                version
                    .loaders
                    .into_iter()
                    .map(|loader| loader.to_ascii_lowercase()),
            );
        }
    }
    Ok(result)
}

fn neorf_english_queries(matches: &[chinese_aliases::NeoRFAliasHit], limit: usize) -> Vec<String> {
    let mut queries = Vec::new();
    for hit in matches {
        for value in &hit.english {
            let query = value.trim();
            if query.len() < 2
                || !query.chars().any(|value| value.is_ascii_alphabetic())
                || queries
                    .iter()
                    .any(|existing: &String| existing.eq_ignore_ascii_case(query))
            {
                continue;
            }
            queries.push(query.to_owned());
            if queries.len() >= limit {
                return queries;
            }
        }
    }
    queries
}

fn neorf_merge_candidate(
    candidates: &mut Vec<NeoRFSearchCandidate>,
    positions: &mut HashMap<String, usize>,
    candidate: NeoRFSearchCandidate,
) {
    if let Some(position) = positions.get(&candidate.project.id).copied() {
        let existing = &mut candidates[position];
        existing.local_relevance = existing.local_relevance.max(candidate.local_relevance);
        existing.loaders.extend(candidate.loaders);
        if let Some(rank) = candidate.keyword_rank {
            existing.keyword_rank = Some(
                existing
                    .keyword_rank
                    .map_or(rank, |current| current.max(rank)),
            );
        }
        if existing.project.localized_title.is_none() {
            existing.project.localized_title = candidate.project.localized_title;
        }
        if existing.project.author.is_empty() && !candidate.project.author.is_empty() {
            existing.project.author = candidate.project.author;
        }
        return;
    }
    positions.insert(candidate.project.id.clone(), candidates.len());
    candidates.push(candidate);
}

async fn neorf_search_chinese_mods(
    http: &NeoRFHttpClient,
    query: &str,
    kind: NeoRFContentKind,
    game_version: Option<&str>,
    loader: Option<&str>,
    offset: u32,
) -> Result<NeoRFContentSearchPage, String> {
    const NEORF_DIRECT_LIMIT: usize = 100;
    const NEORF_KEYWORD_LIMIT: usize = 3;
    const NEORF_KEYWORD_PAGE_SIZE: u32 = 10;

    let alias_matches = chinese_aliases::neorf_search(query, NEORF_DIRECT_LIMIT);
    if alias_matches.is_empty() {
        return neorf_search_modrinth(http, query, kind, game_version, loader, None, offset, 20)
            .await;
    }

    let local_scores: HashMap<String, f32> = alias_matches
        .iter()
        .map(|hit| (hit.slug.clone(), hit.relevance))
        .collect();
    let slugs: Vec<String> = alias_matches.iter().map(|hit| hit.slug.clone()).collect();
    let mut first_error = None;
    let mut had_success = false;
    let mut candidates = Vec::new();
    let mut positions = HashMap::new();
    let keywords = neorf_english_queries(&alias_matches, NEORF_KEYWORD_LIMIT);
    let mut jobs = tokio::task::JoinSet::new();
    {
        let client = http.clone();
        let slugs = slugs.clone();
        jobs.spawn(async move {
            NeoRFSearchFetch::Projects(neorf_fetch_projects(&client, &slugs).await)
        });
    }
    for (keyword_index, keyword) in keywords.iter().cloned().enumerate() {
        let client = http.clone();
        let game_version = game_version.map(str::to_owned);
        let loader = loader.map(str::to_owned);
        jobs.spawn(async move {
            let result = neorf_search_modrinth(
                &client,
                &keyword,
                kind,
                game_version.as_deref(),
                loader.as_deref(),
                None,
                0,
                NEORF_KEYWORD_PAGE_SIZE,
            )
            .await;
            NeoRFSearchFetch::Keyword {
                keyword_index,
                result,
            }
        });
    }
    let mut keyword_pages: Vec<Option<Result<NeoRFContentSearchPage, String>>> =
        (0..keywords.len()).map(|_| None).collect();
    while let Some(joined) = jobs.join_next().await {
        match joined {
            Ok(NeoRFSearchFetch::Projects(Ok(projects))) => {
                had_success = true;
                for project in projects {
                    let (project, loaders) = neorf_project_from_raw(project);
                    let local_relevance = [&project.id, &project.slug]
                        .into_iter()
                        .filter_map(|identifier| local_scores.get(identifier))
                        .copied()
                        .fold(None, |current: Option<f32>, value| {
                            Some(current.map_or(value, |score| score.max(value)))
                        })
                        .unwrap_or_default();
                    neorf_merge_candidate(
                        &mut candidates,
                        &mut positions,
                        NeoRFSearchCandidate {
                            project,
                            loaders,
                            local_relevance,
                            keyword_rank: None,
                        },
                    );
                }
            }
            Ok(NeoRFSearchFetch::Projects(Err(error))) => first_error = Some(error),
            Ok(NeoRFSearchFetch::Keyword {
                keyword_index,
                result,
            }) => keyword_pages[keyword_index] = Some(result),
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error.to_string());
                }
            }
        }
    }
    for (keyword_index, page) in keyword_pages.into_iter().enumerate() {
        let Some(page) = page else {
            continue;
        };
        match page {
            Ok(page) => {
                had_success = true;
                let keyword_weight = 1.0 / (1.0 + keyword_index as f32 * 0.5);
                for (hit_index, hit) in page.hits.into_iter().enumerate() {
                    let loaders = hit
                        .categories
                        .iter()
                        .map(|loader| loader.to_ascii_lowercase())
                        .collect();
                    let local_relevance = local_scores
                        .get(&hit.id)
                        .or_else(|| local_scores.get(&hit.slug))
                        .copied()
                        .unwrap_or_default();
                    let keyword_rank = keyword_weight / (1.0 + hit_index as f32 * 0.15);
                    let project_id = hit.id.clone();
                    let slug = hit.slug.clone();
                    let mut project = hit;
                    if project.localized_title.is_none() {
                        project.localized_title = chinese_aliases::neorf_localized_title(&slug)
                            .or_else(|| chinese_aliases::neorf_localized_title(&project_id));
                    }
                    neorf_merge_candidate(
                        &mut candidates,
                        &mut positions,
                        NeoRFSearchCandidate {
                            project,
                            loaders,
                            local_relevance,
                            keyword_rank: Some(keyword_rank),
                        },
                    );
                }
            }
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }

    if !had_success {
        return Err(first_error.unwrap_or_else(|| "无法连接 Modrinth".to_owned()));
    }

    let requested_version = game_version
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let requested_loader = loader
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_ascii_lowercase);

    candidates.retain(|candidate| {
        if candidate.project.project_type != kind.api_name() {
            return false;
        }
        if let Some(version) = requested_version
            && !candidate
                .project
                .versions
                .iter()
                .any(|value| value == version)
        {
            return false;
        }
        if requested_version.is_none()
            && let Some(loader) = requested_loader.as_deref()
            && !candidate.loaders.contains(loader)
        {
            return false;
        }
        true
    });

    if let Some(version) = requested_version
        && !candidates.is_empty()
    {
        let project_ids: Vec<String> = candidates
            .iter()
            .map(|candidate| candidate.project.id.clone())
            .collect();
        let compatible = neorf_fetch_compatible_loaders(http, &project_ids, version).await?;
        candidates.retain(|candidate| {
            let Some(loaders) = compatible.get(&candidate.project.id) else {
                return false;
            };
            requested_loader
                .as_ref()
                .is_none_or(|requested| loaders.contains(requested))
        });
    }

    candidates.sort_by(|left, right| {
        let left_score = neorf_candidate_score(left);
        let right_score = neorf_candidate_score(right);
        right_score
            .total_cmp(&left_score)
            .then_with(|| right.project.downloads.cmp(&left.project.downloads))
            .then_with(|| left.project.id.cmp(&right.project.id))
    });

    let total_hits = candidates.len() as u64;
    let start = (offset as usize).min(candidates.len());
    let end = start.saturating_add(20).min(candidates.len());
    let hits = candidates
        .into_iter()
        .skip(start)
        .take(end - start)
        .map(|candidate| candidate.project)
        .collect();
    Ok(NeoRFContentSearchPage {
        hits,
        total_hits,
        offset,
    })
}

fn neorf_candidate_score(candidate: &NeoRFSearchCandidate) -> f32 {
    let popularity = ((candidate.project.downloads.max(1) as f32).log10() / 9.0).clamp(0.0, 1.0);
    let localized = if candidate.project.localized_title.is_some() {
        0.06
    } else {
        0.0
    };
    0.62 * candidate.local_relevance
        + 0.2 * popularity
        + 0.12 * candidate.keyword_rank.unwrap_or_default()
        + localized
}

enum NeoRFSearchFetch {
    Projects(Result<Vec<NeoRFRawProject>, String>),
    Keyword {
        keyword_index: usize,
        result: Result<NeoRFContentSearchPage, String>,
    },
}

pub async fn neorf_list_content_versions(
    project_id: String,
    game_version: Option<String>,
    loader: Option<String>,
) -> Result<Vec<NeoRFContentVersionInfo>, String> {
    neorf_list_content_versions_ext(
        project_id,
        game_version,
        loader,
        NeoRFContentSource::Modrinth,
    )
    .await
}

pub async fn neorf_list_content_versions_ext(
    project_id: String,
    game_version: Option<String>,
    loader: Option<String>,
    source: NeoRFContentSource,
) -> Result<Vec<NeoRFContentVersionInfo>, String> {
    let http = NeoRFHttpClient::new().map_err(|error| error.to_string())?;
    if source == NeoRFContentSource::CurseForge {
        return neorf_list_curseforge_versions(
            &http,
            project_id.trim(),
            game_version.as_deref(),
            loader.as_deref(),
        )
        .await;
    }
    let mut url = neorf_api_url(&["project", &project_id, "version"])?;
    {
        let mut pairs = url.query_pairs_mut();
        if let Some(version) = game_version.filter(|value| !value.trim().is_empty()) {
            pairs.append_pair(
                "game_versions",
                &serde_json::to_string(&vec![version.trim()]).map_err(|error| error.to_string())?,
            );
        }
        if let Some(loader) = loader.filter(|value| !value.trim().is_empty()) {
            pairs.append_pair(
                "loaders",
                &serde_json::to_string(&vec![loader.trim().to_ascii_lowercase()])
                    .map_err(|error| error.to_string())?,
            );
        }
    }
    let versions: Vec<NeoRFRawVersion> = neorf_get_json(&http, &url).await?;
    Ok(versions
        .into_iter()
        .map(NeoRFContentVersionInfo::from)
        .collect())
}

async fn neorf_list_curseforge_versions(
    http: &NeoRFHttpClient,
    project_id: &str,
    game_version: Option<&str>,
    loader: Option<&str>,
) -> Result<Vec<NeoRFContentVersionInfo>, String> {
    let project_id = project_id
        .parse::<u64>()
        .map_err(|_| "CurseForge 项目编号无效".to_owned())?;
    let mut url = neorf_curseforge_url(&["v1", "mods", &project_id.to_string(), "files"])?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("pageSize", "1000");
        if let Some(version) = game_version.filter(|value| !value.trim().is_empty()) {
            pairs.append_pair("gameVersion", version.trim());
        }
        if let Some(loader) = loader.and_then(neorf_curseforge_loader_id) {
            pairs.append_pair("modLoaderType", &loader.to_string());
        }
    }
    let response: NeoRFCurseForgeFilesResponse = neorf_curseforge_get_json(http, &url).await?;
    Ok(response
        .data
        .into_iter()
        .map(neorf_curseforge_file_version)
        .collect())
}

async fn neorf_fetch_curseforge_mod(
    http: &NeoRFHttpClient,
    project_id: &str,
) -> Result<NeoRFCurseForgeMod, String> {
    let project_id = project_id
        .parse::<u64>()
        .map_err(|_| "CurseForge 项目编号无效".to_owned())?;
    let url = neorf_curseforge_url(&["v1", "mods", &project_id.to_string()])?;
    let response: NeoRFCurseForgeModResponse = neorf_curseforge_get_json(http, &url).await?;
    Ok(response.data)
}

async fn neorf_fetch_curseforge_file(
    http: &NeoRFHttpClient,
    project_id: &str,
    file_id: &str,
) -> Result<NeoRFCurseForgeFile, String> {
    let project_id = project_id
        .parse::<u64>()
        .map_err(|_| "CurseForge 项目编号无效".to_owned())?;
    let file_id = file_id
        .parse::<u64>()
        .map_err(|_| "CurseForge 文件编号无效".to_owned())?;
    let url = neorf_curseforge_url(&[
        "v1",
        "mods",
        &project_id.to_string(),
        "files",
        &file_id.to_string(),
    ])?;
    let response: NeoRFCurseForgeFileResponse = neorf_curseforge_get_json(http, &url).await?;
    Ok(response.data)
}

async fn neorf_fetch_version(
    http: &NeoRFHttpClient,
    version_id: &str,
) -> Result<NeoRFRawVersion, String> {
    neorf_get_json(http, &neorf_api_url(&["version", version_id])?).await
}

async fn neorf_fetch_project(
    http: &NeoRFHttpClient,
    project_id: &str,
) -> Result<NeoRFProjectInfo, String> {
    neorf_get_json(http, &neorf_api_url(&["project", project_id])?).await
}

fn neorf_content_dir(root: &str, instance: Option<&str>) -> Result<(PathBuf, PathBuf), String> {
    let root = root.trim();
    if root.is_empty() {
        return Err("游戏目录为空".to_owned());
    }
    let root = PathBuf::from(root);
    let game = match instance.map(str::trim).filter(|value| !value.is_empty()) {
        Some(instance) => {
            let relative = Path::new(instance);
            let mut parts = relative.components();
            if !matches!(parts.next(), Some(Component::Normal(_))) || parts.next().is_some() {
                return Err("实例名称不安全".to_owned());
            }
            root.join("instances").join(relative)
        }
        None => root.clone(),
    };
    Ok((root, game))
}

fn neorf_safe_filename(name: &str) -> Result<String, String> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains('\0')
    {
        return Err(format!("文件名不安全：{name}"));
    }
    let mut parts = Path::new(name).components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(_)), None) => Ok(name.to_owned()),
        _ => Err(format!("文件名不安全：{name}")),
    }
}

fn neorf_safe_relative(name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.contains('\\') || name.contains('\0') {
        return Err(format!("整合包包含不安全路径：{name}"));
    }
    let mut result = PathBuf::new();
    for part in Path::new(name).components() {
        let Component::Normal(value) = part else {
            return Err(format!("整合包包含不安全路径：{name}"));
        };
        let text = value.to_string_lossy();
        if text.is_empty() || text == "." || text == ".." {
            return Err(format!("整合包包含不安全路径：{name}"));
        }
        let reserved = text.to_ascii_lowercase();
        if result.as_os_str().is_empty()
            && (reserved == ".neorf"
                || reserved == ".neorf-parts"
                || reserved == ".neorf-installed")
        {
            return Err(format!("整合包试图写入启动器内部目录：{name}"));
        }
        result.push(value);
    }
    if result.as_os_str().is_empty() {
        return Err(format!("整合包包含空路径：{name}"));
    }
    Ok(result)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NeoRFInstanceBinding {
    #[serde(default)]
    id: Option<String>,
    version: String,
    #[serde(default)]
    loader_kind: Option<String>,
}

fn neorf_read_instance_binding(
    root: &Path,
    instance: &str,
) -> Result<NeoRFInstanceBinding, String> {
    let path = root
        .join("instances")
        .join(instance)
        .join(".neorf")
        .join("instance.json");
    let raw = std::fs::read_to_string(&path).map_err(|_| "找不到目标实例的安装记录".to_owned())?;
    let binding: NeoRFInstanceBinding =
        serde_json::from_str(&raw).map_err(|_| "目标实例记录已损坏".to_owned())?;
    if binding.version.trim().is_empty() {
        return Err("目标实例缺少游戏版本信息".to_owned());
    }
    if binding.id.as_deref().is_some_and(|id| id != instance) {
        return Err("目标实例记录与目录不一致".to_owned());
    }
    Ok(binding)
}

struct NeoRFInstallTransaction {
    backup_root: PathBuf,
    entries: Vec<(PathBuf, Option<PathBuf>)>,
    finished: bool,
}

impl NeoRFInstallTransaction {
    fn new(root: &Path) -> Self {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let backup_root = root
            .join(".neorf")
            .join("transactions")
            .join(format!("{}-{stamp}", std::process::id()));
        Self {
            backup_root,
            entries: Vec::new(),
            finished: false,
        }
    }

    fn prepare(&mut self, target: &Path) -> Result<(), String> {
        if self.entries.iter().any(|(path, _)| path == target) {
            return Ok(());
        }
        let backup = match std::fs::symlink_metadata(target) {
            Ok(metadata) => {
                if !metadata.is_file() {
                    return Err(format!("目标文件不是普通文件：{}", target.display()));
                }
                let backup_dir = self.backup_root.join("files");
                std::fs::create_dir_all(&backup_dir)
                    .map_err(|error| format!("无法创建回滚目录：{error}"))?;
                let backup_path = backup_dir.join(self.entries.len().to_string());
                std::fs::copy(target, &backup_path)
                    .map_err(|error| format!("无法备份 {}：{error}", target.display()))?;
                Some(backup_path)
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("无法检查 {}：{error}", target.display())),
        };
        self.entries.push((target.to_path_buf(), backup));
        Ok(())
    }

    fn rollback(&mut self) {
        for (target, backup) in self.entries.drain(..).rev() {
            if let Some(backup) = backup {
                if let Some(parent) = target.parent()
                    && std::fs::create_dir_all(parent).is_err()
                {
                    continue;
                }
                let _ = std::fs::remove_file(&target);
                if std::fs::rename(&backup, &target).is_err() {
                    let _ = std::fs::copy(&backup, &target);
                }
            } else {
                let _ = std::fs::remove_file(&target);
            }
        }
        let _ = std::fs::remove_dir_all(&self.backup_root);
        if let Some(parent) = self.backup_root.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }

    fn commit(mut self) {
        self.finished = true;
        let _ = std::fs::remove_dir_all(&self.backup_root);
        if let Some(parent) = self.backup_root.parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
}

impl Drop for NeoRFInstallTransaction {
    fn drop(&mut self) {
        if !self.finished {
            self.rollback();
        }
    }
}

fn neorf_primary_file(version: &NeoRFRawVersion) -> Result<&NeoRFRawFile, String> {
    version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
        .ok_or_else(|| "该版本没有可下载文件".to_owned())
}

fn neorf_file_item(
    url: &str,
    target: PathBuf,
    sha1: Option<&str>,
    size: Option<u64>,
    label: &str,
) -> Result<NeoRFDownloadItem, String> {
    let sha1 = sha1
        .map(str::trim)
        .filter(|value| value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(|| "下载文件缺少可信的 SHA-1 校验值".to_owned())?
        .to_ascii_lowercase();
    Ok(NeoRFDownloadItem {
        url: url.to_owned(),
        alternates: Vec::new(),
        path: target,
        sha1: Some(sha1),
        size,
        executable: false,
        label: label.to_owned(),
    })
}

fn neorf_announce(sink: &NeoRFContentEventSink, phase: &str) {
    sink(NeoRFLaunchEventView::Prepare {
        phase: phase.to_owned(),
    });
}

async fn neorf_download_items(
    downloader: NeoRFDownloader,
    items: Vec<NeoRFDownloadItem>,
    sink: NeoRFContentEventSink,
) -> Result<(), String> {
    downloader
        .download_all(
            items,
            Arc::new(move |progress| {
                sink(NeoRFLaunchEventView::Progress {
                    downloaded: progress.downloaded,
                    total: progress.total,
                    element: progress.label.clone(),
                });
            }),
        )
        .await
        .map_err(|error| error.to_string())
}

#[frb(ignore)]
fn neorf_pack_archive_manifest(path: &Path) -> Result<NeoRFPackIndex, String> {
    let file = File::open(path).map_err(|error| format!("无法打开整合包：{error}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("整合包不是有效压缩包：{error}"))?;
    let mut entry = archive
        .by_name("modrinth.index.json")
        .map_err(|_| "该文件不是 Modrinth 整合包（缺少 modrinth.index.json）".to_owned())?;
    if entry.size() > 16 * 1024 * 1024 {
        return Err("整合包清单过大".to_owned());
    }
    let mut raw = String::new();
    entry
        .read_to_string(&mut raw)
        .map_err(|error| format!("无法读取整合包清单：{error}"))?;
    let index: NeoRFPackIndex =
        serde_json::from_str(&raw).map_err(|error| format!("整合包清单格式错误：{error}"))?;
    if index.format_version != 1 || index.game != "minecraft" {
        return Err("仅支持格式版本 1 的 Minecraft Modrinth 整合包".to_owned());
    }
    if index.files.len() > NEORF_MAX_PACK_FILES {
        return Err("整合包文件数量超过安全上限".to_owned());
    }
    Ok(index)
}

fn neorf_check_pack_compatibility(
    index: &NeoRFPackIndex,
    game_version: Option<&str>,
    loader: Option<&str>,
) -> Result<(), String> {
    if let Some(expected) = index.dependencies.get("minecraft") {
        if let Some(selected) = game_version.filter(|value| !value.trim().is_empty()) {
            if expected != selected {
                return Err(format!(
                    "整合包要求 Minecraft {expected}，当前选择的是 {selected}"
                ));
            }
        }
    }
    let required_loader = index
        .dependencies
        .keys()
        .find_map(|key| match key.as_str() {
            "fabric-loader" => Some("fabric"),
            "quilt-loader" => Some("quilt"),
            "forge" => Some("forge"),
            "neoforge" => Some("neoforge"),
            _ => None,
        });
    if let (Some(required), Some(selected)) = (
        required_loader,
        loader.filter(|value| !value.trim().is_empty()),
    ) {
        let selected = selected.trim().to_ascii_lowercase();
        if required != selected {
            return Err(format!(
                "整合包需要 {required} 加载器，当前选择的是 {selected}"
            ));
        }
    }
    Ok(())
}

#[frb(ignore)]
fn neorf_extract_pack_overrides(
    archive_path: &Path,
    game_dir: &Path,
    transaction: &mut NeoRFInstallTransaction,
) -> Result<(u32, u64, Vec<String>), String> {
    let file = File::open(archive_path).map_err(|error| format!("无法打开整合包：{error}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("整合包不是有效压缩包：{error}"))?;
    let canonical_game =
        std::fs::canonicalize(game_dir).map_err(|error| format!("游戏目录不可用：{error}"))?;
    let mut total = 0u64;
    let mut count = 0u32;
    let mut written = Vec::new();
    for prefix in ["overrides/", "client-overrides/"] {
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|error| format!("读取整合包覆盖文件失败：{error}"))?;
            let name = entry.name().to_owned();
            let Some(relative_name) = name.strip_prefix(prefix) else {
                continue;
            };
            if relative_name.is_empty() {
                continue;
            }
            if entry.is_symlink() {
                return Err(format!("整合包包含符号链接：{name}"));
            }
            if entry.is_dir() {
                continue;
            }
            let relative = neorf_safe_relative(relative_name)?;
            let destination = canonical_game.join(&relative);
            let mut ancestor = destination.parent();
            while let Some(parent) = ancestor {
                if parent.exists() {
                    let canonical = std::fs::canonicalize(parent)
                        .map_err(|error| format!("无法校验整合包目标：{error}"))?;
                    if !canonical.starts_with(&canonical_game) {
                        return Err(format!("整合包覆盖文件越出游戏目录：{relative_name}"));
                    }
                    break;
                }
                ancestor = parent.parent();
            }
            if let Ok(metadata) = std::fs::symlink_metadata(&destination) {
                if metadata.file_type().is_symlink() {
                    return Err(format!("整合包覆盖目标是符号链接：{relative_name}"));
                }
            }
            total = total
                .checked_add(entry.size())
                .ok_or_else(|| "整合包覆盖文件大小溢出".to_owned())?;
            if total > NEORF_MAX_OVERRIDE_BYTES {
                return Err("整合包覆盖文件解压后超过安全上限".to_owned());
            }
            if let Some(parent) = destination.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|error| format!("无法创建整合包目录：{error}"))?;
            }
            let temporary = destination.with_file_name(format!(
                ".{}.neorf-tmp",
                destination
                    .file_name()
                    .and_then(|value| value.to_str())
                    .unwrap_or("override")
            ));
            let mut output =
                File::create(&temporary).map_err(|error| format!("无法写入覆盖文件：{error}"))?;
            let copied = std::io::copy(&mut entry, &mut output)
                .map_err(|error| format!("复制覆盖文件失败：{error}"))?;
            output
                .sync_all()
                .map_err(|error| format!("同步覆盖文件失败：{error}"))?;
            drop(output);
            if copied != entry.size() {
                let _ = std::fs::remove_file(&temporary);
                return Err(format!("覆盖文件内容不完整：{relative_name}"));
            }
            if let Err(error) = transaction.prepare(&destination) {
                let _ = std::fs::remove_file(&temporary);
                return Err(error);
            }
            std::fs::rename(&temporary, &destination)
                .map_err(|error| format!("替换覆盖文件失败：{error}"))?;
            written.push(relative.to_string_lossy().replace('\\', "/"));
            count += 1;
        }
    }
    Ok((count, total, written))
}

pub async fn neorf_install_curseforge_content_stream(
    request: NeoRFContentInstallRequest,
    sink: StreamSink<NeoRFContentStreamEvent>,
) {
    let event_sink = sink.clone();
    let events: NeoRFContentEventSink = Arc::new(move |event| {
        let _ = event_sink.add(NeoRFContentStreamEvent::Event { event });
    });
    let result = neorf_install_curseforge_with_events(request, events).await;
    let _ = sink.add(match result {
        Ok(result) => NeoRFContentStreamEvent::Completed { result },
        Err(message) => NeoRFContentStreamEvent::Failed { message },
    });
}

#[frb(ignore)]
pub async fn neorf_install_curseforge_content_plain(
    request: NeoRFContentInstallRequest,
) -> Result<NeoRFContentInstallResult, String> {
    neorf_install_curseforge_with_events(request, Arc::new(|_| {})).await
}

async fn neorf_install_curseforge_with_events(
    mut request: NeoRFContentInstallRequest,
    sink: NeoRFContentEventSink,
) -> Result<NeoRFContentInstallResult, String> {
    if request.project_id.trim().is_empty() || request.version_id.trim().is_empty() {
        return Err("缺少项目或版本信息".to_owned());
    }
    let (root, game_dir) = neorf_content_dir(&request.root, request.instance.as_deref())?;
    if let Some(instance) = request
        .instance
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let binding = neorf_read_instance_binding(&root, instance)?;
        request.game_version = Some(binding.version.trim().to_owned());
        request.loader = binding
            .loader_kind
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty());
    }
    let _instance_lock = if let Some(version) = request
        .game_version
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let key = format!(
            "{}|{}|{}",
            request.root.trim().to_ascii_lowercase(),
            request
                .instance
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase(),
            version.to_ascii_lowercase()
        );
        Some(
            crate::neorf::game_session::NeoRFInstanceLock::acquire(&key)
                .map_err(|_| "该实例正在运行或正在被其他任务占用".to_owned())?,
        )
    } else {
        None
    };
    let http = NeoRFHttpClient::new().map_err(|error| error.to_string())?;
    let raw_project = neorf_fetch_curseforge_mod(&http, request.project_id.trim()).await?;
    if raw_project.id.to_string() != request.project_id.trim() {
        return Err("CurseForge 项目不匹配".to_owned());
    }
    if raw_project.class_id != 0 && raw_project.class_id != request.kind.curseforge_class_id() {
        return Err("所选项目类型与安装类型不匹配".to_owned());
    }
    if request.kind == NeoRFContentKind::Modpack {
        return Err("CurseForge 整合包安装暂未支持，请先选择 Modrinth 来源的整合包".to_owned());
    }
    let raw_file =
        neorf_fetch_curseforge_file(&http, request.project_id.trim(), request.version_id.trim())
            .await?;
    if raw_file.mod_id.to_string() != request.project_id.trim() {
        return Err("所选版本不属于这个项目".to_owned());
    }
    let project = neorf_curseforge_project(raw_project, request.kind);
    let version = neorf_curseforge_file_version(raw_file);
    if let Some(expected) = request
        .game_version
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        if !version.game_versions.is_empty()
            && !version.game_versions.iter().any(|value| value == expected)
        {
            return Err(format!("该版本不支持 Minecraft {expected}"));
        }
    }
    if matches!(
        request.kind,
        NeoRFContentKind::Mod | NeoRFContentKind::Modpack
    ) {
        if let Some(loader) = request
            .loader
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            let lower = loader.to_ascii_lowercase();
            let requested_loader = match lower.as_str() {
                "legacyfabric" => "fabric",
                other => other,
            };
            if !version
                .loaders
                .iter()
                .any(|value| value.eq_ignore_ascii_case(requested_loader))
            {
                return Err(format!("该版本不支持 {loader} 加载器"));
            }
        }
    }
    let Some(file) = version.files.first().cloned() else {
        return Err("这个 CurseForge 文件没有可用的下载地址".to_owned());
    };
    let filename = neorf_safe_filename(&file.filename)?;
    let folder = request.kind.folder();
    let target = game_dir.join(folder).join(&filename);
    neorf_announce(&sink, "content-download");
    let item = neorf_file_item(
        &file.url,
        target.clone(),
        file.sha1.as_deref(),
        file.size,
        &filename,
    )?;
    let required = version
        .dependencies
        .iter()
        .filter(|dependency| dependency.dependency_type == "required")
        .count();
    let warnings = if required == 0 {
        Vec::new()
    } else {
        vec![format!(
            "此版本声明了 {required} 个必需依赖，请确认已安装；NeoRF 暂不自动解析模组依赖。"
        )]
    };
    let bytes = file.size.unwrap_or(0);
    let downloader = NeoRFDownloader::new(
        http.clone(),
        request.download_concurrency.clamp(1, 64) as usize,
    )
    .with_root(root.clone());
    let mut transaction = NeoRFInstallTransaction::new(&root);
    transaction.prepare(&target)?;
    neorf_download_items(downloader, vec![item], sink.clone()).await?;
    transaction.commit();
    for warning in &warnings {
        sink(NeoRFLaunchEventView::Patch {
            line: warning.clone(),
        });
    }
    Ok(NeoRFContentInstallResult {
        project_id: project.id,
        version_id: version.id,
        title: project.title,
        installed_paths: vec![target.to_string_lossy().into_owned()],
        bytes,
        warnings,
    })
}

pub async fn neorf_install_content(
    request: NeoRFContentInstallRequest,
    sink: StreamSink<NeoRFLaunchEventView>,
) -> Result<NeoRFContentInstallResult, String> {
    let events: NeoRFContentEventSink = Arc::new(move |event| {
        let _ = sink.add(event);
    });
    neorf_install_content_with_events(request, events).await
}

pub async fn neorf_install_content_stream(
    request: NeoRFContentInstallRequest,
    sink: StreamSink<NeoRFContentStreamEvent>,
) {
    let event_sink = sink.clone();
    let events: NeoRFContentEventSink = Arc::new(move |event| {
        let _ = event_sink.add(NeoRFContentStreamEvent::Event { event });
    });
    let result = neorf_install_content_with_events(request, events).await;
    let _ = sink.add(match result {
        Ok(result) => NeoRFContentStreamEvent::Completed { result },
        Err(message) => NeoRFContentStreamEvent::Failed { message },
    });
}

#[frb(ignore)]
pub async fn neorf_install_content_plain(
    request: NeoRFContentInstallRequest,
) -> Result<NeoRFContentInstallResult, String> {
    neorf_install_content_with_events(request, Arc::new(|_| {})).await
}

async fn neorf_install_content_with_events(
    mut request: NeoRFContentInstallRequest,
    sink: NeoRFContentEventSink,
) -> Result<NeoRFContentInstallResult, String> {
    if request.project_id.trim().is_empty() || request.version_id.trim().is_empty() {
        return Err("缺少项目或版本信息".to_owned());
    }
    let (root, game_dir) = neorf_content_dir(&request.root, request.instance.as_deref())?;
    if let Some(instance) = request
        .instance
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let binding = neorf_read_instance_binding(&root, instance)?;
        request.game_version = Some(binding.version.trim().to_owned());
        request.loader = binding
            .loader_kind
            .map(|value| value.trim().to_ascii_lowercase())
            .filter(|value| !value.is_empty());
    }
    let _instance_lock = if let Some(version) = request
        .game_version
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let key = format!(
            "{}|{}|{}",
            request.root.trim().to_ascii_lowercase(),
            request
                .instance
                .as_deref()
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase(),
            version.to_ascii_lowercase()
        );
        Some(
            crate::neorf::game_session::NeoRFInstanceLock::acquire(&key)
                .map_err(|_| "该实例正在运行或正在被其他任务占用".to_owned())?,
        )
    } else {
        None
    };
    let http = NeoRFHttpClient::new().map_err(|error| error.to_string())?;
    let project = neorf_fetch_project(&http, request.project_id.trim()).await?;
    if project.id != request.project_id.trim() {
        return Err("Modrinth 项目不匹配".to_owned());
    }
    if project.project_type != request.kind.api_name() {
        return Err("所选项目类型与安装类型不匹配".to_owned());
    }
    let version = neorf_fetch_version(&http, request.version_id.trim()).await?;
    if version.project_id != project.id {
        return Err("所选版本不属于这个项目".to_owned());
    }
    if let Some(expected) = request
        .game_version
        .as_deref()
        .filter(|value| !value.trim().is_empty())
    {
        if !version.game_versions.is_empty()
            && !version.game_versions.iter().any(|value| value == expected)
        {
            return Err(format!("该版本不支持 Minecraft {expected}"));
        }
    }
    if matches!(
        request.kind,
        NeoRFContentKind::Mod | NeoRFContentKind::Modpack
    ) {
        if let Some(loader) = request
            .loader
            .as_deref()
            .filter(|value| !value.trim().is_empty())
        {
            let lower = loader.to_ascii_lowercase();
            let requested_loader = match lower.as_str() {
                "legacyfabric" => "fabric",
                other => other,
            };
            if !version
                .loaders
                .iter()
                .any(|value| value.eq_ignore_ascii_case(requested_loader))
            {
                return Err(format!("该版本不支持 {loader} 加载器"));
            }
        }
    }
    if request.kind == NeoRFContentKind::Modpack {
        return neorf_install_modpack(&http, &root, &game_dir, project, version, &request, sink)
            .await;
    }
    let file = neorf_primary_file(&version)?.clone();
    let filename = neorf_safe_filename(&file.filename)?;
    let folder = request.kind.folder();
    let target = game_dir.join(folder).join(&filename);
    neorf_announce(&sink, "content-download");
    let item = neorf_file_item(
        &file.url,
        target.clone(),
        file.hashes.get("sha1").map(String::as_str),
        file.size,
        &filename,
    )?;
    let warnings = neorf_unresolved_dependencies(&version);
    let bytes = file.size.unwrap_or(0);
    let downloader = NeoRFDownloader::new(
        http.clone(),
        request.download_concurrency.clamp(1, 64) as usize,
    )
    .with_root(root.clone());
    let mut transaction = NeoRFInstallTransaction::new(&root);
    transaction.prepare(&target)?;
    neorf_download_items(downloader, vec![item], sink.clone()).await?;
    transaction.commit();
    for warning in &warnings {
        sink(NeoRFLaunchEventView::Patch {
            line: warning.clone(),
        });
    }
    Ok(NeoRFContentInstallResult {
        project_id: project.id,
        version_id: version.id,
        title: project.title,
        installed_paths: vec![target.to_string_lossy().into_owned()],
        bytes,
        warnings,
    })
}

fn neorf_unresolved_dependencies(version: &NeoRFRawVersion) -> Vec<String> {
    let required: Vec<&NeoRFRawDependency> = version
        .dependencies
        .iter()
        .filter(|dependency| dependency.dependency_type == "required")
        .collect();
    if required.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "此版本还声明了 {} 个必需依赖，请确认已安装；NeoRF 暂不自动解析模组依赖。",
            required.len()
        )]
    }
}

async fn neorf_install_modpack(
    http: &NeoRFHttpClient,
    root: &Path,
    game_dir: &Path,
    project: NeoRFProjectInfo,
    version: NeoRFRawVersion,
    request: &NeoRFContentInstallRequest,
    sink: NeoRFContentEventSink,
) -> Result<NeoRFContentInstallResult, String> {
    let file = neorf_primary_file(&version)?.clone();
    let filename = neorf_safe_filename(&file.filename)?;
    let archive_dir = root.join(".neorf").join("modpacks").join(&version.id);
    let archive_path = archive_dir.join(&filename);
    neorf_announce(&sink, "content-download");
    let archive_item = neorf_file_item(
        &file.url,
        archive_path.clone(),
        file.hashes.get("sha1").map(String::as_str),
        file.size,
        &filename,
    )?;
    let downloader = NeoRFDownloader::new(
        http.clone(),
        request.download_concurrency.clamp(1, 64) as usize,
    )
    .with_root(root.to_path_buf());
    neorf_download_items(downloader.clone(), vec![archive_item], sink.clone()).await?;
    let archive_for_read = archive_path.clone();
    let mut index =
        tokio::task::spawn_blocking(move || neorf_pack_archive_manifest(&archive_for_read))
            .await
            .map_err(|error| format!("读取整合包任务失败：{error}"))??;
    neorf_check_pack_compatibility(
        &index,
        request.game_version.as_deref(),
        request.loader.as_deref(),
    )?;
    tokio::fs::create_dir_all(game_dir)
        .await
        .map_err(|error| format!("无法创建游戏目录：{error}"))?;
    let mut transaction = NeoRFInstallTransaction::new(root);
    let mut items = Vec::new();
    let mut expected_bytes = 0u64;
    let mut targets = Vec::new();
    for entry in index.files.drain(..) {
        if entry.env.as_ref().and_then(|env| env.client.as_deref()) == Some("unsupported") {
            continue;
        }
        let relative = neorf_safe_relative(&entry.path)?;
        let Some(url) = entry.downloads.first() else {
            return Err(format!("整合包文件缺少下载地址：{}", entry.path));
        };
        let target = game_dir.join(&relative);
        transaction.prepare(&target)?;
        let item = neorf_file_item(
            url,
            target.clone(),
            entry.hashes.get("sha1").map(String::as_str),
            Some(entry.file_size),
            &format!("整合包：{}", entry.path),
        )?;
        expected_bytes = expected_bytes.saturating_add(entry.file_size);
        targets.push(target.to_string_lossy().into_owned());
        items.push(item);
    }
    neorf_announce(&sink, "content-modpack-files");
    if !items.is_empty() {
        neorf_download_items(downloader, items, sink.clone()).await?;
    }
    let (override_count, override_bytes, override_paths) =
        neorf_extract_pack_overrides(&archive_path, game_dir, &mut transaction)?;
    transaction.commit();
    targets.extend(
        override_paths
            .into_iter()
            .map(|relative| game_dir.join(relative).to_string_lossy().into_owned()),
    );
    let _ = index.name;
    let _ = index.version_id;
    Ok(NeoRFContentInstallResult {
        project_id: project.id,
        version_id: version.id,
        title: project.title,
        installed_paths: targets,
        bytes: expected_bytes.saturating_add(override_bytes),
        warnings: if override_count > 0 {
            Vec::new()
        } else {
            vec!["整合包没有 overrides 文件".to_owned()]
        },
    })
}

#[frb(ignore)]
pub fn neorf_content_noop() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "neorf-content-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    fn request(
        root: &Path,
        project_id: &str,
        version_id: &str,
        kind: NeoRFContentKind,
        game_version: &str,
        loader: Option<&str>,
    ) -> NeoRFContentInstallRequest {
        NeoRFContentInstallRequest {
            root: root.to_string_lossy().into_owned(),
            instance: None,
            project_id: project_id.to_owned(),
            version_id: version_id.to_owned(),
            kind,
            game_version: Some(game_version.to_owned()),
            loader: loader.map(str::to_owned),
            download_concurrency: 8,
        }
    }

    fn verify_download(result: &NeoRFContentInstallResult, root: &Path) {
        assert!(!result.installed_paths.is_empty());
        for installed in &result.installed_paths {
            let path = Path::new(installed);
            assert!(path.starts_with(root));
            assert!(path.is_file(), "missing {}", path.display());
        }
    }

    #[test]
    fn parses_shared_content_category_tags() {
        let all = neorf_parse_content_category(None);
        assert!(!all.curseforge_disabled && !all.modrinth_disabled);
        let both = neorf_parse_content_category(Some("406/worldgen"));
        assert_eq!(both.curseforge, Some(406));
        assert_eq!(both.modrinth.as_deref(), Some("worldgen"));
        assert!(!both.curseforge_disabled && !both.modrinth_disabled);
        let curseforge = neorf_parse_content_category(Some("407/"));
        assert_eq!(curseforge.curseforge, Some(407));
        assert!(curseforge.modrinth_disabled);
        let modrinth = neorf_parse_content_category(Some("/game-mechanics"));
        assert!(modrinth.curseforge_disabled);
        assert_eq!(modrinth.modrinth.as_deref(), Some("game-mechanics"));
    }

    #[test]
    fn builds_curseforge_search_url_with_shared_filters() {
        let url = neorf_curseforge_search_url(
            "钠",
            NeoRFContentKind::Mod,
            Some("1.21.1"),
            Some("fabric"),
            Some(407),
            20,
            20,
        )
        .unwrap();
        let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(query.get("gameId").map(String::as_str), Some("432"));
        assert_eq!(query.get("classId").map(String::as_str), Some("6"));
        assert_eq!(query.get("gameVersion").map(String::as_str), Some("1.21.1"));
        assert_eq!(query.get("modLoaderType").map(String::as_str), Some("4"));
        assert_eq!(query.get("categoryId").map(String::as_str), Some("407"));
        assert_eq!(query.get("pageSize").map(String::as_str), Some("20"));
        assert_eq!(query.get("index").map(String::as_str), Some("20"));
        assert_eq!(query.get("searchFilter").map(String::as_str), Some("钠"));
    }

    #[test]
    fn relative_pack_paths_and_filenames_are_bounded() {
        assert!(neorf_safe_relative("mods/example.jar").is_ok());
        assert!(neorf_safe_relative("../escape.jar").is_err());
        assert!(neorf_safe_relative("/absolute.jar").is_err());
        assert!(neorf_safe_relative("mods\\escape.jar").is_err());
        assert!(neorf_safe_relative(".neorf/settings.json").is_err());
        assert!(neorf_safe_relative(".NEORF/settings.json").is_err());
        assert!(neorf_safe_filename("example.jar").is_ok());
        assert!(neorf_safe_filename("../example.jar").is_err());
        assert!(neorf_safe_filename("sub/example.jar").is_err());
        assert!(neorf_content_dir("/root", Some("../outside")).is_err());
        assert!(neorf_content_dir("/root", Some("nested/instance")).is_err());
        #[cfg(windows)]
        assert!(neorf_content_dir("/root", Some("\\outside")).is_err());
    }

    #[test]
    fn failed_install_restores_replaced_files_and_removes_new_files() {
        let root = temp_root("transaction");
        let existing = root.join("mods").join("existing.jar");
        let created = root.join("config").join("new.txt");
        std::fs::create_dir_all(existing.parent().unwrap()).unwrap();
        std::fs::create_dir_all(created.parent().unwrap()).unwrap();
        std::fs::write(&existing, b"original").unwrap();
        {
            let mut transaction = NeoRFInstallTransaction::new(&root);
            transaction.prepare(&existing).unwrap();
            std::fs::write(&existing, b"replacement").unwrap();
            transaction.prepare(&created).unwrap();
            std::fs::write(&created, b"new").unwrap();
        }
        assert_eq!(std::fs::read(&existing).unwrap(), b"original");
        assert!(!created.exists());
        assert!(!root.join(".neorf").join("transactions").exists());
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn content_install_is_blocked_while_the_instance_is_running() {
        let root = temp_root("lock");
        let instance = "instance-a";
        let metadata_dir = root.join("instances").join(instance).join(".neorf");
        std::fs::create_dir_all(&metadata_dir).unwrap();
        std::fs::write(
            metadata_dir.join("instance.json"),
            r#"{"schemaVersion":1,"id":"instance-a","name":"A","version":"1.21.1","loaderKind":"fabric"}"#,
        )
        .unwrap();
        let key = format!(
            "{}|{}|{}",
            root.to_string_lossy().to_ascii_lowercase(),
            instance,
            "1.21.1"
        );
        let lock = crate::neorf::game_session::NeoRFInstanceLock::acquire(&key).unwrap();
        let mut req = request(
            &root,
            "project",
            "version",
            NeoRFContentKind::Mod,
            "1.21.1",
            Some("fabric"),
        );
        req.instance = Some(instance.to_owned());
        let error = neorf_install_content_plain(req).await.unwrap_err();
        assert!(error.contains("占用"), "unexpected error: {error}");
        drop(lock);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn pack_compatibility_rejects_wrong_game_or_loader() {
        let index = NeoRFPackIndex {
            format_version: 1,
            game: "minecraft".to_owned(),
            version_id: "test".to_owned(),
            name: "test".to_owned(),
            files: Vec::new(),
            dependencies: HashMap::from([
                ("minecraft".to_owned(), "1.21.1".to_owned()),
                ("fabric-loader".to_owned(), "0.19.3".to_owned()),
            ]),
        };
        assert!(neorf_check_pack_compatibility(&index, Some("1.21.1"), Some("fabric")).is_ok());
        assert!(neorf_check_pack_compatibility(&index, Some("1.20.1"), Some("fabric")).is_err());
        assert!(neorf_check_pack_compatibility(&index, Some("1.21.1"), Some("forge")).is_err());
    }

    #[tokio::test]
    #[ignore = "requires live Modrinth access"]
    async fn live_chinese_mod_search_uses_aliases_and_filters_versions() {
        let page = neorf_search_content(
            "输入法".to_owned(),
            NeoRFContentKind::Mod,
            Some("1.20.1".to_owned()),
            Some("fabric".to_owned()),
            0,
        )
        .await
        .unwrap();
        let slugs: Vec<&str> = page
            .hits
            .iter()
            .map(|project| project.slug.as_str())
            .collect();
        assert!(slugs.contains(&"contingameime"));
        assert!(slugs.contains(&"imblocker"));
        assert!(slugs.contains(&"imblocker-original"));
        assert!(
            page.hits
                .iter()
                .filter(|project| project.slug == "contingameime")
                .all(|project| project.localized_title.as_deref() == Some("游戏内输入法续更版"))
        );
        assert!(
            page.hits
                .iter()
                .all(|project| project.versions.iter().any(|version| version == "1.20.1"))
        );
    }

    #[tokio::test]
    #[ignore = "requires live Modrinth access"]
    async fn live_common_chinese_queries_return_compatible_mods() {
        for query in ["优化", "小地图", "钠", "界面", "配方", "YSM 体验优化"] {
            let page = neorf_search_content(
                query.to_owned(),
                NeoRFContentKind::Mod,
                Some("1.20.1".to_owned()),
                Some("fabric".to_owned()),
                0,
            )
            .await
            .unwrap();
            assert!(page.total_hits > 0, "no results for {query}");
            println!("{query}: {} results", page.total_hits);
        }
    }

    #[tokio::test]
    #[ignore = "requires live Modrinth and CDN access"]
    async fn live_downloads_real_mod_shader_resourcepack_and_modpack() {
        let root = std::env::var_os("NEORF_LIVE_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| temp_root("live"));
        std::fs::create_dir_all(&root).unwrap();
        let mod_page = neorf_search_content(
            "Sodium".to_owned(),
            NeoRFContentKind::Mod,
            Some("1.21.1".to_owned()),
            Some("fabric".to_owned()),
            0,
        )
        .await
        .unwrap();
        let sodium = mod_page
            .hits
            .iter()
            .find(|project| project.title == "Sodium")
            .expect("Sodium must be discoverable");
        let mod_versions = neorf_list_content_versions(
            sodium.id.clone(),
            Some("1.21.1".to_owned()),
            Some("fabric".to_owned()),
        )
        .await
        .unwrap();
        let mod_version = mod_versions
            .iter()
            .find(|version| {
                version
                    .files
                    .iter()
                    .any(|file| file.primary && file.sha1.is_some())
            })
            .expect("a Fabric 1.21.1 Sodium version must exist");
        let mod_result = neorf_install_content_plain(request(
            &root,
            &sodium.id,
            &mod_version.id,
            NeoRFContentKind::Mod,
            "1.21.1",
            Some("fabric"),
        ))
        .await
        .unwrap();
        verify_download(&mod_result, &root);
        assert!(mod_result.installed_paths[0].contains("mods"));

        let shader_page = neorf_search_content(
            "Complementary Shaders".to_owned(),
            NeoRFContentKind::Shader,
            Some("1.21.1".to_owned()),
            None,
            0,
        )
        .await
        .unwrap();
        let shader = shader_page
            .hits
            .iter()
            .find(|project| project.title.contains("Complementary Shaders"))
            .expect("Complementary Shaders must be discoverable");
        let shader_versions =
            neorf_list_content_versions(shader.id.clone(), Some("1.21.1".to_owned()), None)
                .await
                .unwrap();
        let shader_version = shader_versions
            .iter()
            .find(|version| {
                version
                    .files
                    .iter()
                    .any(|file| file.primary && file.sha1.is_some())
            })
            .expect("a shader version must exist");
        let shader_result = neorf_install_content_plain(request(
            &root,
            &shader.id,
            &shader_version.id,
            NeoRFContentKind::Shader,
            "1.21.1",
            None,
        ))
        .await
        .unwrap();
        verify_download(&shader_result, &root);
        assert!(shader_result.installed_paths[0].contains("shaderpacks"));

        let resource_page = neorf_search_content(
            "Fresh Animations".to_owned(),
            NeoRFContentKind::ResourcePack,
            Some("1.21.1".to_owned()),
            None,
            0,
        )
        .await
        .unwrap();
        let resource = resource_page
            .hits
            .iter()
            .find(|project| project.title == "Fresh Animations")
            .expect("Fresh Animations must be discoverable");
        let resource_versions =
            neorf_list_content_versions(resource.id.clone(), Some("1.21.1".to_owned()), None)
                .await
                .unwrap();
        let resource_version = resource_versions
            .iter()
            .find(|version| {
                version
                    .files
                    .iter()
                    .any(|file| file.primary && file.sha1.is_some())
            })
            .expect("a resource pack version must exist");
        let resource_result = neorf_install_content_plain(request(
            &root,
            &resource.id,
            &resource_version.id,
            NeoRFContentKind::ResourcePack,
            "1.21.1",
            None,
        ))
        .await
        .unwrap();
        verify_download(&resource_result, &root);
        assert!(resource_result.installed_paths[0].contains("resourcepacks"));

        let pack_page = neorf_search_content(
            "Fabulously Optimized".to_owned(),
            NeoRFContentKind::Modpack,
            Some("1.21.1".to_owned()),
            Some("fabric".to_owned()),
            0,
        )
        .await
        .unwrap();
        let pack = pack_page
            .hits
            .iter()
            .find(|project| project.title == "Fabulously Optimized")
            .expect("Fabulously Optimized must be discoverable");
        let pack_versions = neorf_list_content_versions(
            pack.id.clone(),
            Some("1.21.1".to_owned()),
            Some("fabric".to_owned()),
        )
        .await
        .unwrap();
        let pack_version = pack_versions
            .iter()
            .find(|version| {
                version
                    .files
                    .iter()
                    .any(|file| file.primary && file.sha1.is_some())
            })
            .expect("a Fabric 1.21.1 modpack must exist");
        let pack_result = neorf_install_content_plain(request(
            &root,
            &pack.id,
            &pack_version.id,
            NeoRFContentKind::Modpack,
            "1.21.1",
            Some("fabric"),
        ))
        .await
        .unwrap();
        verify_download(&pack_result, &root);
        assert!(pack_result.installed_paths.len() >= 20);
        assert!(pack_result.bytes > 20_000_000);
        assert!(
            pack_result
                .installed_paths
                .iter()
                .any(|path| path.replace('\\', "/").contains("/mods/"))
        );
        assert!(root.join(".neorf/modpacks").is_dir());
        println!(
            "live content counts: mod={} shader={} resourcepack={} modpack={} bytes={}",
            mod_result.installed_paths.len(),
            shader_result.installed_paths.len(),
            resource_result.installed_paths.len(),
            pack_result.installed_paths.len(),
            pack_result.bytes
        );
        if std::env::var_os("NEORF_LIVE_ROOT").is_none() {
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}
