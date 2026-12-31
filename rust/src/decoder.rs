// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The M419's signal: a matrixed stereo pair (Left total / Right total) decoded to 5.1 … 7.2.4, the B-chain equaliser on each of the
//! thirteen outputs, and the pink noise for aligning the room. No allocation in [`Cinema::process`] once the rate is known.
//!
//! The matrix it decodes (the 4:2:4 matrix every archive stereo surround mix was made with; here without the ±90°
//! shifts, which only spread a mono surround):
//!
//! ```text
//!   Left total = L + 0.707 C + 0.707 S        Right total = R + 0.707 C − 0.707 S
//! ```
//!
//! PASSIVE: L = Left total, R = Right total, C = 0.707 (Left total + Right total), S = 0.707 (Left total − Right total). Each source also leaks 3 decibels down into its two
//! neighbours, so a centre voice comes out of L and R too.
//!
//! STEERED: the passive outputs, with what leaks cancelled. From the envelopes (rectified, 20 milliseconds) of Left total, Right total, M =
//! (Left total + Right total) / 2 and D = (Left total − Right total) / 2, two dominances in −1 … 1: lr = (eLt − eRt) / (eLt + eRt) and
//! cs = (eM − eD) / (eM + eD). Their positive and negative halves are four steering gains aL, aR, aC, aS (0 … 1):
//!
//! ```text
//!   L = Left total − aC M − aS D            R = Right total − aC M + aS D
//!   C = √2 (M − aL Left total / 2 − aR Right total / 2)      S = √2 (D − aL Left total / 2 + aR Right total / 2)
//! ```
//!
//! A source alone in L makes aL = 1, aC = aS = 0: C and S cancel to nothing and R has none. Alone in C: aC = 1, and L and
//! R cancel. Alone in S: aS = 1. So each of the four arrives in its own channel and in no other (the done-when of
//! XTM.WBSps.ca#144: at least 15 decibels). With mixed sources the gains fall towards 0 and the decoder towards PASSIVE.
//!
//! Then: S delayed SURROUND DELAY (0 … 30 milliseconds, 15 to start: the precedence effect keeps the front in front) and low
//! passed at 7 kilohertz, shared with equal power by the surround outputs of the FORMAT on each side (side, rear, top front,
//! top rear: S / √m each); the LFE (Low-Frequency Effects) is M low passed at 120 hertz (4th order).
//!
//! 7.2.4 (user, 2026-12-13: "add the 4 height channels ... make it fully 7.2.4 capable"): thirteen outputs
//! L R C LFE1 LFE2 Lss Rss Lrs Rrs Ltf Rtf Ltr Rtr (in the flow LFE2 last: see CHANNELS); FORMAT 5.1 / 7.1 / 5.1.4 / 7.1.4 /
//! 7.2.4 says which of them play (the others are silent). THROUGH takes a 6 (5.1), 8 (7.1), 10 (5.1.4), 12 (7.1.4) or
//! 13 (7.2.4) channel input and fits it to the FORMAT:
//! - down: absent heights fold into the bed (Ltf → L, Ltr → Lrs, or Lss without rears, each −3 decibels); absent rears
//!   into the sides (−3 decibels); an absent LFE2 into LFE1 (−3 decibels);
//! - up: sides without rears are shared with the rears (−3 decibels each); one LFE feeds both subwoofers; a THROUGH input
//!   without heights leaves them silent (nothing is made up).
//!
//! Last, each output's B-chain: 31 third-octave bells (±12 decibels), DELAY (0 … 50 milliseconds, the room's alignment), LEVEL, MUTE.

use wbs_bchain::BChain;
use wbs_filter_design::biquad::Cascade;
use wbs_filter_design::prototype::{self, Family, Kind};

/// The number of outputs. Why: 7.2.4 = seven bed, two LFE, four heights.
pub const CHANNEL_COUNT: usize = 13;
/// The thirteen outputs, in the order of the flow. Why: the names on the face, the API (Application Programming Interface) and the meters.
///
/// The order keeps the usual layouts as its first channels: the first 6 are a 5.1 (L R C LFE Ls Rs), the first 8 a 7.1,
/// the first 12 a 7.1.4; LFE2 comes last. Why: the insert racks and any 5.1 / 7.1 reader of the flow
/// read it right; the face shows the outputs in the room's order (L R C LFE1 LFE2 Lss Rss Lrs Rrs Ltf Rtf Ltr Rtr).
pub const CHANNELS: [&str; CHANNEL_COUNT] = ["L", "R", "C", "LFE1", "LSS", "RSS", "LRS", "RRS", "LTF", "RTF", "LTR", "RTR", "LFE2"];
/// The indices of the outputs. Why: the rules below name them.
const LEFT: usize = 0;
const RIGHT: usize = 1;
const CENTRE: usize = 2;
const LFE1: usize = 3;
const LSS: usize = 4;
const RSS: usize = 5;
const LRS: usize = 6;
const RRS: usize = 7;
const LTF: usize = 8;
const RTF: usize = 9;
const LTR: usize = 10;
const RTR: usize = 11;
const LFE2: usize = 12;
/// −3 decibels. Why: every fold and share keeps the power.
const MINUS_THREE_DECIBELS: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// The bands of each output's B-chain and their gain range: the M419B's (wbs-bchain).
pub use wbs_bchain::{BANDS, GAIN_RANGE_DECIBELS};
/// The longest surround delay, milliseconds.
pub const MAXIMUM_SURROUND_DELAY_MILLISECONDS: f64 = 30.0;
/// The longest output DELAY, milliseconds. Why: about 17 m of room to align.
pub const MAXIMUM_OUTPUT_DELAY_MILLISECONDS: f64 = 50.0;

