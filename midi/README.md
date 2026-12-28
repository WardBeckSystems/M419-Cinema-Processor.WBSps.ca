# MIDI 2.0 profile: Cinema-Processor.WBSps.ca

Draft, under the development manufacturer identifier 7D. Written by `tools/midi2_profiles.py`; do not edit by hand.

## Profile messages (universal System Exclusive sub-ID 2)

| Sub-ID | Message |
|---|---|
| `20` | Profile Inquiry |
| `21` | Reply to Profile Inquiry |
| `22` | Set Profile On |
| `23` | Set Profile Off |
| `24` | Profile Enabled Report |
| `25` | Profile Disabled Report |

## cinema (bucket MONITORING, 9)

Profile `7D 00 00 09 01`. Resources: ResourceList, DeviceInfo, State, X-Blocks.

Blocks and connections: [BLOCKS.md](../BLOCKS.md).

| Parameter | Kind |
|---|---|
| `cinema/c/delay` | number |
| `cinema/c/level` | number |
| `cinema/c/mute` | bool |
| `cinema/format` | enum |
| `cinema/input` | text |
| `cinema/l/delay` | number |
| `cinema/l/level` | number |
| `cinema/l/mute` | bool |
| `cinema/lfe1/delay` | number |
| `cinema/lfe1/level` | number |
| `cinema/lfe1/mute` | bool |
| `cinema/lfe2/delay` | number |
| `cinema/lfe2/level` | number |
| `cinema/lfe2/mute` | bool |
| `cinema/lrs/delay` | number |
| `cinema/lrs/level` | number |
| `cinema/lrs/mute` | bool |
| `cinema/lss/delay` | number |
| `cinema/lss/level` | number |
| `cinema/lss/mute` | bool |
| `cinema/ltf/delay` | number |
| `cinema/ltf/level` | number |
| `cinema/ltf/mute` | bool |
| `cinema/ltr/delay` | number |
| `cinema/ltr/level` | number |
| `cinema/ltr/mute` | bool |
| `cinema/mode` | enum |
| `cinema/noise` | enum |
| `cinema/noise_level` | number |
| `cinema/r/delay` | number |
| `cinema/r/level` | number |
| `cinema/r/mute` | bool |
| `cinema/rrs/delay` | number |
| `cinema/rrs/level` | number |
| `cinema/rrs/mute` | bool |
| `cinema/rss/delay` | number |
| `cinema/rss/level` | number |
| `cinema/rss/mute` | bool |
| `cinema/rtf/delay` | number |
| `cinema/rtf/level` | number |
| `cinema/rtf/mute` | bool |
| `cinema/rtr/delay` | number |
| `cinema/rtr/level` | number |
| `cinema/rtr/mute` | bool |
| `cinema/surround` | number |
