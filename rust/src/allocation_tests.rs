// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The proof that a warm pass of the worker allocates nothing, frees nothing and opens no file
//! (WardBeckSystems/WBSps.ca-Site-building-tools#64). The looks of the opener thread run between the passes, not counted.
//!
//! A change of the settings is not in it: the new filters of the outputs are designed in the pass that takes them.

use super::pass_tests::rack_in_use;
use super::recording_tests::{post, Room};
use crate::rack;
use serde_json::json;
use std::time::{Duration, Instant};
use wbs_pass_proof::{watch, Counting, Found};
use wbs_rackio::block_loop::BlockWorker;
use wbs_rackio::lock;

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Checks `passes` passes, each by itself.
fn check(room: &mut Room, passes: usize, runs: bool, when: &str) {
    for pass in 0..passes {
        room.feed(runs);
        let found = watch(|| {
            room.worker.pass();
        });
        assert_eq!(found, Found::NOTHING, "{when}, pass {pass}");
        room.look();
    }
}

#[test]
fn a_warm_pass_allocates_nothing_and_opens_no_file() {
    let _alone = rack_in_use();
    let mut room = Room::new();
    post(json!({"noise": "cycle"}));
    room.settle();
    check(&mut room, 100, true, "with no input");
    post(json!({"noise": "off", "flow": "test-room"}));
    room.settle();
    // Longer than a second of real time: the reader marks are due in it.
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(1200) {
        check(&mut room, 50, true, "with an input");
    }
    room.make_again(6);
    check(&mut room, 100, true, "after the input was made again");
    assert!(room.worker.reader.as_ref().is_some_and(|reader| reader.reader().channels() == 6), "the new flow is read");
    check(&mut room, 100, false, "with an input that stopped");
    post(json!({"flow": "test-missing"}));
    room.settle();
    check(&mut room, 600, true, "with an input that is not there");
    lock(rack()).flow.clear();
}