/// Gives the output index of a name (any case; the 5.1 names LFE, LS, RS too). Why: the API, the store and the face.
pub fn channel_of(name: &str) -> Option<usize> {
    let name = name.to_ascii_uppercase();
    let canonical = match name.as_str() {
        "LFE" => "LFE1",
        "LS" => "LSS",
        "RS" => "RSS",
        o => o,
    };
    CHANNELS.iter().position(|candidate| *candidate == canonical)
}

/// The loudspeaker layouts. Why: a room has one; the outputs it lacks are silent and their sound folds into the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    F51,
    F71,
    F514,
    F714,
    F724,
}

impl Format {
    /// All, smallest first. Why: the face's keys and the parameter's options.
    pub const ALL: [Format; 5] = [Format::F51, Format::F71, Format::F514, Format::F714, Format::F724];
    /// The word of the API. Why: settings are JSON (JavaScript Object Notation) words.
    pub fn word(self) -> &'static str {
        match self {
            Format::F51 => "5.1",
            Format::F71 => "7.1",
            Format::F514 => "5.1.4",
            Format::F714 => "7.1.4",
            Format::F724 => "7.2.4",
        }
    }
    /// Reads a word. Why: the inverse of [`Format::word`].
    pub fn from_word(word: &str) -> Option<Format> {
        Format::ALL.into_iter().find(|format| format.word() == word)
    }
    /// True when the layout has rear surrounds. Why: the folds.
    pub fn rears(self) -> bool {
        matches!(self, Format::F71 | Format::F714 | Format::F724)
    }
    /// True when the layout has the four heights.
    pub fn heights(self) -> bool {
        matches!(self, Format::F514 | Format::F714 | Format::F724)
    }
    /// True when the layout has the second LFE.
    pub fn lfe2(self) -> bool {
        self == Format::F724
    }
    /// True when output `output` plays in this layout. Why: the others are silent, dim on the face.
    pub fn has(self, output: usize) -> bool {
        match output {
            LFE2 => self.lfe2(),
            LRS | RRS => self.rears(),
            LTF | RTF | LTR | RTR => self.heights(),
            _ => true,
        }
    }
    /// The layout of a THROUGH input of `channel_count` channels (6, 8, 10, 12, 13). Why: a flow says its width, not its layout.
    pub fn of_width(channel_count: usize) -> Option<Format> {
        match channel_count {
            6 => Some(Format::F51),
            8 => Some(Format::F71),
            10 => Some(Format::F514),
            12 => Some(Format::F714),
            13.. => Some(Format::F724),
            _ => None,
        }
    }
    /// The output each input channel of this layout's flow is, in the usual channel order of each width. Why: THROUGH.
    fn order(self) -> &'static [usize] {
        match self {
            Format::F51 => &[LEFT, RIGHT, CENTRE, LFE1, LSS, RSS],
            Format::F71 => &[LEFT, RIGHT, CENTRE, LFE1, LSS, RSS, LRS, RRS],
            Format::F514 => &[LEFT, RIGHT, CENTRE, LFE1, LSS, RSS, LTF, RTF, LTR, RTR],
            Format::F714 => &[LEFT, RIGHT, CENTRE, LFE1, LSS, RSS, LRS, RRS, LTF, RTF, LTR, RTR],
            Format::F724 => &[LEFT, RIGHT, CENTRE, LFE1, LSS, RSS, LRS, RRS, LTF, RTF, LTR, RTR, LFE2],
        }
    }
}

/// Fits `outputs` (laid out as `from`) to the layout `to`: the folds down, then the shares up. Why: THROUGH of any width into
/// any room; the module documentation gives the rules.
pub fn fit(outputs: &mut [f64; CHANNEL_COUNT], from: Format, to: Format) {
    if from.heights() && !to.heights() {
        outputs[LEFT] += MINUS_THREE_DECIBELS * outputs[LTF];
        outputs[RIGHT] += MINUS_THREE_DECIBELS * outputs[RTF];
        let (left_surround, right_surround) = if from.rears() { (LRS, RRS) } else { (LSS, RSS) };
        outputs[left_surround] += MINUS_THREE_DECIBELS * outputs[LTR];
        outputs[right_surround] += MINUS_THREE_DECIBELS * outputs[RTR];
        for height in [LTF, RTF, LTR, RTR] {
            outputs[height] = 0.0;
        }
    }
    if from.rears() && !to.rears() {
        outputs[LSS] += MINUS_THREE_DECIBELS * outputs[LRS];
        outputs[RSS] += MINUS_THREE_DECIBELS * outputs[RRS];
        outputs[LRS] = 0.0;
        outputs[RRS] = 0.0;
    }
    if !from.rears() && to.rears() {
        outputs[LSS] *= MINUS_THREE_DECIBELS;
        outputs[RSS] *= MINUS_THREE_DECIBELS;
        outputs[LRS] = outputs[LSS];
        outputs[RRS] = outputs[RSS];
    }
    if from.lfe2() && !to.lfe2() {
        outputs[LFE1] += MINUS_THREE_DECIBELS * outputs[LFE2];
        outputs[LFE2] = 0.0;
    } else if !from.lfe2() && to.lfe2() {
        outputs[LFE2] = outputs[LFE1];
    }
}

