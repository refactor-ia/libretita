//! Reads meters and keeps the history. Knows nothing about the screens.
pub mod ino;
pub mod store;
pub mod usb;

use serde::{Deserialize, Serialize};

/// One measurement. Every field is text, exactly as in the CSV of the `libretita` command.
#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
pub struct Reading {
    pub time: String,
    pub kind: String,
    pub value: String,
    pub unit: String,
    pub pulse: String,
    pub device: String,
    pub serial: String,
    pub raw: String,
}
