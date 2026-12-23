use crate::api::{PackType, PAGE_SIZE};
use crate::state::*;
use crate::util;
use mod_api::{ClientHost, DrawContext, GuiBlitRegion, Identifier};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;

const C_PANEL: u32 = 0xFF151A23;
const C_ROW: u32 = 0xFF11151D;
const C_ROW_HI: u32 = 0xFF1C2432;
const C_BORDER: u32 = 0xFF2B3444;
const C_BORDER_HI: u32 = 0xFF4A5A73;
const C_TEXT: u32 = 0xFFF2F5F9;
const C_MUTED: u32 = 0xFF9FA9B8;
const C_DISABLED: u32 = 0xFF5B6472;
const C_ACCENT: u32 = 0xFF3CD87A;
const C_ACCENT_BG: u32 = 0xFF1B3A2B;
const C_ERR: u32 = 0xFFFF7A7A;
const C_WARN: u32 = 0xFFFFC65C;

fn inside(r: [f32; 4], p: [f32; 2]) -> bool {
    p[0] >= r[0] && p[1] >= r[1] && p[0] < r[0] + r[2] && p[1] < r[1] + r[3]
}

fn draw_border(draw: &mut dyn DrawContext, r: [f32; 4], c: u32) {
    draw.fill([r[0], r[1], r[2], 1.0], c);
    draw.fill([r[0], r[1] + r[3] - 1.0, r[2], 1.0], c);
    draw.fill([r[0], r[1], 1.0, r[3]], c);
    draw.fill([r[0] + r[2] - 1.0, r[1], 1.0, r[3]], c);
}

fn draw_button(
    draw: &mut dyn DrawContext,
    rect: [f32; 4],
    label: &str,
    hovered: bool,
    enabled: bool,
    active: bool,
) {
    let bg = if !enabled {
        0xFF191D26
    } else if active {
        C_ACCENT_BG
    } else if hovered {
        C_ROW_HI
    } else {
        C_PANEL
    };
    draw.fill(rect, bg);
    draw_border(
        draw,
        rect,
        if active && enabled {
            C_ACCENT
        } else if hovered && enabled {
            C_BORDER_HI
        } else {
            C_BORDER
        },
    );
    let color = if !enabled {
        C_DISABLED
    } else if hovered {
        0xFFFFFFFF
    } else {
        C_TEXT
    };
    let tw = draw.text_width(label);
    draw.text(
        label,
        [
            rect[0] + (rect[2] - tw).max(0.0) / 2.0,
            rect[1] + (rect[3] - 8.0) / 2.0,
        ],
        color,
        false,
    );
}

fn button_hot(
    draw: &mut dyn DrawContext,
    hotspots: &mut Vec<Hotspot>,
    rect: [f32; 4],
    label: &str,
    mouse: [f32; 2],
    enabled: bool,
    action: Action,
) {
    let hovered = enabled && inside(rect, mouse);
    draw_button(draw, rect, label, hovered, enabled, false);
    if enabled {
        hotspots.push(Hotspot { rect, action });
    }
}

fn tab_hot(
    draw: &mut dyn DrawContext,
    hotspots: &mut Vec<Hotspot>,
    rect: [f32; 4],
    label: &str,
    mouse: [f32; 2],
    enabled: bool,
    active: bool,
    action: Action,
) {
    let hovered = enabled && inside(rect, mouse);
    draw_button(draw, rect, label, hovered, enabled, active);
    if enabled {
        hotspots.push(Hotspot { rect, action });
    }
}

fn clip_str(draw: &dyn DrawContext, s: &str, max_w: f32) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    if draw.text_width(s) <= max_w {
        return s.to_string();
    }
    let ell = draw.text_width("…");
    let mut out = String::new();
    for c in s.chars() {
        let mut test = out.clone();
        test.push(c);
        if draw.text_width(&test) + ell > max_w {
            break;
        }
        out.push(c);
    }
    out.push('…');
    out
}

fn draw_centered(
    draw: &mut dyn DrawContext,
    s: &str,
    rect: [f32; 4],
    y: f32,
    color: u32,
) {
    let text = clip_str(draw, s, rect[2]);
    let tw = draw.text_width(&text);
    draw.text(
        &text,
        [rect[0] + (rect[2] - tw) / 2.0, y],
        color,
        false,
    );
}

fn ensure_image(
    images: &mut HashMap<String, ImageState>,
    tx: &Sender<Msg>,
    url: &str,
    max_side: u32,
) -> Option<(Identifier, u32, u32)> {
    let key = format!("{max_side}|{url}");
    match images.get(&key) {
        Some(ImageState::Ready { id, w, h }) => return Some((id.clone(), *w, *h)),
        Some(ImageState::Loading) | Some(ImageState::Failed) => return None,
        None => {}
    }
    images.insert(key.clone(), ImageState::Loading);
    let tx2 = tx.clone();
    let url = url.to_string();
    std::thread::spawn(move || {
        let result = crate::downloads::fetch_image(&url, max_side);
        let _ = tx2.send(Msg::ImageLoaded { key, result });
    });
    None
}