/// How the input becomes the room's layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Passive,
    Steered,
    /// a 5.1 … 7.2.4 input passes, fitted to the FORMAT (only the B-chain and the levels)
    Through,
}

impl Mode {
    /// The word of the API. Why: settings are JSON words.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Passive => "passive",
            Mode::Steered => "steered",
            Mode::Through => "through",
        }
    }
    /// Reads a word. Why: the inverse of [`Mode::word`].
    pub fn from_word(word: &str) -> Option<Mode> {
        match word {
            "passive" => Some(Mode::Passive),
            "steered" => Some(Mode::Steered),
            "through" => Some(Mode::Through),
            _ => None,
        }
    }
}

/// The pink noise: off, on one output, or stepping round the outputs the FORMAT plays (each NOISE_STEP_S). Why:
/// aligning a room, one loudspeaker at a time, as a cinema's B-chain is set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Noise {
    Off,
    On(usize),
    Cycle,
}
/// How long the cycling noise stays on each output, s.
pub const NOISE_STEP_SECONDS: f64 = 4.0;

/// The settings of the processor. Why: the API, the store and the tests set it whole.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// PASSIVE, STEERED or THROUGH
    pub mode: Mode,
    /// the room's loudspeakers: which outputs play
    pub format: Format,
    /// how late the surrounds are, milliseconds (0 … MAX_DELAY_MS)
    pub surround_milliseconds: f64,
    /// where the pink noise is
    pub noise: Noise,
    /// the noise's level, decibels full scale RMS (Root Mean Square; −20 is the reference: 85 decibels SPL in a calibrated room)
    pub noise_decibels: f64,
    /// the B-chain: per output, 31 gains in decibels
    pub equaliser: [[f64; BANDS]; CHANNEL_COUNT],
    /// each output's LEVEL, decibels (−40 … +12)
    pub level_decibels: [f64; CHANNEL_COUNT],
    /// each output's DELAY, milliseconds (0 … MAX_OUT_DELAY_MS)
    pub delay_milliseconds: [f64; CHANNEL_COUNT],
    /// each output's MUTE
    pub mute: [bool; CHANNEL_COUNT],
}

impl Default for Settings {
    /// STEERED into 5.1, surround 15 milliseconds, noise off at −20 decibels full scale, the B-chain flat, every level 0 decibels, no delays. Why:
    /// archive stereo up-mixed at once, in the commonest room.
    fn default() -> Settings {
        Settings {
            mode: Mode::Steered, format: Format::F51, surround_milliseconds: 15.0, noise: Noise::Off, noise_decibels: -20.0,
            equaliser: [[0.0; BANDS]; CHANNEL_COUNT], level_decibels: [0.0; CHANNEL_COUNT], delay_milliseconds: [0.0; CHANNEL_COUNT], mute: [false; CHANNEL_COUNT],
        }
    }
}

/// One-pole envelope follower. Why: the steering reads the level of Left total, Right total, M and D.
#[derive(Clone, Copy, Default)]
struct Envelope(f64);
impl Envelope {
    #[inline]
    fn run(&mut self, sample: f64, coefficient: f64) -> f64 {
        self.0 = coefficient * self.0 + (1.0 - coefficient) * sample.abs();
        self.0
    }
}
/// The pink noise generator (the generators' filter, Generators.WBSps.ca `spitter.rs`), unit RMS. Why: the alignment
/// signal; the same colour as the console's other pink noise.
#[derive(Clone)]
struct Pink {
    seed: u32,
    filter_states: [f64; 7],
}
impl Pink {
    fn new() -> Pink {
        Pink { seed: 0x2545f491, filter_states: [0.0; 7] }
    }
    #[inline]
    fn next(&mut self) -> f64 {
        let mut state = self.seed;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        self.seed = state;
        let white = state as f64 / 4294967296.0 * 2.0 - 1.0;
        let states = &mut self.filter_states;
        states[0] = 0.99886 * states[0] + white * 0.0555179;
        states[1] = 0.99332 * states[1] + white * 0.0750759;
        states[2] = 0.969 * states[2] + white * 0.153852;
        states[3] = 0.8665 * states[3] + white * 0.3104856;
        states[4] = 0.55 * states[4] + white * 0.5329522;
        states[5] = -0.7616 * states[5] - white * 0.016898;
        let pink = states.iter().sum::<f64>() + white * 0.5362;
        states[6] = white * 0.115926;
        // the filter's RMS for uniform white in −1 … 1 is 1.764 (measured over 120 s at 48 kilohertz); scaled to 1
        pink / 1.764
    }
}

