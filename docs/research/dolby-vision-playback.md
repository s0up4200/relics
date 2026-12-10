# Research: Dolby Vision and HDR playback

Date: 2026-12-10. Status: research only. No production code changed. Branch: `investigate/4k-playback-output`. Follow-ups: [#182](https://github.com/s0up4200/relics/issues/182) and [#183](https://github.com/s0up4200/relics/issues/183).

The claim to test was "Relics probably does not show Dolby Vision profile 5 files correctly". This research replaces "probably" with a test. It answers four questions. What does a user see today when a Dolby Vision profile 5 file plays? What about the other HDR kinds? What changes with the new mpv renderer for embedding apps? What should Relics tell the Silo server, and what does the server then do with a file that Relics cannot show?

## Summary

- **Profile 5 shows the wrong colours today.** The picture plays, with no error, but every colour is shifted. The purple test pattern comes out teal-green. The mean error is 54–55 out of 255, at 1080p and at 4K, with software and with VA-API decoding.
- The cause is the renderer. The libmpv render API of mpv 0.42.0 draws with the old `gpu` renderer. That renderer throws away the Dolby Vision metadata and reads the profile 5 picture as if it were ordinary BT.709 video.
- The other HDR kinds show the right colours today. HLG, profile 8.4, and profile 7 look brighter and flatter than the libplacebo reference. Profile 7 shows only its HDR10 base layer.
- mpv master switches the render API to the `gpu-next` renderer by default. With a libmpv built from master and no change to the Relics code, profile 5 comes out right (mean error 3.1). The change is in no release yet. It is planned for mpv 0.43.
- Relics claims `client_managed_dynamic_range_v1`, so the Silo server sends profile 5 files to Relics as they are. If Relics did not take a profile 5 file, the server would convert it to SDR H.264. That needs a server whose tone mapper applies the Dolby Vision data. Every other server refuses the file with `hdr_transcode_unsupported`. The planner of the pinned Silo commit gives these answers in a test (see "What the Silo server does").

## Sources and versions

| Source | Version |
|---|---|
| mpv on this machine | `pacman -Q mpv`: `1:0.42.0-3`. mpv links below use tag [`v0.42.0`](https://github.com/mpv-player/mpv/tree/v0.42.0) (`b0841e8`). |
| mpv master | [`afd3864`](https://github.com/mpv-player/mpv/tree/afd386480c27e8556e9fdef503a9ca82ab754d4f), fetched 2026-12-10. Its `MPV_VERSION` file says `0.42.0-UNKNOWN`. |
| libplacebo | `pacman -Q libplacebo`: `7.387.0-1`. Links use tag `v7.387.0`. The line numbers come from the installed header of that version. |
| FFmpeg | `ffmpeg -version`: `n9.1` |
| Silo server | The Relics pin [`b78c1ff`](https://github.com/Silo-Server/silo-server/tree/b78c1ff663d10a1296a70317b98e0008de15343b) (`tests/fixtures/silo/SERVER_COMMIT`), 2026-10-11 |
| Relics | `3bfa24f` |
| GPU | AMD Radeon 780M (radeonsi), Mesa EGL |

Paths that start with `src/` are in this repo.

## How Relics draws video

- Relics opens mpv with `vo=libmpv` ([src/mpv.rs L37](../../src/mpv.rs#L37)), and makes an OpenGL render context ([src/mpv.rs L318](../../src/mpv.rs#L318)). It sets no `target-*` or renderer option.
- It renders into the default framebuffer of an EGL window surface with 8 bits for each channel ([src/video.rs L288](../../src/video.rs#L288), [L366](../../src/video.rs#L366)).
- Hardware decoding is on by default (`hwdec=auto-safe`, `src/settings.rs`). On this machine that is VA-API.

## What the user sees, by HDR kind

"Tested" means a frame of a real sample went through the same libmpv render API path as Relics (see "The test"). Each still was measured against a reference that libplacebo renders with the Dolby Vision metadata applied. "Mean error" is the mean absolute difference per channel over the whole frame, out of 255. "Hue" is the hue of the mean colour of the lit parts of the frame.

| Kind | How tested | Relics today (mpv 0.42.0, `gpu`) | mpv master (`gpu-next`) |
|---|---|---|---|
| Dolby Vision profile 5 | Tested: Jellyfin 1080p and 4K samples, software and VA-API decoding | **Wrong colours.** The purple pattern is teal-green: hue 194° against 268° (1080p), 179° against 255° (4K). Mean error 55.2 and 53.8. No error message. | Right: hue 268°, mean error 3.1 (1080p) and 0.4 (4K) |
| Dolby Vision 8.1 (HDR10 base) | Tested: Jellyfin 1080p | Right colours: hue 274° against 269°, mean error 4.7. Shows the HDR10 base layer. | Right: mean error 4.4 |
| Dolby Vision 8.4 (HLG base) | Tested: Jellyfin 1080p and FFmpeg `dv84.mov` (a phone video) | Right hues, but brighter. On the test pattern the mean error is 14.1. On the phone video the picture is washed out: mean error 46, hue 191° against 209°. | Right: mean error 1.1 and 0.9 |
| Dolby Vision profile 7 (dual layer) | Tested: FFmpeg `dovi-p7-hvce.mp4` (one 4K frame, full enhancement layer in the same track). The dual-track FFmpeg sample is all black, so only its stream selection was seen. | Shows the HDR10 base layer, with the right hues but brighter: mean error 21.8 against the base layer as libplacebo renders it. The enhancement layer is not applied. | Equal to the base layer: mean error 2.3. Not established whether the enhancement layer was applied (see "Open risks"). |
| HDR10+ | Tested: FFmpeg `hdr10_plus_h265_sample.hevc` (720p, one frame with HDR10+ metadata) | Right hues, a bit brighter: mean error 11.6 | Right: mean error 2.0 |
| HDR10 | Tested: Jellyfin 1080p HDR10 (HEVC) | Right hues, blues a bit duller: mean error 9.3 | Mean error 7.8 |
| HLG | Tested on HLG made from two 8.4 samples with the Dolby Vision data stripped (`dovi_rpu=strip=1`) | Same as 8.4: right hues, brighter. Washed out on the phone video (mean error 43.2). | Right: mean error 3.6 |

The background of the test pattern is black in every still, in every renderer (each channel below 1 of 255). So no renderer adds a colour cast to black.

## Why profile 5 goes wrong

What the sources say:

1. A profile 5 file carries a base layer that is not standard video. The Silo source puts it this way: "Profile 5's IPTPQc2 … Only an executor that applies the stream's RPU reshaping can convert it; read as plain PQ it comes out green and magenta" ([internal/tonemap/tonemap.go L125-L129](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/tonemap/tonemap.go#L125-L129)). `ffprobe` shows the sample's colour tags as `unknown`, its range as `pc`, and `dv_bl_signal_compatibility_id=0`.
2. When FFmpeg attaches Dolby Vision metadata to a frame, mpv maps it with libplacebo's `pl_map_avdovi_metadata` ([video/mp_image.c L1209-L1216](https://github.com/mpv-player/mpv/blob/v0.42.0/video/mp_image.c#L1209-L1216)). That function sets the colour system to Dolby Vision, the primaries to BT.2020 and the transfer to PQ, and keeps the reshaping data ([libav_internal.h L1037-L1067](https://code.videolan.org/videolan/libplacebo/-/blob/v7.387.0/src/include/libplacebo/utils/libav_internal.h#L1037-L1067)). The probe log shows this: `dolbyvision/bt.2020/pq/full`.
3. The `gpu` renderer undoes that mapping. At each new video format, `gl_video` calls `mp_image_params_restore_dovi_mapping` and then `mp_image_params_guess_csp` ([video/out/gpu/video.c L1012-L1013](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/gpu/video.c#L1012-L1013)). The first function puts the original primaries, transfer and colour system back ([video/mp_image.c L929-L940](https://github.com/mpv-player/mpv/blob/v0.42.0/video/mp_image.c#L929-L940)). The `gpu` renderer has no code that applies the reshaping. In v0.42.0 only `vo_gpu_next.c` and the gpu-next renderer pass `repr.dovi` on ([video/out/vo_gpu_next.c L714-L715](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/vo_gpu_next.c#L714-L715)).
4. For a profile 5 frame, the original values are all unknown. `mp_image_params_guess_csp` then picks BT.709 for any frame 1280 pixels or wider ([video/csputils.c L190-L193](https://github.com/mpv-player/mpv/blob/v0.42.0/video/csputils.c#L190-L193), [video/mp_image.c L1010](https://github.com/mpv-player/mpv/blob/v0.42.0/video/mp_image.c#L1010)). For a full-range frame with an unknown transfer it picks sRGB ([video/mp_image.c L1031-L1032](https://github.com/mpv-player/mpv/blob/v0.42.0/video/mp_image.c#L1031-L1032)).

What I infer from this, and the test supports: the `gpu` renderer decodes the IPTPQc2 picture as full-range BT.709 SDR video. There is no reshaping, no PQ curve, and no tone mapping. The measurement agrees. Relics' still is almost the same as libplacebo's still with `apply_dolbyvision=0`: mean error 1.4 between the two, hue 194° in both.

Why the other kinds keep their colours: their base layer is standard HDR10 or HLG, and its tags are in the stream. After `restore_dovi_mapping`, the `gpu` renderer has true BT.2020 PQ or HLG tags, and it tone-maps them to BT.709 with gamma 2.2 ([video/out/gpu/video.c L2833-L2863](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/gpu/video.c#L2833-L2863)). The brightness gap for HLG, profile 7 and HDR10+ comes from a different tone mapping in `gl_video` and in libplacebo. That is an inference. I did not trace the tone-mapping code of either renderer.

## The test

### Is the CLI enough?

`mpv --vo=gpu` and the render API share the renderer. Both call `gl_video_init` and `gl_video_render_frame` ([video/out/vo_gpu.c L309](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/vo_gpu.c#L309), [L82](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/vo_gpu.c#L82); [video/out/gpu/libmpv_gpu.c L91](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/gpu/libmpv_gpu.c#L91), [L195](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/gpu/libmpv_gpu.c#L195)). But `--vo=gpu` needs a window. So I used the render API itself, which also opens no window.

### The probe

The probe is a C program of about 130 lines. It is not in this repo. It does these steps:

1. It makes an OpenGL context on Mesa's surfaceless EGL platform. It uses the same 8-bit RGBA attributes as `src/video.rs`, with a pbuffer bit in place of the window bit.
2. It makes mpv with `vo=libmpv` and `hwdec=no` or `auto-safe`, and creates the render context with `MPV_RENDER_API_TYPE_OPENGL`. It passes a DRM render node, so that VA-API works without a Wayland display.
3. It loads the file paused at a start time, renders into a `GL_RGBA8` framebuffer, and writes the pixels to a PPM file.

It linked against the system libmpv 0.42.0 for "today". With `LD_LIBRARY_PATH`, it linked against a libmpv built from mpv master `afd3864` for "0.43". That build was made in a scratch folder from `git archive`, with `-Dlibmpv=true -Dcplayer=false`. The log of each run confirms the path: `hwdec-current=vaapi` or `no`, and on master `Using the gpu-next renderer.`

### References

The references came from FFmpeg's libplacebo filter on Vulkan, which also opens no window:

```sh
ffmpeg -init_hw_device vulkan -ss 4 -i FILE -frames:v 1 \
  -vf "libplacebo=w=1920:h=1080:format=rgb24:colorspace=gbr:color_primaries=bt709:color_trc=gamma22:range=pc:apply_dolbyvision=1" ref.ppm
```

The target, BT.709 with gamma 2.2, is the one that the `gpu` renderer picks for HDR input when no target is set ([video/out/gpu/video.c L2833-L2863](https://github.com/mpv-player/mpv/blob/v0.42.0/video/out/gpu/video.c#L2833-L2863)). A second reference used `apply_dolbyvision=0`. For the phone video, both sides turned off rotation (`video-rotate=no`, `-noautorotate`), so that the frames line up. Colour is not affected.

### Samples

Each sample's profile was read with `ffprobe` (stream side data and frame side data), not taken from its file name. Only the head and the tail of each large Jellyfin file were downloaded, with HTTP range requests.

| Sample | Source | `ffprobe` facts |
|---|---|---|
| `Test Jellyfin 1080p DV P5.mp4`, `Test Jellyfin 4K DV P5.mp4` | [repo.jellyfin.org/test-videos](https://repo.jellyfin.org/test-videos/) | `dv_profile=5`, BL compatibility id 0, no enhancement layer, colour tags unknown, range `pc`. An RPU on every frame. |
| `Test Jellyfin 1080p DV P8.1.mp4` | same | `dv_profile=8`, id 1, BT.2020 PQ |
| `Test Jellyfin 1080p DV P8.4.mp4` | same | `dv_profile=8`, id 4, BT.2020 HLG |
| `Test Jellyfin 1080p HEVC HDR10 5M.mp4` | same | BT.2020 PQ, no Dolby Vision |
| `dovi-p7-hvce.mp4` | [fate-suite.ffmpeg.org/mov](https://fate-suite.ffmpeg.org/mov/) | `dv_profile=7`, id 6, enhancement layer present, `disable_residual_flag=0` (a full enhancement layer), one 3840×2160 frame |
| `dv84.mov` | [fate-suite.ffmpeg.org/hevc](https://fate-suite.ffmpeg.org/hevc/) | `dv_profile=8`, id 4, HLG, a 90° rotation tag |
| `hdr10_plus_h265_sample.hevc` | same | 1280×720 PQ, frame side data "HDR Dynamic Metadata SMPTE2094-40 (HDR10+)". Put in MP4 with `-c copy` so that mpv can seek. |
| `dovi-p5.mp4`, `dovi-p7.mp4` | [fate-suite.ffmpeg.org/mov](https://fate-suite.ffmpeg.org/mov/) | Profile 5 and dual-track profile 7, but every frame is black (`signalstats` YMAX=0). Not usable for the picture. |

The Jellyfin samples are a synthetic pattern of purple and blue shapes on black. They are from the same source, so the same time shows the same picture in each format. The frame at 4 s was used (1 s for the 4K file).

### Measurements

`measure.py` reads two PPM stills. It builds the masks from the reference: "lit" is a pixel with its largest channel above 60, and "black" is one below 8. It prints the mean RGB of each mask, the hue of the lit mean, and the mean absolute difference from the reference.

| Still (1080p P5, frame at 4 s) | Lit mean RGB | Hue | Mean error |
|---|---|---|---|
| libplacebo, Dolby Vision applied (reference) | 163.9, 101.4, 235.2 | 268° | 0 |
| Relics today, software decoding | 68.1, 134.4, 154.2 | 194° | 55.2 |
| Relics today, VA-API | 68.2, 134.3, 154.4 | 194° | 55.1 |
| libplacebo, Dolby Vision not applied | 70.4, 133.1, 153.1 | 195° | 54.6 |
| libmpv master, `gpu-next` (default) | 160.6, 98.3, 230.3 | 268° | 3.1 |
| libmpv master, renderer forced to `gpu` | 68.2, 134.3, 154.4 | 194° | 55.1 |

The last row matters most. On the same master build, the `gpu` renderer gives the same wrong picture again. So the renderer is the cause, not some other change on master.

Looked at side by side, the Relics still is plainly teal-green where the reference is purple. The P8.1, HDR10 and HDR10+ stills look like their references. The phone video is visibly washed out, with greenish water, in the Relics still.

## What mpv 0.43 changes

What the sources say:

- Commit [`ad9d850`](https://github.com/mpv-player/mpv/commit/ad9d8503e33c552c39c835d37d833aa479174cbe) adds `video/out/gpu_next/libmpv_gpu_next.c`, a render backend that draws with the renderer of `vo_gpu_next` into the OpenGL and D3D11 targets of the render API. Commit [`eb565a2`](https://github.com/mpv-player/mpv/commit/eb565a237666ee2580f56f978420bcc920f5980e) adds `MPV_RENDER_PARAM_RENDERER`. Commit [`3e8aa53`](https://github.com/mpv-player/mpv/commit/3e8aa53ec1e46a4cc9982ced47eb0010a94f5783) makes gpu-next the default. All three are dated 2026-11-12. No tag contains them yet (`git describe --contains` finds none).
- "If omitted, "gpu-next" is used if it initializes on the given backend, and "gpu" otherwise" ([include/mpv/render.h L447-L465](https://github.com/mpv-player/mpv/blob/afd386480c27e8556e9fdef503a9ca82ab754d4f/include/mpv/render.h#L447-L465)). The API changes list puts this under "mpv 0.43.0", client API 2.7 ([DOCS/client-api-changes.rst L35-L37](https://github.com/mpv-player/mpv/blob/afd386480c27e8556e9fdef503a9ca82ab754d4f/DOCS/client-api-changes.rst#L35-L37)).
- The new backend draws into a target with the colour space `pl_color_space_monitor`. Its comment says "There is no display to take a color space from and none to hint one to" ([libmpv_gpu_next.c L168-L182](https://github.com/mpv-player/mpv/blob/afd386480c27e8556e9fdef503a9ca82ab754d4f/video/out/gpu_next/libmpv_gpu_next.c#L168-L182)). The gpu-next renderer passes the Dolby Vision data on to libplacebo ([video/out/gpu_next/video.c L707-L708](https://github.com/mpv-player/mpv/blob/afd386480c27e8556e9fdef503a9ca82ab754d4f/video/out/gpu_next/video.c#L707-L708)).

What this means for Relics (inference, backed by the test above):

- Relics passes no renderer, so a libmpv from 0.43 gives it gpu-next with no code change. Profile 5 then shows the right colours. The other kinds come closer to the libplacebo reference.
- The output stays SDR. The new backend tone-maps to a standard monitor colour space and does not pass HDR through. So Relics still shows HDR as SDR, as `docs/research/in-app-video.md` found for 0.41.
- Relics gets the new libmpv when Arch updates the `mpv` package. Until then, every user who builds against 0.42 has the `gpu` renderer.

## What the Silo server does

### The claim that Relics makes

Relics sends `"hdr": false`, `"output": {}`, and the claim `client_managed_dynamic_range_v1` on `original_http` ([src/api/mod.rs L1489](../../src/api/mod.rs#L1489), [L1496](../../src/api/mod.rs#L1496), [L1500](../../src/api/mod.rs#L1500)).

What the sources say:

- The claim "asserts that its executor accepts the declared source range and resolves presentation against the live output after receiving the original bytes. The planner may therefore deliver HDR or Dolby Vision through that class even when the active sink does not natively advertise the source range" ([playback-protocol-v3.md L585-L590](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/docs/architecture/playback-protocol-v3.md#L585-L590)). The code comment says that the client "accepts responsibility for mapping any source dynamic range it declares decodable onto the active output" ([internal/playback/protocol_v3.go L84-L89](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/playback/protocol_v3.go#L84-L89)).
- The claim covers every range that is not SDR. It has no list of profiles ([internal/playback/capabilities_v3.go L383-L390](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/playback/capabilities_v3.go#L383-L390)). It also skips the per-delivery `hdr_details` check for the original file ([internal/playback/plan_v3.go L2248-L2253](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/playback/plan_v3.go#L2248-L2253)). So Relics cannot use `hdr_details` to keep profile 5 out while it keeps the claim.
- The narrower claim `client_dv8_base_layer_fallback_v1` is for profile 8 only. It works only when the output carries the base range, HDR10 or HLG ([capabilities_v3.go L424-L455](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/playback/capabilities_v3.go#L424-L455), [playback-protocol-v3.md L592-L613](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/docs/architecture/playback-protocol-v3.md#L592-L613)). With no `output.display`, the output that the server uses is `output.hdr_details`, or else `client_capabilities.hdr_details` ([capabilities_v3.go L230-L271](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/playback/capabilities_v3.go#L230-L271)).
- A Dolby Vision file whose profile the output does not list is not eligible on its own merits ([capabilities_v3.go L362-L373](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/playback/capabilities_v3.go#L362-L373)). It then goes to a server transcode. Without a working tone-map recipe, that ends with `hdr_transcode_unsupported` ([plan_v3.go L1131-L1136](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/playback/plan_v3.go#L1131-L1136)).
- For profile 5 the server can tone-map only on an executor that applies the RPU: software `tonemapx`, QSV `tonemap_opencl`, or NVENC `tonemap_cuda`, each with `apply_dovi=1`. VA-API and VideoToolbox refuse ([internal/tonemap/tonemap.go L247-L260](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/tonemap/tonemap.go#L247-L260), [L500-L509](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/internal/tonemap/tonemap.go#L500-L509), [playback-protocol-v3.md L1652](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/docs/architecture/playback-protocol-v3.md#L1652)). This is the pinned commit itself, Silo #2267. The output is limited-range BT.709 SDR H.264 over HLS ([playback-protocol-v3.md L1579](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/docs/architecture/playback-protocol-v3.md#L1579)). The administrator must also turn tone mapping on.
- After a typed failure on the original file, "normal attempted-plan-key exclusion applies" ([playback-protocol-v3.md L692-L698](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/docs/architecture/playback-protocol-v3.md#L692-L698)).

### The planner, run

To check this against the code, I put a scratch test into a copy of Silo at the pin. The test was not committed anywhere. It decodes a start request with the same fields and values as Relics' `client_description`, and runs `PlanPlaybackV3`. The server has transcoding and both tone-map policies on. The test was run twice: once with one software `tonemapx` executor, which applies the RPU, and once with VA-API only. Silo's own tests `TestPlanPlaybackV3DolbyVisionOnlyBaseNeedsAnRPUExecutor` and `TestPlanPlaybackV3ClientManagedDynamicRange*` passed in the same run.

| Request | Profile 5 | Profile 8.1 | HDR10 |
|---|---|---|---|
| Relics today, start | `original_http`, `client_managed_dynamic_range` | same | same |
| Relics today, `failure_recovery` with the key of that plan | `server_transcode_hls`, H.264 SDR, tone map kind `dolby_vision` (software). VA-API only: `hdr_transcode_unsupported`. | `server_transcode_hls`, tone map kind `pq` | same as 8.1 |
| Without `client_managed_dynamic_range_v1` | Same as the row above | `server_transcode_hls`, tone map | `server_transcode_hls`, tone map |
| `client_dv8_base_layer_fallback_v1` and `output.hdr_details` `{hdr10, hlg}` | Same as the row above | `original_http`, `client_dv8_base_layer`, warning `dolby_vision_base_layer_only` | `original_http`, `validated_original_playback` |

### What Relics should declare

The protocol has no way to say "I manage every HDR range except Dolby Vision profile 5". My recommendation, from the table:

1. **While Relics draws with the `gpu` renderer (libmpv older than client API 2.7):** keep `client_managed_dynamic_range_v1`. Relics shows HDR10, HDR10+, HLG and profile 8 with the right colours, and the claim keeps them on the original file. When mpv reports `track-list/N/dolby-vision-profile` 5 for the video track ([DOCS/man/input.rst L3717](https://github.com/mpv-player/mpv/blob/v0.42.0/DOCS/man/input.rst#L3717)), report a `failure_recovery` replan instead of showing the picture. The server then converts the file to SDR on a server that can, or ends with `hdr_transcode_unsupported`, an honest error. Today Relics sends every failure as `network_degraded` ([src/api/mod.rs L668](../../src/api/mod.rs#L668)). A profile 5 failure should name its cause. The protocol takes any string of up to 64 characters.
2. **Once the render context uses gpu-next (libmpv client API 2.7 or later):** profile 5 shows correctly. Keep the claim, and stop the profile 5 replan.

Options that I do not recommend:

- Drop the claim. Then every HDR file is converted on the server, also the HDR10 and profile 8 files that Relics shows correctly today. A server without tone mapping refuses them all.
- Send `output.hdr_details` with HDR10 and HLG, plus the profile 8 claim. The planner gives the result that we want. But `output.hdr_details` describes the attached display ([playback-protocol-v3.md L550-L552](https://github.com/Silo-Server/silo-server/blob/b78c1ff663d10a1296a70317b98e0008de15343b/docs/architecture/playback-protocol-v3.md#L550-L552)), and Relics shows SDR. The server would also send HDR10 through its own remuxes, as if the screen could show it.

## Open risks / not verified

- **The probe is not Relics.** It uses the same libmpv, the same render API and the same 8-bit RGBA format. But it uses a surfaceless EGL context and a framebuffer object, not Relics' Wayland EGL window surface and framebuffer 0. I did not run Relics or its rig, and I did not touch the running Relics app.
- **The 0.43 result comes from a master build, not a release.** I did not test gpu-next on Relics' Wayland EGL context. The render header says that gpu-next falls back to `gpu` when it fails to initialize. In that case profile 5 would again show the wrong colours.
- **Real films.** The profile 5 picture was tested on a synthetic pattern only. The cause, a picture read in the wrong colour system, applies to any profile 5 content. That is an inference. No real profile 5 film frame was tested.
- **Profile 7.** The only usable sample was one frame. Whether mpv master applied the full enhancement layer from a single-track file is not established: its still matched the base layer, and the FFmpeg reference cannot apply an enhancement layer at all. The dual-track sample has only black frames.
- **The brightness gap** of HLG, 8.4, profile 7 and HDR10+ under the `gpu` renderer is measured, but its cause is not traced. Which of the two tone mappings a viewer prefers was not judged.
- **The Silo test** uses Silo's own fixture file and registries, not a real library row. I used a number for `file_id`, because Silo's `StartRequestV3` decodes `file_id` as an integer while Relics sends a string. I did not check how the real handler reads Relics' string. I did not check whether the server treats the failure `classification` text differently.
- **The proposed profile 5 replan** is a design, not tested code. I did not check how Relics' `original_fallback` handles a recovery that ends in a terminal.
- **The HLG samples** were made by stripping the Dolby Vision data from 8.4 files. They are real HLG pixels, but not a file that an HLG camera or broadcaster made.
- **Silo `main`** may have moved past the pin. This file describes the pin only.
