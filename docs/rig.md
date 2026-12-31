# Live-run rig

The rig runs the real Library window against the fake Silo server of the tests. An agent uses it to change something on the Server and to take a screenshot of the result. The rig is the cargo example `rig` (`examples/rig.rs`).

## What the rig does

- The app sends its API requests to the in-memory fake in `tests/common`. No API request leaves the process.
- The fake answers each request with the first successful fixture of that method and path in `tests/fixtures/silo/index.json`. An unknown request gets a 404.
- The fake keeps the Server settings of the Profile `p-owner` in memory. At start, the fake stores no value, so each setting shows its default.
- The fake has one row for each setting. It ignores `scope`, so each value comes back as a value of the Profile, also a value that the app writes for this device.
- A listener on `127.0.0.1` serves the events socket of Live updates (ADR 0006). It also takes the same API calls from `curl`, and the keys of `POST /rig/key`.
- The window starts signed in, through `LibraryWindow::with_session`. Thus the rig uses no keyring, no sign-in screen, and no release check.
- The window has the real video surface and mpv. The fake gives a plan for the test video of `tests/media` (6 seconds, made by `scripts/make-test-video.sh`), and the listener serves the video to mpv. The media keys do not reach the rig.
- All app state and the mpv log go to the directory that you give. The rig does not read or write the real Relics state, Local settings, artwork cache, or keyring items.
- The window has the app id `relics-rig`. A window rule for the rig does not move the installed Relics.
- The rig starts only in a Hyprland session where no person works. Before it opens its window, it reads `hyprctl monitors all -j`. If a monitor is a real screen, the rig names it and exits with code 2. A headless monitor such as `BENCH` and the virtual screen of a VM, such as `Virtual-1` on agent-box, are not real screens. So run the rig on agent-box, never on the desktop of the user.

## Start the rig

Read the dotfiles `agents/docs/desktop.md` before you start. The test video has a sound, so send the audio of the rig to a null sink as that file says. Then:

1. An agent shell on agent-box has no variables of the Hyprland session, and an agent tool forgets each variable after the command. So start each command in this file that runs `hyprctl` or the rig with this line, so that it reaches that session. `command ls` skips an alias of `ls`, such as `eza`:

   ```bash
   export WAYLAND_DISPLAY=wayland-1 HYPRLAND_INSTANCE_SIGNATURE=$(command ls "$XDG_RUNTIME_DIR/hypr")
   ```

2. Build the rig. Run only one cargo command at a time.

   ```bash
   CARGO_TARGET_DIR=$HOME/.cache/relics-target taskset -c 0-3 nice -n 19 cargo build --example rig -j 4
   ```

3. Make sure that `hyprctl monitors all` lists `BENCH`. If it does not, run `hyprctl output create headless BENCH`. Then add the window rule:

   ```bash
   hyprctl eval 'agent_rule_relics_rig = hl.window_rule({ name = "agent-relics-rig", match = { class = "^(relics-rig)$" }, workspace = "name:bench silent" })'
   ```

4. Start the rig with a new, empty scratch directory. `$S` is your scratchpad.

   ```bash
   mkdir -p $S/rig-state
   PIPEWIRE_PROPS='{ target.object=agent-mute state.restore-props=false state.restore-target=false }' \
     setsid nohup $HOME/.cache/relics-target/debug/examples/rig $S/rig-state > $S/rig.log 2>&1 &
   ```

5. Wait for the line `rig: events socket open` in `$S/rig.log`. The first line gives the address, for example `rig: fake Silo at http://127.0.0.1:40505/`. Each later line is one request that the fake got, or one event that the rig sent.

## Change the Server

`$R` is the address from the first log line, with the slash at the end.

Store a Server setting. The app writes through the same route.

```bash
curl -sS -X PUT "${R}api/v2/settings/values/playback.preferred_quality?scope=profile" -d '{"value":"1080p"}'
```

Remove a Server setting:

```bash
curl -sS -X DELETE "${R}api/v2/settings/values/playback.preferred_quality?scope=profile"
```

Send one frame to each open events socket. The rig does not send an event after a write, so send it yourself:

```bash
curl -sS -X POST "${R}rig/event" -d '{"type":"event","channel":"user_settings","event":"user_settings.changed","data":{"key":"playback.preferred_quality","scope":"profile","profile_id":"p-owner"}}'
```

The reply gives the number of sockets that got the frame, for example `{"sockets":1}`. If the number is 0, the app has no open socket. Then read the log.

To serve other data, for example a new setting or a catalog change, add a route in `Fake::route` of `examples/rig.rs`.