fn draw_texture(draw: &mut dyn DrawContext, id: &Identifier, w: u32, h: u32, rect: [f32; 4]) {
    if w == 0 || h == 0 {
        return;
    }
    let region = GuiBlitRegion::new(
        [0.0, 0.0],
        [w as i32, h as i32],
        [w as i32, h as i32],
    );
    let _ = draw.draw_gui(&mut |canvas| canvas.texture(id, rect, region, 0xFFFF_FFFF));
}

fn draw_remote_image(
    draw: &mut dyn DrawContext,
    images: &mut HashMap<String, ImageState>,
    tx: &Sender<Msg>,
    url: Option<&str>,
    rect: [f32; 4],
    max_side: u32,
    fallback: &str,
) {
    draw.fill(rect, 0xFF0B0E15);
    draw_border(draw, rect, C_BORDER);
    if let Some(url) = url {
        if let Some((id, w, h)) = ensure_image(images, tx, url, max_side) {
            draw_texture(draw, &id, w, h, rect);
            return;
        }
    }
    let ch = fallback.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".to_string());
    let tw = draw.text_width(&ch);
    draw.text(
        &ch,
        [rect[0] + (rect[2] - tw) / 2.0, rect[1] + (rect[3] - 8.0) / 2.0],
        C_MUTED,
        false,
    );
}

pub fn render(
    app: &mut AppState,
    tx: &Sender<Msg>,
    draw: &mut dyn DrawContext,
    mouse: [f32; 2],
) {
    let [w, h] = draw.size();
    draw.fill_gradient([0.0, 0.0, w, h], 0xFF0A0C12, 0xFF131826);

    let AppState {
        view,
        images,
        config,
        downloads,
        modal,
        toast,
        hotspots,
        ..
    } = app;
    hotspots.clear();
    let reserve = if downloads.is_empty() { 0.0 } else { 26.0 };

    match view {
        View::Browse(b) => {
            render_browse(b, draw, images, tx, config, mouse, hotspots, w, h, reserve)
        }
        View::Project(p) => {
            render_project(p, draw, images, tx, mouse, hotspots, w, h, reserve)
        }
        View::Updates(u) => {
            render_updates(u, draw, mouse, hotspots, w, h, reserve)
        }
        View::Settings => render_settings(draw, config, mouse, hotspots, w, h, reserve),
    }

    if let Some(modal) = modal {
        render_modal(modal, draw, mouse, hotspots, w, h);
    }
    render_downloads(downloads, draw, w, h);
    render_toast(toast.as_ref(), draw, w, h);
}

fn frame(draw: &mut dyn DrawContext, w: f32, h: f32) -> ([f32; 4], f32) {
    let panel = [8.0, 8.0, w - 16.0, h - 16.0];
    draw.fill(panel, C_PANEL);
    draw_border(draw, panel, C_BORDER);
    (panel, w - 36.0)
}

