//! Encrypted history. Saved readings are never changed or removed.
use crate::Reading;
use rusqlite::{Connection, OpenFlags, params};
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

    /// Opens a history that must already exist, without changing the file.
    pub fn open_read_only(path: &Path, key: &str) -> Result<Self, String> {
        let open = || -> rusqlite::Result<Connection> {
            let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
            db.pragma_update(None, "key", format!("x'{key}'"))?;
            db.query_row("SELECT count(*) FROM readings", [], |_| Ok(()))?;
            Ok(db)
        };
        open().map(Self).map_err(|_| "Ese código no abre este historial. Revisalo y probá de nuevo.".into())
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

/// Letters and digits that are hard to confuse on paper: no I, L, O or U.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// The recovery code is the key itself, written in groups of four.
pub fn code_from_key(key: &str) -> String {
    let mut bits: String = key.chars().filter_map(|c| c.to_digit(16)).map(|d| format!("{d:04b}")).collect();
    while bits.len() % 5 != 0 {
        bits.push('0');
    }
    let letters: Vec<char> = (0..bits.len() / 5)
        .map(|i| ALPHABET[usize::from_str_radix(&bits[i * 5..i * 5 + 5], 2).expect("five bits")] as char)
        .collect();
    letters.chunks(4).map(|group| group.iter().collect::<String>()).collect::<Vec<_>>().join("-")
}

/// Accepts lower case, spaces and the usual mix-ups (O for 0, I or L for 1).
pub fn key_from_code(code: &str) -> Result<String, String> {
    let wrong = "El código no está completo o tiene un error. Son 13 grupos de 4.";
    let mut bits = String::new();
    for c in code.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let value = ALPHABET.iter().position(|a| *a as char == c).ok_or(wrong)?;
        bits.push_str(&format!("{value:05b}"));
    }
    if bits.len() != 260 || !bits.ends_with("0000") {
        return Err(wrong.into());
    }
    Ok((0..64).map(|i| format!("{:x}", u8::from_str_radix(&bits[i * 4..i * 4 + 4], 2).expect("four bits"))).collect())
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
    fn the_recovery_code_is_the_key() {
        let key = "0123456789abcdef".repeat(4);
        let code = code_from_key(&key);
        assert_eq!((code.len(), code.split('-').count()), (64, 13));
        assert_eq!(key_from_code(&code), Ok(key.clone()));
        assert_eq!(key_from_code(&code.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l")), Ok(key));
        for bad in ["", "ABCD", &code[..63], &format!("{code}0"), &code.replace('0', "U")] {
            assert!(key_from_code(bad).is_err());
        }
    }

    #[test]
    fn a_backup_opens_elsewhere_only_with_its_code_and_is_not_changed() {
        let folder = tempfile::tempdir().unwrap();
        let (path, copy) = (folder.path().join("a.db"), folder.path().join("copy.libretita"));
        let key = "ab".repeat(32);
        Store::open(&path, &key).unwrap().add(&[reading("2026-01-01 08:00", "100")]).unwrap();
        std::fs::copy(&path, &copy).unwrap();
        let before = std::fs::read(&copy).unwrap();

        let mut other = Store::open(&folder.path().join("b.db"), &"cd".repeat(32)).unwrap();
        other.add(&[reading("2026-01-02 08:00", "110")]).unwrap();
        let backup = Store::open_read_only(&copy, &key_from_code(&code_from_key(&key)).unwrap()).unwrap();
        assert_eq!(other.add(&backup.all().unwrap()), Ok(1));
        assert_eq!(other.all().unwrap().len(), 2);

        assert!(Store::open_read_only(&copy, &"cd".repeat(32)).is_err());
        let (empty, damaged) = (folder.path().join("empty"), folder.path().join("damaged"));
        std::fs::write(&empty, b"").unwrap();
        std::fs::write(&damaged, &before[..before.len() / 2]).unwrap();
        for file in [&empty, &damaged] {
            let content = std::fs::read(file).unwrap();
            assert!(Store::open_read_only(file, &key).and_then(|store| store.all()).is_err());
            assert_eq!(std::fs::read(file).unwrap(), content);
        }
        assert!(Store::open_read_only(&folder.path().join("missing"), &key).is_err());
        assert_eq!(std::fs::read(&copy).unwrap(), before);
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
