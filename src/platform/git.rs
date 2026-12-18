use super::new_command;
pub use crate::repository::{BRANCH_FETCH_CONCURRENCY, GitStatusCode, RepoProject};
use crate::resource::text::{self, RepoText};
use anyhow::{Context, Result, bail};
use quick_xml::events::Event;
use quick_xml::{Reader, XmlVersion};
use std::collections::BTreeSet;
use std::path::Path;
pub fn is_repo_dir(path: &Path) -> bool {
    path.join(".repo/manifests/default.xml").exists()
}

pub fn parse_repo_manifest(repo_path: &str) -> Result<Vec<RepoProject>> {
    let manifest_path = Path::new(repo_path).join(".repo/manifests/default.xml");
    if !manifest_path.exists() {
        bail!("{}", text::text(RepoText::NoManifestFile));
    }

    let content = std::fs::read_to_string(&manifest_path).with_context(|| {
        text::format(
            RepoText::ErrManifestRead,
            &[("path", &manifest_path.display().to_string())],
        )
    })?;

    let mut reader = Reader::from_str(&content);
    reader.config_mut().trim_text(true);

    let mut projects = Vec::new();
    let mut buf = Vec::new();
    let mut default_revision: Option<String> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) if e.name().as_ref() == "default" => {
                for attr in e.attributes().flatten() {
                    if attr.key.as_ref() == "revision" {
                        default_revision = attr
                            .normalized_value(XmlVersion::Implicit1_0)
                            .ok()
                            .map(|v| v.into_owned());
                    }
                }
            }
            Ok(Event::Start(ref e)) | Ok(Event::Empty(ref e)) if e.name().as_ref() == "project" => {
                let mut path = None;
                let mut name = None;
                let mut revision = None;
                for attr in e.attributes().flatten() {
                    match attr.key.as_ref() {
                        "path" => {
                            path = attr
                                .normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        }
                        "name" => {
                            name = attr
                                .normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        }
                        "revision" => {
                            revision = attr
                                .normalized_value(XmlVersion::Implicit1_0)
                                .ok()
                                .map(|v| v.into_owned())
                        }
                        _ => {}
                    }
                }
                if let (Some(p), Some(n)) = (path, name) {
                    let xml_branch = revision.or(default_revision.clone());
                    projects.push(RepoProject {
                        path: p,
                        name: n,
                        xml_branch,
                        local_branch: None,
                        actual_remote_branch: None,
                        status_codes: Vec::new(),
                    });
                }
            }
            Ok(Event::Eof) => break,
            Err(error) => {
                let offset = (reader.error_position() as usize).min(content.len());
                let line = content[..offset].bytes().filter(|b| *b == b'\n').count() + 1;
                bail!(
                    "{}：{}",
                    text::format(RepoText::ErrManifestLine, &[("line", &line.to_string())]),
                    error
                )
            }
            _ => {}
        }
        buf.clear();
    }

    Ok(projects)
}

pub fn fetch_single_project_branch(
    repo_path: &str,
    project_path: &str,
) -> (Option<String>, Option<String>) {
    let project_dir = Path::new(repo_path).join(project_path);
    if !project_dir.exists() {
        return (None, None);
    }

    let local = new_command("git")
        .current_dir(&project_dir)
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string());

    let remote = new_command("git")
        .current_dir(&project_dir)
        .args(["rev-parse", "--abbrev-ref", "@{upstream}"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string());

    (local, remote)
}

pub fn fetch_single_project_status_summary(
    repo_path: &str,
    project_path: &str,
) -> Vec<GitStatusCode> {
    let Ok(lines) = fetch_single_project_status_lines_ignoring_symlinks(repo_path, project_path)
    else {
        return Vec::new();
    };
    let mut unique = BTreeSet::new();

    for line in lines {
        let bytes = line.as_bytes();
        if bytes.len() < 2 {
            continue;
        }
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        for code in map_git_status_chars(x, y) {
            unique.insert(code);
        }
    }

    unique.into_iter().collect()
}

