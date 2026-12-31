// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The thread of the M419: it reads the input, decodes and equalises it (decoder.rs) and writes the 13-channel output.
//!
//! Why a separate file: lib.rs holds the state and the API (Application Programming Interface); this file is the loop (the M826's worker, one input and
//! one thirteen-channel output).

use crate::{rack, Cinema, CHANNEL_COUNT, OUT_FLOW, RATE, REV, SET_REV};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, media_now, ClockedWriter, MxlFlow};
use wbs_rackio::block_loop::{BlockWorker, Every, Seen};
use wbs_rackio::{lock, Reader, MAXIMUM_BLOCK, MAXIMUM_CHANNELS, RING_SECONDS};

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
    source: String,
    reader: Option<Reader>,
    /// The read position in the ring of the input.
    cursor: usize,
    /// Opens the input that is missing, at most once a second.
    tries: Every,
    /// The place of the output on the media clock while there is no input.
    clock: ClockedWriter,
    buffer: [Vec<f64>; CHANNEL_COUNT],
    /// The time now. A test gives its own.
    now: fn() -> Instant,
    /// The media clock (samples at this rate). A test gives its own.
    media_time: fn(u32) -> u64,
}

/// The block of one pass: its frames, and the input (empty with no input).
type Block = (usize, Vec<Vec<f64>>);

impl Worker {
    /// Makes the worker with its output flow and no input open yet.
    fn new(now: fn() -> Instant, media_time: fn(u32) -> u64) -> Worker {
        let out = make_out();
        let cinema = Cinema::new(lock(rack()).settings.clone(), RATE);
        Worker {
            out,
            cinema,
            input_revision: Seen::new(),
            settings_revision: Seen::new(),
            source: String::new(),
            reader: None,
            cursor: 0,
            tries: Every::new(Duration::from_secs(1)),
            clock: ClockedWriter::default(),
            buffer: Default::default(),
            now,
            media_time,
        }
    }

    /// After a change of the input by the user: lets the old input go and opens the new one on this pass.
    fn follow_input_choice(&mut self) {
        if !self.input_revision.changed(&REV) {
            return;
        }
        self.source = lock(rack()).flow.clone();
        self.reader = None;
        self.tries.now();
    }

    /// Takes the settings that the user changed.
    fn follow_settings(&mut self) {
        if !self.settings_revision.changed(&SET_REV) {
            return;
        }
        self.cinema.settings = lock(rack()).settings.clone();
        self.cinema.apply();
    }

    /// Lets the reader go when its flow was made again under the same id, so that it is opened again.
    fn release_replaced(&mut self) {
        if let Some(Reader::Own(flow)) = &self.reader {
            if engine().flow(&self.source).is_none_or(|registered| !Arc::ptr_eq(&registered, flow)) {
                self.reader = None;
            }
        }
    }

    /// Opens the input that is missing, at most once a second, and puts what failed into the state.
    fn open_missing(&mut self) {
        if self.source.is_empty() || self.reader.is_some() || !self.tries.due((self.now)()) {
            return;
        }
        let failure = match Reader::open(&self.source) {
            Some(opened) if (1..=MAXIMUM_CHANNELS).contains(&opened.channels()) => self.take_input(opened),
            Some(opened) => format!("{}: {} channels (1 … {MAXIMUM_CHANNELS})", self.source, opened.channels()),
            None => format!("{} not found", self.source),
        };
        lock(rack()).error = failure;
    }

    /// Takes the input that was just opened, from its head. Gives the error text of its rate ("" when right).
    fn take_input(&mut self, opened: Reader) -> String {
        self.cursor = opened.head().unwrap_or(0);
        let mut rack = lock(rack());
        rack.label = opened.label();
        rack.channels = opened.channels();
        let message = if opened.rate() != RATE { format!("{}: {} Hz (the M419 runs at 48 kHz)", self.source, opened.rate()) } else { String::new() };
        self.reader = Some(opened);
        message
    }

    /// Reads the new frames of the input, at most MAXIMUM_BLOCK (None: the input gives no head, and is let go).
    fn read_input(&mut self) -> Option<Block> {
        let open_reader = self.reader.as_ref()?;
        let Some(head) = open_reader.head() else {
            self.reader = None;
            return None;
        };
        let ring_length = open_reader.ring_length().max(1);
        let mut available = (head + ring_length - self.cursor) % ring_length;
        if available > MAXIMUM_BLOCK {
            self.cursor = (head + ring_length - MAXIMUM_BLOCK) % ring_length;
            available = MAXIMUM_BLOCK;
        }
        let block = open_reader.read(self.cursor, available);
        self.cursor = (self.cursor + available) % ring_length;
        self.clock = ClockedWriter::default(); // the input is the pace; without it the clock starts again at now
        Some((available, block.into_iter().map(|channel| channel.into_iter().map(f64::from).collect()).collect()))
    }

    /// Takes the block that is due: from the input; without one, by the media clock (the noise and the ramps still
    /// run). None: the input went away just now.
    fn next_block(&mut self) -> Option<Block> {
        if self.reader.is_some() {
            return self.read_input();
        }
        Some((due(&mut self.clock, (self.media_time)(RATE)), Vec::new()))
    }

    /// Decodes and equalises the block, holds the meters and writes the output.
    fn process_and_write(&mut self, (frame_count, input): Block) {
        let in_peak = input.iter().flat_map(|channel| channel.iter()).fold(0.0f64, |maximum, sample| maximum.max(sample.abs())) as f32;
        self.cinema.process(RATE, &input, frame_count, &mut self.buffer);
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
    /// Follows the input choice and the settings, lets a flow that was made again go, and opens what is missing.
    fn rewire(&mut self) {
        self.follow_input_choice();
        self.follow_settings();
        self.release_replaced();
        self.open_missing();
    }

    /// Processes the block that is due and writes it. Gives the time to wait before the next pass.
    fn mix_block(&mut self) -> Duration {
        let Some(block) = self.next_block() else {
            return Duration::ZERO; // the input went away: look again at once
        };
        if block.0 == 0 {
            return Duration::from_millis(5);
        }
        self.process_and_write(block);
        Duration::from_millis(2)
    }
}

/// Runs the processor for ever: each pass opens the input, takes a block at its pace (or the media clock's: the noise
/// plays with no input), processes it and writes the output. Why: plugin.rs starts it once the MXL (Media eXchange
/// Layer) engine is up. Why not `block_loop::run`: it asks real-time priority, and this thread runs at normal priority.
pub(crate) fn worker() {
    let mut worker = Worker::new(Instant::now, media_now);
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
