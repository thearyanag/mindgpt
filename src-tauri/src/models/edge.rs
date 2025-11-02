use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum EdgeKind {
    #[serde(rename = "SIMILAR")]
    Similar,
    #[serde(rename = "MENTIONS")]
    Mentions,
    #[serde(rename = "SUPPORTS")]
    Supports,
    #[serde(rename = "REFUTES")]
    Refutes,
    #[serde(rename = "DERIVED_FROM")]
    DerivedFrom,
    #[serde(rename = "ANNOTATES")]
    Annotates,
    #[serde(rename = "HAS_THEME")]
    HasTheme,
}

impl EdgeKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            EdgeKind::Similar => "SIMILAR",
            EdgeKind::Mentions => "MENTIONS",
            EdgeKind::Supports => "SUPPORTS",
            EdgeKind::Refutes => "REFUTES",
            EdgeKind::DerivedFrom => "DERIVED_FROM",
            EdgeKind::Annotates => "ANNOTATES",
            EdgeKind::HasTheme => "HAS_THEME",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Edge {
    pub id: String,
    pub src: String,
    pub dst: String,
    pub kind: EdgeKind,
    pub weight: Option<f64>,
    pub data: Option<Value>,
    pub created_at: i64,
    pub session_id: Option<String>,
}

impl Edge {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap()
    }

    pub fn from_json(data: &str) -> anyhow::Result<Self> {
        Ok(serde_json::from_str(data)?)
    }
}

