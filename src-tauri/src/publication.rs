//! The staged inode is the published inode. A filename collision or a user's
//! replacement file must never be treated as our own after a restart.
use md_store::{Publication, Store};
use std::{
    io,
    path::{Path, PathBuf},
};

pub(crate) fn identity(path: &Path) -> io::Result<String> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() {
        return Err(io::Error::other("Not a regular file"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(format!(
            "{}:{}:{}:{}:{}",
            meta.dev(),
            meta.ino(),
            meta.len(),
            meta.mtime(),
            meta.mtime_nsec()
        ))
    }
    #[cfg(not(unix))]
    {
        Ok(format!("{:?}:{}", meta.created()?, meta.len()))
    }
}

pub struct Intent<'a> {
    pub store: &'a Store,
    pub site: &'a str,
    pub user: i64,
    pub id: &'a str,
    pub hash: Option<&'a str>,
    pub copy: Option<&'a md_store::OfflineCopy>,
}

impl Intent<'_> {
    pub fn publish(&self, staged: &Path, folder: &Path, name: &str) -> io::Result<PathBuf> {
        let identity = identity(staged)?;
        let result = md_os::downloads::publish_with(staged, folder, name, |candidate| {
            let item = Publication {
                id: self.id.into(),
                path: candidate
                    .to_str()
                    .ok_or_else(|| io::Error::other("Invalid path"))?
                    .into(),
                identity: identity.clone(),
                hash: self.hash.map(str::to_owned),
            };
            self.store
                .prepare_publication(self.site, self.user, &item, self.copy)
                .map_err(io::Error::other)
        });
        if result.is_err() {
            let _ = self.store.discard_publication(self.id);
        }
        result
    }
}

