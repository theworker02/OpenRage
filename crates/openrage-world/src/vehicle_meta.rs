// The brochure calls it responsive. The coroner calls it a hatchback.
//! Bounded importer for the small XML vehicle-definition slice OpenRage supports.
//!
//! This intentionally reads named values only. It does not infer binary layouts,
//! game flags, or executable behaviour from metadata it does not understand.

use std::path::Path;

use quick_xml::{Reader, events::Event};

const MAX_DOCUMENT_BYTES: usize = 1024 * 1024;
const MAX_DEPTH: usize = 64;
const MAX_VEHICLES: usize = 10_000;
const MAX_TEXT_BYTES: usize = 4096;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VehicleMetaDocument {
    pub vehicles: Vec<VehicleMetaEntry>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VehicleMetaEntry {
    pub model_name: String,
    pub handling_name: Option<String>,
    pub layout_name: Option<String>,
    pub vehicle_class: Option<String>,
    pub audio_name: Option<String>,
    /// Retained as source text. OpenRage does not assign semantics to these flags.
    pub flags: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum VehicleMetaError {
    #[error("vehicle metadata is {actual} bytes; OpenRage accepts at most {limit}")]
    TooLarge { actual: usize, limit: usize },
    #[error("XML nesting exceeds OpenRage's {limit}-element limit")]
    TooDeep { limit: usize },
    #[error("vehicle metadata contains more than {limit} entries")]
    TooManyVehicles { limit: usize },
    #[error("vehicle metadata text exceeds OpenRage's {limit}-byte field limit")]
    TextTooLong { limit: usize },
    #[error("invalid vehicle metadata XML: {0}")]
    Xml(String),
    #[error("vehicle metadata item is missing required modelName")]
    MissingModelName,
}

impl VehicleMetaDocument {
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, VehicleMetaError> {
        let bytes =
            std::fs::read(path).map_err(|error| VehicleMetaError::Xml(error.to_string()))?;
        Self::from_xml_bytes(&bytes)
    }

    pub fn from_xml_bytes(bytes: &[u8]) -> Result<Self, VehicleMetaError> {
        if bytes.len() > MAX_DOCUMENT_BYTES {
            return Err(VehicleMetaError::TooLarge {
                actual: bytes.len(),
                limit: MAX_DOCUMENT_BYTES,
            });
        }

        let mut reader = Reader::from_reader(bytes);
        reader.config_mut().trim_text(true);
        let mut buffer = Vec::new();
        let mut stack: Vec<String> = Vec::new();
        let mut current: Option<VehicleMetaEntry> = None;
        let mut document = Self::default();

        loop {
            match reader
                .read_event_into(&mut buffer)
                .map_err(|error| VehicleMetaError::Xml(error.to_string()))?
            {
                Event::Start(event) => {
                    if stack.len() >= MAX_DEPTH {
                        return Err(VehicleMetaError::TooDeep { limit: MAX_DEPTH });
                    }
                    let tag = String::from_utf8_lossy(event.name().as_ref()).into_owned();
                    if tag == "Item" && current.is_none() {
                        if document.vehicles.len() >= MAX_VEHICLES {
                            return Err(VehicleMetaError::TooManyVehicles {
                                limit: MAX_VEHICLES,
                            });
                        }
                        current = Some(VehicleMetaEntry::default());
                    }
                    stack.push(tag);
                }
                Event::Text(event) => {
                    let Some(entry) = current.as_mut() else {
                        buffer.clear();
                        continue;
                    };
                    let value = String::from_utf8_lossy(event.as_ref()).trim().to_owned();
                    if value.is_empty() {
                        buffer.clear();
                        continue;
                    }
                    if value.len() > MAX_TEXT_BYTES {
                        return Err(VehicleMetaError::TextTooLong {
                            limit: MAX_TEXT_BYTES,
                        });
                    }
                    match stack.last().map(String::as_str) {
                        Some("modelName") => entry.model_name = value,
                        Some("handlingId") | Some("handlingName") => {
                            entry.handling_name = Some(value)
                        }
                        Some("vehicleLayout") | Some("layout") => entry.layout_name = Some(value),
                        Some("vehicleClass") => entry.vehicle_class = Some(value),
                        Some("audioNameHash") | Some("audioName") => entry.audio_name = Some(value),
                        Some("flags") => entry.flags = Some(value),
                        _ => {}
                    }
                }
                Event::End(event) => {
                    let tag = String::from_utf8_lossy(event.name().as_ref()).into_owned();
                    let _ = stack.pop();
                    if tag == "Item" {
                        if let Some(entry) = current.take() {
                            if entry.model_name.is_empty() {
                                return Err(VehicleMetaError::MissingModelName);
                            }
                            document.vehicles.push(entry);
                        }
                    }
                }
                Event::Eof => break,
                Event::Decl(_) | Event::Comment(_) | Event::CData(_) | Event::Empty(_) => {}
                _ => {}
            }
            buffer.clear();
        }

        Ok(document)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] =
        include_bytes!("../../../tests/fixtures/metadata/openrage_vehicles.meta");

    #[test]
    fn reads_documented_named_vehicle_fields() {
        let document = VehicleMetaDocument::from_xml_bytes(FIXTURE).expect("metadata");
        assert_eq!(document.vehicles.len(), 1);
        let vehicle = &document.vehicles[0];
        assert_eq!(vehicle.model_name, "or_testcar");
        assert_eq!(vehicle.handling_name.as_deref(), Some("OR_TESTCAR"));
        assert_eq!(vehicle.layout_name.as_deref(), Some("LAYOUT_STANDARD"));
        assert_eq!(vehicle.audio_name.as_deref(), Some("OR_TESTCAR_AUDIO"));
    }

    #[test]
    fn rejects_missing_model_name() {
        assert!(matches!(
            VehicleMetaDocument::from_xml_bytes(
                b"<root><Item><handlingId>x</handlingId></Item></root>"
            ),
            Err(VehicleMetaError::MissingModelName)
        ));
    }

    #[test]
    fn bounds_untrusted_document_size() {
        let bytes = vec![b'x'; MAX_DOCUMENT_BYTES + 1];
        assert!(matches!(
            VehicleMetaDocument::from_xml_bytes(&bytes),
            Err(VehicleMetaError::TooLarge { .. })
        ));
    }
}
