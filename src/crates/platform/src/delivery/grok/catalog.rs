//! Grok Build's picker and the current choice for a native session come
//! from AgentHost. Grok CLI has its own catalog and model ids.
use super::{Failure, Result};
use crate::delivery::{
    models::{
        valid_model_id, Model, ModelParameter, ModelParameters, Models, ParameterOption,
        ParameterValues, ReasoningEffort, RequestedModel,
    },
    Provider,
};
use serde_json::{json, Value};

fn entries(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn parameter<'a>(row: &'a Value, id: &str) -> Option<&'a str> {
    entries(&row["parameters"]).find(|p| p["id"] == id)?["value"].as_str()
}

// Different model families name their effort setting differently.
fn is_effort(id: &str) -> bool {
    matches!(id, "reasoning_effort" | "reasoning" | "effort")
}

fn effort_parameter(row: &Value) -> Option<&Value> {
    entries(&row["parameters"]).find(|p| p["id"].as_str().is_some_and(is_effort))
}

fn extra(p: &Value, current: &Value) -> Option<ModelParameter> {
    let id = p["id"].as_str()?;
    if !matches!(id, "fast" | "context" | "thinking") {
        return None;
    }
    let options: Vec<_> = entries(&p["options"])
        .filter_map(|o| {
            let value = o["value"].as_str()?;
            Some(ParameterOption {
                value: value.into(),
                name: o["displayName"].as_str().unwrap_or(value).into(),
                increases_model_cost: o["increasesModelCost"] == true,
            })
        })
        .collect();
    let default = parameter(current, id)?;
    Some(ModelParameter {
        id: id.into(),
        name: p["displayName"].as_str().unwrap_or(id).into(),
        default: default.into(),
        options,
    })
}

// Only send a compatibility table where the model lacks some combinations.
// For example, certain models don't offer Fast at their longest context.
fn parameters(row: &Value, current: &Value, efforts: usize) -> Option<ModelParameters> {
    let fields: Vec<_> = entries(&row["parameters"])
        .filter_map(|p| extra(p, current))
        .collect();
    if fields.is_empty() {
        return None;
    }
    let size = fields
        .iter()
        .fold(efforts.max(1), |n, p| n.saturating_mul(p.options.len()));
    let variants = row["variants"].as_array()?;
    let combinations = if variants.len() >= size {
        Vec::new()
    } else {
        variants
            .iter()
            .map(|variant| {
                entries(&variant["parameters"])
                    .filter_map(|p| {
                        let id = p["id"].as_str()?;
                        let id = if is_effort(id) { "reasoningEffort" } else { id };
                        Some((id.to_owned(), p["value"].as_str()?.to_owned()))
                    })
                    .collect()
            })
            .collect()
    };
    Some(ModelParameters {
        fields,
        combinations,
    })
}

fn model(row: &Value, selected: &Value) -> Option<Model> {
    let id = row["modelId"].as_str().filter(|id| valid_model_id(id))?;
    let current = if selected["modelId"] == id {
        selected
    } else {
        entries(&row["variants"])
            .find(|v| v["isDefaultNonMax"] == true)
            .unwrap_or(&Value::Null)
    };
    let effort = effort_parameter(row);
    let efforts: Vec<_> = effort
        .into_iter()
        .flat_map(|p| entries(&p["options"]))
        .filter_map(|o| {
            let value = o["value"].as_str()?;
            Some(ReasoningEffort {
                id: value.into(),
                name: o["displayName"].as_str().unwrap_or(value).into(),
                description: None,
            })
        })
        .collect();
    Some(Model {
        id: id.into(),
        name: row["displayName"].as_str().unwrap_or(id).into(),
        quota: None,
        parameters: parameters(row, current, efforts.len()),
        supported_reasoning_efforts: (!efforts.is_empty()).then_some(efforts),
        default_reasoning_effort: effort
            .and_then(|p| parameter(current, p["id"].as_str()?))
            .map(str::to_owned),
    })
}

