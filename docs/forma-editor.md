# Zenith styles

## Moonrise

Moonrise is the style Zenith opens in since 1.0. Settings → Appearance switches to Classic, and `--moonrise` or `--classic` opens one of them once. Add `--forma-still` for reduced motion. Moonrise reuses the Forma layout, editing logic, Rust paint adapter and media playback. The palette comes from the Couture v1 token export in `app/qml/MoonriseTokens.qml`. Saved custom colors take precedence.

The waveform uses quiet ink until a track is soloed. The meter reserves the accent for its final 6 dB. The export action shows a confirmation sweep only when the host reports a result. Running a real export still writes a file.

The library, Settings, Welcome and dialog headings use the shared
`MoonriseHeading.qml`. Side navigation, segmented controls, tag chips and
the export mode use `MoonriseSelection.qml`. These files are exact copies
of the Moonrise SDK controls. Update both from the SDK together and keep
local focus handling, icons, settings and application behavior in the
surrounding items. The build registers all QML files from `app/qml`.

The settings slider keeps its Qt keyboard, pointer and accessibility
mapping. Its Rust paint layer positions the marker at the exact value and
animates the ribbon independently. Check the first and last positions,
keyboard travel and reduced motion after changing its dimensions.

## Forma preview

Build the regular Linux app with `cargo build --locked -p zenith`. Launch
`target/debug/zenith-clips --forma-editor --system-frame` and open a clip.
The native frame keeps the whole requested content size available to the editor.
Zenith's own title bar otherwise uses 44 pixels. Add `--forma-still` for reduced motion.

The existing `--forma-editor` switch also enables the Forma library, Settings,
Welcome and common dialogs. The library starts on Recent. By day and By game
remain available. Settings shows the estimated video bitrate for each quality
and includes Appearance. Highlight, controls, background and lines use the
same saved colours as classic. Forma adjusts rendered contrast on the current
background without rewriting the chosen hex codes. Reset colours clears the
four overrides in both interfaces and restores each interface’s own defaults.

Close the window and relaunch without these switches to restore stock.
No preference or database migration enables the preview. Edits to real clips
and exports persist normally in both interfaces. For a disposable demo use

```sh
target/debug/zenith-clips --forma-demo --test-clip /absolute/path/to/sample.mp4 \
  --edit --forma-editor --system-frame --size 1280x840
```

This seeds a temporary library with eight copies, so choose a short sample.
The test profile skips the live recorder.

## Controls

- In Settings, choose a section in the persistent sidebar. Use the arrow keys,
  Home or End to move between sections and Enter to jump. The highlight
  follows scrolling.
- Settings → Clips shows the preview cache size. Clear cache removes saved
  thumbnails, filmstrips and waveforms. Opening clips can regenerate them.
  Finalizing Trash also removes previews of the clips that left the library.
- In Setup check, choose Review report to inspect the diagnostic text locally.
  Remove any private details before choosing Copy report. Cancel leaves the
  clipboard alone.
- Appearance opens a Forma colour picker from each pencil button. Drag the
  colour field and hue strip or use the arrow keys (Shift for larger steps).
  Enter a six-digit hex value and press Return to apply. Escape cancels the
  preview. A custom background uses the exact solid colour across the window.
  Reset colours brings back the default gradient.
- Select clips with the top-left checkboxes. Ctrl+A selects all visible
  results. E opens details for one clip or tag editing for several.
  Escape clears the selection. Use an arrow key, Home or End to highlight
  a clip before pressing Return. Actions wait for the current search to finish.
  Move skips clips already in the destination folder.
- Library thumbnails skip near-black frames when possible. This only changes
  the cached preview image. Frame extraction still uses the requested time.
  Forma cards in the library and editor share a separate 4 × 3 sheet of
  keyframes up to 640 pixels on the long edge. Moving across a card selects
  one of twelve samples without seeking the player.

- Click the clip name to rename it. Click the Zenith logo to return to the library.
- Clips lists recordings and filters favourites. Files groups indexed clips by
  folder. Preview overlays a square or wide matte, grid and timecode on the contained video. These display
  choices never alter the export.
