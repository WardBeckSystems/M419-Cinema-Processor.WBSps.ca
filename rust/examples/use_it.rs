// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! A centre voice in an Left total / Right total pair comes out of C alone. Run: `cargo run -p wbs-cinema --example use_it`.
use wbs_cinema::{channel_of, Cinema, Settings, CHANNEL_COUNT};

fn main() {
    let mut cinema = Cinema::new(Settings::default(), 48000); // STEERED into 5.1
    let voice: Vec<f64> = (0..48000).map(|sample_index| (sample_index as f64 * 0.13).sin() * 0.25).collect();
    let mut out: [Vec<f64>; CHANNEL_COUNT] = Default::default();
    for block in voice.chunks(480) {
        cinema.process(48000, &[block.to_vec(), block.to_vec()], block.len(), &mut out);
    }
    let (centre, left) = (channel_of("C").unwrap(), channel_of("L").unwrap());
    assert!(cinema.peak[centre] > 0.2 && cinema.peak[left] < cinema.peak[centre] / 5.0);
}
