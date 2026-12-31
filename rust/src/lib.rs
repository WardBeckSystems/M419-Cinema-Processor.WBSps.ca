// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The M419 Cinema Processor (MONITORING → CINEMA; DSP (Digital Signal Processing) audit 2026-12-13, 2026|59, item 3.7, issue XTM.WBSps.ca#144;
//! was CIN-1): a screening room's processor, and the one part a broadcaster may use, the surround decoder that
//! up-mixes archive matrixed stereo to 5.1.
//!
//! One input, any MXL (Media eXchange Layer) flow (2 channels: Left total / Right total; 6: a 5.1 for THROUGH; 1: mono into C); one output, the MXL flow
//! `wbs-cinema-out` (13 channels, 7.2.4). Between them (decoder.rs): the decoder (PASSIVE or STEERED), the surround
//! delay and the LFE (Low-Frequency Effects), the pink noise per channel, the B-chain (31 third-octave bells per channel, as the M402G's
//! bands), each channel's LEVEL and MUTE. Built from the M826's engine (inputs read by wbs-rackio, the output written
//! as an MXL flow, the settings in a JSON (JavaScript Object Notation) beside the log). The flow goes around the receive lines (XTM.WBSps.ca#148,
//! 2026-12-14: an AMS-81 has 8 strips, the 7.2.4 has 13): the Tap's receivers refuse it, it leaves whole on its own
//! AES67 (Audio Engineering Society standard 67 for audio over Internet Protocol) transmitter (13 channels at 125 µs), and the face's own bars meter it.
//!
//! Files: decoder.rs (the signal), worker.rs (the thread), store.rs (cinema.json), plugin.rs (the host: route, signal
//! path, parameters).
//!
//! API (Application Programming Interface):
//! - GET  /api/cinema: {input: {flow, label, channels, dbfs}, output: {flow, channels: 13, names: [13], dbfs: [13], played: [13]}, mode,
//!   format, formats, surround_ms, noise: "off"|"L"…"RTR"|"cycle", noise_db, `eq`: {L: [31], …}, level_db: [13], delay_ms: [13], mute: [13],
//!   steer: [aL, aR, aC, aS], bands: [31 hertz], error}
//! - POST /api/cinema: any of {flow, mode, format (5.1 | 7.1 | 5.1.4 | 7.1.4 | 7.2.4), surround_ms, delay_ms: {<channel>: milliseconds}, noise, noise_db, `eq`: {<channel>: [31] | {<band 1…31>: decibels}},
//!   level_db: {<channel>: decibels}, mute: {<channel>: true or false}, flat: <channel>|"all"}
//!
//! Build with it: `examples/use_it.rs`.

pub mod decoder;
mod plugin;
mod store;
mod worker;
pub use decoder::{channel_of, Cinema, Format, Mode, Noise, Settings, BANDS, CHANNELS, GAIN_RANGE_DECIBELS, MAXIMUM_SURROUND_DELAY_MILLISECONDS, MAXIMUM_OUTPUT_DELAY_MILLISECONDS, CHANNEL_COUNT};
pub use plugin::plug;

use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use wbs_rackio::lock;

/// The output flow. Why: the worker writes it; its AES67 transmitter, the DAs and the signal path find it by this id (the
/// receive lines refuse it: it goes around them).
pub const OUT_FLOW: &str = "wbs-cinema-out";
/// The rate the processor runs at. Why: the house rate of every rack.
pub const RATE: u32 = 48000;

/// The rack: the input, the settings, the meters and the last error.
#[derive(Clone)]
pub(crate) struct Rack {
    pub flow: String,
    pub label: String,
    pub channels: usize,
    pub in_peak: f32,
    pub settings: Settings,
    pub out_peak: [f64; CHANNEL_COUNT],
    pub steer: [f64; 4],
    pub error: String,
}

/// Gives the one rack. Why: the API, the worker and the store share it.
pub(crate) fn rack() -> &'static Mutex<Rack> {
    static RACK: OnceLock<Mutex<Rack>> = OnceLock::new();
    RACK.get_or_init(|| Mutex::new(Rack { flow: String::new(), label: String::new(), channels: 0, in_peak: 0.0, settings: Settings::default(), out_peak: [0.0; CHANNEL_COUNT], steer: [0.0; 4], error: String::new() }))
}

/// Goes up when the input changes (the worker opens it again), and when the settings change (the worker copies them).
pub(crate) static REV: AtomicU64 = AtomicU64::new(0);
pub(crate) static SET_REV: AtomicU64 = AtomicU64::new(0);

