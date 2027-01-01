use crate::providers::launchermeta::NeoRFLauncherMeta;
use crate::resolver::NeoRFResolver;

use super::types::*;
use crate::neorf::runtime;

fn neorf_meta_client() -> Result<NeoRFLauncherMeta, String> {
    let http = runtime::neorf_http().map_err(|e| e.to_string())?;
    Ok(NeoRFLauncherMeta::new(http))
}

pub async fn neorf_fetch_version_manifest() -> Result<NeoRFVersionManifestView, String> {
    let meta = neorf_meta_client()?;
    let manifest = meta.version_manifest().await.map_err(|e| e.to_string())?;
    Ok(NeoRFVersionManifestView {
        latest_release: manifest.latest.release.clone(),
        latest_snapshot: manifest.latest.snapshot.clone(),
        versions: manifest
            .versions
            .into_iter()
            .map(|entry| NeoRFVersionSummary {
                id: entry.id,
                kind: entry.kind,
                release_time: entry.release_time,
                url: entry.url,
                sha1: entry.sha1,
            })
            .collect(),
    })
}

pub async fn neorf_fetch_version_detail(requested: String) -> Result<NeoRFVersionDetail, String> {
    let http = runtime::neorf_http().map_err(|e| e.to_string())?;
    let mut resolver = NeoRFResolver::new(http);
    let resolved = resolver
        .resolve_version(&requested)
        .await
        .map_err(|e| e.to_string())?;

    let json = &resolved.json;
    Ok(NeoRFVersionDetail {
        id: json.id.clone(),
        kind: json.kind.clone(),
        main_class: json.main_class.clone(),
        inherits_from: json.inherits_from.clone(),
        asset_index_id: json.asset_index.as_ref().map(|index| index.id.clone()),
        assets: json.assets.clone(),
        java_component: json
            .java_version
            .as_ref()
            .map(|java| java.component.clone()),
        java_major_version: json.java_version.as_ref().map(|java| java.major_version),
        is_old: crate::resolver::neorf_is_old(json),
        library_count: json.libraries.len(),
        raw: resolved.raw,
    })
}

pub async fn neorf_fetch_fabric_loader_versions(
    kind: NeoRFLoaderKindView,
) -> Result<Vec<NeoRFLoaderBuild>, String> {
    use crate::providers::fabric::{NeoRFEndpoints, NeoRFFabricMeta};

    let endpoints = NeoRFEndpoints::for_kind(kind.to_core())
        .ok_or_else(|| format!("加载器 {} 不支持 Fabric 元数据", kind.name()))?;
    let http = runtime::neorf_http().map_err(|e| e.to_string())?;
    let meta = NeoRFFabricMeta::new(http, endpoints);
    let versions = meta.versions().await.map_err(|e| e.to_string())?;

    Ok(versions
        .loader
        .into_iter()
        .map(|loader| NeoRFLoaderBuild {
            version: loader.version,
            stable: loader.stable,
        })
        .collect())
}

pub async fn neorf_fetch_neoforge_versions() -> Result<Vec<String>, String> {
    use crate::providers::neoforge::NeoRFNeoForgeMeta;

    let http = runtime::neorf_http().map_err(|e| e.to_string())?;
    let meta = NeoRFNeoForgeMeta::new(http);
    let list = meta.versions().await.map_err(|e| e.to_string())?;
    Ok(list.versions)
}

pub async fn neorf_fetch_neoforge_legacy_versions() -> Result<Vec<String>, String> {
    use crate::providers::neoforge::NeoRFNeoForgeMeta;

    let http = runtime::neorf_http().map_err(|e| e.to_string())?;
    let meta = NeoRFNeoForgeMeta::new(http);
    let list = meta.legacy_versions().await.map_err(|e| e.to_string())?;
    Ok(list.versions)
}

pub async fn neorf_fetch_forge_builds(minecraft_version: String) -> Result<Vec<String>, String> {
    use crate::providers::forge::NeoRFForgeMeta;

    let http = runtime::neorf_http().map_err(|e| e.to_string())?;
    let meta = NeoRFForgeMeta::new(http);
    let metadata = meta.maven_metadata().await;
    Ok(metadata
        .get(&minecraft_version)
        .cloned()
        .unwrap_or_default())
}

pub async fn neorf_fetch_forge_promotions() -> Result<Vec<(String, String)>, String> {
    use crate::providers::forge::NeoRFForgeMeta;

    let http = runtime::neorf_http().map_err(|e| e.to_string())?;
    let meta = NeoRFForgeMeta::new(http);
    let promotions = meta.promotions().await.map_err(|e| e.to_string())?;
    let mut pairs: Vec<(String, String)> = promotions.promos.into_iter().collect();
    pairs.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(pairs)
}

pub fn neorf_neoforge_minecraft_version(version: String) -> Option<String> {
    crate::providers::neoforge::neorf_minecraft_version_of(&version)
}
