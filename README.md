# M419 Cinema Processor

<!-- made:blocks -->
## Block diagrams

Solid lines: audio or data. Dotted lines: side chain or control. What each block does: [BLOCKS.md](BLOCKS.md).

### M419 Cinema Processor

```mermaid
flowchart LR
    M419__input(["INPUT"])
    M419__input_meter>"INPUT PEAK"]
    M419__mode{{"MODE"}}
    M419__fit["THROUGH FIT"]
    M419__matrix["PASSIVE MATRIX"]
    M419__envelopes>"ENVELOPES"]
    M419__steering[["STEERING GAINS"]]
    M419__surround_delay["SURROUND DELAY"]
    M419__surround_filter["SURROUND LOW PASS"]
    M419__share[/"SURROUND SHARE"\]
    M419__lfe["LFE LOW PASS"]
    M419__assemble(("13 OUTPUTS"))
    M419__noise(["PINK NOISE"])
    M419__noise_switch{{"NOISE SWITCH"}}
    M419__delay["OUTPUT DELAY"]
    M419__level[/"LEVEL MUTE FORMAT"\]
    M419__output_meter>"OUTPUT PEAKS"]
    M419__output(["CINEMA OUTPUT"])
    M419__input --> M419__mode
    M419__mode --> M419__fit
    M419__fit --> M419__noise_switch
    M419__noise_switch --> M419B__bells
    M419B__bells --> M419__delay
    M419__delay --> M419__level
    M419__level --> M419__output
    M419__input --> M419__input_meter
    M419__mode --> M419__matrix
    M419__matrix --> M419__assemble
    M419__matrix --> M419__surround_delay
    M419__matrix --> M419__lfe
    M419__matrix -.-> M419__envelopes
    M419__envelopes -.-> M419__steering
    M419__steering -.-> M419__matrix
    M419__surround_delay --> M419__surround_filter
    M419__surround_filter --> M419__share
    M419__share --> M419__assemble
    M419__lfe --> M419__assemble
    M419__assemble --> M419__noise_switch
    M419__noise --> M419__noise_switch
    M419__level --> M419__output_meter
    M419B__bells["M419B · 31 THIRD OCTAVE BELLS"]:::outside
    classDef outside stroke-dasharray: 4 4
```

<!-- /made:blocks -->