/// The processor: the settings, the filters, the surround line, the output lines and the steering state.
pub struct Cinema {
    /// the settings; call [`Cinema::apply`] after a change of them
    pub settings: Settings,
    rate: u32,
    envelopes: [Envelope; 4],
    envelope_coefficient: f64,
    lfe: Cascade,
    surround_lp: Cascade,
    line: Vec<f64>,
    surround_write: usize,
    /// each output's DELAY line, and its write position
    out_line: Vec<Vec<f64>>,
    output_write: usize,
    bchain: Vec<BChain>,
    pink: Pink,
    sample_clock: u64,
    /// the steering gains now (aL, aR, aC, aS), for the face
    pub steer: [f64; 4],
    /// each output's peak in the last block
    pub peak: [f64; CHANNEL_COUNT],
}

impl Cinema {
    /// Makes a processor with `settings` at `rate`. Why: the worker makes one, the tests many.
    pub fn new(settings: Settings, rate: u32) -> Cinema {
        let mut cinema = Cinema {
            settings, rate: 0, envelopes: [Envelope::default(); 4], envelope_coefficient: 0.0, lfe: Cascade::new(2), surround_lp: Cascade::new(1), line: Vec::new(), surround_write: 0,
            out_line: Vec::new(), output_write: 0, bchain: (0..CHANNEL_COUNT).map(|_| BChain::new(rate)).collect(), pink: Pink::new(), sample_clock: 0, steer: [0.0; 4],
            peak: [0.0; CHANNEL_COUNT],
        };
        cinema.set_rate(rate);
        cinema
    }

    /// Designs every filter for `rate`. Why: a new rate; new settings call [`Cinema::apply`].
    fn set_rate(&mut self, rate: u32) {
        self.rate = rate.max(8000);
        let sample_rate = self.rate as f64;
        self.envelope_coefficient = (-1.0 / (0.020 * sample_rate)).exp();
        self.lfe.set(&prototype::design(Family::LinkwitzRiley, 4, Kind::LowPass, 120.0, sample_rate));
        self.surround_lp.set(&prototype::design(Family::Butterworth, 2, Kind::LowPass, 7000.0, sample_rate));
        self.line = vec![0.0; (MAXIMUM_SURROUND_DELAY_MILLISECONDS * 1e-3 * sample_rate) as usize + 2];
        self.surround_write = 0;
        self.out_line = vec![vec![0.0; (MAXIMUM_OUTPUT_DELAY_MILLISECONDS * 1e-3 * sample_rate) as usize + 2]; CHANNEL_COUNT];
        self.output_write = 0;
        self.apply();
    }

    /// Takes new settings into the B-chain. Why: the API changes the gains while audio runs (Cascade keeps its state).
    pub fn apply(&mut self) {
        for (output, chain) in self.bchain.iter_mut().enumerate() {
            chain.set(&self.settings.equaliser[output], self.rate);
        }
    }

    /// Gives the B-chain's response of output `output` at `frequency_hertz`, decibels. Why: the face draws it; the tests check it.
    pub fn equaliser_decibels(&self, output: usize, frequency_hertz: f64) -> f64 {
        self.bchain[output].decibels_at(frequency_hertz)
    }

