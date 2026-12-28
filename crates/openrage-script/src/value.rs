// A number in a fake mustache is still not a string.
//! Script values for the OpenRage IR VM.

use openrage_natives::NativeType;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", content = "v", rename_all = "snake_case")]
pub enum Value {
    Int(i64),
    Float(f32),
    Bool(bool),
    Hash(u32),
    String(String),
    Entity(u32),
    Ped(u32),
    Null,
}

impl Value {
    pub fn as_native_type(&self) -> NativeType {
        match self {
            Self::Int(_) => NativeType::Int,
            Self::Float(_) => NativeType::Float,
            Self::Bool(_) => NativeType::Bool,
            Self::Hash(_) => NativeType::Hash,
            Self::String(_) => NativeType::String,
            Self::Entity(_) => NativeType::Entity,
            Self::Ped(_) => NativeType::Ped,
            Self::Null => NativeType::Void,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(v) => Some(*v),
            Self::Bool(b) => Some(i64::from(*b)),
            Self::Hash(h) => Some(i64::from(*h)),
            Self::Entity(e) | Self::Ped(e) => Some(i64::from(*e)),
            _ => None,
        }
    }

    pub fn as_u32(&self) -> Option<u32> {
        self.as_i64().and_then(|v| u32::try_from(v).ok())
    }

    pub fn as_f32(&self) -> Option<f32> {
        match self {
            Self::Float(v) => Some(*v),
            Self::Int(v) => Some(*v as f32),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }
}
