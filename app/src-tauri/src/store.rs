//! Encrypted history. What a meter said is never changed or removed; only handwritten readings can be.
use crate::Reading;
use chrono::NaiveDateTime;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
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

/// A reading as saved, plus the time the person corrected, if the meter's clock was wrong.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    /// Only for this session: identifies the reading on screen.
    pub id: i64,
    pub reading: Reading,
    pub fixed: Option<String>,
    /// The meter's clock could not be trusted, and nobody corrected this time.
    pub doubtful: bool,
    /// Like `doubtful`, even if the time was corrected: it counts again if the correction is removed.
    marked: bool,
    copy: i64,
}

impl Saved {
    pub fn time(&self) -> &str {
        self.fixed.as_ref().unwrap_or(&self.reading.time)
    }
}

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
                    PRIMARY KEY (time, device, serial, kind, value, unit, pulse, raw, copy)) STRICT;
                -- Corrected times live apart, so what the meter said is never lost.
                CREATE TABLE IF NOT EXISTS fixed_times (
                    time TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, unit TEXT NOT NULL,
                    pulse TEXT NOT NULL, device TEXT NOT NULL, serial TEXT NOT NULL, raw TEXT NOT NULL,
                    copy INTEGER NOT NULL, fixed TEXT NOT NULL,
                    PRIMARY KEY (time, device, serial, kind, value, unit, pulse, raw, copy)) STRICT;
                CREATE TABLE IF NOT EXISTS doubtful_times (
                    time TEXT NOT NULL, kind TEXT NOT NULL, value TEXT NOT NULL, unit TEXT NOT NULL,
                    pulse TEXT NOT NULL, device TEXT NOT NULL, serial TEXT NOT NULL, raw TEXT NOT NULL,
                    copy INTEGER NOT NULL,
                    PRIMARY KEY (time, device, serial, kind, value, unit, pulse, raw, copy)) STRICT;
                CREATE TABLE IF NOT EXISTS last_reads (
                    device TEXT NOT NULL, serial TEXT NOT NULL, at TEXT NOT NULL,
                    PRIMARY KEY (device, serial)) STRICT",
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
        open().map(Self).map_err(|_| "Ese código no abre este historial. Revisalo; si está bien, el archivo puede estar dañado.".into())
    }

    /// Adds only what is missing, all or nothing, and returns how many were new.
    pub fn add(&mut self, readings: &[Reading]) -> Result<usize, String> {
        self.insert(readings).map(|ids| ids.len())
    }

    /// Like `add`, but returns the ids of the new readings.
    pub fn insert(&mut self, readings: &[Reading]) -> Result<Vec<i64>, String> {
        let mut save = || -> rusqlite::Result<Vec<i64>> {
            let change = self.0.transaction()?;
            let (mut seen, mut added) = (HashMap::new(), vec![]);
            for r in readings {
                let copy = seen.entry(r).and_modify(|n| *n += 1).or_insert(0);
                let new = change.execute(
                    "INSERT OR IGNORE INTO readings VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    params![r.time, r.kind, r.value, r.unit, r.pulse, r.device, r.serial, r.raw, *copy],
                )?;
                if new == 1 {
                    added.push(change.last_insert_rowid());
                }
            }
            change.commit()?;
            Ok(added)
        };
        save().map_err(|_| "No pude guardar. Tu historial quedó como estaba.".into())
    }

    /// Newest first, by corrected time.
    pub fn all(&self) -> Result<Vec<Saved>, String> {
        let load = || -> rusqlite::Result<Vec<Saved>> {
            // Copies made by older versions may lack these tables.
            let has = |table: &str| -> rusqlite::Result<bool> {
                self.0.query_row("SELECT count(*) = 1 FROM sqlite_master WHERE name = ?", [table], |row| row.get(0))
            };
            let columns = "time, device, serial, kind, value, unit, pulse, raw, copy";
            let (mut extra, mut joins) = (["NULL", "0"], String::new());
            if has("fixed_times")? {
                extra[0] = "f.fixed";
                joins += &format!(" LEFT JOIN fixed_times f USING ({columns})");
            }
            if has("doubtful_times")? {
                extra[1] = "d.rowid IS NOT NULL";
                joins += &format!(" LEFT JOIN doubtful_times d USING ({columns})");
            }
            let sql = format!(
                "SELECT r.rowid, r.*, {}, {} FROM readings r{joins} ORDER BY coalesce({}, r.time) DESC, r.copy DESC",
                extra[0], extra[1], extra[0]
            );
            self.0
                .prepare(&sql)?
                .query_map([], |row| {
                    let reading = Reading {
                        time: row.get(1)?, kind: row.get(2)?, value: row.get(3)?, unit: row.get(4)?,
                        pulse: row.get(5)?, device: row.get(6)?, serial: row.get(7)?, raw: row.get(8)?,
                    };
                    let fixed: Option<String> = row.get(10)?;
                    let marked = row.get(11)?;
                    let doubtful = marked && fixed.is_none();
                    Ok(Saved { id: row.get(0)?, reading, copy: row.get(9)?, fixed, doubtful, marked })
                })?
                .collect()
        };
        load().map_err(|_| "No pude leer tu historial.".into())
    }

    /// Moves a reading written by hand. There is no meter's time to keep.
    fn move_manual(&mut self, id: i64, time: &str) -> Result<bool, String> {
        self.0
            .execute("UPDATE readings SET time = ?2 WHERE rowid = ?1 AND device = ?3", params![id, time, MANUAL])
            .map(|changed| changed == 1)
            .map_err(|error| match error.sqlite_error_code() {
                Some(rusqlite::ErrorCode::ConstraintViolation) => "Ya tenés otra igual anotada a esa hora.".into(),
                _ => "No pude corregir la hora. Quedó como estaba.".into(),
            })
    }

    /// Corrects the time of one reading, or goes back to the meter's time with `None`.
    pub fn fix_time(&mut self, id: i64, fixed: Option<&str>) -> Result<(), String> {
        if let Some(time) = fixed {
            if self.move_manual(id, time)? {
                return Ok(());
            }
        }
        let columns = "time, device, serial, kind, value, unit, pulse, raw, copy";
        let sql = match fixed {
            Some(_) => format!("INSERT OR REPLACE INTO fixed_times ({columns}, fixed) SELECT {columns}, ?2 FROM readings WHERE rowid = ?1"),
            None => format!(
                "DELETE FROM fixed_times WHERE ?2 IS NULL AND ({columns}) = (SELECT {columns} FROM readings WHERE rowid = ?1)"
            ),
        };
        match self.0.execute(&sql, params![id, fixed]) {
            Ok(1) => Ok(()),
            _ => Err("No pude corregir la hora. Quedó como estaba.".into()),
        }
    }

    /// Marks the meters' times up to `until` as doubtful, or none of them. Returns how many are marked.
    pub fn doubt_until(&mut self, until: Option<&str>) -> Result<usize, String> {
        let mut save = || -> rusqlite::Result<()> {
            let change = self.0.transaction()?;
            change.execute("DELETE FROM doubtful_times", [])?;
            change.execute(
                "INSERT INTO doubtful_times SELECT * FROM readings WHERE time <= ?1 AND device <> ?2",
                params![until, MANUAL],
            )?;
            change.commit()
        };
        save().map_err(|_| "No pude marcar las horas. Quedaron como estaban.")?;
        // A corrected time is not in doubt, but it is again if the person goes back to the meter's.
        Ok(self.all()?.iter().filter(|s| s.doubtful).count())
    }

    /// Deletes a reading written by hand. Readings from a meter are never deleted.
    pub fn delete_manual(&mut self, id: i64) -> Result<(), String> {
        match self.0.execute("DELETE FROM readings WHERE rowid = ?1 AND device = ?2", params![id, MANUAL]) {
            Ok(1) => Ok(()),
            Ok(_) => Err("Solo se pueden borrar las mediciones anotadas a mano.".into()),
            Err(_) => Err("No pude borrarla. Quedó como estaba.".into()),
        }
    }

    /// Adds the readings of a copy, and its corrections where this history has none.
    /// All or nothing.
    pub fn merge(&mut self, saved: &[Saved]) -> Result<usize, String> {
        let mut save = || -> rusqlite::Result<usize> {
            let change = self.0.transaction()?;
            let mut added = 0;
            for s in saved {
                let r = &s.reading;
                added += change.execute(
                    "INSERT OR IGNORE INTO readings VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                    params![r.time, r.kind, r.value, r.unit, r.pulse, r.device, r.serial, r.raw, s.copy],
                )?;
                if let Some(fixed) = &s.fixed {
                    change.execute(
                        "INSERT OR IGNORE INTO fixed_times VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                        params![r.time, r.kind, r.value, r.unit, r.pulse, r.device, r.serial, r.raw, s.copy, fixed],
                    )?;
                }
                if s.marked {
                    change.execute(
                        "INSERT OR IGNORE INTO doubtful_times VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                        params![r.time, r.kind, r.value, r.unit, r.pulse, r.device, r.serial, r.raw, s.copy],
                    )?;
                }
            }
            change.commit()?;
            Ok(added)
        };
        save().map_err(|_| "No pude traer la copia. Tu historial quedó como estaba.".into())
    }

    /// When this meter was read before, and remembers that it was read at `now`.
    pub fn last_read(&mut self, meter: &Reading, now: &str) -> Result<Option<String>, String> {
        let save = || -> rusqlite::Result<Option<String>> {
            let id = params![meter.device, meter.serial];
            let before = self.0.query_row("SELECT at FROM last_reads WHERE device = ? AND serial = ?", id, |r| r.get(0));
            self.0.execute("INSERT OR REPLACE INTO last_reads VALUES (?, ?, ?)", params![meter.device, meter.serial, now])?;
            before.optional()
        };
        save().map_err(|_| "No pude guardar cuándo leí el medidor.".into())
    }
}

