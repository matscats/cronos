use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Read, Write};
use std::path::Path;

use super::WalError;
use super::record::Record;
use super::wal_content::WalContent;

const FILE_NAME: &str = "cronos.wal";

#[derive(Debug)]
pub struct Wal {
    file: File,
}

impl Wal {
    pub fn open(directory: &Path) -> Result<(Self, Vec<String>), WalError> {
        fs::create_dir_all(directory)?;

        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(directory.join(FILE_NAME))?;

        lock(&file)?;

        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;

        let content = WalContent::decode(&bytes)?;

        file.set_len(content.size() as u64)?;
        file.sync_all()?;

        File::open(directory)?.sync_all()?;

        Ok((Self { file }, content.into_payloads()))
    }

    pub fn append(&mut self, payload: &str) -> Result<(), WalError> {
        self.file
            .write_all(Record::new(payload).encode().as_bytes())?;

        self.file.sync_data()?;

        Ok(())
    }
}

fn lock(file: &File) -> Result<(), WalError> {
    file.try_lock().map_err(|error| match error {
        TryLockError::WouldBlock => WalError::InUse,
        TryLockError::Error(error) => WalError::Io(error),
    })
}

#[cfg(test)]
mod tests {
    use tempfile::{TempDir, tempdir};

    use super::*;

    const RECORDS: [&str; 3] = ["first", "second record", "third"];

    fn wal_with_records() -> TempDir {
        let directory = tempdir().unwrap();
        let (mut wal, _) = Wal::open(directory.path()).unwrap();
        RECORDS
            .iter()
            .for_each(|record| wal.append(record).unwrap());
        directory
    }

    fn read(directory: &TempDir) -> Vec<u8> {
        fs::read(directory.path().join(FILE_NAME)).unwrap()
    }

    fn write(directory: &TempDir, content: &[u8]) {
        fs::write(directory.path().join(FILE_NAME), content).unwrap();
    }

    fn recover(directory: &TempDir) -> Vec<String> {
        Wal::open(directory.path()).unwrap().1
    }

    #[test]
    fn creates_an_empty_wal() {
        let parent = tempdir().unwrap();
        let (_, records) = Wal::open(&parent.path().join("new/data")).unwrap();
        assert!(records.is_empty());
    }

    #[test]
    fn recovers_records_in_order() {
        assert_eq!(recover(&wal_with_records()), RECORDS);
    }

    #[test]
    fn appends_after_an_interrupted_write() {
        let directory = wal_with_records();
        let content = read(&directory);
        write(&directory, &content[..content.len() - 3]);

        let (mut wal, records) = Wal::open(directory.path()).unwrap();
        assert_eq!(records, RECORDS[..2]);
        wal.append("fourth").unwrap();
        drop(wal);

        assert_eq!(recover(&directory), ["first", "second record", "fourth"]);
    }

    #[test]
    fn does_not_change_a_corrupted_wal() {
        let directory = wal_with_records();
        let mut content = read(&directory);
        content[Record::new(RECORDS[0]).encode().len()] = b'?';
        content.extend(b"interrupted");
        write(&directory, &content);

        let error = Wal::open(directory.path()).unwrap_err();
        assert_eq!(error.to_string(), "the WAL is corrupted at line 2");
        assert_eq!(read(&directory), content);
    }

    #[test]
    fn allows_only_one_owner() {
        let directory = tempdir().unwrap();
        let owner = Wal::open(directory.path()).unwrap();
        assert!(matches!(Wal::open(directory.path()), Err(WalError::InUse)));

        drop(owner);
        assert!(Wal::open(directory.path()).is_ok());
    }
}
