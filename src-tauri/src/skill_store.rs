use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::dynamic_skills;

const MAX_STEPS: usize = 40_000;
const MAX_TEMPLATE: usize = 40_000;
const MAX_TRIGGERS: usize = 12;
const MAX_TOOLS: usize = 24;
const MAX_HISTORY: usize = 5;
const SKILL_EXISTS_PREFIX: &str = "SKILL_EXISTS:";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillDraft {
    #[serde(default)]
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub triggers: Vec<String>,
    #[serde(default)]
    pub steps: String,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(default)]
    pub tools: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSkill {
    pub id: String,
    pub version: String,
    pub path: String,
    pub created: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSkill {
    pub id: String,
    pub name: String,
    pub version: String,
    pub path: String,
    pub replaced: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillReference {
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillContent {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub triggers: Vec<String>,
    pub tools: Vec<String>,
    pub instructions: String,
    pub references: Vec<SkillReference>,
    pub versions: Vec<String>,
}

pub struct SkillStore {
    root: PathBuf,
}

impl SkillStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn skill_dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    pub fn save(&self, draft: &SkillDraft) -> Result<SavedSkill, String> {
        validate_draft(draft)?;

        let id = match draft.id.as_deref() {
            Some(raw) if !raw.trim().is_empty() => {
                let id = raw.trim().to_ascii_lowercase();
                if !valid_id(&id) {
                    return Err(
                        "技能 ID 只能包含小写字母、数字和连字符，长度 2-40，且不能以连字符开头或结尾"
                            .to_string(),
                    );
                }
                id
            }
            _ => slugify(&draft.name),
        };

        if crate::skills::is_builtin_id(&id) {
            return Err(format!(
                "「{id}」是内置技能，不能通过 skill_save 覆盖；请用 skill_import 导入完整技能包"
            ));
        }

        let dir = self.skill_dir(&id);
        fs::create_dir_all(&dir).map_err(|e| format!("创建技能目录失败: {e}"))?;

        let existing = read_frontmatter(&dir.join("SKILL.md"));
        if existing.is_none() && dir.join("SKILL.md").exists() {
            return Err("现有 SKILL.md 缺少合法 frontmatter，拒绝覆盖".to_string());
        }
        let (version, created) = match &existing {
            Some(parsed) => {
                backup_version(&dir, &parsed.version)?;
                let mut next = bump_patch(&parsed.version);
                while dir.join(".history").join(&next).join("SKILL.md").exists() {
                    next = bump_patch(&next);
                }
                (next, false)
            }
            None => ("1.0.0".to_string(), true),
        };

        let body = render_skill_md(draft, &id, &version);
        write_atomic(&dir.join("SKILL.md"), body.as_bytes())?;

        if let Some(template) = draft.template.as_deref() {
            if !template.trim().is_empty() {
                let refs = dir.join("references");
                fs::create_dir_all(&refs).map_err(|e| format!("创建 references 失败: {e}"))?;
                write_atomic(&refs.join("report-template.md"), template.as_bytes())?;
            }
        }

        prune_history(&dir);

        Ok(SavedSkill {
            id,
            version,
            path: dir.to_string_lossy().to_string(),
            created,
        })
    }

    pub fn import(&self, source: &Path, replace: bool) -> Result<ImportedSkill, String> {
        let source = resolve_skill_dir(source)?;
        let raw = fs::read_to_string(source.join("SKILL.md"))
            .map_err(|e| format!("读取 SKILL.md 失败: {e}"))?;
        let parsed = dynamic_skills::parse_skill(&raw)
            .ok_or("SKILL.md 缺少合法的 frontmatter 或 name 字段")?;
        let folder_id = source
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("无法读取技能目录名")?;
        let id = match parsed.id.as_deref() {
            Some(declared) => declared.trim().to_string(),
            None => folder_id.trim().to_ascii_lowercase(),
        };

        if !valid_id(&id) {
            return Err(
                "技能 ID 只能包含小写字母、数字和连字符，长度 2-40，且不能以连字符开头或结尾"
                    .to_string(),
            );
        }
        if crate::skills::is_builtin_id(&id) {
            return Err(format!("技能 ID 与内置技能冲突: {id}"));
        }

        fs::create_dir_all(&self.root).map_err(|e| format!("创建技能目录失败: {e}"))?;
        let target = self.skill_dir(&id);
        let replaced = target.exists();
        if replaced && !replace {
            return Err(format!("{SKILL_EXISTS_PREFIX}{id}"));
        }

        let token = uuid::Uuid::new_v4().to_string();
        let staging = self.root.join(format!(".import-{token}"));
        if let Err(error) = copy_skill_tree(&source, &staging) {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }

        let backup = if replaced {
            let backup = self.root.join(format!(".backup-{token}"));
            if let Err(error) = fs::rename(&target, &backup) {
                let _ = fs::remove_dir_all(&staging);
                return Err(format!("备份现有技能失败: {error}"));
            }
            Some(backup)
        } else {
            None
        };

        if let Err(error) = fs::rename(&staging, &target) {
            let _ = fs::remove_dir_all(&staging);
            if let Some(backup) = &backup {
                let _ = fs::rename(backup, &target);
            }
            return Err(format!("安装技能失败: {error}"));
        }
        if let Some(backup) = backup {
            let _ = fs::remove_dir_all(backup);
        }

        Ok(ImportedSkill {
            id,
            name: parsed.name,
            version: parsed.version,
            path: target.to_string_lossy().to_string(),
            replaced,
        })
    }

    pub fn read(&self, id: &str) -> Result<SkillContent, String> {
        if !valid_id(id) {
            return Err("技能 ID 不合法".to_string());
        }
        let dir = self.skill_dir(id);
        let content = fs::read_to_string(dir.join("SKILL.md"))
            .map_err(|_| format!("技能不存在: {id}"))?;
        let parsed = dynamic_skills::parse_skill(&content).ok_or("SKILL.md 格式不合法")?;

        let mut references = Vec::new();
        let ref_dir = dir.join("references");
        if let Ok(entries) = fs::read_dir(&ref_dir) {
            for entry in entries.flatten().take(3) {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let text = fs::read_to_string(&path).unwrap_or_default();
                references.push(SkillReference {
                    name: path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("")
                        .to_string(),
                    content: text.chars().take(4_000).collect(),
                });
            }
        }

        Ok(SkillContent {
            id: id.to_string(),
            name: parsed.name,
            version: parsed.version,
            description: parsed.description,
            triggers: parsed.triggers,
            tools: parsed.tools,
            instructions: parsed.detail.chars().take(12_000).collect(),
            references,
            versions: self.versions(id),
        })
    }

    pub fn versions(&self, id: &str) -> Vec<String> {
        if !valid_id(id) {
            return Vec::new();
        }
        let dir = self.skill_dir(id);
        let mut versions = Vec::new();
        if let Some(parsed) = read_frontmatter(&dir.join("SKILL.md")) {
            versions.push(parsed.version);
        }
        if let Ok(entries) = fs::read_dir(dir.join(".history")) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if entry.path().join("SKILL.md").exists() && !versions.contains(&name) {
                    versions.push(name);
                }
            }
        }
        versions.sort_by(|a, b| compare_versions(b, a));
        versions
    }

    pub fn restore(&self, id: &str, version: &str) -> Result<SavedSkill, String> {
        if !valid_id(id) || !valid_version(version) {
            return Err("技能 ID 或版本号不合法".to_string());
        }
        let dir = self.skill_dir(id);
        let current = read_frontmatter(&dir.join("SKILL.md"))
            .ok_or_else(|| format!("技能不存在: {id}"))?;

        if current.version == version {
            return Ok(SavedSkill {
                id: id.to_string(),
                version: version.to_string(),
                path: dir.to_string_lossy().to_string(),
                created: false,
            });
        }

        let history = dir.join(".history").join(version);
        if !history.join("SKILL.md").exists() {
            return Err(format!("版本不存在: {version}"));
        }

        backup_version(&dir, &current.version)?;

        if dir.join("references").exists() {
            fs::remove_dir_all(dir.join("references")).map_err(|e| format!("清理旧版本失败: {e}"))?;
        }
        copy_dir_files(&history, &dir)?;
        if history.join("references").exists() {
            copy_dir_files(&history.join("references"), &dir.join("references"))?;
        }

        Ok(SavedSkill {
            id: id.to_string(),
            version: version.to_string(),
            path: dir.to_string_lossy().to_string(),
            created: false,
        })
    }
}

