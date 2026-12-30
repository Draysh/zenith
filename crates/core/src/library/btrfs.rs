//! Linux library identities. Btrfs assigns an anonymous device number to
//! each mounted subvolume. Its value can change when mount order changes.

use rustix::fs::{Mode, OFlags, fstatfs, fstatvfs, open};
use std::fs::{File, Metadata};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

const BTRFS_SUPER_MAGIC: u32 = 0x9123_683e;

fn key(dev: u64, ino: u64, btrfs_fsid: Option<u64>) -> String {
    match btrfs_fsid {
        Some(fsid) => format!("btrfs-{fsid:016x}:{ino}"),
        None => format!("{dev}:{ino}"),
    }
}

pub(super) fn identity(path: &Path) -> std::io::Result<(Metadata, String)> {
    // Pin the object while looking up both the inode and its filesystem.
    // O_PATH follows symlinks like metadata() without opening devices or
    // requiring permission to read the contents.
    let file = File::from(open(path, OFlags::PATH | OFlags::CLOEXEC, Mode::empty())?);
    let metadata = file.metadata()?;
    // Linux btrfs_statfs folds the filesystem UUID and subvolume root ID
    // into f_fsid. rustix exposes that field as a u64 through fstatvfs.
    // Never switch back to a volatile identifier on a failed lookup.
    let fsid = if fstatfs(&file)?.f_type as u32 == BTRFS_SUPER_MAGIC {
        Some(fstatvfs(&file)?.f_fsid)
    } else {
        None
    };
    let id = key(metadata.dev(), metadata.ino(), fsid);
    Ok((metadata, id))
}

use super::{Result, path_key};
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use std::path::PathBuf;

// Only enrol a legacy root while its original device AND inode still
// match. Once enrolled, even a reused device number must pass the FSID
// check. A missing mount must never be replaced with a fresh directory.
pub(super) fn online(db: &Connection, dir: &Path, bound: &str) -> Result<bool> {
    let Ok((meta, stable)) = identity(dir) else {
        return Ok(false);
    };
    if !meta.is_dir() {
        return Ok(false);
    }
    let current = key(meta.dev(), meta.ino(), None);
    let path = path_key(dir);
    let saved: Option<String> = db.query_row(
        "SELECT stable FROM library_roots WHERE path=?1",
        [&path],
        |row| row.get(0),
    )?;
    if let Some(saved) = &saved {
        if saved != &stable {
            return Ok(false);
        }
    } else if current != bound {
        return Ok(false);
    }
    if !stable.starts_with("btrfs-") || (current == bound && saved.is_some()) {
        return Ok(current == bound);
    }

    // Settings and the scan commit can already own an immediate transaction.
    let tx = db
        .is_autocommit()
        .then(|| Transaction::new_unchecked(db, TransactionBehavior::Immediate))
        .transpose()?;
    let (old, enrolled): (String, Option<String>) = db.query_row(
        "SELECT identity,stable FROM library_roots WHERE path=?1",
        [&path],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if old == current && enrolled.as_ref() == Some(&stable) {
        return Ok(true);
    }
    if old != bound || saved != enrolled {
        return Ok(false);
    }
    if old != current {
        let Some((device, inode)) = old.split_once(':') else {
            return Ok(false);
        };
        if inode != meta.ino().to_string() || device.parse::<u64>().is_err() {
            return Ok(false);
        }
        rebase(db, dir, device, meta.dev())?;
    }
    if identity(dir)?.1 != stable || super::root_identity(dir)? != current {
        return Err(super::offline(dir));
    }
    db.execute(
        "UPDATE library_roots SET identity=?1, stable=?2 WHERE path=?3",
        params![current, stable, path],
    )?;
    if let Some(tx) = tx {
        tx.commit()?;
    }
    Ok(true)
}

// Translate only this root's device prefix. Preserve inode, length,
// timestamp and sample so replaced files still fail reconciliation.
// Include moved and pending files even if their old path is now absent.
fn rebase(db: &Connection, dir: &Path, device: &str, new: u64) -> Result<()> {
    let mut roots = db.prepare("SELECT path FROM library_roots")?;
    let nested = roots
        .query_map([], |r| r.get::<_, String>(0).map(PathBuf::from))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .into_iter()
        .filter(|root| root != dir && root.starts_with(dir))
        .collect::<Vec<_>>();
    for table in ["clips", "replaced_clips"] {
        let mut query = db.prepare(&format!(
            "SELECT rowid, path FROM {table} WHERE stamp LIKE ?1"
        ))?;
        let rows = query
            .query_map([format!("{device}:%")], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    PathBuf::from(row.get::<_, String>(1)?),
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut update = db.prepare(&format!(
            "UPDATE {table} SET stamp=?1 || substr(stamp,instr(stamp,':')) WHERE rowid=?2"
        ))?;
        for (row, path) in rows {
            if path.starts_with(dir) && !nested.iter().any(|root| path.starts_with(root)) {
                update.execute(params![new.to_string(), row])?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_btrfs_device_renumbering_preserves_the_key() {
        let before = key(58, 256, Some(123));
        assert_eq!(before, key(54, 256, Some(123)));
        assert_ne!(before, key(58, 256, Some(124)));
        assert_ne!(before, key(58, 257, Some(123)));
        assert_ne!(before, key(58, 256, None));
        assert_ne!(key(58, 256, None), key(54, 256, None));
    }

    #[test]
    fn path_reuse_is_distinct_from_a_rename() {
        let scratch = tempfile::tempdir().unwrap();
        let a = scratch.path().join("a");
        let b = scratch.path().join("b");
        std::fs::create_dir(&a).unwrap();
        let old = identity(&a).unwrap().1;
        std::fs::rename(&a, &b).unwrap();
        assert!(identity(&a).is_err());
        std::fs::create_dir(&a).unwrap();
        assert_eq!(identity(&b).unwrap().1, old);
        assert_ne!(identity(&a).unwrap().1, old);
    }
}
