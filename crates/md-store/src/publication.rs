//! A committed intent precedes each hard link. The final index write and intent
//! deletion share one transaction, so recovery can be interrupted and repeated.
use super::*;

pub struct Publication {
    pub id: String,
    pub path: String,
    pub identity: String,
    pub hash: Option<String>,
}

impl Store {
    pub fn prepare_publication(
        &self,
        site: &str,
        user: i64,
        item: &Publication,
        copy: Option<&OfflineCopy>,
    ) -> rusqlite::Result<()> {
        let n=self.0.execute("INSERT OR REPLACE INTO publications
            (id,site_id,user_id,path,identity,hash,course_id,resource_key,module_id,section_name,bytes,saved_at)
            SELECT ?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12 FROM sites WHERE id=?2 AND user_id=?3",
            params![item.id,site,user,item.path,item.identity,item.hash,copy.map(|c|c.course_id),copy.map(|c|&c.resource_key),copy.map(|c|c.module_id),copy.map(|c|&c.section_name),copy.map(|c|c.bytes),copy.map(|c|c.saved_at)])?;
        if n != 1 {
            return Err(rusqlite::Error::InvalidQuery);
        }
        Ok(())
    }
    pub fn awaiting_index(&self, id: &str) -> rusqlite::Result<bool> {
        self.0.query_row(
            "SELECT EXISTS(SELECT 1 FROM publications WHERE id=?1)",
            [id],
            |row| row.get(0),
        )
    }
    pub fn publications(&self) -> rusqlite::Result<Vec<Publication>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,path,identity,hash FROM publications")?;
        let rows = stmt.query_map([], |r| {
            Ok(Publication {
                id: r.get(0)?,
                path: r.get(1)?,
                identity: r.get(2)?,
                hash: r.get(3)?,
            })
        })?;
        rows.collect()
    }
    pub fn discard_publication(&self, id: &str) -> rusqlite::Result<()> {
        self.0
            .execute("DELETE FROM publications WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn index_publication(&self, id: &str) -> rusqlite::Result<()> {
        let tx = self.0.unchecked_transaction()?;
        let (site,user,path,hash,offline):(String,i64,String,Option<String>,bool)=tx.query_row(
            "SELECT p.site_id,p.user_id,p.path,p.hash,p.course_id IS NOT NULL FROM publications p JOIN sites s ON s.id=p.site_id AND s.user_id=p.user_id WHERE p.id=?1",[id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?)))?;
        let filename = std::path::Path::new(&path)
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(rusqlite::Error::InvalidQuery)?;
        if offline {
            tx.execute("INSERT INTO offline_copies SELECT id,site_id,course_id,resource_key,module_id,?2,section_name,path,hash,bytes,saved_at FROM publications WHERE id=?1",params![id,filename])?;
        } else {
            if tx.execute("UPDATE downloads SET local_path=?1,filename=?2,state='complete' WHERE id=?3 AND site_id=?4",params![path,filename,id,site])?!=1 {return Err(rusqlite::Error::InvalidQuery)}
            if let Some(hash) = hash {
                self.fingerprint_download(id, user, &hash)?;
            }
        }
        self.discard_publication(id)?;
        tx.commit()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn index_failure_rolls_back_both_the_row_and_intent_deletion() {
        let store = Store::open(":memory:").unwrap();
        store
            .insert(&Site {
                id: "s".into(),
                wwwroot: "https://example.org".into(),
                name: "Example".into(),
                user_id: 1,
                full_name: "Test".into(),
            })
            .unwrap();
        store
            .download_insert(&Download {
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
        let item = Publication {
            id: "d".into(),
            path: "/saved/file".into(),
            identity: "file-id".into(),
            hash: Some("hash".into()),
        };
        assert!(store.prepare_publication("s", 2, &item, None).is_err());
        store.prepare_publication("s", 1, &item, None).unwrap();
        store.0.execute_batch("CREATE TRIGGER fail BEFORE DELETE ON publications BEGIN SELECT RAISE(ABORT,'disk full'); END;").unwrap();
        assert!(store.index_publication("d").is_err());
        assert_eq!(store.download("d").unwrap().unwrap().state, "downloading");
        assert!(store.download_hash("d").unwrap().is_none());
        assert_eq!(store.publications().unwrap().len(), 1);
        store.0.execute_batch("DROP TRIGGER fail").unwrap();
        store.index_publication("d").unwrap();
        assert!(store.publications().unwrap().is_empty());
    }
}
