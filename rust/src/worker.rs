// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The thread of the M419: it reads the input, decodes and equalises it (decoder.rs) and writes the 13-channel output.
//!
//! Why a separate file: lib.rs holds the state and the API (Application Programming Interface); this file is the loop (the M826's worker, one input and
//! one thirteen-channel output). The opener thread (wbs_rackio opener.rs) opens and closes the input, so that a pass
//! opens no file and allocates nothing (WardBeckSystems/WBSps.ca-Site-building-tools#64).

use crate::{rack, Cinema, CHANNEL_COUNT, OUT_FLOW, RATE, REV, SET_REV};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, media_now, ClockedWriter, MxlFlow};
use wbs_rackio::block_loop::{BlockWorker, Seen};
use wbs_rackio::opener::{Clerk, Opener, Tried};
use wbs_rackio::{lock, HeldReader, MAXIMUM_BLOCK, MAXIMUM_CHANNELS, RING_SECONDS};

/// Makes the 13-channel output flow (L R C LFE1 LFE2 Lss Rss Lrs Rrs Ltf Rtf Ltr Rtr; the FORMAT's outputs play). Why: its AES67 (Audio Engineering Society standard 67 for audio over Internet Protocol) transmitter, the DAs and the monitors read it, around the receive lines.
fn make_out() -> Arc<MxlFlow> {
    let mxl_engine = engine();
    let flow = Arc::new(MxlFlow::new(&mxl_engine.shared_memory_base_folder(), &mxl_engine.domain_id(), OUT_FLOW, "M419 CINEMA 7.2.4", RATE, CHANNEL_COUNT, RATE as usize * RING_SECONDS, 256, "rack"));
    wbs_mxl::register_flow(flow.clone());
    wbs_log::information("cinema", &format!("writing {OUT_FLOW} (7.2.4, {CHANNEL_COUNT} channels)"));
    flow
}

/// Gives the samples due at media-clock sample `now`, at most MAXIMUM_BLOCK, and moves `clock` past them.
///
/// Why: with no input the clock is the only pace. The time since the last pass, cut to whole samples, lost half a sample
/// on average at each pass: at 460 passes a second the output fell 200 samples a second behind, and its flow was set back
/// to the clock, an underrun, each 12 s. `clock` counts from one place, so no part of a sample is lost.
fn due(clock: &mut ClockedWriter, now: u64) -> usize {
    let due_frames = clock.due(now, RATE).min(MAXIMUM_BLOCK);
    clock.place(now, due_frames, RATE);
    due_frames
}

/// What the worker keeps from one pass to the next.
///
/// Why: `pass` (wbs_rackio `BlockWorker`) does one block and comes back, so a test can drive the processor one pass at
/// a time.
struct Worker {
    /// The 13-channel output.
    out: Arc<MxlFlow>,
    cinema: Cinema,
    /// The revision of the input (REV) that was taken.
    input_revision: Seen,
    /// The revision of the settings (SET_REV) that was taken.
    settings_revision: Seen,
    /// The thread that opens and closes the input (its one place).
    opener: Opener,
    reader: Option<HeldReader>,
    /// The place of the output on the media clock while there is no input.
    clock: ClockedWriter,
    buffer: [Vec<f64>; CHANNEL_COUNT],
    /// The time now. A test gives its own.
    now: fn() -> Instant,
    /// The media clock (samples at this rate). A test gives its own.
    media_time: fn(u32) -> u64,
}

/// The clerk of the opener thread: it notes the name and the width of the input, or what is wrong with it.
pub(crate) struct CinemaClerk;

impl Clerk for CinemaClerk {
    fn settle(&mut self, tried: &mut [Tried]) {
        for entry in tried.iter_mut().filter(|entry| entry.is_new) {
            let mut rack = lock(rack());
            if rack.flow != entry.source {
                continue; // the user chose another input meanwhile
            }
            rack.error = match &entry.reader {
                Some(opened) if (1..=MAXIMUM_CHANNELS).contains(&opened.channels()) => {
                    rack.label = opened.label();
                    rack.channels = opened.channels();
                    if opened.rate() != RATE { format!("{}: {} Hz (the M419 runs at 48 kHz)", entry.source, opened.rate()) } else { String::new() }
                }
                Some(opened) => {
                    let width = opened.channels();
                    entry.reader = None;
                    format!("{}: {width} channels (1 … {MAXIMUM_CHANNELS})", entry.source)
                }
                None => format!("{} not found", entry.source),
            };
        }
    }
}