pub fn fetch_single_project_status_lines(
    repo_path: &str,
    project_path: &str,
) -> Result<Vec<String>> {
    let project_dir = Path::new(repo_path).join(project_path);
    if !project_dir.exists() {
        return Ok(Vec::new());
    }

    let output = new_command("git")
        .current_dir(&project_dir)
        .args(["status", "-s"])
        .output()
        .context(text::text(RepoText::ErrRunGitStatus))?;
    if !output.status.success() {
        bail!(
            "{}",
            text::format(
                RepoText::ErrGitStatusNonZero,
                &[(
                    "error",
                    &String::from_utf8_lossy(&output.stderr).trim().to_string()
                )],
            )
        );
    }

    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.trim_end().to_string())
        .filter(|line| !line.is_empty())
        .collect())
}

pub fn fetch_single_project_status_lines_ignoring_symlinks(
    repo_path: &str,
    project_path: &str,
) -> Result<Vec<String>> {
    let lines = fetch_single_project_status_lines(repo_path, project_path)?;
    let project_dir = Path::new(repo_path).join(project_path);
    Ok(lines
        .into_iter()
        .filter(|line| {
            parse_git_status_path(line)
                .as_deref()
                .is_none_or(|p| !is_tracked_symlink_path(&project_dir, p))
        })
        .collect())
}

fn map_git_status_chars(x: char, y: char) -> Vec<GitStatusCode> {
    let mut codes = BTreeSet::new();

    if x == '?' && y == '?' {
        codes.insert(GitStatusCode::Untracked);
    }

    for ch in [x, y] {
        match ch {
            'A' => {
                codes.insert(GitStatusCode::Added);
            }
            'M' => {
                codes.insert(GitStatusCode::Modified);
            }
            'D' => {
                codes.insert(GitStatusCode::Deleted);
            }
            'R' => {
                codes.insert(GitStatusCode::Renamed);
            }
            'C' => {
                codes.insert(GitStatusCode::Copied);
            }
            'U' => {
                codes.insert(GitStatusCode::Unmerged);
            }
            _ => {}
        }
    }

    codes.into_iter().collect()
}

fn parse_git_status_path(line: &str) -> Option<String> {
    let mut chars = line.chars();
    chars.next()?;
    chars.next()?;
    let rest: String = chars.collect();
    let raw = rest.trim_start();
    if raw.is_empty() {
        return None;
    }

    let candidate = if let Some((_, dst)) = raw.split_once(" -> ") {
        dst.trim()
    } else {
        raw
    };
    if candidate.is_empty() {
        return None;
    }

    Some(strip_wrapping_quotes(candidate))
}

fn strip_wrapping_quotes(value: &str) -> String {
    if value.len() >= 2 && value.starts_with('"') && value.ends_with('"') {
        value[1..value.len() - 1].to_string()
    } else {
        value.to_string()
    }
}

fn is_tracked_symlink_path(project_dir: &Path, relative_path: &str) -> bool {
    let output = new_command("git")
        .current_dir(project_dir)
        .args(["ls-files", "--stage", "--", relative_path])
        .output();

    let Ok(output) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }

    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .any(|mode| mode == "120000")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manifest_parse_error_reports_line_number() {
        let repo = std::env::temp_dir().join(format!("fka-manifest-{}", std::process::id()));
        let manifests = repo.join(".repo/manifests");
        std::fs::create_dir_all(&manifests).unwrap();
        std::fs::write(
            manifests.join("default.xml"),
            "<manifest>\n  <project path=\"a\" name=\"a\">\n</manifest>\n",
        )
        .unwrap();

        let error = parse_repo_manifest(&repo.to_string_lossy())
            .unwrap_err()
            .to_string();
        let _ = std::fs::remove_dir_all(&repo);

        assert!(error.contains("第 3 行"), "unexpected error: {error}");
    }
}