    /// The outputs the noise steps round: those the FORMAT plays. Why: CYCLE walks the room's loudspeakers only.
    fn played(&self) -> impl Iterator<Item = usize> + '_ {
        (0..CHANNEL_COUNT).filter(|&output| self.settings.format.has(output))
    }

    /// Processes one block: `input` planar (2 channels: Left total Right total; 1: mono into C; 6 / 8 / 10 / 12 / 13: a 5.1 … 7.2.4 for
    /// THROUGH), `out` thirteen planar channels of `frame_count` frames (resized here once). Why: the worker's block.
    pub fn process<Sample: Copy + Into<f64>>(&mut self, rate: u32, input: &[Vec<Sample>], frame_count: usize, out: &mut [Vec<f64>; CHANNEL_COUNT]) {
        if rate != self.rate && rate > 0 {
            self.set_rate(rate);
        }
        for channel_samples in out.iter_mut() {
            channel_samples.resize(frame_count, 0.0);
        }
        let sample_rate = self.rate as f64;
        let fmt = self.settings.format;
        let get = |channel_index: usize, frame: usize| input.get(channel_index).and_then(|samples| samples.get(frame)).map_or(0.0, |sample| (*sample).into());
        let wide = Format::of_width(input.len());
        let mode = match (self.settings.mode, wide) {
            (Mode::Through, None) => Mode::Steered,
            (m, _) => m,
        };
        let line_length = self.line.len();
        let surround_delay = ((self.settings.surround_milliseconds * 1e-3 * sample_rate).round() as usize).min(line_length - 1);
        let coefficient = self.envelope_coefficient;
        let mut steer = self.steer;
        // the decoded surround is shared by m outputs a side: side, rear, top front, top rear
        let surround_share_count = 1 + fmt.rears() as usize + 2 * fmt.heights() as usize;
        let share = 1.0 / (surround_share_count as f64).sqrt();
        // An array: a block allocates nothing.
        let mut played = [0; CHANNEL_COUNT];
        let played_count = self.played().zip(&mut played).map(|(output, place)| *place = output).count();
        for frame_index in 0..frame_count {
            let mut frame_outputs = [0.0f64; CHANNEL_COUNT];
            if let (Mode::Through, Some(from)) = (mode, wide) {
                for (input_index, &output) in from.order().iter().enumerate() {
                    frame_outputs[output] = get(input_index, frame_index);
                }
                fit(&mut frame_outputs, from, fmt);
            } else {
                let (left_total, right_total) = if input.len() == 1 { (get(0, frame_index), get(0, frame_index)) } else { (get(0, frame_index), get(1, frame_index)) };
                let middle = 0.5 * (left_total + right_total);
                let difference = 0.5 * (left_total - right_total);
                let (mut left, mut right, mut centre, mut surround) = (left_total, right_total, std::f64::consts::SQRT_2 * middle, std::f64::consts::SQRT_2 * difference);
                if mode == Mode::Steered {
                    let (envelope_left, envelope_right, envelope_middle, envelope_difference) = (self.envelopes[0].run(left_total, coefficient), self.envelopes[1].run(right_total, coefficient), self.envelopes[2].run(middle, coefficient), self.envelopes[3].run(difference, coefficient));
                    let left_right_balance = if envelope_left + envelope_right > 1e-9 { (envelope_left - envelope_right) / (envelope_left + envelope_right) } else { 0.0 };
                    let centre_surround_balance = if envelope_middle + envelope_difference > 1e-9 { (envelope_middle - envelope_difference) / (envelope_middle + envelope_difference) } else { 0.0 };
                    let (steer_left, steer_right, steer_centre, steer_surround) = (left_right_balance.max(0.0), (-left_right_balance).max(0.0), centre_surround_balance.max(0.0), (-centre_surround_balance).max(0.0));
                    steer = [steer_left, steer_right, steer_centre, steer_surround];
                    left = left_total - steer_centre * middle - steer_surround * difference;
                    right = right_total - steer_centre * middle + steer_surround * difference;
                    centre = std::f64::consts::SQRT_2 * (middle - 0.5 * steer_left * left_total - 0.5 * steer_right * right_total);
                    surround = std::f64::consts::SQRT_2 * (difference - 0.5 * steer_left * left_total + 0.5 * steer_right * right_total);
                }
                // the surround: delayed, 7 kilohertz, −3 decibels to each side, shared by the side's surround outputs
                self.line[self.surround_write] = surround;
                let surround_delayed = self.line[(self.surround_write + line_length - surround_delay) % line_length];
                self.surround_write = (self.surround_write + 1) % line_length;
                let surround_feed = self.surround_lp.run(0, surround_delayed) * MINUS_THREE_DECIBELS * share;
                let lfe = self.lfe.run(0, middle);
                frame_outputs[LEFT] = left;
                frame_outputs[RIGHT] = right;
                frame_outputs[CENTRE] = centre;
                frame_outputs[LFE1] = lfe;
                if fmt.lfe2() {
                    frame_outputs[LFE2] = lfe;
                }
                for surround_output in [LSS, RSS, LRS, RRS, LTF, RTF, LTR, RTR] {
                    if fmt.has(surround_output) {
                        frame_outputs[surround_output] = surround_feed;
                    }
                }
            }
            // the pink noise replaces the programme on its output (the others silent), as a room is aligned
            let on = match self.settings.noise {
                Noise::Off => None,
                Noise::On(output) => Some(output),
                Noise::Cycle => Some(played[((self.sample_clock as f64 / sample_rate / NOISE_STEP_SECONDS) as usize) % played_count]),
            };
            if let Some(noise_output) = on {
                let pink_sample = self.pink.next() * 10f64.powf(self.settings.noise_decibels / 20.0);
                frame_outputs = [0.0; CHANNEL_COUNT];
                frame_outputs[noise_output] = pink_sample;
            }
            self.sample_clock += 1;
            for (output, channel_samples) in out.iter_mut().enumerate() {
                channel_samples[frame_index] = frame_outputs[output];
            }
        }
        self.steer = steer;
        let output_line_length = self.out_line.first().map_or(1, Vec::len);
        let output_write_start = self.output_write;
        for output in 0..CHANNEL_COUNT {
            let gain = if self.settings.mute[output] || !fmt.has(output) { 0.0 } else { 10f64.powf(self.settings.level_decibels[output] / 20.0) };
            let delay_samples = ((self.settings.delay_milliseconds[output] * 1e-3 * sample_rate).round() as usize).min(output_line_length - 1);
            let line = &mut self.out_line[output];
            let channel_samples = &mut out[output];
            let mut write_position = output_write_start;
            for sample in channel_samples.iter_mut() {
                line[write_position] = self.bchain[output].run(*sample);
                *sample = line[(write_position + output_line_length - delay_samples) % output_line_length] * gain;
                write_position = (write_position + 1) % output_line_length;
            }
            self.peak[output] = channel_samples.iter().fold(0.0f64, |maximum, sample| maximum.max(sample.abs()));
        }
        self.output_write = (output_write_start + frame_count) % output_line_length;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encodes `source` (L, R, C, S: which one carries a 1 kilohertz tone at −10 decibels full scale) with the 4:2:4 matrix, two seconds.
    fn encoded(source: usize) -> Vec<Vec<f64>> {
        let frame_count = 96000;
        let amplitude = 10f64.powf(-10.0 / 20.0);
        let minus_three = std::f64::consts::FRAC_1_SQRT_2;
        let (mut left_total, mut right_total) = (vec![0.0; frame_count], vec![0.0; frame_count]);
        for frame in 0..frame_count {
            let tone = amplitude * (std::f64::consts::TAU * 1000.0 * frame as f64 / 48000.0).sin();
            match source {
                0 => left_total[frame] = tone,
                1 => right_total[frame] = tone,
                2 => {
                    left_total[frame] = minus_three * tone;
                    right_total[frame] = minus_three * tone;
                }
                _ => {
                    left_total[frame] = minus_three * tone;
                    right_total[frame] = -minus_three * tone;
                }
            }
        }
        vec![left_total, right_total]
    }

    /// Decodes `input` in 256-frame blocks with `settings`; gives the six channels' RMS (decibels) over the last second.
    fn decode(settings: Settings, input: &[Vec<f64>]) -> [f64; CHANNEL_COUNT] {
        let mut cinema = Cinema::new(settings, 48000);
        let frame_count = input[0].len();
        let mut all: [Vec<f64>; CHANNEL_COUNT] = Default::default();
        let mut out: [Vec<f64>; CHANNEL_COUNT] = Default::default();
        let mut at = 0;
        while at < frame_count {
            let end = (at + 256).min(frame_count);
            let block: Vec<Vec<f64>> = input.iter().map(|channel| channel[at..end].to_vec()).collect();
            cinema.process(48000, &block, end - at, &mut out);
            for output in 0..CHANNEL_COUNT {
                all[output].extend_from_slice(&out[output]);
            }
            at = end;
        }
        std::array::from_fn(|output| {
            let tail = &all[output][frame_count / 2..];
            10.0 * (tail.iter().map(|sample| sample * sample).sum::<f64>() / tail.len() as f64 + 1e-30).log10()
        })
    }

    /// Decodes `input` with `settings`; gives each channel's 1 kilohertz level (decibels, a single-bin DFT (Discrete Fourier Transform) over the last second).
    fn tone_levels(settings: Settings, input: &[Vec<f64>]) -> [f64; CHANNEL_COUNT] {
        let mut cinema = Cinema::new(settings, 48000);
        let frame_count = input[0].len();
        let mut all: [Vec<f64>; CHANNEL_COUNT] = Default::default();
        let mut out: [Vec<f64>; CHANNEL_COUNT] = Default::default();
        for at in (0..frame_count).step_by(256) {
            let end = (at + 256).min(frame_count);
            let block: Vec<Vec<f64>> = input.iter().map(|channel| channel[at..end].to_vec()).collect();
            cinema.process(48000, &block, end - at, &mut out);
            for output in 0..CHANNEL_COUNT {
                all[output].extend_from_slice(&out[output]);
            }
        }
        std::array::from_fn(|output| {
            let tail = &all[output][frame_count / 2..];
            let (mut real, mut imaginary) = (0.0, 0.0);
            for (frame, sample) in tail.iter().enumerate() {
                let phase = std::f64::consts::TAU * 1000.0 * frame as f64 / 48000.0;
                real += sample * phase.cos();
                imaginary += sample * phase.sin();
            }
            20.0 * (2.0 * (real * real + imaginary * imaginary).sqrt() / tail.len() as f64 + 1e-30).log10()
        })
    }

    #[test]
    fn a_matrixed_test_signal_decodes_to_its_channel_with_15_decibels_separation() {
        // The done-when of XTM.WBSps.ca#144: L, R, C and S each encoded alone; STEERED, each decodes to its own
        // channel(s) (S: Ls and Rs) at least 15 decibels over every other of L, R, C, Ls, Rs. PASSIVE, for contrast, leaks
        // 3 decibels into the neighbours (C into L and R).
        let own: [&[usize]; 4] = [&[0], &[1], &[2], &[4, 5]];
        for source in 0..4 {
            let levels = decode(Settings::default(), &encoded(source));
            let mine = own[source].iter().map(|&output| levels[output]).fold(f64::MIN, f64::max);
            for output in [0usize, 1, 2, 4, 5] {
                if own[source].contains(&output) {
                    continue;
                }
                assert!(mine - levels[output] >= 15.0, "source {} → {}: {:.1} dB over {} ({:.1})", ["L", "R", "C", "S"][source], CHANNELS[own[source][0]], mine - levels[output], CHANNELS[output], levels[output]);
            }
        }
        // with a bed under it: the centre tone at −10 decibels full scale and independent noise in L and R 20 decibels down; the tone's
        // 1 kilohertz in L, R and S stays at least 15 decibels under its level in C
        let mut bed = encoded(2);
        let mut seed = 0x1234_5678u32;
        let mut random = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f64 / 4294967296.0 * 2.0 - 1.0
        };
        for frame in 0..bed[0].len() {
            bed[0][frame] += 0.05 * random();
            bed[1][frame] += 0.05 * random();
        }
        let tones = tone_levels(Settings::default(), &bed);
        for output in [0usize, 1, 4] {
            assert!(tones[2] - tones[output] >= 15.0, "C over a bed → {}: {:.1} dB", CHANNELS[output], tones[2] - tones[output]);
        }
        let passive = decode(Settings { mode: Mode::Passive, ..Settings::default() }, &encoded(2));
        assert!((passive[2] - passive[0] - 3.0).abs() < 0.1, "PASSIVE: C leaks into L 3 dB down ({:.2} {:.2})", passive[2], passive[0]);
    }

    #[test]
    fn levels_lfe_surround_delay_and_through() {
        // the centre arrives at its own level (−10 decibels full scale peak = −13 decibels RMS); the LFE carries a 50 hertz mono but not 1 kilohertz
        let levels = decode(Settings::default(), &encoded(2));
        assert!((levels[2] + 13.01).abs() < 0.1, "C {:.2}", levels[2]);
        assert!(levels[3] < levels[2] - 40.0, "1 kHz is out of the LFE");
        let frame_count = 96000;
        let low_tone: Vec<f64> = (0..frame_count).map(|frame| 0.3 * (std::f64::consts::TAU * 50.0 * frame as f64 / 48000.0).sin()).collect();
        let levels = decode(Settings::default(), &[low_tone.clone(), low_tone]);
        assert!(levels[3] > -14.0, "50 Hz in the LFE: {:.1}", levels[3]);
        // the surround is late by SURROUND DELAY: a click in S leaves Ls 15 milliseconds later
        let mut cinema = Cinema::new(Settings::default(), 48000);
        let mut left_total = vec![0.0; 2048];
        let mut right_total = vec![0.0; 2048];
        left_total[0] = 0.5;
        right_total[0] = -0.5;
        let mut out: [Vec<f64>; CHANNEL_COUNT] = Default::default();
        cinema.process(48000, &[left_total, right_total], 2048, &mut out);
        let at = out[4].iter().enumerate().max_by(|first, second| first.1.abs().total_cmp(&second.1.abs())).unwrap().0;
        assert!((720..730).contains(&at), "Ls peaks at {at} (720 = 15 ms, plus the 7 kHz filter's delay)");
        // THROUGH: a 5.1 passes untouched
        let six: Vec<Vec<f64>> = (0..6).map(|channel| vec![0.1 * (channel + 1) as f64; 64]).collect();
        let mut cinema = Cinema::new(Settings { mode: Mode::Through, ..Settings::default() }, 48000);
        cinema.process(48000, &six, 64, &mut out);
        for (input_index, output) in [LEFT, RIGHT, CENTRE, LFE1, LSS, RSS].into_iter().enumerate() {
            assert!((out[output][63] - 0.1 * (input_index + 1) as f64).abs() < 1e-12);
        }
    }

    #[test]
    fn room_equaliser_noise_and_mute() {
        // the B-chain: +6 decibels at 1 kilohertz on C reads +6 at 1 kilohertz and about 0 two octaves away; other channels flat
        let mut settings = Settings::default();
        settings.equaliser[2][17] = 6.0;
        let cinema = Cinema::new(settings.clone(), 48000);
        assert!((cinema.equaliser_decibels(2, 1000.0) - 6.0).abs() < 0.05 && cinema.equaliser_decibels(2, 250.0).abs() < 0.3 && cinema.equaliser_decibels(0, 1000.0).abs() < 1e-9);
        // the noise: on Rs alone, at −20 decibels full scale RMS (± 1 decibels over two seconds), every other channel silent
        let frame_count = 96000;
        let silence = vec![vec![0.0; frame_count], vec![0.0; frame_count]];
        let levels = decode(Settings { noise: Noise::On(RSS), ..Settings::default() }, &silence);
        assert!((levels[RSS] + 20.0).abs() < 1.0, "pink on Rs at {:.2}", levels[RSS]);
        assert!(levels.iter().enumerate().all(|(output, level)| output == RSS || *level < -200.0));
        // MUTE and LEVEL
        let mut settings = Settings::default();
        settings.mute[2] = true;
        settings.level_decibels[0] = -6.0;
        let levels = decode(settings, &encoded(2));
        assert!(levels[2] < -200.0);
        let mut settings = Settings::default();
        settings.level_decibels[LEFT] = -6.0;
        let levels = decode(settings, &encoded(0));
        assert!((levels[0] + 19.03).abs() < 0.1, "L at −6 dB: {:.2}", levels[0]);
    }

    #[test]
    fn formats_fold_down_and_share_up() {
        // 7.2.4 THROUGH into 5.1: heights fold into the bed at −3 decibels, rears into the sides, LFE2 into LFE1
        let mut outputs = [0.0; CHANNEL_COUNT];
        for (output, value) in outputs.iter_mut().enumerate() {
            *value = 1.0 + output as f64;
        }
        let mut folded_down = outputs;
        fit(&mut folded_down, Format::F724, Format::F51);
        assert!((folded_down[LEFT] - (outputs[LEFT] + MINUS_THREE_DECIBELS * outputs[LTF])).abs() < 1e-12, "L + Ltf");
        assert!((folded_down[LSS] - (outputs[LSS] + MINUS_THREE_DECIBELS * (outputs[LRS] + MINUS_THREE_DECIBELS * outputs[LTR]))).abs() < 1e-12, "Lss + Lrs (+ Ltr through the rear)");
        assert!((folded_down[LFE1] - (outputs[LFE1] + MINUS_THREE_DECIBELS * outputs[LFE2])).abs() < 1e-12, "LFE1 + LFE2");
        assert!([LFE2, LRS, RRS, LTF, RTF, LTR, RTR].iter().all(|&output| folded_down[output] == 0.0));
        // 5.1.4 into 7.1: Ltr folds into the side (no rear in the source), then the sides share with the rears
        let mut expected = [0.0; CHANNEL_COUNT];
        expected[LSS] = 1.0;
        expected[LTR] = 1.0;
        fit(&mut expected, Format::F514, Format::F71);
        assert!((expected[LSS] - MINUS_THREE_DECIBELS * (1.0 + MINUS_THREE_DECIBELS)).abs() < 1e-12 && (expected[LRS] - expected[LSS]).abs() < 1e-12);
        // 5.1 into 7.2.4: one LFE feeds both subwoofers; no heights made up
        let mut upmixed = [0.0; CHANNEL_COUNT];
        upmixed[LFE1] = 0.5;
        fit(&mut upmixed, Format::F51, Format::F724);
        assert_eq!((upmixed[LFE2], upmixed[LTF]), (0.5, 0.0));
        // the same layout passes untouched
        let mut same = outputs;
        fit(&mut same, Format::F714, Format::F714);
        assert_eq!(same, outputs);
        // width → layout, and which outputs each plays
        assert_eq!([6, 8, 10, 12, 13].map(Format::of_width), Format::ALL.map(Some));
        assert_eq!(Format::ALL.map(|format| (0..CHANNEL_COUNT).filter(|&output| format.has(output)).count()), [6, 8, 10, 12, 13]);
    }

    #[test]
    fn a_decoded_surround_fills_7_2_4_with_equal_power() {
        // S alone, decoded STEERED into 7.2.4: the side, rear and two heights of each side share it (−6 decibels each, the
        // same power as 5.1's one side), both LFE outputs carry the low end, the front stays quiet
        let surround_5_1 = decode(Settings::default(), &encoded(3));
        let surround_7_2_4 = decode(Settings { format: Format::F724, ..Settings::default() }, &encoded(3));
        for output in [LSS, RSS, LRS, RRS, LTF, RTF, LTR, RTR] {
            assert!((surround_7_2_4[output] - (surround_5_1[LSS] - 6.02)).abs() < 0.1, "{} {:.2} vs 5.1 Ls {:.2}", CHANNELS[output], surround_7_2_4[output], surround_5_1[LSS]);
        }
        assert!(surround_7_2_4[CENTRE] < surround_7_2_4[LSS] - 15.0);
        let low_tone: Vec<f64> = (0..96000).map(|frame| 0.3 * (std::f64::consts::TAU * 50.0 * frame as f64 / 48000.0).sin()).collect();
        let levels = decode(Settings { format: Format::F724, ..Settings::default() }, &[low_tone.clone(), low_tone]);
        assert!((levels[LFE1] - levels[LFE2]).abs() < 1e-9 && levels[LFE1] > -14.0);
        // 5.1: the outputs it lacks are silent
        assert!([LFE2, LRS, RRS, LTF, RTF, LTR, RTR].iter().all(|&output| surround_5_1[output] < -200.0));
    }

    #[test]
    fn each_output_has_its_delay() {
        // a 7.1.4 THROUGH click: Ltf delayed 10 milliseconds leaves 480 samples late, the others at once
        let mut settings = Settings { mode: Mode::Through, format: Format::F714, ..Settings::default() };
        settings.delay_milliseconds[LTF] = 10.0;
        let mut cinema = Cinema::new(settings, 48000);
        let mut input = vec![vec![0.0; 1024]; 12];
        input[0][0] = 1.0;
        input[8][0] = 1.0; // Ltf in a 7.1.4 flow
        let mut out: [Vec<f64>; CHANNEL_COUNT] = Default::default();
        cinema.process(48000, &input, 1024, &mut out);
        let at = |output: usize| out[output].iter().position(|sample| sample.abs() > 0.5);
        assert_eq!((at(LEFT), at(LTF)), (Some(0), Some(480)));
    }
}
