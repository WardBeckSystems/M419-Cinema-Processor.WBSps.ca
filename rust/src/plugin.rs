// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The plugin of the M419: the /api/cinema route, the devices, the signal path of its output and the parameters.
//!
//! Why a separate file: the host sees the processor only through it (as the M826's plugin.rs).

use wbs_plugin::reply::loads_object;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The plugin. Why: wbs_plugin::register takes a static.
struct CinemaPlugin;

impl Plugin for CinemaPlugin {
    wbs_plugin::endpoints!();
    fn name(&self) -> &'static str {
        "cinema"
    }
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        (path == "/api/cinema").then(|| Ok(json_reply(&crate::status())))
    }
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        (path == "/api/cinema").then(|| loads_object(body).and_then(|body| crate::post(&body)).map(|reply| json_reply(&reply)))
    }
}

/// The application, as it declares itself (wbs_plugin::shape): its name, model, domain and the MXL (Media eXchange Layer) flows it makes.
///
/// Why: the SDP (Session Description Protocol) and the NMOS (Networked Media Open Specifications) senders tag each flow with its app, its domain and the domain's shape.
pub static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "CINEMA", model: "M419", domain: wbs_plugin::shape::Domain::Monitoring, flows: &["wbs-cinema-out"] };

/// Registers the plugin, its signal path and its parameters, and starts the processor 3 s later (the MXL engine up).
///
/// Why: the Tap host calls it at its start.
pub fn plug() {
    wbs_plugin::shape::declare(&APP);
    wbs_plugin::register(&CinemaPlugin);
    wbs_plugin::path::provide(hop);
    wbs_plugin::params::declare(params());
    wbs_plugin::spawn_named("cinema-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the hop of the output flow: the input, the decoder and the B-chain. Why: the signal map traces it.
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    if flow != crate::OUT_FLOW {
        return None;
    }
    hop_in(&crate::status())
}

/// Gives the hop of the output from the state `state` (the GET /api/cinema body). Why: `hop` reads the live rack, the
/// tests a rack of their own.
fn hop_in(state: &serde_json::Value) -> Option<wbs_plugin::path::Hop> {
    use wbs_plugin::path::Hop;
    let flow_id = state["input"]["flow"].as_str().unwrap_or("").to_string();
    let mode = state["mode"].as_str().unwrap_or("").to_uppercase();
    let format = state["format"].as_str().unwrap_or("5.1").to_string();
    let noise = state["noise"].as_str().unwrap_or("off").to_string();
    let mut hop = Hop::new();
    if flow_id.is_empty() && noise == "off" {
        return Some(hop.step("M419: no input").idle());
    }
    if !flow_id.is_empty() {
        hop = hop.flow(flow_id);
    }
    hop = hop.step(format!("M419 {mode} to {format}"));
    if noise != "off" {
        hop = hop.step(format!("PINK NOISE on {}", noise.to_uppercase()));
    }
    Some(hop.step("M419 B-chain (31 bands per output), DELAY, LEVEL, MUTE"))
}

/// Gives the parameters: the input, MODE, SURROUND DELAY, NOISE and its level, each output's LEVEL, DELAY and MUTE, the FORMAT. Why:
/// IS-12, IS-07, RPC (Remote Procedure Call), the Stream Deck and LOGIC reach every control (the B-chain's 186 bands are the face's).
pub fn params() -> Vec<wbs_plugin::params::Parameter> {
    use wbs_plugin::params::Parameter;
    const MODULE: &str = "cinema";
    const API_PATH: &str = "/api/cinema";
    let mut parameters = vec![
        Parameter::text(MODULE, "cinema/input", "M419 · INPUT").read(API_PATH, "/input/flow").write(API_PATH, r#"{"flow": $v}"#).on_air(),
        Parameter::options(MODULE, "cinema/mode", "M419 · MODE", &["passive", "steered", "through"]).read(API_PATH, "/mode").write(API_PATH, r#"{"mode": $v}"#).on_air(),
        Parameter::number(MODULE, "cinema/surround", "M419 · SURROUND DELAY", 0.0, crate::MAXIMUM_SURROUND_DELAY_MILLISECONDS, "ms", 0.5).read(API_PATH, "/surround_ms").write(API_PATH, r#"{"surround_ms": $v}"#),
        Parameter::options(MODULE, "cinema/format", "M419 · FORMAT", &crate::Format::ALL.map(crate::Format::word)).read(API_PATH, "/format").write(API_PATH, r#"{"format": $v}"#).on_air(),
        Parameter::options(MODULE, "cinema/noise", "M419 · PINK NOISE", &["off", "L", "R", "C", "LFE1", "LSS", "RSS", "LRS", "RRS", "LTF", "RTF", "LTR", "RTR", "LFE2", "cycle"]).read(API_PATH, "/noise").write(API_PATH, r#"{"noise": $v}"#).on_air(),
        Parameter::number(MODULE, "cinema/noise_level", "M419 · NOISE LEVEL", -60.0, 0.0, "dBFS", 0.5).read(API_PATH, "/noise_db").write(API_PATH, r#"{"noise_db": $v}"#),
    ];
    for (output, name) in crate::CHANNELS.iter().enumerate() {
        parameters.push(Parameter::number(MODULE, format!("cinema/{}/level", name.to_lowercase()), format!("M419 {name} · LEVEL"), -40.0, 12.0, "dB", 0.5).read(API_PATH, format!("/level_db/{output}")).write(API_PATH, format!(r#"{{"level_db": {{"{name}": $v}}}}"#)).on_air());
        parameters.push(Parameter::number(MODULE, format!("cinema/{}/delay", name.to_lowercase()), format!("M419 {name} · DELAY"), 0.0, crate::MAXIMUM_OUTPUT_DELAY_MILLISECONDS, "ms", 0.1).read(API_PATH, format!("/delay_ms/{output}")).write(API_PATH, format!(r#"{{"delay_ms": {{"{name}": $v}}}}"#)));
        parameters.push(Parameter::boolean(MODULE, format!("cinema/{}/mute", name.to_lowercase()), format!("M419 {name} · MUTE")).read(API_PATH, format!("/mute/{output}")).write(API_PATH, format!(r#"{{"mute": {{"{name}": $v}}}}"#)).on_air());
    }
    parameters
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let state = crate::status();
        for parameter in super::params() {
            if let Some((_, ptr)) = parameter.get.as_ref() {
                assert!(state.pointer(ptr).is_some(), "{} reads nothing at {ptr}", parameter.path);
            }
            let probe = match &parameter.kind {
                wbs_plugin::params::Kind::Enum(o) => serde_json::json!(o[0]),
                wbs_plugin::params::Kind::Text => serde_json::json!(""),
                _ => serde_json::json!(0),
            };
            parameter.body(&probe).unwrap_or_else(|error| panic!("{error}"));
        }
    }

    /// The path of the output follows its source: the input, the pink noise, the MODE and the FORMAT (the SDP
    /// contract, host/tests/sdp_paths.rs: a=x-wbs-path must change with them).
    #[test]
    fn the_path_follows_its_source() {
        use wbs_plugin::path::Input;
        let mut rack = crate::Rack { flow: String::new(), label: String::new(), channels: 0, in_peak: 0.0, settings: crate::Settings::default(), out_peak: [0.0; crate::CHANNEL_COUNT], steer: [0.0; 4], error: String::new() };
        let set = |rack: &mut crate::Rack, reply: serde_json::Value| {
            crate::apply(rack, reply.as_object().unwrap()).unwrap();
        };
        let path = |rack: &crate::Rack| super::hop_in(&crate::status_of(rack)).unwrap();
        let hop = path(&rack);
        assert!(hop.idle && hop.inputs.is_empty(), "no input: idle {hop:?}");
        // an input added
        set(&mut rack, serde_json::json!({"flow": "wbs-router-out1"}));
        let hop = path(&rack);
        assert!(!hop.idle && hop.inputs.contains(&Input::Flow("wbs-router-out1".into())), "the input added: {hop:?}");
        // the MODE and FORMAT show
        set(&mut rack, serde_json::json!({"mode": "passive", "format": "7.1.4"}));
        let path_text = format!("{:?}", path(&rack));
        assert!(path_text.contains("M419 PASSIVE to 7.1.4"), "mode and format: {path_text}");
        // the pink noise added
        set(&mut rack, serde_json::json!({"noise": "C"}));
        let path_text = format!("{:?}", path(&rack));
        assert!(path_text.contains("PINK NOISE on C"), "noise on C: {path_text}");
        // the input taken: the noise alone still plays
        set(&mut rack, serde_json::json!({"flow": ""}));
        let hop = path(&rack);
        assert!(!hop.idle && hop.inputs.is_empty() && format!("{hop:?}").contains("PINK NOISE"), "noise alone: {hop:?}");
        // the noise taken too: idle again
        set(&mut rack, serde_json::json!({"noise": "off"}));
        let hop = path(&rack);
        assert!(hop.idle && hop.inputs.is_empty(), "nothing left: idle {hop:?}");
    }

    #[test]
    fn declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        let app = wbs_plugin::shape::app_of("wbs-cinema-out").expect("wbs-cinema-out has its app");
        assert_eq!((app.name, app.domain), ("CINEMA", wbs_plugin::shape::Domain::Monitoring));
    }
}
