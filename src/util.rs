use sha1::Digest as _;
use std::io::Read;
use std::path::Path;

pub fn sha1_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut hasher = sha1::Sha1::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

pub fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

pub fn host_of(url: &str) -> Option<String> {
    let lower = url.to_ascii_lowercase();
    let rest = lower.strip_prefix("https://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    if host.is_empty() || host.contains('@') {
        return None;
    }
    Some(host.to_string())
}

pub fn allowed_modrinth_host(url: &str) -> bool {
    matches!(host_of(url).as_deref(), Some("cdn.modrinth.com"))
}

pub fn safe_filename(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.contains(':')
        || name.chars().any(|c| c.is_control())
    {
        return Err(format!("unsafe filename: {name:?}"));
    }
    Ok(name.to_string())
}

pub fn format_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

pub fn format_size(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.0} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

pub fn short_date(iso: &str) -> String {
    iso.get(0..10).unwrap_or(iso).to_string()
}

/// Turn Modrinth's HTML/Markdown project body into plain readable lines.
pub fn body_to_plain(body: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    let mut tag = String::new();
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if in_tag {
            if c == '>' {
                in_tag = false;
                let tag_lower = tag.to_ascii_lowercase();
                if tag_lower.starts_with("br") || tag_lower.starts_with("/p") || tag_lower.starts_with("/div") || tag_lower.starts_with("/h") || tag_lower.starts_with("/li") || tag_lower.starts_with("/tr") {
                    out.push('\n');
                }
                if tag_lower.starts_with("li") {
                    out.push_str("- ");
                }
                tag.clear();
            } else {
                tag.push(c);
            }
            continue;
        }
        if c == '<' {
            in_tag = true;
            continue;
        }
        out.push(c);
    }

    let decoded = out
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");

    let mut lines = Vec::new();
    for raw in decoded.lines() {
        let mut line = raw.trim().to_string();
        if line.is_empty() {
            if lines.last().is_some_and(|l: &String| !l.is_empty()) {
                lines.push(String::new());
            }
            continue;
        }
        // Markdown headings and bullets
        if let Some(rest) = line.strip_prefix("### ") {
            line = rest.to_string();
        } else if let Some(rest) = line.strip_prefix("## ") {
            line = rest.to_string();
        } else if let Some(rest) = line.strip_prefix("# ") {
            line = rest.to_string();
        } else if let Some(rest) = line.strip_prefix("- ") {
            line = format!("• {rest}");
        } else if let Some(rest) = line.strip_prefix("* ") {
            line = format!("• {rest}");
        }
        // [label](url) -> label (url)
        line = replace_markdown_links(&line);
        line = line.replace("**", "").replace("__", "").replace('`', "");
        lines.push(line);
    }
    let result = lines.join("\n");
    if result.chars().count() > 12_000 {
        truncate_chars(&result, 12_000)
    } else {
        result
    }
}

fn replace_markdown_links(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(start) = rest.find('[') {
        let Some(mid) = rest[start..].find("](") else {
            break;
        };
        let mid = start + mid;
        let Some(end) = rest[mid..].find(')') else {
            break;
        };
        let end = mid + end;
        out.push_str(&rest[..start]);
        let label = &rest[start + 1..mid];
        let url = &rest[mid + 2..end];
        if url.starts_with("http") {
            out.push_str(label);
            out.push_str(" (");
            out.push_str(url);
            out.push(')');
        } else {
            out.push_str(label);
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}