impl Worker {
    /// Makes the worker with its output flow and no input open yet.
    fn new(now: fn() -> Instant, media_time: fn(u32) -> u64, opener: Opener) -> Worker {
        let out = make_out();
        let cinema = Cinema::new(lock(rack()).settings.clone(), RATE);
        Worker {
            out,
            cinema,
            input_revision: Seen::new(),
            settings_revision: Seen::new(),
            opener,
            reader: None,
            clock: ClockedWriter::default(),
            buffer: std::array::from_fn(|_| Vec::with_capacity(MAXIMUM_BLOCK)),
            now,
            media_time,
        }
    }

    /// After a change of the input by the user: gives the old input back and asks for the new one.
    fn follow_input_choice(&mut self) {
        if !self.input_revision.changed(&REV) {
            return;
        }
        if let Some(reader) = self.reader.take() {
            self.opener.give_back(reader);
        }
        self.opener.want(0, &lock(rack()).flow, (self.now)());
    }

    /// Takes the settings that the user changed.
    fn follow_settings(&mut self) {
        if !self.settings_revision.changed(&SET_REV) {
            return;
        }
        self.cinema.settings = lock(rack()).settings.clone();
        self.cinema.apply();
    }

    /// Gives the reader back when its flow was made again under the same id or is gone, and asks for it again.
    fn release_replaced(&mut self) {
        if let Some(reader) = self.reader.take_if(|reader| reader.is_let_go()) {
            self.opener.again(0, reader, (self.now)());
        }
    }

    /// Takes the input that was opened since the last pass, from its head.
    fn take_opened(&mut self) {
        let held = &mut self.reader;
        self.opener.meet(|_, opened| held.replace(opened));
    }

    /// Reads the new frames of the input into its own buffers, at most MAXIMUM_BLOCK, and gives their number (None: the
    /// input is gone, and the next pass gives it back). Without one it gives the frames that are due by the media clock (the
    /// noise and the ramps still run), but none while the opener thread opens the input: that takes a moment.
    fn next_block(&mut self) -> Option<usize> {
        if let Some(reader) = &mut self.reader {
            let available = reader.available()?;
            reader.read(available, available);
            self.clock = ClockedWriter::default(); // the input is the pace; without it the clock starts again at now
            return Some(available);
        }
        if self.opener.is_waiting(0, (self.now)()) {
            return Some(0);
        }
        Some(due(&mut self.clock, (self.media_time)(RATE)))
    }

    /// Decodes and equalises the block, holds the meters and writes the output.
    fn process_and_write(&mut self, frame_count: usize) {
        let input = self.reader.as_ref().map_or(&[][..], HeldReader::block);
        let in_peak = input.iter().flat_map(|channel| channel.iter()).fold(0.0f64, |maximum, sample| maximum.max(f64::from(*sample).abs())) as f32;
        self.cinema.process(RATE, input, frame_count, &mut self.buffer);
        {
            let mut rack = lock(rack());
            rack.in_peak = in_peak;
            rack.out_peak = self.cinema.peak;
            rack.steer = self.cinema.steer;
        }
        wbs_mxl::write_planar(&self.out, &self.buffer);
    }
}

impl BlockWorker for Worker {
    /// Follows the input choice and the settings, gives a flow that was made again back, and takes what was opened.
    fn rewire(&mut self) {
        self.follow_input_choice();
        self.follow_settings();
        self.release_replaced();
        self.take_opened();
    }

    /// Processes the block that is due and writes it. Gives the time to wait before the next pass.
    fn mix_block(&mut self) -> Duration {
        let Some(frame_count) = self.next_block() else {
            return Duration::ZERO; // the input went away: look again at once
        };
        if frame_count == 0 {
            return Duration::from_millis(5);
        }
        self.process_and_write(frame_count);
        Duration::from_millis(2)
    }
}

/// Runs the processor for ever: each pass takes a block at its pace (or the media clock's: the noise
/// plays with no input), processes it and writes the output. Why: plugin.rs starts it once the MXL (Media eXchange
/// Layer) engine is up. Why not `block_loop::run`: it asks real-time priority, and this thread runs at normal priority.
pub(crate) fn worker() {
    let mut worker = Worker::new(Instant::now, media_now, Opener::start("cinema-open", 1, CinemaClerk));
    loop {
        std::thread::sleep(worker.pass());
    }
}

/// The tests of the passes of the worker, sample by sample.
#[cfg(test)]
#[path = "worker_tests.rs"]
mod pass_tests;

/// The recorded blocks of a run.
#[cfg(test)]
#[path = "recording_tests.rs"]
mod recording_tests;

/// The proof that a warm pass allocates nothing and opens no file.
#[cfg(test)]
#[path = "allocation_tests.rs"]
mod allocation_tests;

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