/// Gives a peak in decibels full scale, one decimal (−120 for silence). Why: the meters.
fn decibels_full_scale(value: f64) -> f64 {
    if value > 1e-6 { (20.0 * value.log10() * 10.0).round() / 10.0 } else { -120.0 }
}

/// The word of a noise setting. Why: the API speaks words.
fn noise_word(noise: Noise) -> String {
    match noise {
        Noise::Off => "off".into(),
        Noise::On(c) => CHANNELS[c].into(),
        Noise::Cycle => "cycle".into(),
    }
}

/// Reads an output name (L R C LFE1 LFE2 LSS (Left Side Surround) RSS (Right Side Surround) LRS (Left Rear Surround) RRS (Right Rear Surround) LTF (Left Top Front) RTF (Right Top Front) LTR (Left Top Rear) RTR (Right Top Rear), any case; LFE, LS, RS too) as its index. Why:
/// the API names outputs as the face does.
fn channel(name: &str) -> Result<usize, String> {
    channel_of(name).ok_or_else(|| format!("channel must be one of {}, not '{name}'", CHANNELS.join(" ")))
}

/// Gives the body of GET /api/cinema. Why: the face, the parameters and the signal path read it.
pub fn status() -> Value {
    // The audio thread waits for this lock: it is held for a copy only, and the text is built after that.
    let rack = lock(rack()).clone();
    status_of(&rack)
}

/// Gives the GET /api/cinema body of rack `rack`. Why: `status` gives the live rack's, the tests a rack of their own.
pub(crate) fn status_of(rack: &Rack) -> Value {
    let equaliser: Map<String, Value> = CHANNELS.iter().enumerate().map(|(output, name)| (name.to_string(), json!(rack.settings.equaliser[output].to_vec()))).collect();
    json!({
        "input": {"flow": rack.flow, "label": rack.label, "channels": rack.channels, "dbfs": decibels_full_scale(rack.in_peak as f64)},
        "output": {"flow": OUT_FLOW, "channels": CHANNEL_COUNT, "names": CHANNELS, "dbfs": rack.out_peak.iter().map(|peak| decibels_full_scale(*peak)).collect::<Vec<_>>(),
            "played": (0..CHANNEL_COUNT).map(|output| rack.settings.format.has(output)).collect::<Vec<_>>()},
        "mode": rack.settings.mode.word(),
        "format": rack.settings.format.word(),
        "formats": Format::ALL.map(Format::word),
        "surround_ms": rack.settings.surround_milliseconds,
        "noise": noise_word(rack.settings.noise),
        "noise_db": rack.settings.noise_decibels,
        "eq": equaliser,
        "level_db": rack.settings.level_decibels.to_vec(),
        "delay_ms": rack.settings.delay_milliseconds.to_vec(),
        "mute": rack.settings.mute.to_vec(),
        "steer": rack.steer.iter().map(|value| (value * 100.0).round() / 100.0).collect::<Vec<_>>(),
        "bands": wbs_filter_design::THIRD_OCTAVES.to_vec(),
        "error": rack.error,
    })
}

/// Gives the devices: the input and the 13-channel output (the FORMAT's outputs play). Why: the DISCOVERY tab and the signal map list them.
pub fn devices() -> Vec<wbs_plugin::Device> {
    // The audio thread waits for this lock: it is held for the copy only.
    let rack = lock(rack()).clone();
    vec![
        wbs_plugin::Device {
            id: "in".into(), label: "M419 INPUT".into(), kind: "cinema-input".into(), on: !rack.flow.is_empty(),
            reads: (!rack.flow.is_empty()).then(|| rack.flow.clone()).into_iter().collect(), endpoints: vec!["/api/cinema#in".into()],
            // one input place, listed also while nothing is connected (XTM (Ward-Beck XTM console) issue 260)
            extra: json!({"input_places": 1}), ..Default::default()
        },
        wbs_plugin::Device {
            id: "out".into(), label: format!("M419 {}", rack.settings.format.word()), kind: "cinema-output".into(), on: !rack.flow.is_empty() || rack.settings.noise != Noise::Off,
            writes: vec![OUT_FLOW.into()], endpoints: vec!["/api/cinema#out".into()], extra: json!({"channels": CHANNEL_COUNT, "names": CHANNELS, "format": rack.settings.format.word(), "mode": rack.settings.mode.word()}), ..Default::default()
        },
    ]
}