pub fn default_store() -> SkillStore {
    SkillStore::new(dynamic_skills::skills_root())
}

pub fn save_skill(draft: &SkillDraft) -> Result<SavedSkill, String> {
    default_store().save(draft)
}

pub fn read_skill(id: &str) -> Result<SkillContent, String> {
    default_store().read(id)
}

pub fn skill_versions(id: &str) -> Vec<String> {
    default_store().versions(id)
}

pub fn restore_skill_version(id: &str, version: &str) -> Result<SavedSkill, String> {
    default_store().restore(id, version)
}

fn resolve_skill_dir(source: &Path) -> Result<PathBuf, String> {
    let root = source
        .canonicalize()
        .map_err(|_| format!("目录不存在: {}", source.display()))?;
    if !root.is_dir() {
        return Err("请选择包含 SKILL.md 的技能文件夹".to_string());
    }
    if root.join("SKILL.md").is_file() {
        return Ok(root);
    }

    let mut candidates = Vec::new();
    let entries = fs::read_dir(&root).map_err(|e| format!("读取目录失败: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && path.join("SKILL.md").is_file() {
            candidates.push(path);
        }
    }

    match candidates.len() {
        1 => Ok(candidates.remove(0)),
        0 => Err("所选文件夹内没有 SKILL.md，请选择技能目录或其上级目录".to_string()),
        _ => Err("所选文件夹包含多个技能，请直接选择其中一个技能目录".to_string()),
    }
}

