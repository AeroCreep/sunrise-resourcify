use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

pub fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::AgentBuilder::new()
            .tls_connector(Arc::new(crate::tls::RustlsConnector::new()))
            .user_agent(USER_AGENT)
            .build()
    })
}

pub const API: &str = "https://api.modrinth.com/v2";
pub const USER_AGENT: &str = concat!(
    "AeroCreep/sunrise-resourcify/",
    env!("CARGO_PKG_VERSION"),
    " (github.com/AeroCreep/sunrise-resourcify)"
);
pub const PAGE_SIZE: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackType {
    ResourcePack,
    DataPack,
    ShaderPack,
}

impl PackType {
    pub const ALL: [PackType; 3] = [Self::ResourcePack, Self::DataPack, Self::ShaderPack];

    pub fn label(self) -> &'static str {
        match self {
            Self::ResourcePack => "Resource Packs",
            Self::DataPack => "Data Packs",
            Self::ShaderPack => "Shader Packs",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            Self::ResourcePack => "Resource Packs",
            Self::DataPack => "Data Packs",
            Self::ShaderPack => "Shaders",
        }
    }

    pub fn project_type(self) -> &'static str {
        match self {
            Self::ResourcePack => "resourcepack",
            Self::DataPack => "datapack",
            Self::ShaderPack => "shader",
        }
    }

    pub fn update_loaders(self) -> &'static [&'static str] {
        match self {
            Self::ResourcePack => &["minecraft"],
            Self::DataPack => &["datapack"],
            Self::ShaderPack => &["iris", "optifine", "canvas"],
        }
    }

    pub fn dir_name(self) -> &'static str {
        match self {
            Self::ResourcePack => "resourcepacks",
            Self::DataPack => "datapacks",
            Self::ShaderPack => "shaderpacks",
        }
    }

    pub fn config_key(self) -> &'static str {
        match self {
            Self::ResourcePack => "resource_packs_enabled",
            Self::DataPack => "data_packs_enabled",
            Self::ShaderPack => "shader_packs_enabled",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Relevance,
    Downloads,
    Follows,
    Newest,
    Updated,
}

