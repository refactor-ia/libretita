//! VivaChek Ino (VGM01) over USB. Protocol: docs/vivachek-ino.md
//! Only sends the two known read requests, so it never changes anything on the meter.
use crate::Reading;
use chrono::NaiveDate;
use std::io::{Read, Write};
use std::time::Duration;

pub const USB_ID: (u16, u16) = (0x8e14, 0x0a00);
pub const BAUD: u32 = 9600;
const HOST: [u8; 4] = [0x01, 0x10, 0x01, 0x20];
const METER: [u8; 4] = [0x01, 0x20, 0x01, 0x10];

/// CRC-16/Modbus, low byte first, one nibble per byte.
fn crc(data: &[u8]) -> [u8; 4] {
    let mut crc = 0xffffu16;
    for byte in data {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ if crc & 1 == 1 { 0xa001 } else { 0 };
        }
    }
    let [low, high] = crc.to_le_bytes();
    [low >> 4, low & 15, high >> 4, high & 15]
}

fn frame(header: [u8; 4], command: u8, kind: u8, data: &[u8]) -> Vec<u8> {
    let mut body = header.to_vec();
    body.extend([command, kind]);
    body.extend((data.len() as u16).to_be_bytes());
    body.extend(data);
    let check = crc(&body);
    [&[0x7b], &body[..], &check, &[0x7d]].concat()
}

const SILENT: &str = "El medidor no responde.";

fn exact(port: &mut impl Read, size: usize) -> Result<Vec<u8>, String> {
    let mut data = vec![0; size];
    port.read_exact(&mut data).map_err(|_| SILENT)?;
    Ok(data)
}

fn read_frame(port: &mut impl Read) -> Result<([u8; 2], Vec<u8>), String> {
    if exact(port, 1)? != [0x7b] {
        return Err("El medidor envió algo inesperado.".into());
    }
    let mut body = exact(port, 8)?;
    if body[..4] != METER {
        return Err("El medidor envió algo inesperado.".into());
    }
    let size = u16::from_be_bytes([body[6], body[7]]).into();
    let data = exact(port, size)?;
    body.extend(&data);
    if exact(port, 5)? != [&crc(&body)[..], &[0x7d]].concat() {
        return Err("Los datos llegaron dañados.".into());
    }
    Ok(([body[4], body[5]], data))
}

/// Fails on anything not seen before: a wrong health value is worse than no value.
/// Errors never include the record, because it holds the date and the value.
fn parse(data: &[u8], serial: &str) -> Result<Reading, String> {
    let unknown = "Una medición tiene un formato que no conozco. No guardé nada.";
    let &[year, month, day, hour, minute, high, low, unit, sample] = data else {
        return Err(unknown.into());
    };
    let kind = match sample {
        0x11 => "glucose",
        0x22 => "glucose_control",
        _ => return Err(unknown.into()),
    };
    if low > 99 || unit != 0 {
        return Err(unknown.into());
    }
    let time = NaiveDate::from_ymd_opt(2000 + i32::from(year), month.into(), day.into())
        .and_then(|date| date.and_hms_opt(hour.into(), minute.into(), 0))
        .ok_or("Una medición tiene una fecha inválida. No guardé nada.")?;
    Ok(Reading {
        time: time.format("%Y-%m-%d %H:%M").to_string(),
        kind: kind.into(),
        value: (u32::from(high) * 100 + u32::from(low)).to_string(), // base 100, not a 16-bit integer
        unit: "mg/dL".into(),
        pulse: String::new(),
        device: "vivachek-ino".into(),
        serial: serial.into(),
        raw: format!("{unit:02x}{sample:02x}"),
    })
}

