//! Encrypted history. Saved readings are never changed or removed.
use crate::Reading;
use rusqlite::{Connection, params};
use std::collections::HashMap;
use std::path::Path;

/// The columns of the CSV, in order.
#[rustfmt::skip]
const FIELDS: [&str; 8] = [
    "time", // the meter's local time
    "kind",
    "value",
    "unit",
    "pulse",
    "device",
    "serial",
    "raw",
];

pub struct Store(Connection);

impl Store {
    /// `key` is 32 bytes in hex.
    pub fn open(path: &Path, key: &str) -> Result<Self, String> {
        let open = || -> rusqlite::Result<Connection> {
            let db = Connection::open(path)?;
            db.pragma_update(None, "key", format!("x'{key}'"))?;
            // `copy` tells apart identical readings, which are kept as often as the meter has them.
            db.execute_batch(
                "CREATE TABLE IF NOT EXISTS readings (
                    time TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, unit TEXT NOT NULL,
                    pulse TEXT NOT NULL, device TEXT NOT NULL, serial TEXT NOT NULL, raw TEXT NOT NULL,
                    copy INTEGER NOT NULL,
                    PRIMARY KEY (time, device, serial, kind, value, unit, pulse, raw, copy)) STRICT",
            )?;
            Ok(db)
        };
        open().map(Self).map_err(|_| "No pude abrir tu historial con la clave guardada. No lo toqué.".into())
    }

    /// Adds only what is missing, all or nothing, and returns how many were new.
    pub fn add(&mut self, readings: &[Reading]) -> Result<usize, String> {
        let mut save = || -> rusqlite::Result<usize> {
            let change = self.0.transaction()?;
            let (mut seen, mut added) = (HashMap::new(), 0);
            for r in readings {
                let copy = seen.entry(r).and_modify(|n| *n += 1).or_insert(0);
                added += change.execute(
                    "INSERT OR IGNORE INTO readings VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    params![r.time, r.kind, r.value, r.unit, r.pulse, r.device, r.serial, r.raw, *copy],
                )?;
            }
            change.commit()?;
            Ok(added)
        };
        save().map_err(|_| "No pude guardar. Tu historial quedó como estaba.".into())
    }

    /// Newest first.
    pub fn all(&self) -> Result<Vec<Reading>, String> {
        let load = || -> rusqlite::Result<Vec<Reading>> {
            let mut query = self.0.prepare("SELECT * FROM readings ORDER BY time DESC, copy DESC")?;
            query
                .query_map([], |row| {
                    Ok(Reading {
                        time: row.get(0)?, kind: row.get(1)?, value: row.get(2)?, unit: row.get(3)?,
                        pulse: row.get(4)?, device: row.get(5)?, serial: row.get(6)?, raw: row.get(7)?,
                    })
                })?
                .collect()
        };
        load().map_err(|_| "No pude leer tu historial.".into())
    }
}

/// Reads the file saved by the `libretita` command. Rejects it whole if anything is off.
pub fn from_csv(data: &[u8]) -> Result<Vec<Reading>, String> {
    let damaged = "Tu historial anterior está dañado o tiene otro formato. No lo toqué.";
    if !data.ends_with(b"\n") {
        return Err(damaged.into()); // cut in the middle of a row
    }
    let mut rows = csv::Reader::from_reader(data);
    if rows.headers().map_err(|_| damaged)? != &csv::StringRecord::from(FIELDS.to_vec()) {
        return Err(damaged.into());
    }
    rows.deserialize().collect::<Result<_, _>>().map_err(|_| damaged.into())
}

pub fn to_csv(readings: &[Reading]) -> Result<Vec<u8>, String> {
    let mut file = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(vec![]);
    for reading in readings {
        file.serialize(reading).map_err(|_| "No pude preparar el archivo.")?;
    }
    file.into_inner().map_err(|_| "No pude preparar el archivo.".into())
}

/// Every reading here is synthetic.
#[cfg(test)]
mod tests {
    use super::*;

    fn reading(time: &str, value: &str) -> Reading {
        Reading {
            time: time.into(), kind: "glucose".into(), value: value.into(), unit: "mg/dL".into(),
            pulse: String::new(), device: "x".into(), serial: "TEST0001".into(), raw: "0011".into(),
        }
    }

    #[test]
    fn importing_twice_adds_nothing_and_identical_readings_are_kept() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("a.db"), &"ab".repeat(32)).unwrap();
        let (a, b) = (reading("2026-01-01 08:00", "100"), reading("2026-01-02 08:00", "110"));
        assert_eq!(store.add(&[a.clone(), a.clone(), b.clone()]), Ok(3));
        assert_eq!(store.add(&[a.clone(), a.clone(), b.clone()]), Ok(0));
        assert_eq!(store.add(&[a.clone()]), Ok(0));
        assert_eq!(store.all().unwrap(), [b, a.clone(), a]);
    }

    #[test]
    fn the_file_cannot_be_read_without_the_key() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.db");
        Store::open(&path, &"ab".repeat(32)).unwrap().add(&[reading("2026-01-01 08:00", "100")]).unwrap();
        let file = std::fs::read(&path).unwrap();
        for text in [&b"SQLite format 3"[..], b"glucose", b"TEST0001"] {
            assert!(!file.windows(text.len()).any(|part| part == text));
        }
        assert!(Store::open(&path, &"cd".repeat(32)).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), file);
        assert_eq!(Store::open(&path, &"ab".repeat(32)).unwrap().all().unwrap().len(), 1);
    }

    #[test]
    fn csv_round_trip_and_damaged_files() {
        let readings = [reading("2026-01-02 08:00", "110"), reading("2026-01-01 08:00", "100")];
        let file = to_csv(&readings).unwrap();
        assert!(file.starts_with(format!("{}\r\n", FIELDS.join(",")).as_bytes()));
        assert_eq!(from_csv(&file).unwrap(), readings);
        for cut in 1..file.len() {
            // A cut between rows cannot be told apart from a shorter file.
            if !file[..cut].ends_with(b"\n") {
                assert!(from_csv(&file[..cut]).is_err(), "cut {cut}");
            }
        }
        assert!(from_csv(b"other,format\n1,2\n").is_err());
    }
}