fn render_browse(
    b: &mut BrowseState,
    draw: &mut dyn DrawContext,
    images: &mut HashMap<String, ImageState>,
    tx: &Sender<Msg>,
    config: &crate::config::Config,
    mouse: [f32; 2],
    hotspots: &mut Vec<Hotspot>,
    w: f32,
    h: f32,
    reserve: f32,
) {
    let (_, cw) = frame(draw, w, h);
    let x = 18.0;

    draw.text("Sunrise Resourcify", [x, 15.0], C_TEXT, true);
    let mut rx = x + cw;
    let done = [rx - 56.0, 15.0, 56.0, 20.0];
    rx -= 62.0;
    let settings = [rx - 70.0, 15.0, 70.0, 20.0];
    rx -= 76.0;
    let updates = [rx - 70.0, 15.0, 70.0, 20.0];
    button_hot(draw, hotspots, updates, "Updates", mouse, true, Action::OpenUpdates(b.pack_type));
    button_hot(draw, hotspots, settings, "Settings", mouse, true, Action::OpenSettings);
    button_hot(draw, hotspots, done, "Done", mouse, true, Action::Done);

    let mut tab_x = x;
    for pt in PackType::ALL {
        let enabled = config.enabled(pt);
        let rect = [tab_x, 42.0, 112.0, 20.0];
        tab_hot(
            draw,
            hotspots,
            rect,
            pt.short_label(),
            mouse,
            enabled,
            b.pack_type == pt,
            Action::Tab(pt),
        );
        tab_x += 118.0;
    }

    let fixed = 56.0 + 6.0 + 140.0 + 8.0 + 22.0 + 4.0 + 50.0 + 4.0 + 22.0;
    let search_w = (cw - fixed).max(120.0);
    let search = [x, 68.0, search_w, 20.0];
    draw.fill(search, 0xFF0C1018);
    draw_border(draw, search, C_BORDER);
    let (placeholder, color) = if b.query.is_empty() {
        (if b.loading { "Searching…" } else { "Search Modrinth…" }, C_MUTED)
    } else {
        (b.query.as_str(), C_TEXT)
    };
    let shown = clip_str(draw, placeholder, search_w - 12.0);
    draw.text(&shown, [search[0] + 5.0, 74.0], color, false);

    let mut bx = x + search_w + 6.0;
    let search_btn = [bx, 68.0, 56.0, 20.0];
    button_hot(draw, hotspots, search_btn, "Search", mouse, true, Action::SubmitSearch);
    bx += 56.0 + 6.0;
    let sort_btn = [bx, 68.0, 140.0, 20.0];
    button_hot(
        draw,
        hotspots,
        sort_btn,
        &format!("Sort: {}", b.sort.label()),
        mouse,
        true,
        Action::SortNext,
    );
    bx += 140.0 + 8.0;
    let prev = [bx, 68.0, 22.0, 20.0];
    button_hot(draw, hotspots, prev, "<", mouse, b.offset >= PAGE_SIZE, Action::PagePrev);
    bx += 22.0 + 4.0;
    let pages = page_count(b.total.max(b.offset + PAGE_SIZE));
    let label = format!("{}/{}", b.offset / PAGE_SIZE + 1, pages);
    draw_centered(draw, &label, [bx, 68.0, 50.0, 20.0], 74.0, C_MUTED);
    bx += 50.0 + 4.0;
    let next = [bx, 68.0, 22.0, 20.0];
    button_hot(
        draw,
        hotspots,
        next,
        ">",
        mouse,
        b.offset + PAGE_SIZE < b.total,
        Action::PageNext,
    );

    let top = 96.0;
    let bottom = (h - 18.0 - reserve).max(top + 20.0);

    if b.loading && b.hits.is_empty() {
        draw_centered(draw, "Searching Modrinth…", [x, top, cw, 30.0], top + 20.0, C_MUTED);
        return;
    }
    if let Some(err) = &b.error {
        let msg = clip_str(draw, &format!("Could not load results: {err}"), cw);
        draw.text(&msg, [x, top + 10.0], C_ERR, false);
        let retry = [x, top + 30.0, 70.0, 20.0];
        button_hot(draw, hotspots, retry, "Retry", mouse, true, Action::SubmitSearch);
        return;
    }
    if b.hits.is_empty() {
        draw_centered(draw, "No results found.", [x, top, cw, 30.0], top + 20.0, C_MUTED);
        return;
    }

    let row_h = 44.0;
    let content_h = (bottom - top).max(20.0);
    let total_h = b.hits.len() as f32 * row_h;
    let max_scroll = (total_h - content_h).max(0.0);
    if b.scroll > max_scroll {
        b.scroll = max_scroll;
    }
    let scroll = b.scroll;
    let hits = b.hits.clone();
    let pack_type = b.pack_type;
    let content = [x, top, cw, content_h];

    let _ = draw.with_scissor(content, &mut |d| {
        let mut y = top - scroll;
        for hit in &hits {
            if y + row_h > top && y < bottom {
                let r = [x, y, cw, row_h - 4.0];
                let hov = inside(r, mouse);
                d.fill(r, if hov { C_ROW_HI } else { C_ROW });
                draw_border(d, r, if hov { C_BORDER_HI } else { C_BORDER });
                let mut hit_rect = r;
                hit_rect[1] = hit_rect[1].max(top);
                hit_rect[3] = ((r[1] + r[3]).min(bottom) - hit_rect[1]).max(0.0);
                let open_action = Action::OpenProject {
                    project_id: hit.project_id.clone(),
                    title: hit.title.clone(),
                    author: hit.author.clone(),
                    icon_url: hit.icon_url.clone(),
                };
                if hit_rect[3] > 0.0 {
                    hotspots.push(Hotspot {
                        rect: hit_rect,
                        action: open_action.clone(),
                    });
                }
                let icon = [r[0] + 5.0, r[1] + 4.0, 32.0, 32.0];
                draw_remote_image(
                    d,
                    images,
                    tx,
                    hit.icon_url.as_deref(),
                    icon,
                    64,
                    &hit.title,
                );
                let tx0 = r[0] + 43.0;
                let text_w = (r[2] - 43.0 - 90.0).max(40.0);
                let title = clip_str(d, &hit.title, text_w);
                d.text(&title, [tx0, r[1] + 4.0], C_TEXT, false);
                let author = if hit.author.is_empty() {
                    "unknown"
                } else {
                    hit.author.as_str()
                };
                let meta = clip_str(
                    d,
                    &format!(
                        "by {author}  ·  {} downloads  ·  {} follows",
                        util::format_count(hit.downloads),
                        util::format_count(hit.follows)
                    ),
                    text_w,
                );
                d.text(&meta, [tx0, r[1] + 15.0], C_MUTED, false);
                let desc = clip_str(d, &hit.description, text_w);
                d.text(&desc, [tx0, r[1] + 26.0], C_MUTED, false);
                let br = [r[0] + r[2] - 82.0, r[1] + 10.0, 76.0, 20.0];
                if pack_type == PackType::DataPack {
                    button_hot(d, hotspots, br, "Versions", mouse, true, open_action);
                } else {
                    button_hot(
                        d,
                        hotspots,
                        br,
                        "Install",
                        mouse,
                        true,
                        Action::InstallLatest {
                            project_id: hit.project_id.clone(),
                            title: hit.title.clone(),
                        },
                    );
                }
            }
            y += row_h;
        }
    });
}