fn copy_skill_tree(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("创建临时技能目录失败: {e}"))?;
    let entries = fs::read_dir(from).map_err(|e| format!("读取技能目录失败: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|e| format!("读取文件类型失败 {}: {e}", path.display()))?;
        if file_type.is_symlink() {
            continue;
        }
        let destination = to.join(entry.file_name());
        if file_type.is_dir() {
            copy_skill_tree(&path, &destination)?;
        } else if file_type.is_file() {
            fs::copy(&path, &destination)
                .map_err(|e| format!("复制文件失败 {}: {e}", path.display()))?;
        }
    }
    Ok(())
}

pub fn valid_id(id: &str) -> bool {
    let len = id.len();
    (2..=40).contains(&len)
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
}

fn valid_version(version: &str) -> bool {
    let parts: Vec<&str> = version.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

fn validate_draft(draft: &SkillDraft) -> Result<(), String> {
    if draft.name.trim().is_empty() {
        return Err("技能名称不能为空".to_string());
    }
    if draft.name.chars().count() > 80 {
        return Err("技能名称不能超过 80 个字符".to_string());
    }
    if draft.description.chars().count() > 500 {
        return Err("技能描述不能超过 500 个字符".to_string());
    }
    if draft.steps.trim().is_empty() {
        return Err("技能步骤不能为空".to_string());
    }
    if draft.steps.chars().count() > MAX_STEPS {
        return Err("技能步骤过长".to_string());
    }
    if draft
        .template
        .as_deref()
        .map(|t| t.chars().count() > MAX_TEMPLATE)
        .unwrap_or(false)
    {
        return Err("报告模板过长".to_string());
    }
    if draft.triggers.len() > MAX_TRIGGERS {
        return Err(format!("触发词最多 {MAX_TRIGGERS} 个"));
    }
    if draft.tools.len() > MAX_TOOLS {
        return Err(format!("可用工具最多 {MAX_TOOLS} 个"));
    }
    let text = format!(
        "{}{}{}",
        draft.name,
        draft.description,
        draft.steps
    );
    if text.contains('\0') {
        return Err("内容包含非法字符".to_string());
    }
    Ok(())
}

fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.chars() {
        let c = ch.to_ascii_lowercase();
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-').to_string();
    let slug = if slug.len() > 40 {
        slug[..40].trim_matches('-').to_string()
    } else {
        slug
    };
    if slug.len() >= 2 {
        return slug;
    }
    format!(
        "skill-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    )
}

fn bump_patch(version: &str) -> String {
    let parts: Vec<u64> = version
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect();
    let major = parts.first().copied().unwrap_or(1);
    let minor = parts.get(1).copied().unwrap_or(0);
    let patch = parts.get(2).copied().unwrap_or(0);
    format!("{major}.{minor}.{}", patch + 1)
}

fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parse = |v: &str| -> (u64, u64, u64) {
        let mut it = v.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
        (
            it.next().unwrap_or(0),
            it.next().unwrap_or(0),
            it.next().unwrap_or(0),
        )
    };
    parse(a).cmp(&parse(b))
}

fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn render_skill_md(draft: &SkillDraft, id: &str, version: &str) -> String {
    let triggers = draft
        .triggers
        .iter()
        .map(|t| one_line(t))
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(",");
    let tools = draft
        .tools
        .iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect::<Vec<_>>()
        .join(",");

    let mut body = draft.steps.trim().to_string();
    if draft
        .template
        .as_deref()
        .map(|t| !t.trim().is_empty())
        .unwrap_or(false)
    {
        body.push_str("\n\n## 报告模板\n\n见 `references/report-template.md`。\n");
    }

    format!(
        "---\nname: {}\nid: {}\nversion: {}\ndescription: {}\ntriggers: {}\ntools: {}\nsource: local\n---\n\n{}\n",
        one_line(&draft.name),
        id,
        version,
        one_line(&draft.description),
        triggers,
        tools,
        body
    )
}

fn read_frontmatter(path: &Path) -> Option<dynamic_skills::ParsedSkill> {
    fs::read_to_string(path)
        .ok()
        .and_then(|content| dynamic_skills::parse_skill(&content))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let tmp = path.with_extension(format!("tmp-{}", uuid::Uuid::new_v4()));
    fs::write(&tmp, bytes).map_err(|e| format!("写入失败: {e}"))?;
    if path.exists() {
        let _ = fs::remove_file(path);
    }
    fs::rename(&tmp, path).map_err(|e| format!("写入失败: {e}"))?;
    Ok(())
}

fn backup_version(dir: &Path, version: &str) -> Result<(), String> {
    let target = dir.join(".history").join(version);
    if target.join("SKILL.md").exists() {
        return Ok(());
    }
    fs::create_dir_all(&target).map_err(|e| format!("创建版本备份失败: {e}"))?;
    fs::copy(dir.join("SKILL.md"), target.join("SKILL.md"))
        .map_err(|e| format!("备份 SKILL.md 失败: {e}"))?;
    let refs = dir.join("references");
    if refs.exists() {
        copy_dir_files(&refs, &target.join("references"))?;
    }
    Ok(())
}

fn copy_dir_files(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| format!("创建目录失败: {e}"))?;
    let entries = fs::read_dir(from).map_err(|e| format!("读取目录失败: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = match path.file_name() {
            Some(name) => name,
            None => continue,
        };
        fs::copy(&path, to.join(name)).map_err(|e| format!("复制文件失败: {e}"))?;
    }
    Ok(())
}

