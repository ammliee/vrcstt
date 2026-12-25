# VRCSTT

VRCSTT turns microphone audio into live captions in VRChat's chatbox over OSC. Speech recognition runs locally with [tinyasr](https://github.com/dkaraush/tinyasr). English, Russian and Ukrainian work offline from the first launch.

## Quick start

1. Enable **OSC** in VRChat's Action Menu.
2. Run `vrcstt.exe` from a writable folder. The mic starts off. Click the gear to change the default microphone or spoken language.
3. Press **F8** or click **Start captions**. A rising tone means the mic is open. Press **F8** again to stop. A falling tone means captions stopped or failed to start.

**Muting yourself in VRChat does not stop captions.** Use VRCSTT's shortcut or **Stop captions** to stop transcribing.

## Settings

Click the gear to open settings. Stop captions before changing the microphone, language or OSC target.

- **Activation** defaults to **Auto**, which uses Silero voice detection. If background noise triggers captions, choose **Manual** and drag the threshold above the idle mic level but below your speaking level. The white mark on the meter shows the threshold.
- **Shortcut** works while another app has focus. Enter a combination like `Ctrl+Shift+M` and click **Apply**.
- **OSC target** defaults to `127.0.0.1:9000` for VRChat on the same PC. Remote targets receive unencrypted captions over UDP. If the preview works but the chatbox stays empty, check the target and [VRChat's OSC Debug panel](https://docs.vrchat.com/docs/osc-debugging).

## Live captions

VRCSTT sends the latest text at most once per second. Words can change as tinyasr hears more of the sentence. When a caption reaches the [chatbox limit](https://docs.vrchat.com/docs/osc-as-input-controller#chatbox), older words scroll out to make room. After a pause of at least four seconds, the next words start a fresh caption.

## Models and local data

The executable includes Silero voice detection and a shared speech model for English, Russian and Ukrainian. Other models download from [tinyasr's main branch](https://github.com/dkaraush/tinyasr/tree/main/models) on first use. To refresh a downloaded model, close VRCSTT and remove its file from `vrcstt-data/models`.

VRCSTT saves settings on exit. To keep your settings and downloaded models when moving the app, copy the `vrcstt-data` folder alongside `vrcstt.exe`. VRCSTT saves no recordings or transcripts.
