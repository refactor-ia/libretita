//! Finds a connected meter and reads it.
use crate::{Reading, ino};
use serialport::{SerialPortType, available_ports};
use std::time::Duration;

/// macOS lists each port twice, as `cu.` and `tty.`. The dot matters: Linux ports are called `ttyACM0`.
fn is_duplicate(name: &str) -> bool {
    name.starts_with("/dev/tty.")
}

pub fn meters() -> Vec<String> {
    let ports = available_ports().unwrap_or_default().into_iter();
    ports
        .filter(|p| matches!(&p.port_type, SerialPortType::UsbPort(usb) if (usb.vid, usb.pid) == ino::USB_ID))
        .map(|p| p.port_name)
        .filter(|name| !is_duplicate(name))
        .collect()
}

pub fn read_meter() -> Result<Vec<Reading>, String> {
    let names = meters();
    let name = match names.as_slice() {
        [] => return Err("No veo el medidor. Conectalo con un cable USB de datos.".into()),
        [name] => name,
        _ => return Err("Hay más de un medidor conectado. Dejá uno solo.".into()),
    };
    let mut port = serialport::new(name, ino::BAUD).timeout(Duration::from_secs(2)).open().map_err(|error| {
        match error.kind {
            serialport::ErrorKind::Io(std::io::ErrorKind::PermissionDenied) => {
                "Tu computadora no me deja usar el medidor. Cerrá otros programas que lo estén usando."
            }
            _ => "No pude conectarme. Desenchufá el medidor y volvé a conectarlo.",
        }
    })?;
    std::thread::sleep(Duration::from_millis(500));
    let _ = port.clear(serialport::ClearBuffer::Input);
    ino::read(&mut port).map_err(|e| format!("{e} Fijate que la pantalla diga PC."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{self, Store};
    use std::fs;

    #[test]
    fn only_the_mac_duplicates_are_skipped() {
        assert!(is_duplicate("/dev/tty.usbmodem1"));
        for name in ["/dev/cu.usbmodem1", "/dev/ttyACM0", "/dev/ttyUSB0", "COM3"] {
            assert!(!is_duplicate(name), "{name}");
        }
    }

    /// Needs a connected meter and LIBRETITA_CSV, a file just saved by `libretita import`.
    /// Prints only counts and yes or no: whoever runs it must not see the readings.
    #[test]
    #[ignore]
    fn real_meter_matches_the_python_command() {
        let file = std::env::var("LIBRETITA_CSV").expect("LIBRETITA_CSV");
        let python = store::from_csv(&fs::read(file).expect("CSV")).expect("valid CSV");
        let rust = read_meter().expect("meter");
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(&folder.path().join("a.db"), &"ab".repeat(32)).unwrap();
        let (first, second) = (store.add(&rust).unwrap(), store.add(&python).unwrap());
        let sorted = |mut list: Vec<Reading>| {
            list.sort_by(|a, b| (&a.time, &a.value, &a.raw).cmp(&(&b.time, &b.value, &b.raw)));
            list
        };
        let same = sorted(rust.clone()) == sorted(python.clone());
        println!("python {} | rust {} | saved {first} | added again {second} | same: {same}", python.len(), rust.len());
        assert!(same && second == 0 && first == rust.len() && !rust.is_empty());
    }
}