fn prune_history(dir: &Path) {
    let history = dir.join(".history");
    let Ok(entries) = fs::read_dir(&history) else {
        return;
    };
    let mut versions: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    versions.sort_by(|a, b| compare_versions(b, a));
    for version in versions.into_iter().skip(MAX_HISTORY) {
        let _ = fs::remove_dir_all(history.join(version));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(tag: &str) -> (SkillStore, PathBuf) {
        let root = std::env::temp_dir().join(format!(
            "energymind-store-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        (SkillStore::new(&root), root)
    }

    fn temp_path(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "energymind-store-source-{}-{tag}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn draft(steps: &str) -> SkillDraft {
        SkillDraft {
            id: Some("complaint-handling".to_string()),
            name: "投诉处理".to_string(),
            description: "处理客户投诉并输出核对报告".to_string(),
            triggers: vec!["投诉".to_string(), "客诉".to_string()],
            steps: steps.to_string(),
            template: Some("# 核对报告\n\n- 问题描述\n- 处理结论".to_string()),
            tools: vec!["files_read_file".to_string()],
        }
    }

    #[test]
    fn save_read_bump_and_restore() {
        let (store, root) = temp_store("flow");

        let first = store.save(&draft("## 步骤\n1. 记录投诉")).unwrap();
        assert_eq!(first.version, "1.0.0");
        assert!(first.created);

        let content = store.read("complaint-handling").unwrap();
        assert!(content.instructions.contains("记录投诉"));
        assert_eq!(content.references.len(), 1);
        assert_eq!(content.triggers, vec!["投诉", "客诉"]);
        assert_eq!(content.tools, vec!["files_read_file"]);

        let second = store.save(&draft("## 步骤\n1. 记录投诉\n2. 核对模板")).unwrap();
        assert_eq!(second.version, "1.0.1");
        assert!(!second.created);

        let versions = store.versions("complaint-handling");
        assert_eq!(versions, vec!["1.0.1", "1.0.0"]);

        store.restore("complaint-handling", "1.0.0").unwrap();
        let restored = store.read("complaint-handling").unwrap();
        assert_eq!(restored.version, "1.0.0");
        assert!(!restored.instructions.contains("核对模板"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_invalid_explicit_id() {
        let (store, root) = temp_store("bad-id");
        let mut bad = draft("步骤");
        bad.id = Some("../escape".to_string());
        assert!(store.save(&bad).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn auto_generates_id_from_chinese_name() {
        let (store, root) = temp_store("slug");
        let mut item = draft("步骤");
        item.id = None;
        let saved = store.save(&item).unwrap();
        assert!(saved.id.starts_with("skill-"));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn imports_external_skill_directory_with_assets() {
        let (store, root) = temp_store("import");
        let parent = temp_path("external");
        let skill_dir = parent.join("engineering-file-organizer");
        fs::create_dir_all(skill_dir.join("rules")).unwrap();
        fs::create_dir_all(skill_dir.join("scripts")).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: 工程文件整理\ndescription: 按规则整理物料资料\nversion: 1.2.0\n---\n\n## 步骤\n1. 先预览\n",
        )
        .unwrap();
        fs::write(skill_dir.join("rules/departments.json"), "{}").unwrap();
        fs::write(skill_dir.join("scripts/organize.py"), "print('ok')").unwrap();

        let imported = store.import(&parent, false).unwrap();
        assert_eq!(imported.id, "engineering-file-organizer");
        assert_eq!(imported.version, "1.2.0");
        assert!(!imported.replaced);
        assert!(root.join("engineering-file-organizer/rules/departments.json").exists());
        assert!(root.join("engineering-file-organizer/scripts/organize.py").exists());

        let content = store.read("engineering-file-organizer").unwrap();
        assert!(content.instructions.contains("先预览"));

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn import_rejects_existing_skill_unless_replaced() {
        let (store, root) = temp_store("replace");
        let parent = temp_path("replace-source");
        let skill_dir = parent.join("replaceable-skill");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: 可替换技能\ndescription: test\nversion: 1.0.0\n---\n\n第一版\n",
        )
        .unwrap();

        let first = store.import(&skill_dir, false).unwrap();
        assert!(!first.replaced);
        let error = store.import(&skill_dir, false).unwrap_err();
        assert!(error.starts_with("SKILL_EXISTS:"));

        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: 可替换技能\ndescription: test\nversion: 1.1.0\n---\n\n第二版\n",
        )
        .unwrap();
        let replaced = store.import(&skill_dir, true).unwrap();
        assert!(replaced.replaced);
        assert_eq!(replaced.version, "1.1.0");
        assert!(store.read(&first.id).unwrap().instructions.contains("第二版"));

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn import_uses_declared_skill_id() {
        let (store, root) = temp_store("declared-id");
        let parent = temp_path("declared-id-source");
        let skill_dir = parent.join("source-folder");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("SKILL.md"),
            "---\nname: 声明 ID\nid: declared-skill\ndescription: test\nversion: 2.0.0\n---\n\n内容\n",
        )
        .unwrap();

        let imported = store.import(&parent, false).unwrap();
        assert_eq!(imported.id, "declared-skill");
        assert!(root.join("declared-skill/SKILL.md").exists());
        assert!(store.read("declared-skill").is_ok());

        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(&parent);
    }

    #[test]
    fn save_rejects_builtin_skill_id() {
        let (store, root) = temp_store("builtin-id");
        let mut item = draft("步骤");
        item.id = Some("organizer".to_string());
        let error = store.save(&item).unwrap_err();
        assert!(error.contains("内置技能"));
        assert!(!root.join("organizer").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
