# VRCSTT

Run **vrcstt.exe** from a writable folder. It starts with the microphone off. English, Russian and Ukrainian share a built-in speech model. These languages and voice detection work offline on first launch. Settings and any additional models live in `vrcstt-data` next to the executable.

1. In VRChat, open the Action Menu and enable **OSC**. Leave the target at `127.0.0.1:9000` unless you changed VRChat's input port or use another machine. A remote target receives your captions in plain text over UDP.
2. Click the gear to select the microphone and spoken language. Stop captions before changing the microphone, language or OSC target. Other speech models download from [tinyasr](https://github.com/dkaraush/tinyasr/tree/main/models) on first use. To refresh a downloaded model, close the app and remove its file from `vrcstt-data/models`. Recognition runs locally.
3. Click **Start captions** or press **F8**. The rising cue means the mic is open. A falling cue means transcription stopped or failed to start. To change the shortcut, type a combination such as `Ctrl+Shift+M` and click **Apply**. This toggle controls VRCSTT independently of VRChat's voice mute.
4. Leave **Activation** on **Auto** for Silero voice detection. For an additional volume gate, click **Manual** and drag the slider to a level above the idle mic reading and below your speaking level. The white mark on the meter shows the threshold. The gate stays open for 400 ms after volume drops.

Live words can change as tinyasr hears more context. The app sends the latest caption at most once per second, retaining the newest words within [VRChat's chatbox limit](https://docs.vrchat.com/docs/osc-as-input-controller#chatbox). A four-second pause starts a fresh caption.

The app saves settings on normal exit. It does not save recordings or transcripts. For connection checks, use [VRChat OSC Debug](https://docs.vrchat.com/docs/osc-debugging). UDP does not confirm delivery.

## Build

The project pins Rust 1.100.0 through rustup. The Windows build uses MSVC and the Windows SDK, including `fxc.exe` for GPUI's shaders. Run `cargo build --release --locked` and `cargo test --release --locked`. The output is in `target/release`. Use release mode for real-time inference.

A clean build downloads the English speech model and Silero VAD from tinyasr’s `main` branch over HTTPS and embeds both compressed files. Incremental builds reuse them. Model downloads have no pinned checksum.

The interface uses [GPUI Kit](https://gpui-kit.com) with GPUI's Direct3D 11 renderer on Windows. The microphone and language menus support search. Only Windows x64 was built here. Other targets may require platform development packages and global shortcuts depend on the desktop session.

Tinyasr and its speech models are GPL-3.0-or-later. See [the license](TINYASR-LICENSE.txt) and [upstream attribution](https://github.com/dkaraush/tinyasr#license), including Silero VAD. Keep the license and corresponding source requirements in mind if redistributing.
