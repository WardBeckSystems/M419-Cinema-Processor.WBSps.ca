// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The tests of the passes of worker.rs, sample by sample, with a media clock of the test.

use super::{CinemaClerk, Worker};
use crate::decoder::{Cinema, Settings};
use crate::{rack, CHANNEL_COUNT, OUT_FLOW, RATE, REV};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::block_loop::BlockWorker;
use wbs_rackio::opener::Opener;
use wbs_rackio::{lock, Reader, RING_SECONDS};

/// The media clock of the test, in samples. It moves only when the test moves it.
static NOW: AtomicU64 = AtomicU64::new(1_000_000_000);

fn time_of_the_test(_rate: u32) -> u64 {
    NOW.load(Ordering::SeqCst)
}

/// Keeps the one rack and its output flow for one test at a time.
pub(super) fn rack_in_use() -> MutexGuard<'static, ()> {
    static IN_USE: Mutex<()> = Mutex::new(());
    lock(&IN_USE)
}

/// Gives a registered flow that has its ring and keeps its own place.
fn source_flow(id: &str) -> Arc<MxlFlow> {
    // The rings of a test are in a folder of its own (wbs_log::test_folder), not in one that two programs share.
    std::env::remove_var("WBS_SHM_BASE");
    let media_engine = engine();
    let flow = Arc::new(MxlFlow::new(&media_engine.shared_memory_base_folder(), &media_engine.domain_id(), id, id, RATE, 2, RATE as usize * RING_SECONDS, 256, "rack"));
    flow.birth();
    flow.set_clock_locked(false);
    wbs_mxl::register_flow(flow.clone());
    flow
}

/// Gives `frame_count` frames of each output channel from ring frame `start`.
fn heard(start: usize, frame_count: usize) -> Vec<Vec<f32>> {
    Reader::open(OUT_FLOW).unwrap().read(start, frame_count)
}

/// With no input a pass writes what the media clock moved; with an input it writes the decoder's samples of the frames
/// that came, and an input with no new frames is waited for.
#[test]
fn the_passes_write_the_decoded_input() {
    let _alone = rack_in_use();
    lock(rack()).settings = Settings::default();
    let mut worker = Worker::new(Instant::now, time_of_the_test, Opener::new(1));
    worker.out.birth();
    worker.out.set_clock_locked(false);
    lock(rack()).flow.clear();

    assert_eq!(worker.pass(), Duration::from_millis(2), "the first pass gives 5 milliseconds");
    assert_eq!(worker.out.write_head(), 240);
    assert_eq!(worker.pass(), Duration::from_millis(5), "no time went by: nothing is due");

    let source = source_flow("wbs-cinema-test-source");
    lock(rack()).flow = source.flow_id.clone();
    REV.fetch_add(1, Ordering::SeqCst);
    assert_eq!(worker.pass(), Duration::from_millis(5), "a new input, asked for");
    worker.opener.desk().look(Instant::now(), &mut CinemaClerk);
    assert_eq!(worker.pass(), Duration::from_millis(5), "a new input, with no frames yet");

    let input: Vec<Vec<f64>> = [3.0, 7.0].iter().map(|step| (0..480).map(|frame_index| ((frame_index as f64 * step) % 97.0) / 200.0).collect()).collect();
    source.write_planar(&input);
    assert_eq!(worker.pass(), Duration::from_millis(2));

    // The same frames through a decoder of the test, after the 240 frames of silence that the first pass gave.
    let mut decoder = Cinema::new(Settings::default(), RATE);
    let mut expected: [Vec<f64>; CHANNEL_COUNT] = Default::default();
    decoder.process::<f64>(RATE, &[], 240, &mut expected);
    let single: Vec<Vec<f64>> = input.iter().map(|channel| channel.iter().map(|sample| *sample as f32 as f64).collect()).collect();
    decoder.process(RATE, &single, 480, &mut expected);
    let expected: Vec<Vec<f32>> = expected.iter().map(|channel| channel.iter().map(|sample| *sample as f32).collect()).collect();
    assert_eq!(heard(240, 480), expected);
    assert!(expected.iter().any(|channel| channel.iter().any(|sample| *sample != 0.0)), "the decoder gave sound");

    lock(rack()).flow.clear();
    wbs_mxl::unregister_flow(&source.flow_id);
    source.close();
}