fn render_project(
    p: &mut ProjectState,
    draw: &mut dyn DrawContext,
    images: &mut HashMap<String, ImageState>,
    tx: &Sender<Msg>,
    mouse: [f32; 2],
    hotspots: &mut Vec<Hotspot>,
    w: f32,
    h: f32,
    reserve: f32,
) {
    let (_, cw) = frame(draw, w, h);
    let x = 18.0;

    let back = [x, 15.0, 54.0, 20.0];
    button_hot(draw, hotspots, back, "Back", mouse, true, Action::Back);
    let title = clip_str(draw, &p.title, (cw - 64.0 - 150.0).max(40.0));
    draw.text_scaled(&title, [x + 62.0, 17.0], 1.1, C_TEXT, true);

    let done = [x + cw - 56.0, 15.0, 56.0, 20.0];
    let updates = [x + cw - 56.0 - 6.0 - 74.0, 15.0, 74.0, 20.0];
    button_hot(draw, hotspots, updates, "Updates", mouse, true, Action::OpenUpdates(p.pack_type));
    button_hot(draw, hotspots, done, "Done", mouse, true, Action::Done);

    let authors = if !p.authors.is_empty() {
        p.authors.join(", ")
    } else if !p.author.is_empty() {
        p.author.clone()
    } else {
        "unknown".to_string()
    };
    let meta = if let Some(project) = &p.project {
        let license = project
            .license
            .as_ref()
            .map(|l| {
                if l.name.is_empty() {
                    l.id.clone()
                } else {
                    l.name.clone()
                }
            })
            .unwrap_or_else(|| "unknown".to_string());
        format!(
            "by {authors}  ·  {} downloads  ·  {} followers  ·  License: {license}",
            util::format_count(project.downloads),
            util::format_count(project.followers)
        )
    } else {
        format!("by {authors}")
    };
    let meta = clip_str(draw, &meta, cw);
    draw.text(&meta, [x, 42.0], C_MUTED, false);

    let tab1 = [x, 58.0, 110.0, 20.0];
    let tab2 = [x + 116.0, 58.0, 110.0, 20.0];
    tab_hot(
        draw,
        hotspots,
        tab1,
        "Description",
        mouse,
        true,
        p.tab == ProjectTab::Description,
        Action::ProjectTab(ProjectTab::Description),
    );
    tab_hot(
        draw,
        hotspots,
        tab2,
        &format!("Versions ({})", p.versions.len()),
        mouse,
        true,
        p.tab == ProjectTab::Versions,
        Action::ProjectTab(ProjectTab::Versions),
    );

    let content = [x, 84.0, cw, (h - 18.0 - reserve - 84.0).max(20.0)];
    draw.fill(content, 0xFF0C1018);
    draw_border(draw, content, C_BORDER);

    if p.loading {
        draw_centered(draw, "Loading project…", content, content[1] + 20.0, C_MUTED);
        return;
    }
    if let Some(err) = &p.error {
        let msg = clip_str(draw, &format!("Could not load project: {err}"), content[2] - 16.0);
        draw.text(&msg, [content[0] + 8.0, content[1] + 10.0], C_ERR, false);
        let retry = [content[0] + 8.0, content[1] + 30.0, 70.0, 20.0];
        button_hot(draw, hotspots, retry, "Retry", mouse, true, Action::RetryProject);
        return;
    }

    match p.tab {
        ProjectTab::Description => {
            render_project_description(p, draw, images, tx, content)
        }
        ProjectTab::Versions => {
            render_project_versions(p, draw, mouse, hotspots, content)
        }
    }
}