/// The device of a reading written by hand.
pub const MANUAL: &str = "manual";

/// The range most meters can show. Anything else is a typing mistake.
pub fn manual_glucose(value: &str, time: &str, now: &str) -> Result<Reading, String> {
    if value.contains([',', '.']) {
        // "5,6" is mmol/L. Asking for "no comma" would turn it into 56 mg/dL.
        return Err("Libretita anota en mg/dL, sin decimales. Si tu medidor muestra mmol/L, no lo anotes acá: todavía no lo convierte.".into());
    }
    let number: u32 = value.trim().parse().map_err(|_| "Escribí el valor solo con números.")?;
    if !(10..=600).contains(&number) {
        return Err("Ese valor no parece posible. Tiene que estar entre 10 y 600 mg/dL.".into());
    }
    check_time(time, now)?;
    Ok(Reading {
        time: time.into(), kind: "glucose".into(), value: number.to_string(), unit: "mg/dL".into(),
        pulse: String::new(), device: MANUAL.into(), serial: String::new(), raw: String::new(),
    })
}

pub fn check_time(time: &str, now: &str) -> Result<(), String> {
    if parse_time(time).is_none() {
        return Err("Esa fecha no es válida.".into());
    }
    if time > now {
        return Err("Esa hora todavía no llegó.".into());
    }
    Ok(())
}

