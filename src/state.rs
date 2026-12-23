use crate::api::{self, PackType, Project, SearchHit, SearchResponse, Sort, Version, VersionFile, PAGE_SIZE};
use crate::config::Config;
use crate::downloads;
use crate::util;
use mod_api::{ClientHost, Identifier};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const MOD_ID: &str = "resourcify";

#[derive(Debug)]
pub enum Msg {
    SearchDone {
        request_id: u64,
        result: Result<SearchResponse, String>,
    },
    ProjectDone {
        request_id: u64,
        result: Result<ProjectBundle, String>,
    },
    UpdatesDone {
        request_id: u64,
        result: Result<Vec<downloads::UpdateEntry>, String>,
    },
    DownloadDone {
        task_id: u64,
        result: Result<String, String>,
    },
    ImageLoaded {
        key: String,
        result: Result<DecodedImage, String>,
    },
}

#[derive(Debug)]
pub struct ProjectBundle {
    pub project: Project,
    pub versions: Vec<Version>,
    pub authors: Vec<String>,
}

#[derive(Debug)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

pub enum DownloadStatus {
    Running,
    Done,
    Failed(String),
}

pub struct DownloadUi {
    pub label: String,
    pub bytes: Arc<AtomicU64>,
    pub total: Arc<AtomicU64>,
    pub status: DownloadStatus,
    pub finished_at: Option<Instant>,
}

pub enum ImageState {
    Loading,
    Ready { id: Identifier, w: u32, h: u32 },
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectTab {
    Description,
    Versions,
}

#[derive(Clone)]
pub struct BrowseState {
    pub pack_type: PackType,
    pub query: String,
    pub sort: Sort,
    pub offset: u32,
    pub total: u32,
    pub hits: Vec<SearchHit>,
    pub loading: bool,
    pub error: Option<String>,
    pub request_id: u64,
    pub scroll: f32,
}

pub struct ProjectState {
    pub pack_type: PackType,
    pub project_id: String,
    pub title: String,
    pub author: String,
    pub icon_url: Option<String>,
    pub project: Option<Project>,
    pub authors: Vec<String>,
    pub versions: Vec<Version>,
    pub loading: bool,
    pub error: Option<String>,
    pub request_id: u64,
    pub tab: ProjectTab,
    pub desc_scroll: f32,
    pub ver_scroll: f32,
    pub body_plain: Option<String>,
    pub wrapped: Vec<String>,
    pub wrapped_width: f32,
}

pub struct UpdatesState {
    pub pack_type: PackType,
    pub world: Option<String>,
    pub loading: bool,
    pub error: Option<String>,
    pub request_id: u64,
    pub entries: Vec<downloads::UpdateEntry>,
    pub scroll: f32,
}

pub enum View {
    Browse(BrowseState),
    Project(ProjectState),
    Updates(UpdatesState),
    Settings,
}

pub enum WorldPurpose {
    InstallDataPack {
        title: String,
        version_label: String,
        file: VersionFile,
    },
    Updates {
        pack_type: PackType,
    },
}

pub enum Modal {
    WorldPick {
        purpose: WorldPurpose,
        worlds: Vec<String>,
    },
}

#[derive(Clone, Debug)]
pub enum Action {
    Tab(PackType),
    SubmitSearch,
    SortNext,
    SortPrev,
    PagePrev,
    PageNext,
    OpenProject {
        project_id: String,
        title: String,
        author: String,
        icon_url: Option<String>,
    },
    ProjectTab(ProjectTab),
    Back,
    InstallLatest {
        project_id: String,
        title: String,
    },
    InstallVersion {
        version: Version,
        title: String,
        pack_type: PackType,
    },
    OpenUpdates(PackType),
    UpdateEntry(usize),
    RefreshUpdates,
    OpenSettings,
    ToggleConfig(&'static str),
    CloseModal,
    PickWorld(String),
    Done,
    RetryProject,
    RetryUpdates,
}

#[derive(Clone, Debug)]
pub struct Hotspot {
    pub rect: [f32; 4],
    pub action: Action,
}

pub struct Toast {
    pub text: String,
    pub expires: Instant,
}

pub struct AppState {
    pub initialized: bool,
    pub config: Config,
    pub config_dir: PathBuf,
    pub instance_dir: PathBuf,
    pub view: View,
    pub last_browse: Option<BrowseState>,
    pub modal: Option<Modal>,
    pub hotspots: Vec<Hotspot>,
    pub next_request: u64,
    pub next_task: u64,
    pub downloads: HashMap<u64, DownloadUi>,
    pub images: HashMap<String, ImageState>,
    pub toast: Option<Toast>,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            initialized: false,
            config: Config::default(),
            config_dir: PathBuf::new(),
            instance_dir: PathBuf::new(),
            view: View::Browse(BrowseState {
                pack_type: PackType::ResourcePack,
                query: String::new(),
                sort: Sort::Relevance,
                offset: 0,
                total: 0,
                hits: Vec::new(),
                loading: false,
                error: None,
                request_id: 0,
                scroll: 0.0,
            }),
            last_browse: None,
            modal: None,
            hotspots: Vec::new(),
            next_request: 0,
            next_task: 0,
            downloads: HashMap::new(),
            images: HashMap::new(),
            toast: None,
        }
    }
}

