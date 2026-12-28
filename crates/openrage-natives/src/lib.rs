// A matching signature does not establish a cause of death.
#![doc(
    html_logo_url = "https://raw.githubusercontent.com/theworker02/OpenRage/main/docs/brand/openrage-logo.jpeg"
)]

//! Native function registry and call contracts — ORKB `native.ped-anim-task-contracts`.
//!
//! Signatures come from a pinned snapshot of alloc8or's GTA V native DB
//! (`research/natives/gta5-ped-anim-task.json`; names, hashes, parameter and return types
//! only). A contract here is the **signature**: arity and argument types. What a native does
//! is not modelled and is not claimed.

#![forbid(unsafe_code)]

use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;

/// Pinned ped/animation/task signature snapshot.
pub const PED_ANIM_TASK_SNAPSHOT: &str =
    include_str!("../../../research/natives/gta5-ped-anim-task.json");

#[derive(Debug, Clone)]
pub struct NativeEntry {
    pub hash: u64,
    pub name: String,
}

/// Script-visible value types used by the snapshot. Unrecognised spellings are an error at
/// load time rather than a silent catch-all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeType {
    Void,
    Int,
    Float,
    Bool,
    Hash,
    Entity,
    Ped,
    Vector3,
    String,
    IntPtr,
    FloatPtr,
}

impl NativeType {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "void" => Self::Void,
            "int" => Self::Int,
            "float" => Self::Float,
            "BOOL" => Self::Bool,
            "Hash" => Self::Hash,
            "Entity" => Self::Entity,
            "Ped" => Self::Ped,
            "Vector3" => Self::Vector3,
            "const char*" => Self::String,
            "int*" => Self::IntPtr,
            "float*" => Self::FloatPtr,
            _ => return None,
        })
    }

    /// Whether an argument of type `arg` may be passed where `self` is expected.
    /// `Ped` is an `Entity` handle, so a ped may be passed for an entity parameter.
    pub fn accepts(self, arg: NativeType) -> bool {
        self == arg || (self == Self::Entity && arg == Self::Ped)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NativeParam {
    pub name: String,
    pub ty: NativeType,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NativeSignature {
    pub name: String,
    pub namespace: String,
    pub hash: u64,
    pub jhash: Option<u32>,
    pub params: Vec<NativeParam>,
    pub return_type: NativeType,
    /// First game build the source lists the native for.
    pub build: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeError {
    Json(String),
    UnknownType { native: String, ty: String },
    BadHash { native: String, value: String },
    DuplicateHash { hash: u64 },
    Arity { native: String, expected: usize, got: usize },
    ArgType { native: String, index: usize, expected: NativeType, got: NativeType },
}

impl fmt::Display for NativeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "snapshot json: {e}"),
            Self::UnknownType { native, ty } => write!(f, "{native}: unknown type `{ty}`"),
            Self::BadHash { native, value } => write!(f, "{native}: bad hash `{value}`"),
            Self::DuplicateHash { hash } => write!(f, "duplicate native hash {hash:#018X}"),
            Self::Arity { native, expected, got } => {
                write!(f, "{native}: expected {expected} argument(s), got {got}")
            }
            Self::ArgType { native, index, expected, got } => {
                write!(f, "{native}: argument {index} expects {expected:?}, got {got:?}")
            }
        }
    }
}

impl std::error::Error for NativeError {}