const TIME: &str = "%Y-%m-%d %H:%M";

pub fn parse_time(text: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(text, TIME).ok().filter(|time| time.format(TIME).to_string() == text)
}

/// A new reading was taken after the previous read and before this one. If its time says otherwise,
/// the meter's clock is wrong. Returns by how many minutes at least: negative when it runs behind.
pub fn clock_error(new: &[&str], before: Option<&str>, now: &str) -> Option<i64> {
    const TOLERANCE: i64 = 10;
    let times: Vec<_> = new.iter().filter_map(|time| parse_time(time)).collect();
    let ahead = (*times.iter().max()? - parse_time(now)?).num_minutes();
    if ahead > TOLERANCE {
        return Some(ahead);
    }
    let behind = (*times.iter().min()? - parse_time(before?)?).num_minutes();
    (behind < -TOLERANCE).then_some(behind)
}

/// False when either does not exist yet: a new file overwrites nothing.
pub fn same_file(a: &Path, b: &Path) -> bool {
    a.canonicalize().is_ok_and(|a| b.canonicalize().is_ok_and(|b| a == b))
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
    let readings: Vec<Reading> = rows.deserialize().collect::<Result<_, _>>().map_err(|_| damaged)?;
    // A spreadsheet can rewrite dates and numbers when it saves the file.
    let known = |r: &Reading| {
        parse_time(&r.time).is_some()
            && ["glucose", "glucose_control"].contains(&r.kind.as_str())
            && (r.device != "vivachek-ino" || r.raw == if r.kind == "glucose" { "0011" } else { "0022" })
            && r.unit == "mg/dL"
            && r.value.parse::<u16>().is_ok()
    };
    if readings.iter().all(known) { Ok(readings) } else { Err(damaged.into()) }
}

