use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub resource_packs_enabled: bool,
    pub data_packs_enabled: bool,
    pub shader_packs_enabled: bool,
    pub full_res_thumbnail: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            resource_packs_enabled: true,
            data_packs_enabled: true,
            shader_packs_enabled: true,
            full_res_thumbnail: false,
        }
    }
}

impl Config {
    fn path(config_dir: &Path) -> PathBuf {
        config_dir.join("resourcify.json")
    }

    pub fn load(config_dir: &Path) -> Self {
        let path = Self::path(config_dir);
        match std::fs::read_to_string(&path) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(_) => {
                let config = Self::default();
                config.save(config_dir);
                config
            }
        }
    }

    pub fn save(&self, config_dir: &Path) {
        let path = Self::path(config_dir);
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }

    pub fn enabled(&self, pack_type: crate::api::PackType) -> bool {
        match pack_type {
            crate::api::PackType::ResourcePack => self.resource_packs_enabled,
            crate::api::PackType::DataPack => self.data_packs_enabled,
            crate::api::PackType::ShaderPack => self.shader_packs_enabled,
        }
    }

    pub fn set_enabled(&mut self, pack_type: crate::api::PackType, value: bool) {
        match pack_type {
            crate::api::PackType::ResourcePack => self.resource_packs_enabled = value,
            crate::api::PackType::DataPack => self.data_packs_enabled = value,
            crate::api::PackType::ShaderPack => self.shader_packs_enabled = value,
        }
    }
}
