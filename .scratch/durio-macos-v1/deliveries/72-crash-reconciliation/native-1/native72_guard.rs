//! 仅原生观察的前置守卫，产品候选不包含本模块；Host::launch 前先验证 Tauri 实际解析结果。
use std::path::{Path, PathBuf};

const BASE: &str = "/private/tmp/durio-t72-native-20261106-1";
const SHORT: &str = "/private/tmp/t72n1";
const ID: &str = "app.durio.desktop.dev.native72";
const MARKER: &str = "durio-p1-t72-native-20261106-1-v2";

pub struct Checked {
    pub data: PathBuf,
    pub cache: PathBuf,
}

pub fn before_host(data: PathBuf, cache: PathBuf) -> Result<Checked, String> {
    check(Path::new(BASE), Path::new(SHORT), data, cache)
}

fn check(base: &Path, short: &Path, data: PathBuf, cache: PathBuf) -> Result<Checked, String> {
    let data_suffix = format!("home/Library/Application Support/{ID}");
    let cache_suffix = format!("home/Library/Caches/{ID}");
    // 先做词法 allowlist；不对默认区或任何外部目录做 stat、canonicalize 或文件读取。
    for (actual, suffix) in [(&data, &data_suffix), (&cache, &cache_suffix)] {
        if actual != &base.join(suffix) && actual != &short.join(suffix) {
            return Err(format!("native72 refused before Host::launch: outside allowlist: {}", actual.display()));
        }
    }
    if base.canonicalize().map_err(|e| e.to_string())? != base {
        return Err("native72 base is not canonical".into());
    }
    if !short.is_symlink() || short.canonicalize().map_err(|e| e.to_string())? != base {
        return Err("native72 short HOME is not this isolated base".into());
    }
    for suffix in [&data_suffix, &cache_suffix] {
        let expected = base.join(suffix);
        let mut parent = expected.as_path();
        while parent != base {
            if parent.is_symlink() {
                return Err(format!("native72 symlink refused before Host::launch: {}", parent.display()));
            }
            parent = parent.parent().ok_or("missing isolated ancestor")?;
        }
    }
    let marker_path = base.join("native72-marker.json");
    if marker_path.is_symlink() {
        return Err("native72 marker symlink refused".into());
    }
    let marker: serde_json::Value = serde_json::from_slice(&std::fs::read(marker_path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    if marker["testMarker"] != MARKER || marker["enabled"] != true
        || marker["appData"] != base.join(&data_suffix).to_string_lossy().as_ref()
        || marker["appCache"] != base.join(&cache_suffix).to_string_lossy().as_ref()
    {
        return Err("native72 required marker/path binding refused before Host::launch".into());
    }
    eprintln!("[native72] before Host::launch checked resolved data={} cache={}", data.display(), cache.display());
    Ok(Checked { data, cache })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, PathBuf, PathBuf, PathBuf, PathBuf) {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().canonicalize().unwrap().join("base");
        std::fs::create_dir(&base).unwrap();
        let short = base.with_file_name("short");
        std::os::unix::fs::symlink(&base, &short).unwrap();
        let data = base.join(format!("home/Library/Application Support/{ID}"));
        let cache = base.join(format!("home/Library/Caches/{ID}"));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&cache).unwrap();
        let marker = serde_json::json!({"testMarker":MARKER,"enabled":true,"appData":data,"appCache":cache});
        std::fs::write(base.join("native72-marker.json"),serde_json::to_vec(&marker).unwrap()).unwrap();
        (temp,base,short,data,cache)
    }
    #[test]
    fn tauri_resolved_data_and_cache_must_both_match_the_allowlist_before_host_can_start() {
        let (_temp,base,short,data,cache) = fixture();
        let checked = check(&base,&short,data.clone(),cache.clone()).unwrap();
        assert_eq!(checked.data,data); assert_eq!(checked.cache,cache);
        for (d,c) in [(PathBuf::from("/Users/nineofour/Library/Application Support/app.durio.desktop.dev.native72"),cache.clone()),(data.clone(),PathBuf::from("/Users/nineofour/Library/Caches/app.durio.desktop.dev.native72"))] {
            assert!(check(&base,&short,d,c).err().unwrap().contains("outside allowlist"));
        }
    }
    #[test]
    fn wrong_or_absent_marker_refuses_the_resolved_paths_before_host_can_start() {
        let (_temp,base,short,data,cache) = fixture();
        std::fs::write(base.join("native72-marker.json"),b"{}").unwrap();
        assert!(check(&base,&short,data.clone(),cache.clone()).err().unwrap().contains("marker/path binding"));
        std::fs::remove_file(base.join("native72-marker.json")).unwrap();
        assert!(check(&base,&short,data,cache).is_err());
    }
    #[test]
    fn symlinked_data_or_cache_cannot_escape_before_host_can_start() {
        let (_temp,base,short,data,cache) = fixture();
        for escaped in [&data,&cache] {
            std::fs::remove_dir(escaped).unwrap();
            std::os::unix::fs::symlink(base.parent().unwrap(),escaped).unwrap();
            assert!(check(&base,&short,data.clone(),cache.clone()).err().unwrap().contains("symlink refused"));
            std::fs::remove_file(escaped).unwrap(); std::fs::create_dir(escaped).unwrap();
        }
    }
}
