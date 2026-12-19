# Aurisphere

Headphone virtual surround for Linux. Aurisphere adds a **7.1.4 (or 7.1 / 5.1) virtual sound card** to PipeWire. Games, films and music that output surround audio play into it, and Aurisphere renders every speaker channel to binaural stereo with head-related transfer functions (HRTFs), so your headphones sound like a speaker system around and above you, in the spirit of Dolby Atmos for Headphones.

Built for one desktop: Debian 13 (Trixie), KDE Plasma, PipeWire + WirePlumber.

> Aurisphere virtualises **channel beds** (up to 7.1.4). It does not decode Dolby Atmos object metadata (TrueHD / E-AC-3 JOC), which needs Dolby's proprietary decoder.

## How it works

```
apps ──7.1.4──▶ [Aurisphere sink] ──▶ HRTF convolution per speaker ──▶ stereo ──▶ headphones
                 (PipeWire node)        (aurisphere-core, sofar)          (playback stream)
```

| Crate | What it does |
|---|---|
| `aurisphere-core` | Speaker layouts, SOFA HRTF loading, partitioned FFT convolution (`sofar`). No audio server code, fully unit tested. |
| `aurisphere-pipewire` | The virtual sink node and the playback stream, joined by a lock-free ring buffer. |
| `aurisphere` | The command-line tool. |

## Build on Debian Trixie

```bash
sudo apt install build-essential pkg-config clang libpipewire-0.3-dev libspa-0.2-dev
# Install Rust with rustup (https://rustup.rs): Trixie's packaged rustc 1.85 is too old, 1.88+ is needed.
cargo build --release
```

## Get an HRTF

Aurisphere needs a `.sofa` file. Good free choices:

- **MIT KEMAR** (small, neutral): `curl -LO https://raw.githubusercontent.com/hoene/libmysofa/main/share/MIT_KEMAR_normal_pinna.sofa`
- **SADIE II** (University of York; high quality, several heads, 48 kHz)
- **ARI / CIPIC / LISTEN** databases on https://www.sofaconventions.org

HRTFs are personal: try several and keep the one where front/back and height are clearest for you.

## Use

Try it offline first, on any multichannel WAV file:

```bash
target/release/aurisphere render --sofa MIT_KEMAR_normal_pinna.sofa --layout 7.1 movie-7.1.wav binaural.wav
```

Run the live virtual sink:

```bash
# Find your headphones' node name
pw-cli ls Node | grep -E 'node.name|node.description'

target/release/aurisphere sink --sofa MIT_KEMAR_normal_pinna.sofa --layout 7.1.4 \
    --target alsa_output.usb-YourHeadphones.analog-stereo
```

Then pick **Aurisphere 7.1.4 (headphones)** in the KDE volume applet (or `wpctl set-default`). Always pass `--target` when Aurisphere is the default output; otherwise its own output could be routed back into it.

## Status and roadmap

- [x] Core renderer with unit tests, offline WAV rendering
- [x] PipeWire virtual sink (first version, not yet tested on real hardware)
- [ ] systemd user service so the sink starts with the session
- [ ] Config file (HRTF, layout, target, gain) in `~/.config/aurisphere/`
- [ ] Room reverb / distance cues, headphone EQ
- [ ] Head tracking (filter crossfades via `sofar`'s real-time publisher)
- [ ] Plasma system tray toggle

## Development

Coding rules live in [`CLAUDE.md`](CLAUDE.md). Every change must pass:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```