pub(super) fn list(reply: &Value, selected: &Value) -> Result<Models> {
    let models: Vec<_> = entries(&reply["models"])
        .filter_map(|row| model(row, selected))
        .collect();
    if models.is_empty() {
        return Err(Failure::Unavailable("Grok Build offered no models".into()));
    }
    let id = selected.get("modelId").unwrap_or(&reply["defaultModelId"]);
    let default = models.iter().find(|m| id == &m.id);
    Ok(Models {
        provider: Provider::Grok,
        default: default.map(|m| m.id.clone()),
        default_reasoning_effort: default.and_then(|m| m.default_reasoning_effort.clone()),
        models,
        aliases: false,
    })
}

/// SendMessage without a requestedModel resets the session to Auto. Read
/// the host's last choice, including changes made in the native app.
pub(super) fn current(
    id: &str,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Value> {
    let reply = call(
        "ListSessions",
        json!({"sessionId":id,"allWorkspaces":true,"local":{}}),
    )?;
    let row = entries(&reply["sessions"])
        .find(|r| r["sessionId"] == id)
        .ok_or_else(|| Failure::Unavailable("Grok Build session not found".into()))?;
    Ok(row["requestedModel"].clone())
}

pub(super) fn requested(
    asked: Option<&RequestedModel>,
    level: Option<&str>,
    current: Value,
    call: &mut impl FnMut(&str, Value) -> Result<Value>,
) -> Result<Option<Value>> {
    if asked.is_none() && level.is_none() {
        return Ok((!current.is_null()).then_some(current));
    }
    let catalog = call("ListModels", json!({}))?;
    let listed = list(&catalog, &current)?;
    let selection = listed
        .select(asked.map(std::ops::Deref::deref), level)
        .map_err(Failure::InvalidInput)?;
    let id = selection
        .model
        .ok_or_else(|| Failure::InvalidInput("Choose a Grok Build model".into()))?;
    let row = entries(&catalog["models"])
        .find(|r| r["modelId"] == id)
        .ok_or_else(|| Failure::InvalidInput("Unknown Grok Build model".into()))?;
    let mut changes = ParameterValues::new();
    if current["modelId"] == id {
        for p in entries(&current["parameters"]) {
            if let (Some(k), Some(v)) = (p["id"].as_str(), p["value"].as_str()) {
                changes.insert(k.into(), v.into());
            }
        }
    }
    if let Some(values) = asked.and_then(RequestedModel::parameters) {
        let fields = listed
            .models
            .iter()
            .find(|m| m.id == id)
            .and_then(|m| m.parameters.as_ref());
        for (key, value) in values {
            let supported = fields.is_some_and(|f| {
                f.fields
                    .iter()
                    .any(|p| p.id == *key && p.options.iter().any(|option| option.value == *value))
            });
            if !supported {
                return Err(Failure::InvalidInput(format!(
                    "Grok Build does not offer {key}={value} for {id}"
                )));
            }
            changes.insert(key.clone(), value.clone());
        }
    }
    if let Some(level) = selection.reasoning_effort {
        let key = effort_parameter(row)
            .and_then(|p| p["id"].as_str())
            .ok_or_else(|| {
                Failure::InvalidInput("Grok Build offered no effort for this model".into())
            })?;
        changes.insert(key.into(), level);
    }
    let mut params = json!({"modelId":id});
    if !changes.is_empty() {
        params["changedParameters"] = changes
            .iter()
            .map(|(key, value)| json!({"id":key,"value":value}))
            .collect();
    }
    let mut reply = call("ResolveModel", params)?;
    let resolved = reply["requestedModel"].take();
    if resolved["modelId"] != id
        || changes
            .iter()
            .any(|(k, v)| parameter(&resolved, k) != Some(v.as_str()))
    {
        return Err(Failure::Rejected(
            "Grok Build did not confirm the selected model and options".into(),
        ));
    }
    Ok(Some(resolved))
}
