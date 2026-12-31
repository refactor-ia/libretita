#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use libretita_app::store::{self, Store};
use libretita_app::usb::{meters, read_meter};
use serde::Serialize;
use std::{fs, io::Write, path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// What the screen needs. The serial number stays in the history.
#[derive(Serialize)]
struct Shown {
    id: i64,
    time: String,
    meter_time: Option<String>, // only when the person corrected it
    kind: String,
    value: String,
    unit: String,
    manual: bool,
    doubtful: bool,
}

/// Opened on first use, so a keychain problem is shown on screen.
#[derive(Default)]
struct History(Mutex<Option<Store>>);

impl History {
    fn with<T>(&self, app: &AppHandle, work: impl FnOnce(&mut Store) -> Result<T, String>) -> Result<T, String> {
        let mut store = self.0.lock().map_err(|_| "Algo falló. Cerrá Libretita y volvé a abrirla.")?;
        if store.is_none() {
            let path = history_file(app)?;
            *store = Some(Store::open(&path, &key(path.exists())?)?);
        }
        work(store.as_mut().expect("just opened"))
    }
}

fn history_file(app: &AppHandle) -> Result<PathBuf, String> {
    let folder = app.path().app_data_dir().map_err(|_| "No encuentro dónde guardar tu historial.")?;
    fs::create_dir_all(&folder).map_err(|_| "No pude crear la carpeta de tu historial.")?;
    Ok(folder.join("libretita.db"))
}

fn keychain() -> Result<keyring::Entry, String> {
    keyring::Entry::new("Libretita", "historial").map_err(|_| DENIED.into())
}

const DENIED: &str = "No pude usar el llavero de tu computadora, donde se guarda la clave de tu historial.";

fn key(history_exists: bool) -> Result<String, String> {
    let denied = DENIED;
    let entry = keychain()?;
    match entry.get_password() {
        Ok(key) => Ok(key),
        // A new key would not open the old history, so never replace a lost one.
        Err(keyring::Error::NoEntry) if history_exists => {
            Err("Falta la clave de tu historial en el llavero. No toqué nada.".into())
        }
        Err(keyring::Error::NoEntry) => {
            let mut bytes = [0u8; 32];
            getrandom::fill(&mut bytes).map_err(|_| denied)?;
            let key: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            entry.set_password(&key).map_err(|_| denied)?;
            Ok(key)
        }
        Err(_) => Err(denied.into()),
    }
}

fn old_history(app: &AppHandle) -> Option<PathBuf> {
    let path = app.path().home_dir().ok()?.join("Libretita").join("mediciones.csv");
    path.exists().then_some(path)
}

#[tauri::command(async)]
fn load(app: AppHandle, history: State<History>) -> Result<Vec<Shown>, String> {
    let readings = history.with(&app, |store| store.all())?;
    Ok(readings
        .into_iter()
        .map(|s| Shown {
            id: s.id,
            time: s.time().to_string(),
            meter_time: s.fixed.is_some().then(|| s.reading.time.clone()),
            doubtful: s.doubtful,
            manual: s.reading.device == store::MANUAL,
            kind: s.reading.kind,
            value: s.reading.value,
            unit: s.reading.unit,
        })
        .collect())
}

#[tauri::command(async)]
fn meter_connected() -> bool {
    !meters().is_empty()
}

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M").to_string()
}

#[derive(Serialize)]
struct Synced {
    added: usize,
    /// Minutes the meter's clock is off, at least. Negative when it runs behind.
    clock_error: Option<i64>,
    /// The last one taken among the new ones.
    newest: Option<i64>,
}

/// Reads the whole meter before saving anything.
#[tauri::command(async)]
fn sync(app: AppHandle, history: State<History>) -> Result<Synced, String> {
    let start = now();
    let readings = read_meter()?;
    history.with(&app, |store| {
        let new = store.insert(&readings)?;
        let Some(meter) = readings.first() else {
            return Ok(Synced { added: 0, clock_error: None, newest: None });
        };
        let before = store.last_read(meter, &start)?;
        let saved = store.all()?;
        let fresh: Vec<_> = saved.iter().filter(|s| new.contains(&s.id)).collect();
        let times: Vec<&str> = fresh.iter().map(|s| s.reading.time.as_str()).collect();
        Ok(Synced {
            added: new.len(),
            clock_error: store::clock_error(&times, before.as_deref(), &now()),
            newest: fresh.iter().max_by_key(|s| &s.reading.time).map(|s| s.id),
        })
    })
}

/// Returns false when that same reading was already written down.
#[tauri::command(async)]
fn write_down(app: AppHandle, history: State<History>, value: String, time: String) -> Result<bool, String> {
    let reading = store::manual_glucose(&value, &time, &now())?;
    history.with(&app, |store| Ok(store.add(&[reading])? == 1))
}

/// Marks the meters' times up to that moment as doubtful, or removes every mark.
#[tauri::command(async)]
fn doubt_until(app: AppHandle, history: State<History>, time: Option<String>) -> Result<usize, String> {
    if let Some(time) = &time {
        store::check_time(time, &now())?;
    }
    history.with(&app, |store| store.doubt_until(time.as_deref()))
}

