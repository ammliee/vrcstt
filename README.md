# VRCSTT

VRCSTT turns microphone audio into live captions in VRChat's chatbox over OSC. Speech recognition runs locally with [tinyasr](https://github.com/dkaraush/tinyasr). English, Russian and Ukrainian work offline from the first launch.

## Quick start

Download the [release](https://github.com/ammliee/vrcstt/releases) for your platform. Run the Windows x64 executable, extract and run `vrcstt` on Linux x64, or unzip and open `VRCSTT.app` on Apple Silicon.

1. Enable **OSC** in VRChat's Action Menu.
2. VRCSTT starts with the mic off. Click the gear to change the default microphone or spoken language.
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

The executable includes Silero voice detection and a shared speech model for English, Russian and Ukrainian. Other models download from [tinyasr's main branch](https://github.com/dkaraush/tinyasr/tree/main/models) on first use. To refresh a downloaded model, close VRCSTT and remove its file from the `models` subfolder in the app's data folder.

VRCSTT saves settings on exit and keeps no recordings or transcripts. On Windows and Linux, use a writable folder and keep `vrcstt-data` next to the executable. On macOS, settings and downloaded models live in `~/Library/Application Support/VRCSTT`.

## Releases

Publishing a GitHub Release or prerelease builds and tests its tag on Windows, Linux and macOS. Once all three pass, the workflow attaches the executables to that release. To test the builds without publishing, use **Actions → Release executables → Run workflow**.