/// Reads number `value` of `what` in `low … high`. Why: every POST field is checked before anything changes.
fn number(value: &Value, what: &str, low: f64, high: f64) -> Result<f64, String> {
    let number = value.as_f64().ok_or_else(|| format!("{what} must be a number"))?;
    if !(low..=high).contains(&number) {
        return Err(format!("{what} {number} is outside {low} … {high}"));
    }
    Ok(number)
}

/// Applies a POST /api/cinema body to `rack` (checked whole on a copy first: a bad field changes nothing). Gives true when
/// the input changed. Why: post() and the tests share it.
pub(crate) fn apply(rack: &mut Rack, body: &Map<String, Value>) -> Result<bool, String> {
    let mut settings = rack.settings.clone();
    let mut flow = None;
    for (key, value) in body {
        match key.as_str() {
            "flow" => {
                let flow_id = value.as_str().ok_or("flow must be a flow id or \"\"")?;
                if flow_id == OUT_FLOW {
                    return Err("the M419's own output cannot be its input (a loop)".into());
                }
                flow = Some(flow_id.to_string());
            }
            "mode" => settings.mode = value.as_str().and_then(Mode::from_word).ok_or("mode must be passive, steered or through")?,
            "format" => settings.format = value.as_str().and_then(Format::from_word).ok_or("format must be 5.1, 7.1, 5.1.4, 7.1.4 or 7.2.4")?,
            "delay_ms" => {
                for (output_name, milliseconds_value) in value.as_object().ok_or("delay_ms must be {channel: ms}")? {
                    settings.delay_milliseconds[channel(output_name)?] = number(milliseconds_value, "delay_ms", 0.0, MAXIMUM_OUTPUT_DELAY_MILLISECONDS)?;
                }
            }
            "surround_ms" => settings.surround_milliseconds = number(value, key, 0.0, MAXIMUM_SURROUND_DELAY_MILLISECONDS)?,
            "noise" => {
                let word = value.as_str().ok_or("noise must be off, cycle or a channel")?;
                settings.noise = match word.to_ascii_lowercase().as_str() {
                    "off" => Noise::Off,
                    "cycle" => Noise::Cycle,
                    _ => Noise::On(channel(word)?),
                };
            }
            "noise_db" => settings.noise_decibels = number(value, key, -60.0, 0.0)?,
            "eq" => {
                for (output_name, gains) in value.as_object().ok_or("eq must be {channel: [31 dB] or {band: dB}}")? {
                    let output = channel(output_name)?;
                    match gains {
                        Value::Array(a) if a.len() == BANDS => {
                            for (band, gain) in a.iter().enumerate() {
                                settings.equaliser[output][band] = number(gain, "eq", -GAIN_RANGE_DECIBELS, GAIN_RANGE_DECIBELS)?;
                            }
                        }
                        Value::Object(m) => {
                            for (band_text, gain) in m {
                                let band: usize = band_text.parse().ok().filter(|band_number| (1..=BANDS).contains(band_number)).ok_or_else(|| format!("eq band must be 1 … {BANDS}"))?;
                                settings.equaliser[output][band - 1] = number(gain, "eq", -GAIN_RANGE_DECIBELS, GAIN_RANGE_DECIBELS)?;
                            }
                        }
                        _ => return Err(format!("eq {output_name} must be [{BANDS} dB] or {{band: dB}}")),
                    }
                }
            }
            "level_db" => {
                for (output_name, decibels_value) in value.as_object().ok_or("level_db must be {channel: dB}")? {
                    settings.level_decibels[channel(output_name)?] = number(decibels_value, "level_db", -40.0, 12.0)?;
                }
            }
            "mute" => {
                for (output_name, muted) in value.as_object().ok_or("mute must be {channel: bool}")? {
                    settings.mute[channel(output_name)?] = muted.as_bool().ok_or("mute must be true or false")?;
                }
            }
            "flat" => {
                let word = value.as_str().ok_or("flat must be a channel or \"all\"")?;
                if word.eq_ignore_ascii_case("all") {
                    settings.equaliser = [[0.0; BANDS]; CHANNEL_COUNT];
                } else {
                    settings.equaliser[channel(word)?] = [0.0; BANDS];
                }
            }
            _ => return Err(format!("the M419 has no setting '{key}'")),
        }
    }
    rack.settings = settings;
    if let Some(flow_id) = flow {
        if flow_id != rack.flow {
            rack.flow = flow_id;
            rack.label.clear();
            rack.channels = 0;
            return Ok(true);
        }
    }
    Ok(false)
}