## Move in the app and take a screenshot

Send each key inside the app with `POST /rig/key`. The rig gives the key to its own window, so no key goes through the compositor. Never send a key with `hyprctl`, `wtype`, or `ydotool`: a synthetic key on the desktop of the user closes the menu that they have open.

```bash
curl -sS -X POST "${R}rig/key" -d ','
```

The body is one key in the notation of GPUI, for example `,`, `p`, `escape`, `space`, `enter`, `down`, or `shift-tab`. The reply is `{"sent":true}`, or a 400 with `{"sent":false}` for a key that GPUI cannot parse.

The `,` key opens the Settings page, and Escape goes back. The other keys are the keys of the app.

Take each screenshot of the window, not of the full monitor, because the monitor also shows the bar of the desktop. `hyprctl clients -j` gives `at` and `size` of the window with the class `relics-rig`:

```bash
grim -g "<x>,<y> <width>x<height>" $S/before.png
```

Use the same rectangle for the before and the after image. The window shows only fake data and the address `127.0.0.1`, so a capture has no token and no real server address.

## Play the test video

The Home page of the fake has one Item, Heat. Send the `p` key to the window, as "Move in the app and take a screenshot" says, to play it. The Player view opens and plays the 6 seconds of video, then closes at the end. The `space` key pauses the video, and the `i` key shows the Playback info.

The plan depends on the `playback.preferred_quality` Server setting:

- With no value, `auto`, or `original`, the fake gives the Original file, `sample.mp4`.
- With another value, the fake gives a transcode plan, the HLS copy of the video. The Quality ladder steps are `1080p-medium` and `720p-low`. A value that is the label of a transcode step plays that step. Each other value plays `1080p-medium`.

To get a transcode plan, store the setting and send its event, as "Change the Server" says, with the value `1080p`. A Quality ladder pick in the Player view (the `v` key) asks the fake for a new plan of the picked step. Like a current Silo server, the fake lists no source step, so the pick Auto returns to the Original file.

Each request of mpv for the video adds a line to `$S/rig.log`, for example `rig: GET /rig/media/hls/index.m3u8 -> 206`.

### Ask for a burn-in

Each plan has one subtitle track, `English (PGS)`. Only a burn-in can show it. A burn-in is a transcode in which the Server draws the subtitles into the video. On a transcode plan, the app asks for the burn-in with a `track_change` replan in two cases:

- The subtitle choice at the start is the track. To get this choice, store `always` in `playback.subtitle_mode` and `en` in `playback.subtitle_language`, and send the event of each setting.
- The user picks the track in the Track picker of the subtitles (the `s` key).

A pick of Off in that Track picker stops the burn-in. Each replan adds a line to `$S/rig.log`, for example `rig: replan "track_change" with subtitle {"id":"","index":0}`. The fake then gives a plan that draws the track. The video does not change, so the rig shows no subtitles.

### Start a recovery

Make the next request for the video fail with a 503. Each call adds one failure:

```bash
curl -sS -X POST "${R}rig/playback/fail"
```

Then play the Item, or pick a Quality ladder step. With one failure, the app refreshes the token and loads the plan again. With two failures, it then asks for a new plan (`POST playback/<session>/replan`) and plays it. With three failures, the Player view shows "Lost connection to the server", and Enter starts the recovery again.

### Read the mpv log

mpv writes its log to `$S/rig-state/mpv.log`. Each playback of an Item starts a new log. The log is long, so read the info, warning, and error lines first:

```bash
grep -E '\]\[(i|w|e|f)\]\[' $S/rig-state/mpv.log
```

A failed load shows as `[e][stream] Failed to open <url>`. A file that plays shows its tracks (`● Video --vid=1`) and its `VO:` line.

### Take a screenshot of the video

The video shows in the window, so take the screenshot of the window as "Move in the app and take a screenshot" says. Take it in the first 6 seconds, or pause the video first with `space`.

## Clean up

Clean up in this order, also when the run fails:

1. Stop the rig. The command line must match the start command:

   ```bash
   pkill -xf "$HOME/.cache/relics-target/debug/examples/rig $S/rig-state"
   ```

2. Make sure that `hyprctl clients -j` shows no window with the class `relics-rig`.
3. Turn off the window rule:

   ```bash
   hyprctl eval 'agent_rule_relics_rig:set_enabled(false); if agent_rule_relics_rig:is_enabled() then error("rule still on") end'
   ```

4. Unload the null sink, as `agents/docs/desktop.md` says.
