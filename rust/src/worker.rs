// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The thread of the M419: it reads the input, decodes and equalises it (decoder.rs) and writes the 13-channel output.
//!
//! Why a separate file: lib.rs holds the state and the API (Application Programming Interface); this file is the loop (the M826's worker, one input and
//! one thirteen-channel output).

use crate::{rack, Cinema, CHANNEL_COUNT, OUT_FLOW, RATE, REV, SET_REV};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, media_now, ClockedWriter, MxlFlow};
use wbs_rackio::{lock, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// Makes the 13-channel output flow (L R C LFE1 LFE2 Lss Rss Lrs Rrs Ltf Rtf Ltr Rtr; the FORMAT's outputs play). Why: its AES67 (Audio Engineering Society standard 67 for audio over Internet Protocol) transmitter, the DAs and the monitors read it, around the receive lines.
fn make_out() -> Arc<MxlFlow> {
    let mxl_engine = engine();
    let flow = Arc::new(MxlFlow::new(&mxl_engine.shm_base_dir(), &mxl_engine.domain_id(), OUT_FLOW, "M419 CINEMA 7.2.4", RATE, CHANNEL_COUNT, RATE as usize * RING_S, 256, "rack"));
    wbs_mxl::register_flow(flow.clone());
    wbs_log::info("cinema", &format!("writing {OUT_FLOW} (7.2.4, {CHANNEL_COUNT} channels)"));
    flow
}

/// Gives the samples due at media-clock sample `now`, at most MAX_BLOCK, and moves `clock` past them.
///
/// Why: with no input the clock is the only pace. The time since the last pass, cut to whole samples, lost half a sample
/// on average at each pass: at 460 passes a second the output fell 200 samples a second behind, and its flow was set back
/// to the clock, an underrun, each 12 s. `clock` counts from one place, so no part of a sample is lost.
fn due(clock: &mut ClockedWriter, now: u64) -> usize {
    let due_frames = clock.due(now, RATE).min(MAX_BLOCK);
    clock.place(now, due_frames, RATE);
    due_frames
}

/// Runs the processor for ever: opens the input, takes a block at its pace (or the media clock's: the noise plays
/// with no input), processes it and writes the output. Why: plugin.rs starts it once the MXL (Media eXchange Layer) engine is up.
pub(crate) fn worker() {
    let out = make_out();
    let mut cinema = Cinema::new(lock(rack()).settings.clone(), RATE);
    let (mut rev, mut set_rev) = (u64::MAX, u64::MAX);
    let mut source = String::new();
    let mut reader: Option<Reader> = None;
    let mut cursor = 0usize;
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut clock = ClockedWriter::default();
    let mut buffer: [Vec<f64>; CHANNEL_COUNT] = Default::default();
    loop {
        let revision_now = REV.load(Ordering::Acquire);
        if revision_now != rev {
            rev = revision_now;
            source = lock(rack()).flow.clone();
            reader = None;
            tries = Instant::now() - Duration::from_secs(10);
        }
        let settings_revision_now = SET_REV.load(Ordering::Acquire);
        if settings_revision_now != set_rev {
            set_rev = settings_revision_now;
            cinema.settings = lock(rack()).settings.clone();
            cinema.apply();
        }
        // a flow made again under the same id: open it again
        if let Some(Reader::Own(f)) = &reader {
            if engine().flow(&source).is_none_or(|registered| !Arc::ptr_eq(&registered, f)) {
                reader = None;
            }
        }
        if !source.is_empty() && reader.is_none() && tries.elapsed() >= Duration::from_secs(1) {
            tries = Instant::now();
            let failure = match Reader::open(&source) {
                Some(opened) if (1..=MAX_CHANNELS).contains(&opened.channels()) => {
                    cursor = opened.head().unwrap_or(0);
                    let mut rack = lock(rack());
                    rack.label = opened.label();
                    rack.channels = opened.channels();
                    let message = if opened.rate() != RATE { format!("{}: {} Hz (the M419 runs at 48 kHz)", source, opened.rate()) } else { String::new() };
                    reader = Some(opened);
                    message
                }
                Some(opened) => format!("{source}: {} channels (1 … {MAX_CHANNELS})", opened.channels()),
                None => format!("{source} not found"),
            };
            lock(rack()).error = failure;
        }
        // the clock: the input; without one, the media clock (the noise and the ramps still run)
        let (frame_count, input): (usize, Vec<Vec<f64>>) = match &reader {
            Some(open_reader) => {
                let Some(head) = open_reader.head() else {
                    reader = None;
                    continue;
                };
                let ring_length = open_reader.len().max(1);
                let mut available = (head + ring_length - cursor) % ring_length;
                if available > MAX_BLOCK {
                    cursor = (head + ring_length - MAX_BLOCK) % ring_length;
                    available = MAX_BLOCK;
                }
                let block = open_reader.read(cursor, available);
                cursor = (cursor + available) % ring_length;
                clock = ClockedWriter::default(); // the input is the pace; without it the clock starts again at now
                (available, block.into_iter().map(|channel| channel.into_iter().map(f64::from).collect()).collect())
            }
            None => (due(&mut clock, media_now(RATE)), Vec::new()),
        };
        if frame_count == 0 {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        let in_peak = input.iter().flat_map(|channel| channel.iter()).fold(0.0f64, |maximum, sample| maximum.max(sample.abs())) as f32;
        cinema.process(RATE, &input, frame_count, &mut buffer);
        {
            let mut rack = lock(rack());
            rack.in_peak = in_peak;
            rack.out_peak = cinema.peak;
            rack.steer = cinema.steer;
        }
        wbs_mxl::write_planar(&out, &buffer);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 60 s of passes of about 2.17 milliseconds (as the live worker's) give each sample of the clock one time: the output never
    /// comes near the 50 milliseconds after which its flow counts an underrun.
    #[test]
    fn without_an_input_no_part_of_a_sample_is_lost() {
        let at = |nanoseconds: u128| ((1_800_000_000_000_000_000 + nanoseconds) * RATE as u128 / 1_000_000_000) as u64;
        let mut clock = ClockedWriter::default();
        let (mut time_nanoseconds, mut given) = (0u128, 0u64);
        while time_nanoseconds < 60_000_000_000 {
            given += due(&mut clock, at(time_nanoseconds)) as u64;
            // the first pass gives 5 milliseconds, then each pass what the clock moved
            assert_eq!(given, at(time_nanoseconds) - at(0) + RATE as u64 / 200, "after {time_nanoseconds} ns");
            time_nanoseconds += 2_170_003;
        }
        assert_eq!(clock.slips, 0);
    }

    /// A worker that stood still for 3 s starts again at the clock's now, with no burst of old silence.
    #[test]
    fn a_stop_is_not_made_up() {
        let mut clock = ClockedWriter::default();
        let start_samples = 1_800_000_000 * RATE as u64;
        due(&mut clock, start_samples);
        assert_eq!(due(&mut clock, start_samples + 3 * RATE as u64), RATE as usize / 200);
        assert_eq!(due(&mut clock, start_samples + 3 * RATE as u64 + 480), 480);
    }
}
