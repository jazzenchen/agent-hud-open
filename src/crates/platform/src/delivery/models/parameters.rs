//! Model IDs stay strings for callers that only select a model. Native
//! model parameters belong to the selection and travel with it in the journal.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::Deref};

pub type ParameterValues = BTreeMap<String, String>;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(untagged, deny_unknown_fields)]
pub enum RequestedModel {
    Id(String),
    Configured {
        id: String,
        parameters: ParameterValues,
    },
}

impl RequestedModel {
    pub fn parameters(&self) -> Option<&ParameterValues> {
        match self {
            Self::Id(_) => None,
            Self::Configured { parameters, .. } => Some(parameters),
        }
    }
}

impl Deref for RequestedModel {
    type Target = str;
    fn deref(&self) -> &str {
        match self {
            Self::Id(id) | Self::Configured { id, .. } => id,
        }
    }
}

impl From<String> for RequestedModel {
    fn from(id: String) -> Self {
        Self::Id(id)
    }
}

impl From<&str> for RequestedModel {
    fn from(id: &str) -> Self {
        Self::Id(id.into())
    }
}

/// Additional controls offered by the native picker. Effort uses the
/// existing reasoningEffort field on both starts and follow-ups.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ModelParameters {
    pub fields: Vec<ModelParameter>,
    /// Omitted when every combination is valid.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub combinations: Vec<ParameterValues>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct ModelParameter {
    pub id: String,
    pub name: String,
    pub default: String,
    pub options: Vec<ParameterOption>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ParameterOption {
    pub value: String,
    pub name: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub increases_model_cost: bool,
}