/// `time` is the corrected time; `meter_time` is what the meter said.
pub fn to_csv(saved: &[Saved]) -> Result<Vec<u8>, String> {
    let mut file = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(vec![]);
    let mut write = |row: Vec<&str>| file.write_record(row).map_err(|_| "No pude preparar el archivo.");
    write([&FIELDS[..], &["meter_time", "doubtful_time"]].concat())?;
    for s in saved {
        let r = &s.reading;
        write(vec![s.time(), &r.kind, &r.value, &r.unit, &r.pulse, &r.device, &r.serial, &r.raw, if r.device == MANUAL { "" } else { &r.time }, if s.doubtful { "yes" } else { "" }])?;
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
        let saved: Vec<_> = store.all().unwrap().into_iter().map(|s| s.reading).collect();
        assert_eq!(saved, [b, a.clone(), a]);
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
        assert_eq!(other.merge(&backup.all().unwrap()), Ok(1));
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
    fn a_corrected_time_never_replaces_the_original() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("a.db"), &"ab".repeat(32)).unwrap();
        let readings = [reading("2026-01-01 08:00", "100"), reading("2026-01-01 08:00", "100"), reading("2026-01-01 09:00", "110")];
        let ids = store.insert(&readings).unwrap();
        store.fix_time(ids[0], Some("2026-01-01 15:50")).unwrap();
        let saved = store.all().unwrap();
        assert_eq!(saved.iter().map(|s| s.time()).collect::<Vec<_>>(), ["2026-01-01 15:50", "2026-01-01 09:00", "2026-01-01 08:00"]);
        assert_eq!(saved[0].reading.time, "2026-01-01 08:00");
        assert_eq!(store.add(&readings), Ok(0)); // the meter sends the old time again

        let csv = String::from_utf8(to_csv(&saved).unwrap()).unwrap();
        assert!(csv.lines().next().unwrap().ends_with(",raw,meter_time,doubtful_time"));
        assert!(csv.lines().nth(1).unwrap().starts_with("2026-01-01 15:50,") && csv.lines().nth(1).unwrap().ends_with(",2026-01-01 08:00,"));

        let mut other = Store::open(&folder.path().join("b.db"), &"cd".repeat(32)).unwrap();
        assert_eq!(other.merge(&saved), Ok(3));
        assert_eq!(other.all().unwrap()[0].time(), "2026-01-01 15:50");

        store.fix_time(ids[0], None).unwrap();
        assert!(store.all().unwrap().iter().all(|s| s.fixed.is_none()));
        assert!(store.fix_time(999, Some("2026-01-01 15:50")).is_err());
    }

    #[test]
    fn a_copy_from_the_first_version_still_opens() {
        let folder = tempfile::tempdir().unwrap();
        let (path, key) = (folder.path().join("a.db"), "ab".repeat(32));
        let mut store = Store::open(&path, &key).unwrap();
        store.add(&[reading("2026-01-01 08:00", "100")]).unwrap();
        store.0.execute_batch("DROP TABLE fixed_times; DROP TABLE doubtful_times; DROP TABLE last_reads").unwrap();
        drop(store);
        assert_eq!(Store::open_read_only(&path, &key).unwrap().all().unwrap().len(), 1);
        assert_eq!(Store::open(&path, &key).unwrap().all().unwrap().len(), 1);
    }

    #[test]
    fn readings_by_hand_are_checked() {
        let now = "2026-01-05 14:00";
        for (value, time, message) in [
            ("", now, "solo con números"), ("5,6", now, "mmol/L"), ("5.6", now, "mmol/L"), ("-90", now, "solo con números"),
            ("9", now, "entre 10 y 600"), ("601", now, "entre 10 y 600"),
            ("100", "2026-01-05 14:01", "todavía no llegó"), ("100", "ayer", "no es válida"),
        ] {
            assert!(manual_glucose(value, time, now).unwrap_err().contains(message), "{value} {time}");
        }
        for value in ["10", " 100 ", "600"] {
            let r = manual_glucose(value, now, now).unwrap();
            assert_eq!((r.value.as_str(), r.unit.as_str(), r.device.as_str()), (value.trim(), "mg/dL", MANUAL));
        }
    }

    #[test]
    fn readings_by_hand_can_be_moved_deleted_copied_and_exported() {
        let by_hand = |time: &str| manual_glucose("100", time, "2026-01-05 14:00").unwrap();
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("a.db"), &"ab".repeat(32)).unwrap();
        let meter = store.insert(&[reading("2026-01-05 08:00", "100")]).unwrap()[0];
        let hand = store.insert(&[by_hand("2026-01-05 08:00")]).unwrap()[0];
        assert_eq!(store.add(&[by_hand("2026-01-05 08:00")]), Ok(0)); // already written

        // Once moved, its old time is free and its new time is taken.
        store.fix_time(hand, Some("2026-01-05 09:00")).unwrap();
        assert_eq!(store.add(&[by_hand("2026-01-05 09:00")]), Ok(0));
        assert_eq!(store.add(&[by_hand("2026-01-05 08:00")]), Ok(1));
        assert!(store.fix_time(hand, Some("2026-01-05 08:00")).unwrap_err().contains("otra igual"));
        assert!(store.all().unwrap().iter().all(|s| s.fixed.is_none()));

        let saved = store.all().unwrap();
        let csv = String::from_utf8(to_csv(&saved).unwrap()).unwrap();
        assert_eq!(csv.matches(",manual,,,,\r\n").count(), 2); // no serial, raw or meter time
        let mut other = Store::open(&folder.path().join("b.db"), &"cd".repeat(32)).unwrap();
        assert_eq!(other.merge(&saved), Ok(3));
        assert_eq!(other.all().unwrap().iter().filter(|s| s.reading.device == MANUAL).count(), 2);

        assert!(store.delete_manual(meter).unwrap_err().contains("a mano"));
        store.delete_manual(hand).unwrap();
        assert_eq!(store.all().unwrap().len(), 2);
    }

    #[test]
    fn doubtful_times_are_marked_without_changing_anything() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("a.db"), &"ab".repeat(32)).unwrap();
        let readings = [
            reading("2026-01-01 08:00", "100"), reading("2026-01-01 08:00", "100"), reading("2026-01-02 08:00", "110"),
            reading("2026-01-03 08:00", "120"), manual_glucose("90", "2026-01-01 07:00", "2026-01-05 14:00").unwrap(),
        ];
        let ids = store.insert(&readings).unwrap();
        store.fix_time(ids[2], Some("2026-01-02 15:50")).unwrap();
        let marked = |store: &Store| store.all().unwrap().iter().filter(|s| s.doubtful).map(|s| s.time().to_string()).collect::<Vec<_>>();
        let times = |store: &Store| store.all().unwrap().iter().map(|s| (s.time().to_string(), s.reading.clone())).collect::<Vec<_>>();
        let before = times(&store);

        assert_eq!(store.doubt_until(Some("2026-01-02 08:00")), Ok(2)); // not the corrected, handwritten or later ones
        assert_eq!(marked(&store), ["2026-01-01 08:00", "2026-01-01 08:00"]);
        assert_eq!(times(&store), before);
        store.fix_time(ids[0], Some("2026-01-01 09:00")).unwrap();
        assert_eq!(marked(&store), ["2026-01-01 08:00"]); // correcting it settles the doubt
        store.fix_time(ids[2], None).unwrap(); // corrected before marking, and now back to the meter's time
        assert_eq!(marked(&store), ["2026-01-02 08:00", "2026-01-01 08:00"]);
        store.fix_time(ids[2], Some("2026-01-02 15:50")).unwrap();

        let saved = store.all().unwrap();
        assert_eq!(String::from_utf8(to_csv(&saved).unwrap()).unwrap().matches(",yes\r\n").count(), 1);
        let mut other = Store::open(&folder.path().join("b.db"), &"cd".repeat(32)).unwrap();
        other.merge(&saved).unwrap();
        assert_eq!(marked(&other), ["2026-01-01 08:00"]);
        let corrected = other.all().unwrap().iter().find(|s| s.time() == "2026-01-02 15:50").unwrap().id;
        other.fix_time(corrected, None).unwrap();
        assert_eq!(marked(&other), ["2026-01-02 08:00", "2026-01-01 08:00"]); // the copy kept its mark

        assert_eq!(store.doubt_until(None), Ok(0));
        assert!(marked(&store).is_empty());
    }

    #[test]
    fn the_same_file_is_recognized_by_any_path() {
        let folder = tempfile::tempdir().unwrap();
        let (file, other) = (folder.path().join("a.db"), folder.path().join("b.db"));
        std::fs::write(&file, b"a").unwrap();
        std::fs::write(&other, b"a").unwrap();
        std::fs::create_dir(folder.path().join("sub")).unwrap();
        assert!(same_file(&file, &folder.path().join("sub").join("..").join("a.db")));
        assert!(!same_file(&file, &other));
        assert!(!same_file(&file, &folder.path().join("new")));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&file, folder.path().join("link")).unwrap();
            assert!(same_file(&file, &folder.path().join("link")));
        }
    }

    #[test]
    fn a_wrong_meter_clock_is_noticed() {
        let (before, now) = (Some("2026-01-05 13:00"), "2026-01-05 14:00");
        assert_eq!(clock_error(&["2026-01-05 06:10"], before, now), Some(-410));
        assert_eq!(clock_error(&["2026-01-05 13:30"], before, now), None);
        assert_eq!(clock_error(&["2026-01-05 12:55"], before, now), None);
        assert_eq!(clock_error(&["2026-01-05 16:00"], None, now), Some(120));
        assert_eq!(clock_error(&["2026-01-05 06:10"], None, now), None); // first time: nothing to compare with
        assert_eq!(clock_error(&[], before, now), None);
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("a.db"), &"ab".repeat(32)).unwrap();
        let meter = reading("2026-01-01 08:00", "100");
        assert_eq!(store.last_read(&meter, "2026-01-05 13:00"), Ok(None));
        assert_eq!(store.last_read(&meter, now), Ok(Some("2026-01-05 13:00".into())));
    }

    #[test]
    fn damaged_csv_files_are_rejected() {
        let readings = [reading("2026-01-02 08:00", "110"), reading("2026-01-01 08:00", "100")];
        let readings = readings.map(|r| Reading { device: "vivachek-ino".into(), ..r });
        let mut file = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(vec![]);
        readings.iter().for_each(|r| file.serialize(r).unwrap());
        let file = file.into_inner().unwrap();
        assert_eq!(from_csv(&file).unwrap(), readings);
        for cut in 1..file.len() {
            // A cut between rows cannot be told apart from a shorter file.
            if !file[..cut].ends_with(b"\n") {
                assert!(from_csv(&file[..cut]).is_err(), "cut {cut}");
            }
        }
        let text = String::from_utf8(file).unwrap();
        for (good, bad) in [("2026-01-02 08:00", "1/2/2026 8:00"), ("110", ""), ("110", "110.0"), ("mg/dL", "mmol/L"), ("glucose", "other"), ("0011", "11")] {
            assert!(from_csv(text.replacen(good, bad, 1).as_bytes()).is_err(), "{bad}");
        }
        assert!(from_csv(b"other,format\n1,2\n").is_err());
    }
}