/// POST /api/cinema: applies the change, saves and gives the status.
pub fn post(body: &Map<String, Value>) -> Result<Value, String> {
    let moved = apply(&mut lock(rack()), body)?;
    if moved {
        REV.fetch_add(1, Ordering::AcqRel);
    }
    SET_REV.fetch_add(1, Ordering::AcqRel);
    store::save();
    Ok(status())
}

/// Starts the processor once: restores cinema.json, starts the worker. Why: plugin.rs calls it when the MXL engine is up.
pub fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    store::restore();
    REV.fetch_add(1, Ordering::AcqRel);
    SET_REV.fetch_add(1, Ordering::AcqRel);
    std::thread::Builder::new().name("cinema".into()).spawn(worker::worker).ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh() -> Rack {
        Rack { flow: String::new(), label: String::new(), channels: 0, in_peak: 0.0, settings: Settings::default(), out_peak: [0.0; CHANNEL_COUNT], steer: [0.0; 4], error: String::new() }
    }

    #[test]
    fn the_api_sets_mode_noise_equaliser_levels() {
        let mut rack = fresh();
        assert!(apply(&mut rack, json!({"flow": "wbs-router-out1"}).as_object().unwrap()).unwrap());
        apply(&mut rack, json!({"mode": "passive", "noise": "ls", "noise_db": -30, "surround_ms": 20,
            "eq": {"C": {"18": 6.0}, "L": vec![1.0; 31]}, "level_db": {"LFE": 10.0}, "mute": {"RS": true}}).as_object().unwrap()).unwrap();
        assert_eq!((rack.settings.mode, rack.settings.noise, rack.settings.noise_decibels, rack.settings.surround_milliseconds), (Mode::Passive, Noise::On(4), -30.0, 20.0));
        assert_eq!((rack.settings.equaliser[2][17], rack.settings.equaliser[0][30], rack.settings.level_decibels[3], rack.settings.mute[5]), (6.0, 1.0, 10.0, true));
        apply(&mut rack, json!({"format": "7.2.4", "noise": "LTR", "delay_ms": {"LTF": 12.5}, "level_db": {"LFE2": -3.0}}).as_object().unwrap()).unwrap();
        assert_eq!((rack.settings.format, rack.settings.noise, rack.settings.delay_milliseconds[8], rack.settings.level_decibels[12]), (Format::F724, Noise::On(10), 12.5, -3.0));
        apply(&mut rack, json!({"flat": "all"}).as_object().unwrap()).unwrap();
        assert_eq!(rack.settings.equaliser, [[0.0; BANDS]; CHANNEL_COUNT]);
    }

    #[test]
    fn bad_posts_change_nothing() {
        let mut rack = fresh();
        assert!(apply(&mut rack, json!({"mode": "passive", "surround_ms": 31}).as_object().unwrap()).is_err());
        assert_eq!(rack.settings.mode, Mode::Steered, "the whole body is checked first");
        assert!(apply(&mut rack, json!({"eq": {"C": {"32": 1.0}}}).as_object().unwrap()).is_err());
        assert!(apply(&mut rack, json!({"eq": {"X": {"1": 1.0}}}).as_object().unwrap()).is_err());
        assert!(apply(&mut rack, json!({"eq": {"C": {"1": 13.0}}}).as_object().unwrap()).is_err());
        assert!(apply(&mut rack, json!({"flow": OUT_FLOW}).as_object().unwrap()).is_err(), "no loop");
        assert!(apply(&mut rack, json!({"what": 1}).as_object().unwrap()).is_err());
        assert!(apply(&mut rack, json!({"format": "9.1.6"}).as_object().unwrap()).is_err());
        assert!(apply(&mut rack, json!({"delay_ms": {"L": 51}}).as_object().unwrap()).is_err());
    }

    #[test]
    fn status_and_devices() {
        let state = status();
        assert_eq!(state["output"]["flow"], OUT_FLOW);
        assert_eq!(state["bands"].as_array().unwrap().len(), BANDS);
        assert_eq!(state["eq"]["LFE1"].as_array().unwrap().len(), BANDS);
        assert_eq!((state["output"]["channels"].as_u64(), state["output"]["dbfs"].as_array().unwrap().len()), (Some(13), 13));
        assert_eq!(state["format"], "5.1");
        assert_eq!(devices()[1].writes, [OUT_FLOW]);
    }
}
