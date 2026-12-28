# Block diagrams: Cinema-Processor.WBSps.ca

Written from `blocks.json` by `tools/block_diagrams.py`; do not edit by hand. Solid lines: audio or data. Dotted lines: side chain or control.

## M419 Cinema Processor

Read from: [rust/src/decoder.rs](rust/src/decoder.rs), [rust/src/worker.rs](rust/src/worker.rs), [rust/src/lib.rs](rust/src/lib.rs), [rust/src/plugin.rs](rust/src/plugin.rs)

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

| Block | Role | What it does | Parameters |
|---|---|---|---|
| INPUT | input | One flow at 48 kHz: 2 channels Lt Rt, 1 mono, or 6/8/10/12/13 for THROUGH; no flow: media clock paces | `cinema/input` |
| INPUT PEAK | meter | Peak of each input block, dBFS | – |
| MODE | switch | passive, steered or through; THROUGH with fewer than 6 channels runs steered | `cinema/mode` |
| THROUGH FIT | processor | Puts the wide input on its outputs, folds down or shares up to the FORMAT at -3 dB | – |
| PASSIVE MATRIX | processor | M = (Lt+Rt)/2, D = (Lt-Rt)/2; L = Lt, R = Rt, C = 1.414 M, S = 1.414 D | – |
| ENVELOPES | detector | Rectified one-pole followers, 20 ms, of Lt, Rt, M and D | – |
| STEERING GAINS | control | Balances lr and cs give four gains 0 to 1 that cancel what leaks into neighbours | – |
| SURROUND DELAY | delay | Delays S by 0 to 30 ms | `cinema/surround` |
| SURROUND LOW PASS | filter | Butterworth 2nd order low pass at 7 kHz | – |
| SURROUND SHARE | gain | S x 0.707 / sqrt(m) to each of the m surround outputs a side of the FORMAT | – |
| LFE LOW PASS | filter | Linkwitz-Riley 4th order low pass at 120 Hz of M; copied to LFE2 in 7.2.4 | – |
| 13 OUTPUTS | mixer | L, R, C, LFE and surrounds placed on the 13 outputs | – |
| PINK NOISE | generator | Xorshift white through the pink filter, unit RMS, at -60 to 0 dB | `cinema/noise_level` |
| NOISE SWITCH | switch | off, one output, or cycle (4 s on each output of the FORMAT); all other outputs silent | `cinema/noise` |
| OUTPUT DELAY | delay | Ring per output, 0 to 50 ms, after the B-chain | `cinema/l/delay` `cinema/r/delay` `cinema/c/delay` `cinema/lfe1/delay` `cinema/lss/delay` `cinema/rss/delay` `cinema/lrs/delay` `cinema/rrs/delay` `cinema/ltf/delay` `cinema/rtf/delay` `cinema/ltr/delay` `cinema/rtr/delay` `cinema/lfe2/delay` |
| LEVEL MUTE FORMAT | gain | -40 to +12 dB; zero when muted or the output is not in FORMAT 5.1 to 7.2.4 | `cinema/l/level` `cinema/l/mute` `cinema/r/level` `cinema/r/mute` `cinema/c/level` `cinema/c/mute` `cinema/lfe1/level` `cinema/lfe1/mute` `cinema/lss/level` `cinema/lss/mute` `cinema/rss/level` `cinema/rss/mute` `cinema/lrs/level` `cinema/lrs/mute` `cinema/rrs/level` `cinema/rrs/mute` `cinema/ltf/level` `cinema/ltf/mute` `cinema/rtf/level` `cinema/rtf/mute` `cinema/ltr/level` `cinema/ltr/mute` `cinema/rtr/level` `cinema/rtr/mute` `cinema/lfe2/level` `cinema/lfe2/mute` `cinema/format` |
| OUTPUT PEAKS | meter | Peak of each of the 13 outputs per block | – |
| CINEMA OUTPUT | output | 13 channel flow wbs-cinema-out, 48 kHz | – |