fn render_project_description(
    p: &mut ProjectState,
    draw: &mut dyn DrawContext,
    images: &mut HashMap<String, ImageState>,
    tx: &Sender<Msg>,
    content: [f32; 4],
) {
    let wrap_w = (content[2] - 16.0).max(60.0);
    if p.wrapped_width != wrap_w
        || (p.wrapped.is_empty() && p.body_plain.as_ref().is_some_and(|b| !b.is_empty()))
    {
        let plain = p.body_plain.clone().unwrap_or_default();
        p.wrapped = wrap_plain(draw, &plain, wrap_w);
        p.wrapped_width = wrap_w;
    }
    let gallery: Vec<String> = p
        .project
        .as_ref()
        .map(|pr| {
            pr.gallery
                .iter()
                .take(3)
                .map(|g| g.best_url().to_string())
                .filter(|u| !u.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let gallery_h = if gallery.is_empty() { 0.0 } else { 84.0 };
    let total_h = gallery_h + p.wrapped.len() as f32 * 10.0 + 16.0;
    let max_scroll = (total_h - content[3]).max(0.0);
    if p.desc_scroll > max_scroll {
        p.desc_scroll = max_scroll;
    }
    let scroll = p.desc_scroll;
    let lines = &p.wrapped;

    let _ = draw.with_scissor(content, &mut |d| {
        let mut y = content[1] + 6.0 - scroll;
        if !gallery.is_empty() {
            let gap = 6.0;
            let iw = ((content[2] - 16.0 - gap * 2.0) / 3.0).min(180.0).max(30.0);
            let ih = 78.0;
            let mut gx = content[0] + 8.0;
            for url in &gallery {
                let r = [gx, y, iw, ih];
                if r[1] + r[3] > content[1] && r[1] < content[1] + content[3] {
                    draw_remote_image(d, images, tx, Some(url.as_str()), r, 256, "img");
                }
                gx += iw + gap;
            }
            y += ih + 6.0;
        }
        for line in lines {
            if y + 10.0 > content[1] && y < content[1] + content[3] {
                let s = clip_str(d, line, content[2] - 16.0);
                d.text(&s, [content[0] + 8.0, y], C_TEXT, false);
            }
            y += 10.0;
            if y > content[1] + content[3] + 20.0 {
                break;
            }
        }
    });
}

fn wrap_plain(draw: &mut dyn DrawContext, text: &str, width: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        if para.trim().is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut cur = String::new();
        for word in para.split_whitespace() {
            if cur.is_empty() {
                if draw.text_width(word) <= width {
                    cur = word.to_string();
                } else {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        let mut test = chunk.clone();
                        test.push(ch);
                        if draw.text_width(&test) > width && !chunk.is_empty() {
                            lines.push(std::mem::take(&mut chunk));
                        }
                        chunk.push(ch);
                    }
                    cur = chunk;
                }
            } else {
                let test = format!("{cur} {word}");
                if draw.text_width(&test) <= width {
                    cur = test;
                } else {
                    lines.push(std::mem::take(&mut cur));
                    cur = word.to_string();
                }
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        if lines.len() > 500 {
            lines.push("…".to_string());
            break;
        }
    }
    lines
}

fn render_project_versions(
    p: &mut ProjectState,
    draw: &mut dyn DrawContext,
    mouse: [f32; 2],
    hotspots: &mut Vec<Hotspot>,
    content: [f32; 4],
) {
    if p.versions.is_empty() {
        draw_centered(draw, "No versions found.", content, content[1] + 20.0, C_MUTED);
        return;
    }
    let row_h = 38.0;
    let total_h = p.versions.len() as f32 * row_h + 8.0;
    let max_scroll = (total_h - content[3]).max(0.0);
    if p.ver_scroll > max_scroll {
        p.ver_scroll = max_scroll;
    }
    let scroll = p.ver_scroll;
    let title = p.title.clone();
    let pack_type = p.pack_type;
    let top = content[1];
    let bottom = content[1] + content[3];
    let versions = &p.versions;

    let _ = draw.with_scissor(content, &mut |d| {
        let mut y = top + 4.0 - scroll;
        for v in versions {
            if y + row_h > top && y < bottom {
                let r = [content[0] + 4.0, y, content[2] - 8.0, row_h - 4.0];
                let hov = inside(r, mouse);
                d.fill(r, if hov { C_ROW_HI } else { C_ROW });
                draw_border(d, r, if hov { C_BORDER_HI } else { C_BORDER });
                let name = if v.name.is_empty() {
                    v.version_number.clone()
                } else {
                    v.name.clone()
                };
                let name = clip_str(d, &name, r[2] - 94.0);
                d.text(&name, [r[0] + 5.0, r[1] + 4.0], C_TEXT, false);
                let gv = if v.game_versions.is_empty() {
                    String::new()
                } else {
                    format!("  ·  {}", util::truncate_chars(&v.game_versions.join(", "), 56))
                };
                let line2 = clip_str(
                    d,
                    &format!("{}  ·  {}{}", v.version_number, v.version_type, gv),
                    r[2] - 94.0,
                );
                let color = match v.version_type.as_str() {
                    "beta" => C_WARN,
                    "alpha" => C_ERR,
                    _ => C_MUTED,
                };
                d.text(&line2, [r[0] + 5.0, r[1] + 17.0], color, false);
                let br = [r[0] + r[2] - 82.0, r[1] + 9.0, 76.0, 20.0];
                button_hot(
                    d,
                    hotspots,
                    br,
                    "Install",
                    mouse,
                    true,
                    Action::InstallVersion {
                        version: v.clone(),
                        title: title.clone(),
                        pack_type,
                    },
                );
            }
            y += row_h;
        }
    });
}

fn render_updates(
    u: &mut UpdatesState,
    draw: &mut dyn DrawContext,
    mouse: [f32; 2],
    hotspots: &mut Vec<Hotspot>,
    w: f32,
    h: f32,
    reserve: f32,
) {
    let (_, cw) = frame(draw, w, h);
    let x = 18.0;

    let back = [x, 15.0, 54.0, 20.0];
    button_hot(draw, hotspots, back, "Back", mouse, true, Action::Back);
    let title = format!("Updates — {}", u.pack_type.label());
    draw.text_scaled(&title, [x + 62.0, 17.0], 1.1, C_TEXT, true);
    let done = [x + cw - 56.0, 15.0, 56.0, 20.0];
    let refresh = [x + cw - 56.0 - 6.0 - 70.0, 15.0, 70.0, 20.0];
    button_hot(draw, hotspots, refresh, "Refresh", mouse, true, Action::RefreshUpdates);
    button_hot(draw, hotspots, done, "Done", mouse, true, Action::Done);

    if let Some(world) = &u.world {
        let label = clip_str(draw, &format!("World: {world}"), cw);
        draw.text(&label, [x, 42.0], C_MUTED, false);
    } else {
        draw.text(&format!("Folder: {}", u.pack_type.dir_name()), [x, 42.0], C_MUTED, false);
    }

    let content = [x, 62.0, cw, (h - 18.0 - reserve - 62.0).max(20.0)];
    draw.fill(content, 0xFF0C1018);
    draw_border(draw, content, C_BORDER);

    if u.loading {
        draw_centered(draw, "Scanning installed packs…", content, content[1] + 20.0, C_MUTED);
        return;
    }
    if let Some(err) = &u.error {
        let msg = clip_str(draw, &format!("Update check failed: {err}"), content[2] - 16.0);
        draw.text(&msg, [content[0] + 8.0, content[1] + 10.0], C_ERR, false);
        let retry = [content[0] + 8.0, content[1] + 30.0, 70.0, 20.0];
        button_hot(draw, hotspots, retry, "Retry", mouse, true, Action::RefreshUpdates);
        return;
    }
    if u.entries.is_empty() {
        draw_centered(draw, "Everything is up to date.", content, content[1] + 20.0, C_ACCENT);
        return;
    }

    let row_h = 38.0;
    let total_h = u.entries.len() as f32 * row_h + 8.0;
    let max_scroll = (total_h - content[3]).max(0.0);
    if u.scroll > max_scroll {
        u.scroll = max_scroll;
    }
    let scroll = u.scroll;
    let top = content[1];
    let bottom = content[1] + content[3];
    let entries = &u.entries;

    let _ = draw.with_scissor(content, &mut |d| {
        let mut y = top + 4.0 - scroll;
        for (i, entry) in entries.iter().enumerate() {
            if y + row_h > top && y < bottom {
                let r = [content[0] + 4.0, y, content[2] - 8.0, row_h - 4.0];
                let hov = inside(r, mouse);
                d.fill(r, if hov { C_ROW_HI } else { C_ROW });
                draw_border(d, r, if hov { C_BORDER_HI } else { C_BORDER });
                let title = clip_str(d, &entry.title, r[2] - 94.0);
                d.text(&title, [r[0] + 5.0, r[1] + 4.0], C_TEXT, false);
                let old_name = entry
                    .old_path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("?");
                let new_label = if entry.version.version_number.is_empty() {
                    entry.version.name.clone()
                } else {
                    entry.version.version_number.clone()
                };
                let line2 = clip_str(
                    d,
                    &format!("{old_name}  →  {new_label}  ({})", util::short_date(&entry.version.date_published)),
                    r[2] - 94.0,
                );
                d.text(&line2, [r[0] + 5.0, r[1] + 17.0], C_MUTED, false);
                let br = [r[0] + r[2] - 82.0, r[1] + 9.0, 76.0, 20.0];
                button_hot(d, hotspots, br, "Update", mouse, true, Action::UpdateEntry(i));
            }
            y += row_h;
        }
    });
}

fn render_settings(
    draw: &mut dyn DrawContext,
    config: &crate::config::Config,
    mouse: [f32; 2],
    hotspots: &mut Vec<Hotspot>,
    w: f32,
    h: f32,
    _reserve: f32,
) {
    let (_, cw) = frame(draw, w, h);
    let x = 18.0;
    let back = [x, 15.0, 54.0, 20.0];
    button_hot(draw, hotspots, back, "Back", mouse, true, Action::Back);
    draw.text_scaled("Settings", [x + 62.0, 17.0], 1.1, C_TEXT, true);
    let done = [x + cw - 56.0, 15.0, 56.0, 20.0];
    button_hot(draw, hotspots, done, "Done", mouse, true, Action::Done);

    draw.text(
        "Choose which kinds of packs Resourcify shows and updates.",
        [x, 40.0],
        C_MUTED,
        false,
    );

    let rows: [(&str, &str, bool); 4] = [
        (
            "resource_packs_enabled",
            "Resource packs browser",
            config.resource_packs_enabled,
        ),
        ("data_packs_enabled", "Data packs browser", config.data_packs_enabled),
        ("shader_packs_enabled", "Shader packs browser", config.shader_packs_enabled),
        ("full_res_thumbnail", "Full-resolution thumbnails", config.full_res_thumbnail),
    ];
    let mut y = 62.0;
    for (key, label, value) in rows {
        let r = [x, y, cw.min(320.0), 22.0];
        let hov = inside(r, mouse);
        draw.fill(r, if hov { C_ROW_HI } else { C_ROW });
        draw_border(draw, r, if hov { C_BORDER_HI } else { C_BORDER });
        let box_rect = [r[0] + 5.0, r[1] + 5.0, 12.0, 12.0];
        draw.fill(box_rect, 0xFF0C1018);
        draw_border(draw, box_rect, if value { C_ACCENT } else { C_BORDER_HI });
        if value {
            draw.text("x", [box_rect[0] + 3.0, box_rect[1] + 2.0], C_ACCENT, false);
        }
        draw.text(label, [r[0] + 24.0, r[1] + 7.0], C_TEXT, false);
        hotspots.push(Hotspot {
            rect: r,
            action: Action::ToggleConfig(key),
        });
        y += 26.0;
    }
}

fn render_modal(
    modal: &Modal,
    draw: &mut dyn DrawContext,
    mouse: [f32; 2],
    hotspots: &mut Vec<Hotspot>,
    w: f32,
    h: f32,
) {
    draw.fill([0.0, 0.0, w, h], 0x99000000);
    let Modal::WorldPick { worlds, .. } = modal;
    let shown = worlds.len().min(8);
    let mw = 320.0_f32.min(w - 40.0);
    let row_h = 22.0;
    let mh = 42.0 + shown as f32 * row_h + 32.0;
    let x = (w - mw) / 2.0;
    let y = ((h - mh) / 2.0).max(8.0);

    draw.fill([x, y, mw, mh], C_PANEL);
    draw_border(draw, [x, y, mw, mh], C_ACCENT);
    draw.text("Select a world", [x + 10.0, y + 10.0], C_TEXT, false);
    let mut ry = y + 28.0;
    for world in worlds.iter().take(8) {
        let r = [x + 10.0, ry, mw - 20.0, 20.0];
        button_hot(draw, hotspots, r, world, mouse, true, Action::PickWorld(world.clone()));
        ry += row_h;
    }
    let cancel = [x + mw - 70.0, y + mh - 26.0, 60.0, 20.0];
    button_hot(draw, hotspots, cancel, "Cancel", mouse, true, Action::CloseModal);
}

fn render_downloads(
    downloads: &HashMap<u64, DownloadUi>,
    draw: &mut dyn DrawContext,
    w: f32,
    h: f32,
) {
    if downloads.is_empty() {
        return;
    }
    let mut entries: Vec<(u64, &DownloadUi)> = downloads.iter().map(|(id, d)| (*id, d)).collect();
    entries.sort_by_key(|(id, _)| *id);
    let shown = entries.len().min(3);
    let row_h = 13.0;
    let bh = shown as f32 * row_h + 6.0;
    let rect = [16.0, h - 16.0 - bh, w - 32.0, bh];
    draw.fill(rect, 0xEE0C1018);
    draw_border(draw, rect, C_BORDER);
    let mut y = rect[1] + 4.0;
    for (_, d) in entries.iter().rev().take(shown) {
        let (text, color) = match &d.status {
            DownloadStatus::Running => {
                let b = d.bytes.load(Ordering::Relaxed);
                let t = d.total.load(Ordering::Relaxed);
                let pct = if t > 0 {
                    format!("  {:3}%", (b.saturating_mul(100) / t).min(100))
                } else {
                    "  …".to_string()
                };
                (format!("Downloading {}{pct}", d.label), C_TEXT)
            }
            DownloadStatus::Done => (format!("Installed {}", d.label), C_ACCENT),
            DownloadStatus::Failed(e) => (format!("Failed {}: {e}", d.label), C_ERR),
        };
        let text = clip_str(draw, &text, rect[2] - 16.0);
        draw.text(&text, [rect[0] + 6.0, y], color, false);
        y += row_h;
    }
}

fn render_toast(toast: Option<&Toast>, draw: &mut dyn DrawContext, w: f32, h: f32) {
    let Some(t) = toast else { return };
    let text = clip_str(draw, &t.text, w - 80.0);
    let tw = draw.text_width(&text);
    let rect = [(w - tw - 16.0) / 2.0, h - 48.0, tw + 16.0, 18.0];
    draw.fill(rect, 0xEE1D2635);
    draw_border(draw, rect, C_ACCENT);
    draw.text(&text, [rect[0] + 8.0, rect[1] + 5.0], C_TEXT, false);
}

pub fn on_click(
    app: &mut AppState,
    tx: &Sender<Msg>,
    host: &mut dyn ClientHost,
    mouse: [f32; 2],
    button: i32,
) -> bool {
    if button != 0 {
        return true;
    }
    let action = app
        .hotspots
        .iter()
        .rev()
        .find(|h| inside(h.rect, mouse))
        .map(|h| h.action.clone());
    if let Some(action) = action {
        handle_action(app, tx, host, action);
    }
    true
}

fn handle_action(
    app: &mut AppState,
    tx: &Sender<Msg>,
    host: &mut dyn ClientHost,
    action: Action,
) {
    match action {
        Action::Tab(pt) => {
            if app.config.enabled(pt) {
                app.open_browse(tx, pt);
            } else {
                app.toast(format!("{} are disabled in Settings", pt.label()));
            }
        }
        Action::SubmitSearch => {
            if let View::Browse(b) = &app.view {
                let (pt, q, s) = (b.pack_type, b.query.clone(), b.sort);
                app.start_search(tx, pt, q, s, 0);
            }
        }
        Action::SortNext => {
            if let View::Browse(b) = &app.view {
                let (pt, q, s) = (b.pack_type, b.query.clone(), b.sort.next());
                app.start_search(tx, pt, q, s, 0);
            }
        }
        Action::SortPrev => {
            if let View::Browse(b) = &app.view {
                let (pt, q, s) = (b.pack_type, b.query.clone(), b.sort.prev());
                app.start_search(tx, pt, q, s, 0);
            }
        }
        Action::PagePrev => {
            if let View::Browse(b) = &app.view {
                if b.offset >= PAGE_SIZE {
                    let (pt, q, s, o) = (b.pack_type, b.query.clone(), b.sort, b.offset - PAGE_SIZE);
                    app.start_search(tx, pt, q, s, o);
                }
            }
        }
        Action::PageNext => {
            if let View::Browse(b) = &app.view {
                if b.offset + PAGE_SIZE < b.total {
                    let (pt, q, s, o) = (b.pack_type, b.query.clone(), b.sort, b.offset + PAGE_SIZE);
                    app.start_search(tx, pt, q, s, o);
                }
            }
        }
        Action::OpenProject {
            project_id,
            title,
            author,
            icon_url,
        } => {
            let pack_type = match &app.view {
                View::Browse(b) => b.pack_type,
                View::Project(p) => p.pack_type,
                _ => PackType::ResourcePack,
            };
            app.open_project(tx, pack_type, project_id, title, author, icon_url);
        }
        Action::ProjectTab(tab) => {
            if let View::Project(p) = &mut app.view {
                p.tab = tab;
            }
        }
        Action::Back => {
            if let Some(b) = app.last_browse.take() {
                app.view = View::Browse(b);
            } else {
                app.open_browse(tx, PackType::ResourcePack);
            }
        }
        Action::InstallLatest { project_id, title } => {
            if let View::Browse(b) = &app.view {
                let pt = b.pack_type;
                app.start_install_latest(tx, pt, project_id, title);
            }
        }
        Action::InstallVersion {
            version,
            title,
            pack_type,
        } => {
            app.start_install_version(tx, pack_type, title, version);
        }
        Action::OpenUpdates(pt) => app.begin_updates(tx, pt),
        Action::UpdateEntry(i) => app.start_update_install(tx, i),
        Action::RefreshUpdates => {
            if let View::Updates(u) = &app.view {
                let (pt, w) = (u.pack_type, u.world.clone());
                app.open_updates(tx, pt, w);
            }
        }
        Action::OpenSettings => {
            if let View::Browse(b) = &app.view {
                app.last_browse = Some(b.clone());
            }
            app.view = View::Settings;
        }
        Action::ToggleConfig(key) => {
            match key {
                "resource_packs_enabled" => {
                    app.config.resource_packs_enabled = !app.config.resource_packs_enabled
                }
                "data_packs_enabled" => app.config.data_packs_enabled = !app.config.data_packs_enabled,
                "shader_packs_enabled" => {
                    app.config.shader_packs_enabled = !app.config.shader_packs_enabled
                }
                "full_res_thumbnail" => {
                    app.config.full_res_thumbnail = !app.config.full_res_thumbnail
                }
                _ => {}
            }
            app.config.save(&app.config_dir);
        }
        Action::CloseModal => app.modal = None,
        Action::PickWorld(world) => {
            if let Some(Modal::WorldPick { purpose, .. }) = app.modal.take() {
                match purpose {
                    WorldPurpose::InstallDataPack {
                        title,
                        version_label,
                        file,
                    } => {
                        let inst = app.instance_dir.clone();
                        let dest = inst.join("saves").join(&world).join("datapacks");
                        let label = format!("{title} {version_label}");
                        app.start_install(tx, &inst, dest, file, label, None);
                    }
                    WorldPurpose::Updates { pack_type } => {
                        app.open_updates(tx, pack_type, Some(world));
                    }
                }
            }
        }
        Action::Done => {
            app.modal = None;
            host.close_screen();
        }
        Action::RetryProject => {
            if let View::Project(p) = &app.view {
                let (pt, id, title, author, icon) = (
                    p.pack_type,
                    p.project_id.clone(),
                    p.title.clone(),
                    p.author.clone(),
                    p.icon_url.clone(),
                );
                app.open_project(tx, pt, id, title, author, icon);
            }
        }
        Action::RetryUpdates => {
            if let View::Updates(u) = &app.view {
                let (pt, w) = (u.pack_type, u.world.clone());
                app.open_updates(tx, pt, w);
            }
        }
    }
}

pub fn on_scroll(app: &mut AppState, scroll: f64) -> bool {
    if app.modal.is_some() {
        return true;
    }
    let delta = -scroll as f32 * 24.0;
    match &mut app.view {
        View::Browse(b) => {
            b.scroll = (b.scroll + delta).max(0.0);
            true
        }
        View::Project(p) => {
            match p.tab {
                ProjectTab::Description => p.desc_scroll = (p.desc_scroll + delta).max(0.0),
                ProjectTab::Versions => p.ver_scroll = (p.ver_scroll + delta).max(0.0),
            }
            true
        }
        View::Updates(u) => {
            u.scroll = (u.scroll + delta).max(0.0);
            true
        }
        View::Settings => true,
    }
}

pub fn on_key(app: &mut AppState, tx: &Sender<Msg>, key: &str) -> bool {
    if app.modal.is_some() {
        if key == "key.keyboard.escape" {
            app.modal = None;
        }
        return true;
    }
    if key == "key.keyboard.escape" {
        return false;
    }
    if let View::Browse(b) = &mut app.view {
        if key == "key.keyboard.enter" {
            let (pt, q, s) = (b.pack_type, b.query.clone(), b.sort);
            app.start_search(tx, pt, q, s, 0);
            return true;
        }
        if key == "key.keyboard.backspace" {
            b.query.pop();
            return true;
        }
    }
    false
}

pub fn on_char(app: &mut AppState, c: char, modifiers: u32) -> bool {
    if app.modal.is_some() {
        return true;
    }
    if modifiers & 0x0E != 0 || c.is_control() {
        return false;
    }
    if let View::Browse(b) = &mut app.view {
        if b.query.chars().count() < 80 {
            b.query.push(c);
        }
        return true;
    }
    false
}
