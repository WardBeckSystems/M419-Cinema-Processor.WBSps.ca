// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The settings of the M419 in cinema.json beside the log. Why: a restart of the Tap keeps the room's alignment.

use crate::{rack, status};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use wbs_rackio::lock;

/// Gives the path of cinema.json. Why: beside the log, as matrix.json.
fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("cinema.json")
}

/// Writes the input and the settings (the POST body that sets them again). Why: post() calls it after each change.
pub(crate) fn save() {
    let state = status();
    let saved = json!({
        "flow": state["input"]["flow"], "mode": state["mode"], "format": state["format"], "surround_ms": state["surround_ms"], "noise": "off",
        "noise_db": state["noise_db"], "eq": state["eq"],
        "level_db": crate::CHANNELS.iter().enumerate().map(|(output, name)| (name.to_string(), state["level_db"][output].clone())).collect::<Map<String, Value>>(),
        "delay_ms": crate::CHANNELS.iter().enumerate().map(|(output, name)| (name.to_string(), state["delay_ms"][output].clone())).collect::<Map<String, Value>>(),
        "mute": crate::CHANNELS.iter().enumerate().map(|(output, name)| (name.to_string(), state["mute"][output].clone())).collect::<Map<String, Value>>(),
    });
    let file_path = file();
    if let Some(folder) = file_path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(error) = std::fs::write(&file_path, serde_json::to_string(&saved).unwrap_or_default()) {
        wbs_log::warn("cinema", &format!("could not save {}: {error}", file_path.display()));
    }
}

/// Reads cinema.json back through the API (Application Programming Interface)'s checks (a bad file changes nothing). The noise always starts off. Why:
/// start() calls it once; a restart must not fill a room with pink noise.
pub(crate) fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(Value::Object(d)) = serde_json::from_str::<Value>(&text) else { return };
    let mut rack = lock(rack());
    if let Err(error) = crate::apply(&mut rack, &d) {
        wbs_log::warn("cinema", &format!("cinema.json not restored: {error}"));
    }
}
