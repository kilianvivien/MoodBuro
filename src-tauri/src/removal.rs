//! Account removal never leaves history in another user's live account.
use md_store::{DownloadFilter, Store};
use std::path::Path;

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choices {
    pub downloads: bool,
    pub offline: bool,
    pub export_history: bool,
}

pub fn prepare(
    store: &Store,
    root: &Path,
    site: &str,
    choices: &Choices,
) -> Result<Vec<(String, String)>, String> {
    let files = store
        .removal_files(site, choices.downloads, choices.offline)
        .map_err(|_| "Could not read download history.")?;
    if choices.export_history {
        let (history, _) = store
            .downloads_page(
                &DownloadFilter {
                    site_id: Some(site),
                    ..Default::default()
                },
                0,
                u32::MAX,
            )
            .map_err(|_| "Could not read download history.")?;
        let export = || -> std::io::Result<()> {
            let bytes = serde_json::to_vec_pretty(&history)?;
            md_os::downloads::directory(root)?;
            let path = root.join(format!("MoodBuro-history-{}.json", uuid::Uuid::new_v4()));
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            use std::io::Write;
            let mut file = options.open(path)?;
            file.write_all(&bytes)?;
            file.sync_all()
        };
        export().map_err(|_| "Could not export download history. The organisation was kept.")?;
    }
    Ok(files)
}

pub fn archive(root: &Path, files: Vec<(String, String)>) -> usize {
    files
        .into_iter()
        .filter(|(path, hash)| {
            !matches!(
                md_os::offline::remove_copy(
                    root,
                    Path::new(path),
                    hash,
                    &uuid::Uuid::new_v4().to_string()
                ),
                Ok(md_os::offline::Removal::Archived | md_os::offline::Removal::Missing)
            )
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_files_require_both_choices_and_export_omits_local_paths() {
        let store = Store::open(":memory:").unwrap();
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        store
            .insert(&md_store::Site {
                id: "s".into(),
                wwwroot: "https://example.org".into(),
                name: "Example".into(),
                user_id: 1,
                full_name: "Test".into(),
            })
            .unwrap();
        store
            .download_insert(&md_store::Download {
                id: "d".into(),
                site_id: "s".into(),
                filename: "notes.pdf".into(),
                local_path: "/private/notes.pdf".into(),
                state: "complete".into(),
                started_at: 1,
                course_id: Some(2),
                course_name: None,
            })
            .unwrap();
        store.fingerprint_download("d", 1, "hash").unwrap();
        store
            .save_offline_copy(
                &md_store::OfflineCopy {
                    id: "c".into(),
                    site_id: "s".into(),
                    course_id: 2,
                    resource_key: "key".into(),
                    module_id: 3,
                    filename: "notes.pdf".into(),
                    section_name: "Week".into(),
                    local_path: "/private/notes.pdf".into(),
                    sha256: "hash".into(),
                    bytes: 8,
                    saved_at: 1,
                    refreshed_at: 1,
                },
                1,
            )
            .unwrap();
        for (downloads, offline) in [(false, false), (true, false), (false, true)] {
            assert!(store
                .removal_files("s", downloads, offline)
                .unwrap()
                .is_empty());
        }
        let paths = prepare(
            &store,
            &root,
            "s",
            &Choices {
                downloads: true,
                offline: true,
                export_history: true,
            },
        )
        .unwrap();
        assert_eq!(paths.len(), 1);
        let file = root.read_dir().unwrap().next().unwrap().unwrap().path();
        let json = std::fs::read_to_string(file).unwrap();
        assert!(json.contains("notes.pdf") && !json.contains("/private"));
        std::fs::remove_dir_all(root).unwrap();
    }
}