<!-- made:top -->
| Module | What it does | Live module | Archive document | Core code |
|---|---|---|---|---|
| **M419 Cinema Processor** | STEREO SURROUND TO 5.1 … 7.2.4 | [#cinema](https://xtm.wbsps.ca/#cinema) | new module | [wbs-cinema](https://github.com/WardBeckSystems/M419-Cinema-Processor.WBSps.ca/tree/main/rust/src) |
| **M419 Cinema Processor Outputs** | TRIM, DELAY AND MUTE OF EACH OUTPUT | [#cinema](https://xtm.wbsps.ca/#cinema) | new module | [wbs-cinema](https://github.com/WardBeckSystems/M419-Cinema-Processor.WBSps.ca/tree/main/rust/src) |
<!-- /made:top -->

A screening room's processor for the Ward-Beck XTM and the Ward-Beck Audio Tap, and the part of it a broadcaster
uses: the surround decoder that up-mixes archive matrixed stereo (Lt / Rt) to 5.1 … 7.2.4. Then a B-chain (EQ, delay,
level) on each of the thirteen outputs and pink noise to align the room.

From the DSP Modules Audit of 2026-12-13 (2026|59), item 3.7
([XTM.WBSps.ca#144](https://github.com/WardBeckSystems/XTM.WBSps.ca/issues/144)). It stands in the XTM's
MONITORING ▸ CINEMA bucket. Its output meters on the face's own bars (one per output).

7.2.4 (2026-12-13, 2026|59): thirteen outputs, L R C LFE1 LFE2 Lss Rss Lrs Rrs Ltf Rtf Ltr Rtr. The flow
`wbs-cinema-out` always carries all thirteen, in the order L R C LFE1 Lss Rss Lrs Rrs Ltf Rtf Ltr Rtr LFE2: its
first 6 channels are a 5.1, its first 8 a 7.1, its first 12 a 7.1.4, so any 5.1 or 7.1 reader reads it right. The
FORMAT says which outputs play; the others are silent.

## Manual

<!-- made:manual -->
The same manual is in the console: put the pointer on the module and press **?**.

### M419 Cinema Processor

#### What it is for

The M419 feeds the loudspeakers of a cinema. It makes surround sound from a stereo film track, or fits a surround programme to the loudspeakers of the room.

#### How it works

The Audio Tap runs the M419. Lt and Rt are the two channels of a stereo film track that hold four: left, right, centre and surround. The M419 decodes them, makes the LFE (low-frequency effects) from the tones below 120 Hz, and sends 13 channels to the flow wbs-cinema-out. The M419B equalizer, the TRIM, the DELAY and the MUTE of each output follow.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **INPUT** | Shows the source. Click it to pick a flow with a rate of 48 kHz: two channels for PASSIVE and STEERED, 6 to 13 for THROUGH. |
| 2 | **Input bar** | Shows the level of the input. |
| 3 | **PASSIVE** | Decodes with fixed sums: L is Lt, R is Rt, C is their sum, S is their difference. |
| 4 | **STEERED** | Decodes and moves each sound to its own channel, so less leaks to the others. The module starts here. |
| 5 | **THROUGH** | Passes a surround input and fits it to the FORMAT. |
| 6 | **L, R, C, S** | These four lamps show where the decoder steers the sound now. |
| 7 | **FORMAT** | Selects the loudspeakers of the room: 5.1, 7.1, 5.1.4, 7.1.4 or 7.2.4. It starts at 5.1. Channels that the room does not have go to the nearest loudspeakers. |
| 8 | **SURROUND DELAY** | Makes the surround channels late, from 0 to 30 ms. It starts at 15 ms. A double-click sets it back. |
| 9 | **PINK NOISE** | Sends test noise to one output, or to each output for 4 s with CYCLE. BACK and NEXT step through the list. It starts at OFF. |
| 10 | **NOISE LEVEL** | Sets the level of the test noise, from −60 to 0 dBFS. It starts at −20 dBFS. |

#### How to play a stereo film track in surround

1. Click INPUT and pick the flow with Lt and Rt.
2. Push the FORMAT of the room.
3. Push STEERED.
4. Turn SURROUND DELAY until the voices come only from the front.
5. Look that the lamp C lights on the dialogue.

**Result:** The dialogue comes from the centre, and the room sound comes from the surrounds.

#### How to play a surround programme

1. Click INPUT and pick the flow with 6 to 13 channels.
2. Push THROUGH.
3. Push the FORMAT of the room.
4. Look at the bars of the output modules.

**Result:** Each loudspeaker of the FORMAT plays its channel.

#### How to line up the levels of the loudspeakers

1. Set NOISE LEVEL to −20 dBFS.
2. Step PINK NOISE to L.
3. Measure the level at the listening place.
4. Turn TRIM of the output until the level is correct.
5. Step PINK NOISE to the next output and do the same.
6. Step PINK NOISE to OFF.

**Result:** All loudspeakers have the correct level.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| INPUT shows NO TAP. | The Audio Tap does not run on this computer. | Start the Ward-Beck Audio Tap. |
| Noise comes from the loudspeakers and not the film. | PINK NOISE is on. | Step PINK NOISE to OFF. |
| A flow is not in the list of INPUT. | Its rate is not 48 kHz. | Send the source at 48 kHz. |
| The dialogue comes from the surrounds. | SURROUND DELAY is too short for this room. | Turn SURROUND DELAY up. |

#### Good to know

- The surround channels of the decoder have no tones above 7 kHz.
- The three M419B modules in this view set the tone of each output.

### M419 Cinema Processor Outputs

#### What it is for

These modules set the level, the delay and the mute of each loudspeaker output of the M419. There is one module for each pair, such as L R, and one for C alone.

#### How it works

The output modules have no RECEIVER. They take the sound from the M419 Cinema Processor in the same view, after its decoder and the M419B equalizer. All outputs go to the flow wbs-cinema-out.

#### On the face

| No. | Control | What it does |
|---|---|---|
| 1 | **Bars** | Show the level of each output of the module. |
| 2 | **Output name** | Names the output. It is green while the output plays, red while it is muted, and dark when the FORMAT does not have it. |
| 3 | **TRIM** | Sets the level of the output, from −40 to +12 dB. It starts at 0 dB. The screen below shows the value. A double-click sets it back. |
| 4 | **DELAY** | Makes the output late, from 0 to 50 ms. It starts at 0 ms. The screen below shows the value. A double-click sets it back. |
| 5 | **NOISE** | Lights while PINK NOISE of the M419 plays on this output. |
| 6 | **MUTE** | Silences the output. The key is lit while the output is muted. |

#### How to match a loudspeaker to the others

1. On the M419, step PINK NOISE to this output.
2. Look that its NOISE lamp lights.
3. Measure the level at the listening place.
4. Turn TRIM until the level is the same as the other loudspeakers.
5. On the M419, step PINK NOISE to OFF.

**Result:** The loudspeaker is as loud as the others.

#### How to correct a loudspeaker that is too near

1. Measure the distance from the listener to the farthest loudspeaker.
2. Measure the distance to this loudspeaker.
3. Turn DELAY up by 2.9 ms for each metre of difference.

**Result:** The sound of both loudspeakers arrives together.

#### How to find a bad loudspeaker

1. Play a programme.
2. Push MUTE on all outputs but one.
3. Listen, then push MUTE again to move to the next output.

**Result:** You hear one loudspeaker at a time.

#### If something is wrong

| What you see or hear | Why | What to do |
|---|---|---|
| The name of the output is dark. | The FORMAT of the M419 does not have this output. | Push a FORMAT with this output on the M419. |
| The name is red and there is no sound. | MUTE is in. | Push MUTE until its light goes out. |
| The name is green, but the bar does not move. | The channel has no sound now. | Step PINK NOISE of the M419 to this output for a test. |

#### Good to know

- TRIM and DELAY work on one output only, also when the output is part of a pair.
<!-- /made:manual -->

## Front

<!-- made:front -->
<img src="docs/front.png" alt="The front of the M419 Cinema Processor" height="420">
<img src="docs/front-m419-l-r.png" alt="The front of the M419 Cinema Processor Outputs" height="420">
<!-- /made:front -->

## In its bucket

<!-- made:bucket -->
<img src="docs/bucket.png" alt="The whole bucket: CINEMA in the XTM" width="100%">
<!-- /made:bucket -->

## Its board

<!-- made:board -->
Hold the model number M419 for 0.6 s: the board opens.

<img src="docs/pcb.png" alt="The board: IN, GUIDE, CIRCUIT, SETTINGS, OUT" width="100%">
<!-- /made:board -->

## How to use

<!-- made:use -->
Open the XTM at [#cinema](https://xtm.wbsps.ca/#cinema). The [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap) must run on the same computer.

**M419 Cinema Processor**

1. PICK the source at INPUT.
2. PICK the loudspeakers of the room at FORMAT.
3. PUSH STEERED when the source is stereo.
4. PUSH THROUGH when the source is already surround.
5. TURN DELAY to make the surrounds late.
6. WATCH the lamps show where the sound is.

**M419 Cinema Processor Outputs**

1. TURN TRIM to match the other loudspeakers.
2. TURN DELAY to make a near loudspeaker late.
3. PUSH MUTE to silence one output.
4. WATCH the bars move with the sound.
<!-- /made:use -->

- **An old stereo surround mix:** STEERED, and the FORMAT of the room. Speech goes to C, effects to the surrounds.
- **A mix that is already 5.1 or more:** THROUGH. The FORMAT folds it down, or shares it out, to the loudspeakers you have.
- **To align a room:** PINK NOISE on CYCLE goes round the loudspeakers. Set TRIM until they are equally loud and DELAY
  until near and far arrive together. Then set the B-chain on the M419B.

With no INPUT the output carries silence, or the pink noise, and stays on the house clock. After a restart of the Tap
the pink noise is always off.

## Controls

| Control | Range | What it does |
|---------|-------|--------------|
| INPUT | any MXL flow | 2 channels: Lt / Rt; 6 / 8 / 10 / 12 / 13: a 5.1 / 7.1 / 5.1.4 / 7.1.4 / 7.2.4 (THROUGH); 1: mono into C |
| MODE | PASSIVE · STEERED · THROUGH | PASSIVE: L = Lt, R = Rt, C = their sum, S = their difference; STEERED: what leaks is cancelled, each source in its own channel; THROUGH: a multichannel input passes, fitted to the FORMAT |
| FORMAT | 5.1 · 7.1 · 5.1.4 · 7.1.4 · 7.2.4 | the room's loudspeakers: which outputs play |
| SURROUND DELAY | 0 … 30 ms | Ls / Rs late (15 to start), so the front stays in front |
| PINK NOISE | OFF, L … RTR, CYCLE | on one output, or round the FORMAT's outputs (4 s each) |
| NOISE LEVEL | −60 … 0 dBFS RMS | the noise's level |
| B-CHAIN | 31 third-octave bands, ±12 dB | per output, on the [M419B B-Chain EQ](https://github.com/WardBeckSystems/M419B-B-Chain-EQ.WBSps.ca) beside it (crate `wbs-bchain`) |
| DELAY | 0 … 50 ms | per output: the room's alignment |
| TRIM, MUTE | −40 … +12 dB | per output (the API and the parameter name the TRIM `level`) |

The four steering lamps (L R C S) show where the decoder hears the sound.

The face: the M419 (two units: INPUT, MODE and the steering lamps, FORMAT, SURROUND DELAY, the PINK NOISE ring and
its big LEVEL knob), then the outputs in pairs, one unit each (L R · C · LFE1 LFE2 · Lss Rss · Lrs Rrs · Ltf Rtf ·
Ltr Rtr: the pair's bars, each output's TRIM, DELAY, noise lamp and MUTE; dim when the FORMAT lacks it). The second
bucket holds the three M419Bs (FRONT, SURROUND, HEIGHTS).

## Ins and outs

<!-- made:io -->
| Module |  | Flow | Channels | Rate |
|---|---|---|---|---|
| M419 | in | the MXL flow that you pick | 13 | – |
| M419 | out | `wbs-cinema-out` | 13 | – |

Control by a protocol: each line of [Parameters](#parameters) has the same path in NMOS IS-12, NMOS IS-07 (a tally), Ember+ and SMPTE ST 2138. By RPC, `cinema/surround` is `GetCinemaSurround` and `SetCinemaSurround`; by OSC, the address `/cinema/surround`.
<!-- /made:io -->

## API

<!-- made:api -->
The Tap answers on `http://localhost:8467`. The answers below are from a Tap with no settings, cut where "…" stands. Send a body with `curl -s localhost:8467/<route> -d '<body>'`.

**`GET /api/cinema`**

```json
{
  "input": { "flow": "", "label": "", "channels": 0, "dbfs": -120 },
  "output": {
    "flow": "wbs-cinema-out",
    "channels": 13,
    "names": ["L", "R", "… 11 more"],
    "dbfs": [-120, -120, "… 11 more"],
    "played": [true, true, "… 11 more"]
  },
  "mode": "steered",
  "format": "5.1",
  "formats": ["5.1", "7.1", "… 3 more"],
  "surround_ms": 15,
  "noise": "off",
  "noise_db": -20,
  "eq": {
    "L": [0, 0, "… 29 more"],
    "R": [0, 0, "… 29 more"],
    "C": [0, 0, "… 29 more"],
    "LFE1": [0, 0, "… 29 more"],
    "LSS": [0, 0, "… 29 more"],
    "RSS": [0, 0, "… 29 more"],
    "LRS": [0, 0, "… 29 more"],
    "RRS": [0, 0, "… 29 more"],
    "…": "5 more keys"
  },
  "level_db": [0, 0, "… 11 more"],
  "delay_ms": [0, 0, "… 11 more"],
  "mute": [false, false, "… 11 more"],
  "steer": [0, 0, 0, 0],
  "bands": [20, 25, "… 29 more"],
  "…": "1 more key"
}
```

**`POST /api/cinema`**. The answer is the new state, as `GET` gives it.

```jsonc
{"flow":"wbs-flow-ref-tone"}
{"mode":"steered"}
```
<!-- /made:api -->

### POST fields

Send one or more of these fields. The Tap examines the full body first. A bad field changes nothing.

| Field | Value |
|---|---|
| `flow` | an MXL (Media eXchange Layer) flow identifier; `""` for no input |
| `mode` | `passive`, `steered`, `through` |
| `format` | `5.1`, `7.1`, `5.1.4`, `7.1.4`, `7.2.4` |
| `surround_ms` | 0 … 30 |
| `noise` | `off`, `cycle`, or an output name (for example `LFE1`) |
| `noise_db` | −60 … 0 |
| `eq` | `{output: [31 values in dB]}` or `{output: {band 1 … 31: dB}}`, ±12 dB |
| `level_db` | `{output: dB}`, −40 … 12 (the TRIM knobs) |
| `delay_ms` | `{output: milliseconds}`, 0 … 50 |
| `mute` | `{output: true or false}` |
| `flat` | an output name or `all`: sets its B-chain to 0 dB |

The Tap saves the settings in `cinema.json` beside its log.

## Parameters

<!-- made:params -->
<details>
<summary><code>cinema</code>: 42 kinds of parameter</summary>

| Path | Label | Kind | Range | Unit | Step |  |
|---|---|---|---|---|---|---|
| `cinema/input` | M419 · INPUT | text | – | – | – | get, set |
| `cinema/mode` | M419 · MODE | enum | passive, steered, through | – | – | get, set |
| `cinema/surround` | M419 · SURROUND DELAY | number | 0 … 30 | ms | 0.5 | get, set |
| `cinema/format` | M419 · FORMAT | enum | 5.1, 7.1, 5.1.4, 7.1.4, 7.2.4 | – | – | get, set |
| `cinema/noise` | M419 · PINK NOISE | enum | off, L, R, C, LFE1, LSS, RSS, LRS … (15) | – | – | get, set |
| `cinema/noise_level` | M419 · NOISE LEVEL | number | −60 … 0 | dBFS | 0.5 | get, set |
| `cinema/l/level` | M419 L · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/l/delay` | M419 L · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/l/mute` | M419 L · MUTE | bool | true, false | – | – | get, set |
| `cinema/r/level` | M419 R · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/r/delay` | M419 R · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/r/mute` | M419 R · MUTE | bool | true, false | – | – | get, set |
| `cinema/c/level` | M419 C · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/c/delay` | M419 C · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/c/mute` | M419 C · MUTE | bool | true, false | – | – | get, set |
| `cinema/lfe<n>/level`, n = 1, 2 | M419 LFE1 · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/lfe<n>/delay`, n = 1, 2 | M419 LFE1 · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/lfe<n>/mute`, n = 1, 2 | M419 LFE1 · MUTE | bool | true, false | – | – | get, set |
| `cinema/lss/level` | M419 LSS · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/lss/delay` | M419 LSS · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/lss/mute` | M419 LSS · MUTE | bool | true, false | – | – | get, set |
| `cinema/rss/level` | M419 RSS · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/rss/delay` | M419 RSS · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/rss/mute` | M419 RSS · MUTE | bool | true, false | – | – | get, set |
| `cinema/lrs/level` | M419 LRS · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/lrs/delay` | M419 LRS · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/lrs/mute` | M419 LRS · MUTE | bool | true, false | – | – | get, set |
| `cinema/rrs/level` | M419 RRS · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/rrs/delay` | M419 RRS · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/rrs/mute` | M419 RRS · MUTE | bool | true, false | – | – | get, set |
| `cinema/ltf/level` | M419 LTF · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/ltf/delay` | M419 LTF · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/ltf/mute` | M419 LTF · MUTE | bool | true, false | – | – | get, set |
| `cinema/rtf/level` | M419 RTF · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/rtf/delay` | M419 RTF · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/rtf/mute` | M419 RTF · MUTE | bool | true, false | – | – | get, set |
| `cinema/ltr/level` | M419 LTR · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/ltr/delay` | M419 LTR · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/ltr/mute` | M419 LTR · MUTE | bool | true, false | – | – | get, set |
| `cinema/rtr/level` | M419 RTR · LEVEL | number | −40 … 12 | dB | 0.5 | get, set |
| `cinema/rtr/delay` | M419 RTR · DELAY | number | 0 … 50 | ms | 0.1 | get, set |
| `cinema/rtr/mute` | M419 RTR · MUTE | bool | true, false | – | – | get, set |

</details>

All of them, with their values now: `GET /api/params`.
<!-- /made:params -->

## Hooks and handles

<!-- made:hooks -->
### DSP and engine

Crate [`wbs-cinema`](https://github.com/WardBeckSystems/M419-Cinema-Processor.WBSps.ca/tree/main/rust/src)

<details>
<summary>33 public items</summary>

| Public item | What it does |
|---|---|
| `const CHANNEL_COUNT: usize = 13` (`decoder`) | The number of outputs. |
| `const CHANNELS: [&str; CHANNEL_COUNT] = ["L", "R", "C", "LFE1", "LSS", "RSS" …` (`decoder`) | The thirteen outputs, in the order of the flow. |
| `const MAXIMUM_SURROUND_DELAY_MILLISECONDS: f64 = 30.0` (`decoder`) | The longest surround delay, milliseconds. |
| `const MAXIMUM_OUTPUT_DELAY_MILLISECONDS: f64 = 50.0` (`decoder`) | The longest output DELAY, milliseconds. |
| `fn channel_of(name: &str) -> Option<usize>` (`decoder`) | Gives the output index of a name (any case; the 5.1 names LFE, LS, RS too). |
| `enum Format` (`decoder`) | The loudspeaker layouts. |
| `const ALL: [Format; 5] = [Format::F51, Format::F71, Format::F514, Format::F714 …` (`decoder`, `Format`) | All, smallest first. |
| `fn word(self) -> &'static str` (`decoder`, `Format`) | The word of the API. |
| `fn from_word(word: &str) -> Option<Format>` (`decoder`, `Format`) | Reads a word. |
| `fn rears(self) -> bool` (`decoder`, `Format`) | True when the layout has rear surrounds. |
| `fn heights(self) -> bool` (`decoder`, `Format`) | True when the layout has the four heights. |
| `fn lfe2(self) -> bool` (`decoder`, `Format`) | True when the layout has the second LFE. |
| `fn has(self, output: usize) -> bool` (`decoder`, `Format`) | True when output `output` plays in this layout. |
| `fn of_width(channel_count: usize) -> Option<Format>` (`decoder`, `Format`) | The layout of a THROUGH input of `channel_count` channels (6, 8, 10, 12, 13). |
| `fn fit(outputs: &mut [f64; CHANNEL_COUNT], from: Format, to: Format)` (`decoder`) | Fits `outputs` (laid out as `from`) to the layout `to`: the folds down, then the shares up. |
| `enum Mode` (`decoder`) | How the input becomes the room's layout. |
| `fn word(self) -> &'static str` (`decoder`, `Mode`) | The word of the API. |
| `fn from_word(word: &str) -> Option<Mode>` (`decoder`, `Mode`) | Reads a word. |
| `enum Noise` (`decoder`) | The pink noise: off, on one output, or stepping round the outputs the FORMAT plays (each NOISE_STEP_S). |
| `const NOISE_STEP_SECONDS: f64 = 4.0` (`decoder`) | How long the cycling noise stays on each output, s. |
| `struct Settings` (`decoder`) | The settings of the processor. |
| `struct Cinema` (`decoder`) | The processor: the settings, the filters, the surround line, the output lines and the steering state. |
| `fn new(settings: Settings, rate: u32) -> Cinema` (`decoder`, `Cinema`) | Makes a processor with `settings` at `rate`. |
| `fn apply(&mut self)` (`decoder`, `Cinema`) | Takes new settings into the B-chain. |
| `fn equaliser_decibels(&self, output: usize, frequency_hertz: f64) -> f64` (`decoder`, `Cinema`) | Gives the B-chain's response of output `output` at `frequency_hertz`, decibels. |
| `fn process(&mut self, rate: u32, input: &[Vec<f64>], frame_count: usize, out: &mut [Vec<f64>; CHANNEL_COUNT])` (`decoder`, `Cinema`) | Processes one block: `input` planar (2 channels: Left total Right total; 1: mono into C; 6 / 8 / 10 / 12 / 13: a 5.1 … 7.2.4 for THROUGH), `out` thirteen … |
| `fn plug()` | Registers the plugin, its signal path and its parameters, and starts the processor 3 s later (the MXL engine up). |
| `const OUT_FLOW: &str = "wbs-cinema-out"` | The output flow. |
| `const RATE: u32 = 48000` | The rate the processor runs at. |
| `fn status() -> Value` | Gives the body of GET /api/cinema. |
| `fn devices() -> Vec<wbs_plugin::Device>` | Gives the devices: the input and the 13-channel output (the FORMAT's outputs play). |
| `fn post(body: &Map<String, Value>) -> Result<Value, String>` | POST /api/cinema: applies the change, saves and gives the status. |
| `fn start()` | Starts the processor once: restores cinema.json, starts the worker. |

</details>

### Face

| Export | File | What it is |
|---|---|---|
| `const CHANNELS` | [web/cinema.ts](web/cinema.ts) | The thirteen outputs, in the order of the flow (rust/src/decoder.rs CHANNELS): the first 6 a 5.1, the first 8 a 7.1, the first 12 a 7.1.4, LFE2 last. |
| `const CHANNEL_COUNT` | [web/cinema.ts](web/cinema.ts) | The number of outputs. |
| `const PAIRS` | [web/cinema.ts](web/cinema.ts) | The output modules, in the room's order, in pairs as the meters are (meters in pairs). |
| `const channelIndex` | [web/cinema.ts](web/cinema.ts) | The index of output `name` in the flow. |
| `const FORMATS` | [web/cinema.ts](web/cinema.ts) | The room layouts (rust Format), smallest first. |
| `const plays` | [web/cinema.ts](web/cinema.ts) | True when layout `format` plays output `outputName`. |
| `const BANDS` | [web/cinema.ts](web/cinema.ts) | The B-chain's bands, gain range, the surround delay's top, the output delay's top. |
| `const CENTRES` | [web/cinema.ts](web/cinema.ts) | The third-octave centres (the Tap sends them too). |
| `const fresh` | [web/cinema.ts](web/cinema.ts) | Gives the bucket before the first reply. |
| `const cinema` | [web/cinema.ts](web/cinema.ts) | The one client of the CINEMA bucket. |
| `class CinemaView` | [web/index.ts](web/index.ts) | The CINEMA bucket view. |

`data-*` handles (the code looks for them): `data-cin-bar`, `data-cin-bars`, `data-cin-format`, `data-cin-in`, `data-cin-knob`, `data-cin-mode`, `data-cin-mute`, `data-cin-noise`, `data-ir-mod`, `data-step`.

`data-*` marks (the face writes them; the XTM's shell or CSS reads them): `data-meter-ch`, `data-rack-units`, `data-title`, `data-turns`.
<!-- /made:hooks -->

## Build with it

<!-- made:build -->
The crate `wbs-cinema` is a member of the workspace of the [Ward-Beck Audio Tap](https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap), where this repo is `modules/Cinema-Processor.WBSps.ca`. It builds there, not alone. Another crate of the workspace uses it with:

```toml
[dependencies]
wbs-cinema = { path = "../../Cinema-Processor.WBSps.ca/rust" }
```

The example [rust/examples/use_it.rs](rust/examples/use_it.rs):

```rust
//! A centre voice in a Left total / Right total pair comes out of C alone. Run: `cargo run -p wbs-cinema --example use_it`.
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
```

Build and test:

```sh
git clone --recurse-submodules https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap && cd Ward-Beck-Audio-Tap
cargo test -p wbs-cinema
cargo run -p wbs-cinema --example use_it

# the face, in the XTM
git clone --recurse-submodules https://github.com/WardBeckSystems/XTM.WBSps.ca && cd XTM.WBSps.ca
npm install && npx vite
```
<!-- /made:build -->

## Reuse it

<!-- made:reuse -->
- **As a Tap plugin**: `wbs-cinema` plugs into the Audio Tap. Put it in the dependencies of `host/`; the host finds its `plug()`. Leave it out, and the Tap runs without it.
- **As a face**: the XTM mounts this repo as `Cinema-Processor.WBSps.ca/`. The face imports the parts that it shares (the module shell, the dot screens) from the `src/` of the XTM, so it runs inside the XTM or a page with that folder. The XTM uses it so (`src/views/cinema-view.ts`):

  ```ts
  import { CinemaView, cinema, plays, BANDS, type RackPart } from '../../Cinema-Processor.WBSps.ca/web';
  ```
- **Licence**: Apache 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)). Keep the notices. Ward-Beck Systems is a trademark; the licence does not cover the name.
<!-- /made:reuse -->

- **In a Rust program:** `Cinema` in the crate `wbs-cinema` is the whole signal path with no Tap and no thread: `new`,
  change `settings`, `apply`, then `process` block by block. See [rust/examples/use_it.rs](rust/examples/use_it.rs).
- **In the Tap:** `plug()` registers the processor; it reads any MXL flow and writes `wbs-cinema-out`.
- **In a page:** `CinemaView` in [web/index.ts](web/index.ts) draws the bucket; other modules join it as a `RackPart`.

## Test

<!-- made:test -->
The tests and the procedure by hand: [TEST.md](TEST.md). From the XTM's folder:

```sh
node tools/module-test.mjs Cinema-Processor.WBSps.ca
```
<!-- /made:test -->

## Where the 7.2.4 goes: around the RX lines

The owner's decision of 2026-12-14 ([XTM.WBSps.ca#148](https://github.com/WardBeckSystems/XTM.WBSps.ca/issues/148)):
the 7.2.4 goes **around** the RX lines, not through a 13-channel AMS-81. An RX line's AMS-81 has 8 strips, so
channels 9 to 13 (the four heights and LFE2) would drop on it.

```
                                                     ┌────────────────────────────┐
                                                     │ RX 1 … 16 · AMS-81 (8 ch)  │  (not through)
                                                     └────────────────────────────┘
INPUT ──► M419 ──► wbs-cinema-out (13 ch) ──┐
                                            └──── around, under the RX lines ────► its own AES67 transmitter,
                                                                                    13 ch at 125 µs ──► DISTRIBUTION DA
```

- The Tap's receivers refuse it (`wbs-receivers` `AROUND_RX`): `POST /api/receiver {kind: "mxl", ref:
  "wbs-cinema-out"}` answers with the reason. The XTM's RX pickers do not list it (WebRouter `AROUND_RX`).
- It leaves whole on its own AES67 transmitter (`wbs-aes67` `on_demand`), which a DA of the DISTRIBUTION bucket can
  give eight more names; any reader of the MXL flow takes it too.
- The M419's own bars (one per output, in pairs) meter it.
- The SCHEMATIC's SIGNAL FLOW sheet draws it so: the M419, its wire around the RX LINES block, to the 7.2.4 OUT.

## How it works

`rust/src/decoder.rs`: the matrix Lt = L + 0.707 C + 0.707 S, Rt = R + 0.707 C − 0.707 S, decoded passively, then
steered from the envelopes of Lt, Rt, their sum and their difference (two dominances, four steering gains). Ls and Rs
from S (−3 dB each), delayed and low passed at 7 kHz, shared with equal power by the side's surround outputs of the
FORMAT (side, rear, top front, top rear); the LFE from the sum low passed at 120 Hz (4th order), on LFE2 too in 7.2.4.

THROUGH fits the input's layout to the FORMAT. Down: absent heights fold into the bed (top front into L / R, top rear
into the rears, or the sides without rears, each −3 dB); absent rears into the sides (−3 dB); an absent LFE2 into
LFE1 (−3 dB). Up: sides without rears are shared with the rears (−3 dB each); one LFE feeds both subwoofers; no
heights are made up from a bed. Then each output's B-chain (bells from Ward-Beck-Plugin-Core's filter-design, the
M402G's bands), DELAY, LEVEL and MUTE.

## Layout

- `rust/`: the Tap plugin, crate `wbs-cinema` (in the Audio Tap's workspace; its own process `cinema`):
  `GET` / `POST /api/cinema`, the output flow `wbs-cinema-out` (13 channels), the settings in `cinema.json`.
- `web/`: the face (index.ts, cinema.ts, cinema.css), for the XTM.
- [TEST.md](TEST.md), [test/module-test.json](test/module-test.json): the tests.

## Install

The Audio Tap contains the plugin of this module. The XTM contains the face. You do not install the module alone.

```sh
git clone --recursive https://github.com/WardBeckSystems/Ward-Beck-Audio-Tap.git
bash Ward-Beck-Audio-Tap/linux/install.sh
```

The installer asks for a profile and shows each change before it starts.

## MIDI (Musical Instrument Digital Interface) 2.0

The draft profile is in [midi/README.md](midi/README.md) and [midi/profile.json](midi/profile.json).
`midi2_profiles.py` writes these files. Do not edit them.

## Test this repository alone

A clone of this repository is enough: the shared crates come from git. On Linux, first install `libasound2-dev libudev-dev pkg-config`.

```sh
cargo test --locked --manifest-path rust/Cargo.toml
```

## Licence

Apache License 2.0. Copyright (c) 2016 Tony Kuzub, contributor and maintainer. Ward-Beck Systems is a trademark.