- M opens or closes Mixer. V selects Preview. C enters Cinema and C or Escape
  returns. Space toggles playback and Enter plays the edit from the start.
- S splits, Q and W trim, and Ctrl+Z undoes. Gain and playback volume remain
  separate. The timeline shows up to three complete
  tracks, with vertical scrolling for additional tracks. The export sheet retains
  service presets, custom sizes, full quality, progress, cancellation and drag-out.
- Ctrl+K opens editor commands. Ctrl+E or the gear opens export settings.
  The main export button starts the selected job. Completed files can be
  copied again or dragged out of the result card.
- S beside an audio track solos it for monitoring only. Playing the edit
  or entering Cinema clears solo. Track peak estimates the loudest active
  track from cached waveform samples and gain. It is not a master meter.
- Timeline previews sample cached keyframes. The hover view fits the whole
  frame while the filmstrip crops each cell to fill its slot. The final
  keyframe repeats through the end of the video. Switching views or opening
  a dialog dismisses the thumbnail until the pointer moves again.

## Integration and checks

The vendored Forma 0.1.0 development snapshot supplies PlayerLayout, typography,
animation and control paint. Its engine sources and Qt host match the shared
tree. Zenith selects a 52 ms icon hover delay with Controls::set_icon_dwell
and tunes the hover spring in the native adapter. Version 1 paint requests
keep their QML fallback until a frame is available. Qt retains input, accessibility and focus. The existing
MpvPlayer stays in the scene when panels change. The desktop layout uses the
content rectangle at 992 × 640 and above. Its 44 px header and 246 px
three-track timeline leave a 2030 × 1142 video slot at 2560 × 1440. Smaller windows use compact margins
and a 220 px sidebar. Mixer keeps playback above the timeline and
pairs each channel with a gain control, mute, solo and estimated peak. The
channel strips and waveform lanes share one edit and undo history. Compact
layouts keep the meters inline and scroll through complete channel rows.

```sh
cargo test --locked --workspace
sh tests/virtual-rows.sh
cargo clippy --locked --workspace --all-targets -- -D warnings
sh tests/ui.sh target/debug/zenith-clips --classic
sh tests/ui.sh target/debug/zenith-clips --moonrise
sh tests/ui.sh target/debug/zenith-clips --forma-track
sh tests/ui.sh target/debug/zenith-clips --forma-editor
sh tests/ui.sh target/debug/zenith-clips --forma-editor --forma-still
```

For visual review use the same source and content bounds for both launches.
Measure the non-black image inside the video slot. The reference targets a
16:9 source. Other aspects are contained by libmpv. Compare playback on a
physical GPU and in a live Discord share before considering a default change.

## Parity checks for the native preview

Use a disposable library for edits. Launch once with the regular interface
and again with `--forma-editor` at the same size. Give the window keyboard
focus before testing shortcuts on a virtual display.

1. Select By day, then change the sort order to size or duration. Check that
   date headings remain and Shift selection follows the visible order.
   Compare E and M for single and multiple clips. Cancel each dialog.
2. Rename a clip, press Return, then M. Mixer should open without adding a
   letter to the title. Close Ctrl+K with Escape and check that Cinema still
   exits on the next Escape. On narrow windows use Commands for hidden tools.
3. Trim a copy with W, change Game gain and export. Check the duration and
   audio streams with ffprobe. Undo twice and reopen to verify both values.
   Mute every track and check that the export summary says video only.
4. Save different highlight and control colours, reopen Settings, then compare
   track gain in Mixer and Timeline. Reset colours and verify all four overrides
   clear. With multiple monitors, check Largest and a named display separately.
5. Arm shortcut capture in Settings and Welcome. Click Copy once and paste into
   a scratch field. The next function key should leave the saved binding alone.
   Check the footer and confirmation at 900 × 600.

These checks complement the automated scenarios. Device lists supplied by a
test recorder can verify selection and persistence. Physical capture, audio
routing, desktop shortcut registration and live sharing need a desktop session.