impl NativeSignature {
    /// Check a call's argument types against the signature.
    pub fn check_call(&self, args: &[NativeType]) -> Result<(), NativeError> {
        if args.len() != self.params.len() {
            return Err(NativeError::Arity {
                native: self.name.clone(),
                expected: self.params.len(),
                got: args.len(),
            });
        }
        for (i, (p, &a)) in self.params.iter().zip(args).enumerate() {
            if !p.ty.accepts(a) {
                return Err(NativeError::ArgType {
                    native: self.name.clone(),
                    index: i,
                    expected: p.ty,
                    got: a,
                });
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
struct RawSnapshot {
    natives: Vec<RawNative>,
}

#[derive(Deserialize)]
struct RawNative {
    name: String,
    namespace: String,
    hash: String,
    jhash: Option<String>,
    params: Vec<RawParam>,
    return_type: String,
    build: String,
}

#[derive(Deserialize)]
struct RawParam {
    #[serde(rename = "type")]
    ty: String,
    name: String,
}

fn parse_hex(native: &str, s: &str) -> Result<u64, NativeError> {
    let digits = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u64::from_str_radix(digits, 16).map_err(|_| NativeError::BadHash {
        native: native.to_string(),
        value: s.to_string(),
    })
}

fn parse_type(native: &str, s: &str) -> Result<NativeType, NativeError> {
    NativeType::parse(s).ok_or_else(|| NativeError::UnknownType {
        native: native.to_string(),
        ty: s.to_string(),
    })
}

/// Parse a signature snapshot (see [`PED_ANIM_TASK_SNAPSHOT`] for the shape).
pub fn load_snapshot(json: &str) -> Result<Vec<NativeSignature>, NativeError> {
    let raw: RawSnapshot = serde_json::from_str(json).map_err(|e| NativeError::Json(e.to_string()))?;
    raw.natives
        .into_iter()
        .map(|n| {
            let params = n
                .params
                .iter()
                .map(|p| Ok(NativeParam { name: p.name.clone(), ty: parse_type(&n.name, &p.ty)? }))
                .collect::<Result<Vec<_>, NativeError>>()?;
            Ok(NativeSignature {
                hash: parse_hex(&n.name, &n.hash)?,
                jhash: n
                    .jhash
                    .as_deref()
                    .filter(|j| !j.is_empty())
                    .map(|j| parse_hex(&n.name, j).map(|v| v as u32))
                    .transpose()?,
                return_type: parse_type(&n.name, &n.return_type)?,
                params,
                name: n.name,
                namespace: n.namespace,
                build: n.build,
            })
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct NativeRegistry {
    by_hash: HashMap<u64, NativeEntry>,
    signatures: HashMap<u64, NativeSignature>,
    by_name: HashMap<String, u64>,
}

impl NativeRegistry {
    /// Registry holding the pinned ped/animation/task signatures.
    pub fn with_ped_anim_task_contracts() -> Result<Self, NativeError> {
        let mut r = Self::default();
        for sig in load_snapshot(PED_ANIM_TASK_SNAPSHOT)? {
            r.register_signature(sig)?;
        }
        Ok(r)
    }

    pub fn len(&self) -> usize {
        self.by_hash.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_hash.is_empty()
    }

    pub fn register(&mut self, entry: NativeEntry) {
        self.by_hash.insert(entry.hash, entry);
    }

    pub fn register_signature(&mut self, sig: NativeSignature) -> Result<(), NativeError> {
        if self.signatures.contains_key(&sig.hash) {
            return Err(NativeError::DuplicateHash { hash: sig.hash });
        }
        self.register(NativeEntry { hash: sig.hash, name: sig.name.clone() });
        self.by_name.insert(sig.name.clone(), sig.hash);
        self.signatures.insert(sig.hash, sig);
        Ok(())
    }

    pub fn get(&self, hash: u64) -> Option<&NativeEntry> {
        self.by_hash.get(&hash)
    }

    pub fn signature(&self, hash: u64) -> Option<&NativeSignature> {
        self.signatures.get(&hash)
    }

    pub fn signature_by_name(&self, name: &str) -> Option<&NativeSignature> {
        self.by_name.get(name).and_then(|h| self.signatures.get(h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use NativeType::*;

    fn registry() -> NativeRegistry {
        NativeRegistry::with_ped_anim_task_contracts().unwrap()
    }

    #[test]
    fn snapshot_loads_with_every_type_recognised() {
        let r = registry();
        assert_eq!(r.len(), 37);
        let mbr = r.signature_by_name("GET_PED_CURRENT_MOVE_BLEND_RATIO").unwrap();
        assert_eq!(mbr.params.iter().map(|p| p.ty).collect::<Vec<_>>(), [Ped, FloatPtr, FloatPtr]);
        assert_eq!(mbr.return_type, Bool);
        assert_eq!(mbr.jhash, None, "empty upstream jhash means no legacy hash");
        let s = r.signature_by_name("TASK_PLAY_ANIM").unwrap();
        assert_eq!(s.namespace, "TASK");
        assert_eq!(s.hash, 0xEA47FE3719165B94);
        assert_eq!(s.params.len(), 11);
        assert_eq!(s.return_type, Void);
        assert_eq!(r.get(s.hash).unwrap().name, "TASK_PLAY_ANIM");
    }

    #[test]
    fn call_contract_checks_arity_and_types() {
        let r = registry();
        let req = r.signature_by_name("REQUEST_ANIM_DICT").unwrap();
        assert!(req.check_call(&[String]).is_ok());
        assert!(matches!(req.check_call(&[]), Err(NativeError::Arity { .. })));
        assert!(matches!(req.check_call(&[Int]), Err(NativeError::ArgType { index: 0, .. })));

        // A ped handle is accepted where an entity is expected, not the reverse.
        let playing = r.signature_by_name("IS_ENTITY_PLAYING_ANIM").unwrap();
        assert!(playing.check_call(&[Ped, String, String, Int]).is_ok());
        let bone = r.signature_by_name("GET_PED_BONE_INDEX").unwrap();
        assert!(bone.check_call(&[Entity, Int]).is_err());
    }

    #[test]
    fn unknown_type_and_duplicate_hash_are_errors() {
        let bad = r#"{"natives":[{"name":"X","namespace":"N","hash":"0x1","jhash":null,
            "params":[{"type":"Any","name":"p0"}],"return_type":"void","build":"323"}]}"#;
        assert!(matches!(load_snapshot(bad), Err(NativeError::UnknownType { .. })));

        let mut r = registry();
        let dup = r.signature_by_name("TASK_PAUSE").unwrap().clone();
        assert!(matches!(r.register_signature(dup), Err(NativeError::DuplicateHash { .. })));
    }
}