pub fn recover(store: &Store, root: &Path) {
    use crate::diagnostics::{record, Category::Downloads};
    let Ok(items) = store.publications() else {
        record(Downloads, "publication journal unavailable");
        return;
    };
    for item in items {
        let path = Path::new(&item.path);
        // A crash before hard_link leaves no destination. Do not retry a
        // missing file later if a different document appears under that name.
        if path.try_exists().is_ok_and(|exists| !exists) {
            let _ = store.discard_publication(&item.id);
            record(Downloads, "publication destination missing");
            continue;
        }
        if md_os::offline::managed_path(root, path).is_err()
            || identity(path).ok().as_ref() != Some(&item.identity)
            || item
                .hash
                .as_ref()
                .is_some_and(|h| md_os::offline::hash(path).ok().as_ref() != Some(h))
        {
            record(Downloads, "pending file missing or changed; left untouched");
            continue;
        }
        if store.index_publication(&item.id).is_err() {
            record(Downloads, "saved file awaiting index recovery");
        } else {
            record(Downloads, "recovered saved file index");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn restart_recovers_both_indexes_once_and_preserves_a_local_edit() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&root).unwrap();
        let db = root.join("store.sqlite");
        let store = Store::open(&db).unwrap();
        let mut site = md_store::Site {
            id: "s".into(),
            wwwroot: "https://example.org".into(),
            name: "Example".into(),
            user_id: 1,
            full_name: "Test".into(),
        };
        store.insert(&site).unwrap();
        fs::write(root.join("offline.pdf"), "existing").unwrap();
        for id in ["download", "offline", "edited"] {
            let staged = root.join("staged");
            fs::write(&staged, "original").unwrap();
            let hash = md_os::offline::hash(&staged).unwrap();
            let copy = md_store::OfflineCopy {
                id: id.into(),
                site_id: "s".into(),
                course_id: 2,
                resource_key: "key".into(),
                module_id: 3,
                filename: "offline.pdf".into(),
                section_name: "Week".into(),
                local_path: String::new(),
                sha256: hash.clone(),
                bytes: 8,
                saved_at: 1,
                refreshed_at: 1,
            };
            if id != "offline" {
                store
                    .download_insert(&md_store::Download {
                        id: id.into(),
                        site_id: "s".into(),
                        filename: id.into(),
                        local_path: staged.to_string_lossy().into(),
                        state: "downloading".into(),
                        started_at: 1,
                        course_id: None,
                        course_name: None,
                    })
                    .unwrap();
            }
            let intent = Intent {
                store: &store,
                site: "s",
                user: 1,
                id,
                hash: Some(&hash),
                copy: (id == "offline").then_some(&copy),
            };
            let path = intent
                .publish(&staged, &root, &format!("{id}.pdf"))
                .unwrap();
            if id == "edited" {
                fs::write(path, "modified").unwrap();
            }
        }
        // Simulate exit after link creation but before the index transaction.
        drop(store);
        let store = Store::open(&db).unwrap();
        store.downloads_interrupt().unwrap();
        recover(&store, &root);
        recover(&store, &root);
        assert_eq!(
            store.download("download").unwrap().unwrap().state,
            "complete"
        );
        assert!(store.download_hash("download").unwrap().is_some());
        let copies = store.offline_copies("s", 2).unwrap();
        assert_eq!(copies.len(), 1);
        assert_eq!(copies[0].filename, "offline (2).pdf");
        assert_eq!(fs::read(root.join("offline.pdf")).unwrap(), b"existing");
        assert_eq!(fs::read(root.join("edited.pdf")).unwrap(), b"modified");
        assert_eq!(store.download("edited").unwrap().unwrap().state, "failed");
        assert_eq!(store.publications().unwrap().len(), 1);
        site.user_id = 2;
        store.update(&site).unwrap();
        assert!(store.publications().unwrap().is_empty());
        drop(store);
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod crash_tests {
    use super::*;
    use std::{fs, process::Command};

    // Exit without destructors or closing SQLite. Only the child created by this
    // test uses the temporary database and staged payload.
    #[test]
    fn abrupt_exit_at_each_publication_boundary() {
        const ROOT: &str = "MOODBURO_TEST_PUBLICATION_ROOT";
        if let Some(dir) = std::env::var_os(ROOT) {
            let root = PathBuf::from(dir);
            let store = Store::open(root.join("test.db")).unwrap();
            let staged = root.join("staged");
            let path = root.join("saved");
            let item = Publication {
                id: "d".into(),
                path: path.to_str().unwrap().into(),
                identity: identity(&staged).unwrap(),
                hash: Some(md_os::offline::hash(&staged).unwrap()),
            };
            store.prepare_publication("s", 1, &item, None).unwrap();
            let step = std::env::var("MOODBURO_TEST_PUBLICATION_STEP").unwrap();
            if step != "prepared" {
                fs::hard_link(&staged, &path).unwrap();
            }
            if step == "indexed" {
                store.index_publication("d").unwrap();
            }
            std::process::exit(73);
        }
        for step in ["prepared", "linked", "indexed"] {
            let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
            fs::create_dir(&root).unwrap();
            fs::write(root.join("staged"), "original").unwrap();
            let db = root.join("test.db");
            let store = Store::open(&db).unwrap();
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
                    filename: "file".into(),
                    local_path: "staging".into(),
                    state: "downloading".into(),
                    started_at: 1,
                    course_id: None,
                    course_name: None,
                })
                .unwrap();
            drop(store);
            let status = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "publication::crash_tests::abrupt_exit_at_each_publication_boundary",
                ])
                .env(ROOT, &root)
                .env("MOODBURO_TEST_PUBLICATION_STEP", step)
                .status()
                .unwrap();
            assert_eq!(status.code(), Some(73));
            let store = Store::open(db).unwrap();
            store.downloads_interrupt().unwrap();
            recover(&store, &root);
            recover(&store, &root);
            let row = store.download("d").unwrap().unwrap();
            if step == "prepared" {
                assert!(!root.join("saved").exists());
                assert_eq!(row.state, "failed");
            } else {
                assert_eq!(row.state, "complete");
                assert_eq!(fs::read(row.local_path).unwrap(), b"original");
                assert!(store.publications().unwrap().is_empty());
            }
            drop(store);
            fs::remove_dir_all(root).unwrap();
        }
    }
}