pub fn read(port: &mut (impl Read + Write)) -> Result<Vec<Reading>, String> {
    let ask = |port: &mut dyn Write, command| {
        port.write_all(&frame(HOST, command, 0x55, &[])).map_err(|_| "Se cortó la conexión con el medidor.")
    };
    ask(port, 0x77)?;
    let ([0x77, 0xaa], serial) = read_frame(port).map_err(|e| format!("{e} Fijate que la pantalla diga PC."))? else {
        return Err("El medidor envió algo inesperado.".into());
    };
    let serial = String::from_utf8_lossy(&serial).trim().to_string();
    std::thread::sleep(Duration::from_millis(200)); // it ignores a request sent right after its reply
    ask(port, 0xdd)?;
    let mut readings = vec![];
    loop {
        match read_frame(port).map_err(|e| match e.as_str() {
            SILENT => "Se cortó la lectura. No guardé nada de este intento.".to_string(),
            _ => format!("{e} No guardé nada de este intento."),
        })? {
            ([0xd1, 0x66], _) => return Ok(readings),
            ([0xdd, 0xaa], data) => readings.push(parse(&data, &serial)?),
            _ => return Err("El medidor envió algo inesperado.".into()),
        }
    }
}

/// All frames here are synthetic: never commit someone's real readings or serial number.
#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const RECORD: [u8; 9] = [26, 1, 2, 8, 30, 1, 40, 0, 0x11];

    struct Fake(Cursor<Vec<u8>>, Vec<u8>);
    impl Read for Fake {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> { self.0.read(buffer) }
    }
    impl Write for Fake {
        fn write(&mut self, data: &[u8]) -> std::io::Result<usize> { self.1.write(data) }
        fn flush(&mut self) -> std::io::Result<()> { Ok(()) }
    }

    #[test]
    fn reads_the_history_with_read_requests_only() {
        let replies = [
            frame(METER, 0x77, 0xaa, b"TEST0001"),
            frame(METER, 0xdd, 0xaa, &RECORD),
            frame(METER, 0xd1, 0x66, &[]),
        ];
        let mut meter = Fake(Cursor::new(replies.concat()), vec![]);
        let readings = read(&mut meter).unwrap();
        assert_eq!(readings.len(), 1);
        assert_eq!((readings[0].time.as_str(), readings[0].value.as_str()), ("2026-01-02 08:30", "140"));
        assert_eq!((readings[0].raw.as_str(), readings[0].serial.as_str()), ("0011", "TEST0001"));
        let sent: String = meter.1.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(sent, "7b0110012077550000010b0b047d7b01100120dd550000030a060c7d");
    }

    #[test]
    fn explains_a_silent_meter_and_a_pulled_cable() {
        let mut silent = Fake(Cursor::new(vec![]), vec![]);
        assert!(read(&mut silent).unwrap_err().contains("diga PC"));
        let half = [frame(METER, 0x77, 0xaa, b"TEST0001"), frame(METER, 0xdd, 0xaa, &RECORD)].concat();
        let error = read(&mut Fake(Cursor::new(half), vec![])).unwrap_err();
        assert!(error.contains("Se cortó") && !error.contains("PC"));
        let mut damaged = [frame(METER, 0x77, 0xaa, b"TEST0001"), frame(METER, 0xdd, 0xaa, &RECORD)].concat();
        let last = damaged.len() - 8;
        damaged[last] ^= 1;
        assert!(read(&mut Fake(Cursor::new(damaged), vec![])).unwrap_err().contains("dañados"));
    }

    #[test]
    fn rejects_damaged_or_cut_frames() {
        let mut data = frame(METER, 0xdd, 0xaa, &RECORD);
        assert!(read_frame(&mut Cursor::new(&data[..data.len() - 1])).is_err());
        data[15] ^= 1;
        assert!(read_frame(&mut Cursor::new(&data)).is_err());
    }

    #[test]
    fn rejects_unknown_records_instead_of_guessing() {
        for (position, byte) in [(1, 13), (6, 100), (7, 0x0a), (8, 0x55)] {
            let mut data = RECORD;
            data[position] = byte;
            assert!(parse(&data, "T").is_err(), "position {position}");
        }
        assert!(parse(&RECORD[..8], "T").is_err());
    }
}