impl Sort {
    pub const ALL: [Sort; 5] = [
        Sort::Relevance,
        Sort::Downloads,
        Sort::Follows,
        Sort::Newest,
        Sort::Updated,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Sort::Relevance => "Relevance",
            Sort::Downloads => "Downloads",
            Sort::Follows => "Follows",
            Sort::Newest => "Newest",
            Sort::Updated => "Updated",
        }
    }

    pub fn api(self) -> &'static str {
        match self {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Follows => "follows",
            Sort::Newest => "newest",
            Sort::Updated => "updated",
        }
    }

    pub fn next(self) -> Sort {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Sort {
        let i = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct SearchResponse {
    pub hits: Vec<SearchHit>,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub limit: u32,
    #[serde(default)]
    pub total_hits: u32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct SearchHit {
    pub project_id: String,
    #[serde(default)]
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default)]
    pub versions: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub license: Option<License>,
    #[serde(default)]
    pub gallery: Vec<GalleryImage>,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub source_url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct License {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct GalleryImage {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub raw_url: Option<String>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub title: Option<String>,
}

impl GalleryImage {
    pub fn best_url(&self) -> &str {
        self.raw_url.as_deref().unwrap_or(&self.url)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Version {
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub files: Vec<VersionFile>,
}

impl Version {
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files
            .iter()
            .find(|f| f.primary)
            .or_else(|| self.files.first())
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct VersionFile {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub hashes: FileHashes,
}

#[derive(Clone, Debug, Deserialize, Default)]
pub struct FileHashes {
    #[serde(default)]
    pub sha512: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Member {
    #[serde(default)]
    pub ordering: i64,
    pub user: MemberUser,
}

#[derive(Clone, Debug, Deserialize)]
pub struct MemberUser {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub name: Option<String>,
}

fn http_err(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let body = crate::util::truncate_chars(body.trim(), 140);
            if body.is_empty() {
                format!("Modrinth returned HTTP {code}")
            } else {
                format!("Modrinth returned HTTP {code}: {body}")
            }
        }
        other => format!("Modrinth request failed: {other}"),
    }
}

fn get_json<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    let resp = agent().get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(http_err)?;
    let text = resp.into_string().map_err(|e| format!("read Modrinth response: {e}"))?;
    serde_json::from_str::<T>(&text).map_err(|e| format!("bad Modrinth response: {e}"))
}

pub fn search(
    pack_type: PackType,
    query: &str,
    sort: Sort,
    offset: u32,
) -> Result<SearchResponse, String> {
    let facets = format!("[[\"project_type:{}\"]]", pack_type.project_type());
    let resp = agent().get(&format!("{API}/search"))
        .set("User-Agent", USER_AGENT)
        .query("query", query)
        .query("facets", &facets)
        .query("limit", &PAGE_SIZE.to_string())
        .query("offset", &offset.to_string())
        .query("index", sort.api())
        .call()
        .map_err(http_err)?;
    let text = resp
        .into_string()
        .map_err(|e| format!("read Modrinth search response: {e}"))?;
    serde_json::from_str::<SearchResponse>(&text)
        .map_err(|e| format!("bad Modrinth search response: {e}"))
}

pub fn project(id: &str) -> Result<Project, String> {
    get_json(&format!("{API}/project/{id}"))
}

pub fn versions(id: &str) -> Result<Vec<Version>, String> {
    get_json(&format!("{API}/project/{id}/version"))
}

pub fn members(id: &str) -> Result<Vec<Member>, String> {
    get_json(&format!("{API}/project/{id}/members"))
}

pub fn projects_by_ids(ids: &[String]) -> Result<Vec<Project>, String> {
    let ids_json = serde_json::to_string(ids).map_err(|e| e.to_string())?;
    let resp = agent().get(&format!("{API}/projects"))
        .set("User-Agent", USER_AGENT)
        .query("ids", &ids_json)
        .call()
        .map_err(http_err)?;
    let text = resp
        .into_string()
        .map_err(|e| format!("read Modrinth projects response: {e}"))?;
    serde_json::from_str::<Vec<Project>>(&text)
        .map_err(|e| format!("bad Modrinth projects response: {e}"))
}

pub fn updates(
    hashes: &[String],
    loaders: &[&str],
) -> Result<HashMap<String, Version>, String> {
    let body = serde_json::json!({
        "hashes": hashes,
        "loaders": loaders,
        "algorithm": "sha1",
    });
    let body_text = serde_json::to_string(&body).map_err(|e| e.to_string())?;
    let resp = agent().post(&format!("{API}/version_files/update"))
        .set("User-Agent", USER_AGENT)
        .set("Content-Type", "application/json")
        .send_string(&body_text)
        .map_err(http_err)?;
    let text = resp
        .into_string()
        .map_err(|e| format!("read Modrinth update response: {e}"))?;
    serde_json::from_str::<HashMap<String, Version>>(&text)
        .map_err(|e| format!("bad Modrinth update response: {e}"))
}

#[cfg(test)]
mod live_tests {
    use super::*;

    #[test]
    #[ignore]
    fn live_search_works() {
        let resp = search(PackType::ResourcePack, "faithful", Sort::Relevance, 0)
            .expect("live search failed");
        eprintln!("hits={} total={}", resp.hits.len(), resp.total_hits);
        assert!(!resp.hits.is_empty());
        assert!(!resp.hits[0].project_id.is_empty());
    }
}

pub fn authors(members: &[Member]) -> Vec<String> {
    let mut list: Vec<&Member> = members.iter().collect();
    list.sort_by_key(|m| m.ordering);
    let mut out = Vec::new();
    for m in list {
        let name = if !m.user.username.is_empty() {
            m.user.username.clone()
        } else if let Some(name) = &m.user.name {
            name.clone()
        } else {
            continue;
        };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}
