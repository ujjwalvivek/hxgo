//! `/api/state`: a small JSON object the UI keeps on the server (open panel, selected repo, tabs...),
//! so a refresh, another browser or a day later opens exactly where you left off.
use crate::{
    util::{bad, ApiResult},
    S,
};
use axum::{extract::State, routing::get, Json, Router};
use serde_json::{Map, Value};
use std::path::PathBuf;

const MAX_BYTES: usize = 256 * 1024;

pub fn routes() -> Router<S> {
    Router::new().route("/api/state", get(read).put(replace).patch(merge))
}

pub struct UiState {
    file: PathBuf,
    value: std::sync::Mutex<Map<String, Value>>,
}

impl UiState {
    pub fn load(data: &std::path::Path) -> Self {
        let file = data.join("ui-state.json");
        let value = std::fs::read(&file)
            .ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default();
        UiState { file, value: std::sync::Mutex::new(value) }
    }

    fn save(&self, v: &Map<String, Value>) -> ApiResult<()> {
        let bytes = serde_json::to_vec(v).map_err(anyhow::Error::from)?;
        if bytes.len() > MAX_BYTES {
            return Err(bad(format!("state is {} bytes; the limit is {MAX_BYTES}", bytes.len())));
        }
        let tmp = self.file.with_extension("tmp");
        std::fs::write(&tmp, &bytes)?;
        std::fs::rename(&tmp, &self.file)?;
        Ok(())
    }
}

/// `GET /api/state` → the whole object (`{}` at first).
async fn read(State(s): State<S>) -> Json<Value> {
    Json(Value::Object(s.ui.value.lock().unwrap().clone()))
}

/// `PUT /api/state` with an object replaces everything.
async fn replace(State(s): State<S>, Json(v): Json<Value>) -> ApiResult<Json<Value>> {
    let Value::Object(m) = v else { return Err(bad("state must be a JSON object")) };
    let mut cur = s.ui.value.lock().unwrap();
    s.ui.save(&m)?;
    *cur = m;
    Ok(Json(Value::Object(cur.clone())))
}

/// `PATCH /api/state` with an object sets those top-level keys; a `null` value deletes the key.
async fn merge(State(s): State<S>, Json(v): Json<Value>) -> ApiResult<Json<Value>> {
    let Value::Object(patch) = v else { return Err(bad("state patch must be a JSON object")) };
    let mut cur = s.ui.value.lock().unwrap();
    let mut next = cur.clone();
    for (k, v) in patch {
        if v.is_null() {
            next.remove(&k);
        } else {
            next.insert(k, v);
        }
    }
    s.ui.save(&next)?;
    *cur = next;
    Ok(Json(Value::Object(cur.clone())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_reload() {
        let d = std::env::temp_dir().join(format!("hxgo-state-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let st = UiState::load(&d);
        let mut m = Map::new();
        m.insert("panel".into(), Value::from("git"));
        st.save(&m).unwrap();
        assert_eq!(UiState::load(&d).value.lock().unwrap().get("panel"), Some(&Value::from("git")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
