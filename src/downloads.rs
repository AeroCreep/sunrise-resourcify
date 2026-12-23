use crate::api::{self, PackType, Version, VersionFile};
use crate::state::DecodedImage;
use crate::util;
use sha2::{Digest, Sha512};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Debug)]
pub struct UpdateEntry {
    pub old_path: PathBuf,
    pub title: String,
    pub icon_url: Option<String>,
    pub version: Version,
    pub file: VersionFile,
}

pub fn validate_file(file: &VersionFile) -> Result<(), String> {
    util::safe_filename(&file.filename)?;
    if !util::allowed_modrinth_host(&file.url) {
        return Err(format!("file is not from cdn.modrinth.com: {}", file.url));
    }
    if file.hashes.sha512.as_deref().is_none_or(|s| s.len() != 128) {
        return Err("file has no usable SHA-512 checksum".to_string());
    }
    Ok(())
}

pub fn download_and_install(
    instance_dir: &Path,
    dest_dir: &Path,
    file: &VersionFile,
    bytes: &AtomicU64,
    total: &AtomicU64,
    remove_after: Option<&Path>,
) -> Result<PathBuf, String> {
    validate_file(file)?;
    let filename = util::safe_filename(&file.filename)?;
    let want = file.hashes.sha512.clone().unwrap_or_default();
    total.store(file.size, Ordering::Relaxed);

    let temp_dir = instance_dir.join("resourcify-temp");
    std::fs::create_dir_all(&temp_dir)
        .map_err(|e| format!("could not create temp folder: {e}"))?;
    let temp_path = temp_dir.join(format!(
        "dl-{}-{}.tmp",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    let result = (|| -> Result<(), String> {
        let resp = api::agent()
            .get(&file.url)
            .set("User-Agent", api::USER_AGENT)
            .call()
            .map_err(|e| format!("download failed: {e}"))?;
        let mut reader = resp.into_reader();
        let mut out = std::fs::File::create(&temp_path)
            .map_err(|e| format!("could not create temp file: {e}"))?;
        let mut hasher = Sha512::new();
        let mut buf = [0u8; 64 * 1024];
        let mut done: u64 = 0;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| format!("download read failed: {e}"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])
                .map_err(|e| format!("could not write download: {e}"))?;
            hasher.update(&buf[..n]);
            done += n as u64;
            bytes.store(done, Ordering::Relaxed);
        }
        out.flush().map_err(|e| format!("flush failed: {e}"))?;
        drop(out);

        let got = util::hex(&hasher.finalize());
        if !got.eq_ignore_ascii_case(&want) {
            return Err("SHA-512 checksum did not match".to_string());
        }
        std::fs::create_dir_all(dest_dir)
            .map_err(|e| format!("could not create destination folder: {e}"))?;
        let dest = dest_dir.join(&filename);
        if dest.exists() {
            std::fs::remove_file(&dest)
                .map_err(|e| format!("could not replace {}: {e}", dest.display()))?;
        }
        std::fs::rename(&temp_path, &dest)
            .map_err(|e| format!("could not move downloaded file into place: {e}"))?;
        if let Some(old) = remove_after {
            if old != dest.as_path() && old.exists() {
                let _ = std::fs::remove_file(old);
            }
        }
        Ok(())
    })();

    if result.is_err() {
        let _ = std::fs::remove_file(&temp_path);
    }
    result?;
    Ok(dest_dir.join(&filename))
}

pub fn scan_updates(
    instance_dir: &Path,
    pack_type: PackType,
    world: Option<&str>,
) -> Result<Vec<UpdateEntry>, String> {
    let dir = match pack_type {
        PackType::ResourcePack => instance_dir.join("resourcepacks"),
        PackType::ShaderPack => instance_dir.join("shaderpacks"),
        PackType::DataPack => {
            let Some(world) = world else {
                return Err("no world selected".to_string());
            };
            instance_dir.join("saves").join(world).join("datapacks")
        }
    };
    let files = collect_zips(&dir, 0);
    if files.is_empty() {
        return Ok(Vec::new());
    }

    let mut hash_to_path: HashMap<String, PathBuf> = HashMap::new();
    let mut hashes: Vec<String> = Vec::new();
    for path in files {
        if let Ok(hash) = util::sha1_file(&path) {
            if !hash_to_path.contains_key(&hash) {
                hashes.push(hash.clone());
            }
            hash_to_path.entry(hash).or_insert(path);
        }
    }
    if hashes.is_empty() {
        return Ok(Vec::new());
    }

    let found = api::updates(&hashes, pack_type.update_loaders())?;
    let mut raw: Vec<(PathBuf, Version, VersionFile)> = Vec::new();
    for (hash, version) in found {
        let Some(old_path) = hash_to_path.get(&hash) else {
            continue;
        };
        let Some(file) = version.primary_file().cloned() else {
            continue;
        };
        if let Some(new_sha1) = &file.hashes.sha1 {
            if new_sha1.eq_ignore_ascii_case(&hash) {
                continue;
            }
            if hash_to_path.contains_key(new_sha1) {
                continue;
            }
        }
        raw.push((old_path.clone(), version, file));
    }

    let mut ids: Vec<String> = raw
        .iter()
        .map(|(_, v, _)| v.project_id.clone())
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    let projects = if ids.is_empty() {
        Vec::new()
    } else {
        api::projects_by_ids(&ids).unwrap_or_default()
    };
    let titles: HashMap<String, (String, Option<String>)> = projects
        .into_iter()
        .map(|p| (p.id, (p.title, p.icon_url)))
        .collect();

    Ok(raw
        .into_iter()
        .map(|(old_path, version, file)| {
            let (title, icon_url) = titles
                .get(&version.project_id)
                .cloned()
                .unwrap_or((version.project_id.clone(), None));
            UpdateEntry {
                old_path,
                title,
                icon_url,
                version,
                file,
            }
        })
        .collect())
}

fn collect_zips(dir: &Path, depth: u32) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if depth > 4 {
        return out;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let Ok(ty) = entry.file_type() else { continue };
        let path = entry.path();
        if ty.is_dir() {
            out.extend(collect_zips(&path, depth + 1));
        } else if ty.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
        {
            out.push(path);
        }
    }
    out
}

pub fn fetch_image(url: &str, max_side: u32) -> Result<DecodedImage, String> {
    if !util::allowed_modrinth_host(url) {
        return Err("image host is not allowed".to_string());
    }
    let resp = api::agent()
        .get(url)
        .set("User-Agent", api::USER_AGENT)
        .call()
        .map_err(|e| format!("image request failed: {e}"))?;
    if let Some(len) = resp
        .header("Content-Length")
        .and_then(|v| v.parse::<u64>().ok())
    {
        if len > 16 * 1024 * 1024 {
            return Err("image is too large".to_string());
        }
    }
    let mut data = Vec::new();
    resp.into_reader()
        .take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("image read failed: {e}"))?;
    if data.len() > 16 * 1024 * 1024 {
        return Err("image is too large".to_string());
    }
    let img = image::load_from_memory(&data).map_err(|e| format!("image decode failed: {e}"))?;
    if img.width() == 0 || img.height() == 0 {
        return Err("image has no pixels".to_string());
    }
    let img = if img.width() > max_side || img.height() > max_side {
        img.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Ok(DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}
