// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The blocks of the worker in a run that is the same each time: each sample and its place, compared with
//! `tests/golden/recorded-blocks.json` (WardBeckSystems/WBSps.ca-Site-building-tools#64).
//!
//! The test gives the clock (wbs-pass-proof `TestClock`). The changes come while the clock stands still.
//!
//! A meant change of the sound: `WBS_GOLDEN_BLESS=1 cargo test -p wbs-cinema recorded`, then commit the file. The whole
//! recording: `WBS_RECORD_FILE=<file>`.

use super::pass_tests::rack_in_use;
use super::{CinemaClerk, Worker};
use crate::{rack, OUT_FLOW, SET_REV};
use serde_json::{json, Map, Value};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use wbs_pass_proof::{Noise, Recording, TestClock};
use wbs_rackio::block_loop::BlockWorker;
use wbs_rackio::lock;
use wbs_rackio::opener::Opener;

/// The time between two passes, and its frames at 48 kHz.
const STEP: Duration = Duration::from_millis(2);
const STEP_FRAMES: usize = 96;

/// Sends one POST /api/cinema body to the processor.
pub(super) fn post(body: Value) {
    let Value::Object(map): Value = body else { panic!("a body is an object") };
    crate::post(&map).expect("the processor takes the body");
}

/// The processor with its input, driven by the test.
pub(super) struct Room {
    pub(super) worker: Worker,
    source: Noise,
    recording: Recording,
    pass: usize,
    /// The time that the passes took.
    times: Vec<Duration>,
}

impl Room {
    /// Makes the processor as new, with no input, and the stereo flow "test-room".
    pub(super) fn new() -> Room {
        {
            let mut rack = lock(rack());
            (rack.settings, rack.error, rack.channels) = (Default::default(), String::new(), 0);
            rack.flow.clear();
            rack.label.clear();
        }
        SET_REV.fetch_add(1, Ordering::AcqRel);
        TestClock::start_again();
        let source = Noise::new("test-room", 2, 0.3);
        let worker = Worker::new(TestClock::now, TestClock::media_now, Opener::new(1));
        let mut recording = Recording::new(OUT_FLOW);
        recording.follow();
        Room { worker, source, recording, pass: 0, times: Vec::new() }
    }

    /// Lets the worker take a change while the clock stands still.
    pub(super) fn settle(&mut self) {
        for _look in 0..2 {
            self.worker.pass();
            self.look();
        }
        self.worker.pass();
        self.recording.take();
    }

    /// Does one look of the opener thread. Why: the test has no thread, so that each run is the same.
    pub(super) fn look(&self) {
        self.worker.opener.desk().look(TestClock::now(), &mut CinemaClerk);
    }

    /// Moves the clock one step on, and writes the source when it `runs`.
    pub(super) fn feed(&mut self, runs: bool) {
        TestClock::advance(STEP);
        self.pass += 1;
        // The source rests one pass in seven, and gives its frames on the next.
        if runs && !self.pass.is_multiple_of(7) {
            self.source.write(if self.pass % 7 == 1 { 2 * STEP_FRAMES } else { STEP_FRAMES });
        }
    }

    /// Does `passes` recorded passes.
    pub(super) fn run(&mut self, passes: usize, runs: bool) {
        for _pass in 0..passes {
            self.feed(runs);
            let started = Instant::now();
            self.worker.pass();
            self.times.push(started.elapsed());
            self.look();
            self.recording.take();
        }
    }

    /// Makes the source again, with `channels` channels, as its writer does.
    pub(super) fn make_again(&mut self, channels: usize) {
        let before = std::mem::replace(&mut self.source, Noise::new("test-room", channels, 0.3));
        before.flow.close();
        self.source.write(STEP_FRAMES); // its place is the clock's before the worker opens it
    }

    /// Gives the digest of the output until now, and the input, the meters and the error of GET /api/cinema.
    fn result(&self) -> Value {
        let status = crate::status();
        // The sum with zero has no sign: `max` of the two zeros gives either one, by how the compiler builds it.
        let steer: Vec<f64> = status["steer"].as_array().into_iter().flatten().filter_map(Value::as_f64).map(|gain| gain + 0.0).collect();
        // As text: no reading of numbers can change it.
        json!({"flows": self.recording.digests(), "input": status["input"].to_string(), "dbfs": status["output"]["dbfs"].to_string(), "steer": json!(steer).to_string(), "error": status["error"]})
    }
}

#[test]
fn the_recorded_blocks_are_the_same() {
    let _alone = rack_in_use();
    let mut results = Map::new();
    let mut room = Room::new();
    room.settle();
    post(json!({"noise": "cycle"}));
    room.run(100, true);
    results.insert("no input".into(), room.result());

    post(json!({"noise": "off", "flow": "test-room", "format": "7.2.4"}));
    room.settle();
    room.run(200, true);
    results.insert("decoded".into(), room.result());

    post(json!({"mode": "passive", "delay_ms": {"L": 7.5}, "level_db": {"C": -6.0}, "mute": {"R": true}, "eq": {"L": {"17": 6.0}}}));
    room.run(100, true);
    room.run(60, false);
    room.run(60, true);
    results.insert("changed".into(), room.result());

    // Its writer makes the flow again, wider.
    TestClock::advance(Duration::from_secs(1)); // a worker may try to open a flow only once a second
    room.make_again(6);
    post(json!({"mode": "through"}));
    room.settle();
    room.run(100, true);
    results.insert("made again".into(), room.result());

    post(json!({"flow": "test-missing"}));
    room.settle();
    room.run(60, true);
    results.insert("missing".into(), room.result());

    room.recording.write_file();
    lock(rack()).flow.clear();
    let golden = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/recorded-blocks.json");
    Recording::check(&golden, &Value::Object(results));
}

/// The time of one pass with a stereo input decoded to 7.2.4. It proves nothing: it prints.
/// `cargo test --release -p wbs-cinema pass_time -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, not a check"]
fn pass_time() {
    let _alone = rack_in_use();
    let mut room = Room::new();
    post(json!({"flow": "test-room", "format": "7.2.4"}));
    room.settle();
    room.run(500, true);
    for round in 1..=3 {
        room.times.clear();
        room.run(5000, true);
        room.times.sort();
        let at = |part: f64| room.times[((room.times.len() - 1) as f64 * part) as usize];
        println!("round {round}: 5000 passes of 2 milliseconds: mean {:?}, middle {:?}, 99 % {:?}, longest {:?}", room.times.iter().sum::<Duration>() / 5000, at(0.5), at(0.99), at(1.0));
    }
    lock(rack()).flow.clear();
}
