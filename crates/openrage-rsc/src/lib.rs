// The resource is in pieces. Thankfully most of them are numbered.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! RSC7 resource containers — ORKB: `fmt.rsc7.*`.

#![forbid(unsafe_code)]

pub mod error;
pub mod header;
pub mod pages;
pub mod reader;

pub use error::{ResourceError, Result};
pub use header::{ResourceFile, ResourceHeader, ResourceVersion, RSC7_MAGIC};
pub use pages::{page_size_from_flags, flags_for_size};
pub use reader::{
    PointerListHeader, Segment, VirtualPtr, ResourceReader, SYSTEM_BASE, GRAPHICS_BASE,
};