#[tauri::command(async)]
fn delete_manual(app: AppHandle, history: State<History>, id: i64) -> Result<(), String> {
    history.with(&app, |store| store.delete_manual(id))
}

/// `time` is "YYYY-MM-DD HH:MM", or nothing to go back to what the meter said.
#[tauri::command(async)]
fn fix_time(app: AppHandle, history: State<History>, id: i64, time: Option<String>) -> Result<(), String> {
    if let Some(time) = &time {
        store::check_time(time, &now())?;
    }
    history.with(&app, |store| store.fix_time(id, time.as_deref()))
}

#[tauri::command(async)]
fn has_old_history(app: AppHandle) -> bool {
    old_history(&app).is_some()
}

/// Copies the readings of the `libretita` command. Its file is left as it is.
#[tauri::command(async)]
fn import_old_history(app: AppHandle, history: State<History>) -> Result<usize, String> {
    let path = old_history(&app).ok_or("No encuentro tu historial anterior.")?;
    let data = fs::read(path).map_err(|_| "No pude abrir tu historial anterior.")?;
    history.with(&app, |store| store.add(&store::from_csv(&data)?))
}

/// Never write over the history, or over the one of the Python command.
fn safe_target(app: &AppHandle, file: tauri_plugin_dialog::FilePath) -> Result<PathBuf, String> {
    let path = file.into_path().map_err(|_| "No pude guardar en ese lugar.")?;
    if store::same_file(&path, &history_file(app)?) || old_history(app).is_some_and(|old| store::same_file(&path, &old)) {
        return Err("Ahí está guardado tu historial. Elegí otro nombre.".into());
    }
    Ok(path)
}

/// The person picks the file, so nothing leaves the encrypted history without them.
#[tauri::command(async)]
fn export(app: AppHandle, history: State<History>) -> Result<bool, String> {
    let Some(file) = app.dialog().file().set_file_name("libretita-exportado.csv").add_filter("CSV", &["csv"]).blocking_save_file()
    else {
        return Ok(false);
    };
    let path = safe_target(&app, file)?;
    let data = store::to_csv(&history.with(&app, |store| store.all())?)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600); // not encrypted: only for its owner
    options.open(path).and_then(|mut file| file.write_all(&data)).map_err(|_| "No pude guardar el archivo.")?;
    Ok(true)
}

/// True when there is a history and the keychain does not have the key that opens it.
#[tauri::command(async)]
fn needs_code(app: AppHandle) -> Result<bool, String> {
    let path = history_file(&app)?;
    if !path.exists() {
        return Ok(false);
    }
    match keychain()?.get_password() {
        Ok(key) => Ok(Store::open_read_only(&path, &key).is_err()),
        Err(keyring::Error::NoEntry) => Ok(true),
        Err(_) => Err(DENIED.into()),
    }
}

#[tauri::command(async)]
fn recovery_code(app: AppHandle, history: State<History>) -> Result<String, String> {
    history.with(&app, |_| Ok(()))?; // makes sure the key exists and opens the history
    Ok(store::code_from_key(&key(true)?))
}

/// Puts the right key back. It is stored only after it opened the history.
#[tauri::command(async)]
fn recover(app: AppHandle, code: String) -> Result<(), String> {
    let key = store::key_from_code(&code)?;
    Store::open_read_only(&history_file(&app)?, &key)?;
    keychain()?.set_password(&key).map_err(|_| DENIED.into())
}

/// The copy is as encrypted as the original.
#[tauri::command(async)]
fn save_backup(app: AppHandle, history: State<History>) -> Result<bool, String> {
    let name = "mi-historial.libretita";
    let Some(file) = app.dialog().file().set_file_name(name).add_filter("Libretita", &["libretita"]).blocking_save_file()
    else {
        return Ok(false);
    };
    let path = safe_target(&app, file)?;
    let source = history_file(&app)?;
    history.with(&app, |_| fs::copy(&source, path).map_err(|_| "No pude guardar la copia.".into()))?;
    Ok(true)
}

/// Adds the readings of a copy to this history. Nothing is replaced or removed.
#[tauri::command(async)]
fn restore_backup(app: AppHandle, history: State<History>, code: String) -> Result<Option<usize>, String> {
    let key = store::key_from_code(&code)?;
    let Some(file) = app.dialog().file().add_filter("Libretita", &["libretita"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|_| "No pude abrir ese archivo.")?;
    let saved = Store::open_read_only(&path, &key)?.all()?;
    history.with(&app, |store| store.merge(&saved)).map(Some)
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(History::default())
        .invoke_handler(tauri::generate_handler![
            load, meter_connected, sync, has_old_history, import_old_history, export,
            write_down, delete_manual, doubt_until, fix_time, needs_code, recovery_code, recover, save_backup, restore_backup
        ])
        .run(tauri::generate_context!())
        .expect("could not start Libretita");
}