impl AppState {
    pub fn next_request(&mut self) -> u64 {
        self.next_request += 1;
        self.next_request
    }

    pub fn next_task(&mut self) -> u64 {
        self.next_task += 1;
        self.next_task
    }

    pub fn toast(&mut self, text: impl Into<String>) {
        self.toast = Some(Toast {
            text: text.into(),
            expires: Instant::now() + Duration::from_secs(6),
        });
    }

    pub fn tick(&mut self) {
        let now = Instant::now();
        self.downloads.retain(|_, d| match d.finished_at {
            Some(at) => now.duration_since(at) < Duration::from_secs(6),
            None => true,
        });
        if self.toast.as_ref().is_some_and(|t| now >= t.expires) {
            self.toast = None;
        }
    }

    pub fn list_worlds(&self) -> Vec<String> {
        let mut worlds = Vec::new();
        let saves = self.instance_dir.join("saves");
        if let Ok(entries) = std::fs::read_dir(&saves) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && path.join("level.dat").is_file() {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        worlds.push(name.to_string());
                    }
                }
            }
        }
        worlds.sort();
        worlds
    }

    pub fn open_browse(&mut self, tx: &Sender<Msg>, pack_type: PackType) {
        self.start_search(tx, pack_type, String::new(), Sort::Relevance, 0);
    }

    pub fn start_search(
        &mut self,
        tx: &Sender<Msg>,
        pack_type: PackType,
        query: String,
        sort: Sort,
        offset: u32,
    ) {
        let request_id = self.next_request();
        self.view = View::Browse(BrowseState {
            pack_type,
            query: query.clone(),
            sort,
            offset,
            total: 0,
            hits: Vec::new(),
            loading: true,
            error: None,
            request_id,
            scroll: 0.0,
        });
        let tx2 = tx.clone();
        std::thread::spawn(move || {
            let result = api::search(pack_type, &query, sort, offset);
            let _ = tx2.send(Msg::SearchDone { request_id, result });
        });
    }

    pub fn open_project(
        &mut self,
        tx: &Sender<Msg>,
        pack_type: PackType,
        project_id: String,
        title: String,
        author: String,
        icon_url: Option<String>,
    ) {
        if let View::Browse(b) = &self.view {
            self.last_browse = Some(b.clone());
        }
        let request_id = self.next_request();
        self.view = View::Project(ProjectState {
            pack_type,
            project_id: project_id.clone(),
            title,
            author,
            icon_url,
            project: None,
            authors: Vec::new(),
            versions: Vec::new(),
            loading: true,
            error: None,
            request_id,
            tab: ProjectTab::Description,
            desc_scroll: 0.0,
            ver_scroll: 0.0,
            body_plain: None,
            wrapped: Vec::new(),
            wrapped_width: 0.0,
        });
        let tx2 = tx.clone();
        std::thread::spawn(move || {
            let result = (|| -> Result<ProjectBundle, String> {
                let project = api::project(&project_id)?;
                let mut versions = api::versions(&project_id)?;
                versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
                let members = api::members(&project_id).unwrap_or_default();
                let authors = api::authors(&members);
                Ok(ProjectBundle {
                    project,
                    versions,
                    authors,
                })
            })();
            let _ = tx2.send(Msg::ProjectDone { request_id, result });
        });
    }

    pub fn open_updates(
        &mut self,
        tx: &Sender<Msg>,
        pack_type: PackType,
        world: Option<String>,
    ) {
        if let View::Browse(b) = &self.view {
            self.last_browse = Some(b.clone());
        }
        let request_id = self.next_request();
        self.view = View::Updates(UpdatesState {
            pack_type,
            world: world.clone(),
            loading: true,
            error: None,
            request_id,
            entries: Vec::new(),
            scroll: 0.0,
        });
        let instance_dir = self.instance_dir.clone();
        let tx2 = tx.clone();
        std::thread::spawn(move || {
            let result = downloads::scan_updates(&instance_dir, pack_type, world.as_deref());
            let _ = tx2.send(Msg::UpdatesDone { request_id, result });
        });
    }

    pub fn begin_updates(&mut self, tx: &Sender<Msg>, pack_type: PackType) {
        if pack_type == PackType::DataPack {
            let worlds = self.list_worlds();
            if worlds.is_empty() {
                self.toast("No worlds found in saves/");
                return;
            }
            self.modal = Some(Modal::WorldPick {
                purpose: WorldPurpose::Updates { pack_type },
                worlds,
            });
        } else {
            self.open_updates(tx, pack_type, None);
        }
    }

    pub fn begin_download(&mut self, label: String) -> (u64, Arc<AtomicU64>, Arc<AtomicU64>) {
        let task_id = self.next_task();
        let bytes = Arc::new(AtomicU64::new(0));
        let total = Arc::new(AtomicU64::new(0));
        self.downloads.insert(
            task_id,
            DownloadUi {
                label,
                bytes: bytes.clone(),
                total: total.clone(),
                status: DownloadStatus::Running,
                finished_at: None,
            },
        );
        (task_id, bytes, total)
    }

    pub fn start_install(
        &mut self,
        tx: &Sender<Msg>,
        instance_dir: &Path,
        dest_dir: PathBuf,
        file: VersionFile,
        label: String,
        remove_after: Option<PathBuf>,
    ) {
        if let Err(e) = downloads::validate_file(&file) {
            self.toast(format!("Cannot install: {e}"));
            return;
        }
        let (task_id, bytes, total) = self.begin_download(label.clone());
        let tx2 = tx.clone();
        let instance_dir = instance_dir.to_path_buf();
        std::thread::spawn(move || {
            let result = downloads::download_and_install(
                &instance_dir,
                &dest_dir,
                &file,
                &bytes,
                &total,
                remove_after.as_deref(),
            )
            .map(|_| label);
            let _ = tx2.send(Msg::DownloadDone { task_id, result });
        });
    }

    pub fn start_install_version(
        &mut self,
        tx: &Sender<Msg>,
        pack_type: PackType,
        title: String,
        version: Version,
    ) {
        let Some(file) = version.primary_file().cloned() else {
            self.toast("That version has no downloadable file");
            return;
        };
        let version_label = if version.version_number.is_empty() {
            version.name.clone()
        } else {
            version.version_number.clone()
        };
        if pack_type == PackType::DataPack {
            let worlds = self.list_worlds();
            if worlds.is_empty() {
                self.toast("No worlds found in saves/");
                return;
            }
            self.modal = Some(Modal::WorldPick {
                purpose: WorldPurpose::InstallDataPack {
                    title,
                    version_label,
                    file,
                },
                worlds,
            });
            return;
        }
        let dest_dir = self.instance_dir.join(pack_type.dir_name());
        let label = format!("{title} {version_label}");
        let instance_dir = self.instance_dir.clone();
        self.start_install(tx, &instance_dir, dest_dir, file, label, None);
    }

    pub fn start_install_latest(
        &mut self,
        tx: &Sender<Msg>,
        pack_type: PackType,
        project_id: String,
        title: String,
    ) {
        if pack_type == PackType::DataPack {
            self.open_project(
                tx,
                pack_type,
                project_id,
                title,
                String::new(),
                None,
            );
            return;
        }
        let (task_id, bytes, total) = self.begin_download(format!("{title} (latest)"));
        let tx2 = tx.clone();
        let instance_dir = self.instance_dir.clone();
        let dest_dir = instance_dir.join(pack_type.dir_name());
        std::thread::spawn(move || {
            let result = (|| -> Result<(), String> {
                let mut versions = api::versions(&project_id)?;
                versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));
                let version = versions
                    .into_iter()
                    .find(|v| v.primary_file().is_some())
                    .ok_or_else(|| "that project has no downloadable version".to_string())?;
                let file = version.primary_file().ok_or("no file")?.clone();
                downloads::validate_file(&file)?;
                downloads::download_and_install(
                    &instance_dir,
                    &dest_dir,
                    &file,
                    &bytes,
                    &total,
                    None,
                )?;
                Ok(())
            })();
            let result = result.map(|_| title);
            let _ = tx2.send(Msg::DownloadDone { task_id, result });
        });
    }

    pub fn start_update_install(&mut self, tx: &Sender<Msg>, index: usize) {
        let entry = match &self.view {
            View::Updates(u) => u.entries.get(index).cloned(),
            _ => None,
        };
        let Some(entry) = entry else { return };
        let dest_dir = entry
            .old_path
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| self.instance_dir.clone());
        let label = format!("{} {}", entry.title, entry.version.version_number);
        let instance_dir = self.instance_dir.clone();
        self.start_install(
            tx,
            &instance_dir,
            dest_dir,
            entry.file,
            label,
            Some(entry.old_path),
        );
    }

    pub fn handle_msg(&mut self, msg: Msg, host: &mut dyn ClientHost) {
        match msg {
            Msg::SearchDone { request_id, result } => {
                if let View::Browse(b) = &mut self.view {
                    if b.request_id == request_id {
                        b.loading = false;
                        match result {
                            Ok(resp) => {
                                b.hits = resp.hits;
                                b.total = resp.total_hits;
                                b.error = None;
                            }
                            Err(e) => b.error = Some(e),
                        }
                    }
                }
            }
            Msg::ProjectDone { request_id, result } => {
                if let View::Project(p) = &mut self.view {
                    if p.request_id == request_id {
                        p.loading = false;
                        match result {
                            Ok(bundle) => {
                                p.title = bundle.project.title.clone();
                                p.icon_url = bundle.project.icon_url.clone();
                                p.body_plain = Some(util::body_to_plain(&bundle.project.body));
                                p.wrapped.clear();
                                p.wrapped_width = 0.0;
                                p.project = Some(bundle.project);
                                p.authors = bundle.authors;
                                p.versions = bundle.versions;
                                p.error = None;
                            }
                            Err(e) => p.error = Some(e),
                        }
                    }
                }
            }
            Msg::UpdatesDone { request_id, result } => {
                if let View::Updates(u) = &mut self.view {
                    if u.request_id == request_id {
                        u.loading = false;
                        match result {
                            Ok(entries) => {
                                u.entries = entries;
                                u.error = None;
                            }
                            Err(e) => u.error = Some(e),
                        }
                    }
                }
            }
            Msg::DownloadDone { task_id, result } => {
                let mut toast_text = None;
                if let Some(d) = self.downloads.get_mut(&task_id) {
                    match result {
                        Ok(label) => {
                            d.status = DownloadStatus::Done;
                            d.label = label.clone();
                            toast_text = Some(format!("Installed {label}"));
                        }
                        Err(e) => {
                            d.status = DownloadStatus::Failed(e.clone());
                            toast_text = Some(format!("Download failed: {e}"));
                        }
                    }
                    d.finished_at = Some(Instant::now());
                }
                if let Some(text) = toast_text {
                    self.toast(text);
                }
            }
            Msg::ImageLoaded { key, result } => match result {
                Ok(img) => {
                    let id_text = format!("resourcify:img/{:016x}", fnv1a(key.as_bytes()));
                    match Identifier::parse(&id_text) {
                        Ok(id) => match host.create_dynamic_texture(&id, img.width, img.height, 1, &img.rgba) {
                            Ok(()) => {
                                self.images.insert(
                                    key,
                                    ImageState::Ready {
                                        id,
                                        w: img.width,
                                        h: img.height,
                                    },
                                );
                            }
                            Err(e) => {
                                log::warn!("resourcify: could not create texture: {e:?}");
                                self.images.insert(key, ImageState::Failed);
                            }
                        },
                        Err(e) => {
                            log::warn!("resourcify: bad texture id: {e:?}");
                            self.images.insert(key, ImageState::Failed);
                        }
                    }
                }
                Err(e) => {
                    log::warn!("resourcify: image failed: {e}");
                    self.images.insert(key, ImageState::Failed);
                }
            },
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn page_count(total: u32) -> u32 {
    total.div_ceil(PAGE_SIZE).max(1)
}
