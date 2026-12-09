use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use super::process;

const PREFIX: &str = "ContentProvider_";

pub fn sweep() {
    let since = SystemTime::now();
    let Some(running) = process::roblox_and_studio_pids() else { return };
    let Ok(entries) = fs::read_dir(std::env::temp_dir().join("Roblox")) else { return };
    let (mut removed, mut freed) = (0u32, 0u64);
    for entry in entries.flatten() {
        let stale = entry.file_type().is_ok_and(|t| t.is_dir())
            && entry.file_name().to_str().is_some_and(|n| is_stale(n, &running))
            && entry.metadata().and_then(|m| m.created()).is_ok_and(|c| c < since);
        if !stale {
            continue;
        }
        let path = entry.path();
        let before = size(&path);
        let _ = fs::remove_dir_all(&path);
        let left = if path.exists() {
            size(&path)
        } else {
            removed += 1;
            0
        };
        freed += before.saturating_sub(left);
    }
    if removed > 0 || freed > 0 {
        log::info!("roblox leftovers: {removed} old ContentProvider folders removed, {:.1} MB freed", freed as f64 / 1_048_576.0);
    }
}

fn folder_pid(name: &str) -> Option<u32> {
    let digits = name.strip_prefix(PREFIX)?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn is_stale(name: &str, running: &HashSet<u32>) -> bool {
    folder_pid(name).is_some_and(|pid| !running.contains(&pid))
}

fn size(dir: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(dir) else { return 0 };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_pid_from_a_content_provider_folder() {
        assert_eq!(folder_pid("ContentProvider_9652"), Some(9652));
        assert_eq!(folder_pid("ContentProvider_0"), Some(0));
        for name in ["ContentProvider_", "ContentProvider_+5", "ContentProvider_12a", "ContentProvider_99999999999", "contentprovider_5", "ContentProvider5", "cache", "rbx-storage", "x_ContentProvider_5"] {
            assert_eq!(folder_pid(name), None, "{name}");
        }
    }

    #[test]
    fn only_folders_of_gone_clients_are_stale() {
        let running = HashSet::from([9652, 10232]);
        assert!(!is_stale("ContentProvider_9652", &running));
        assert!(!is_stale("ContentProvider_10232", &running));
        assert!(is_stale("ContentProvider_10372", &running));
        assert!(!is_stale("http-wob", &running));
        assert!(!is_stale("InternalPreloadSettings", &running));
        assert!(is_stale("ContentProvider_1", &HashSet::new()));
    }
}
