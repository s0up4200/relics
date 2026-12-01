# Research: how Rust media apps keep decoded artwork memory low

Date: 2026-12-01. Status: research only. No code changed.

This note asks how Rust media players and library apps keep the memory of decoded posters, thumbnails and
album covers low, and which of their techniques the GPUI library window of Relics can copy.

Method:

- Source code only, read at the commits in the table below. Shallow clones in `~/.cache/agent-scratch/poster-memory/`.
  No app was built or run. No request went to a media server.
- GPUI: the `gpui-pre` 0.3.7 and `gpui-pre-wgpu` 0.3.7 crates in `~/.cargo/registry`. They are a snapshot of Zed
  commit `1a28cff` (see `in-app-video.md`). Line numbers for GPUI are from those crates. Zed `main` at `48293a7` has
  the same `wgpu_atlas.rs`, apart from two `wgpu` descriptor fields.
- Zed's tracker: issues and pull requests found with `gh search` for `RenderImage`, `drop_image`, `atlas memory`,
  `image memory` and `GTT`.
- A line that starts with **Inferred** is a conclusion from the code, not a fact that a source states.

Sources:

| Project | Repo | Commit (date) |
|---|---|---|
| GPUI (gpui-pre 0.3.7) | crates.io snapshot of zed-industries/zed | `1a28cff` (2026-09-27) |
| Zed | github.com/zed-industries/zed | `48293a7` (2026-12-01) |
| iced | github.com/iced-rs/iced | `280cd8f` (2026-12-01) |
| libcosmic | github.com/pop-os/libcosmic | `009fb9d` (2026-11-24), iced submodule pop-os/iced `115018b` |
| COSMIC Files | github.com/pop-os/cosmic-files | `f120c0c` (2026-11-24) |
| Tsukimi (Jellyfin/Emby, GTK4) | github.com/tsukinaha/tsukimi | `7dbc627` (2026-11-27) |
| Delfin (Jellyfin, GTK4) | codeberg.org/avery42/delfin | `820b466` (2024-11-29, the newest commit) |
| Fractal (Matrix, GTK4) | gitlab.gnome.org/World/fractal | `c38d053` (2026-12-01) |
| glycin (GNOME image loader) | gitlab.gnome.org/GNOME/glycin | `e2ea3b3` (2026-11-18) |
| Loupe (GNOME image viewer) | gitlab.gnome.org/GNOME/loupe | `b9fc214` (2026-11-23) |
| Amberol (music player) | gitlab.gnome.org/World/amberol | `bf24055` (2026-11-04) |
| Shortwave (radio) | gitlab.gnome.org/World/Shortwave | `95d5ac5` (2026-11-29) |
| psst (Spotify, druid) | github.com/jpochyla/psst | `2d684f2` (2026-11-30) |
| spotify-player (Spotify, TUI) | github.com/aome510/spotify-player | `8d17ede` (2026-11-17) |

## Summary table

"CPU copy after upload" asks whether the decoded pixels stay in app memory after the GPU has them.

| Project | Where decoded pixels live | CPU copy after upload | Cache bound | Decode size | Pixel format | Allocator |
|---|---|---|---|---|---|---|
| GPUI 0.3.7 (Relics today) | CPU `RenderImage` + GPU atlas | Kept, needed to upload again | None in GPUI; app calls `drop_image` | Full file size | BGRA8, 4 B/px | System (Relics sets `M_MMAP_THRESHOLD` 128 KiB) |
| Zed (app) | Same as GPUI | Kept | Image viewer frees on close; open PR adds a 64 MiB LRU of atlas tiles | Full size | BGRA8 | mimalloc is an opt-in feature |
| iced / libcosmic | CPU until upload, then GPU atlas only | **Freed**: entry becomes `Device` | **Drawn in the last frame** (trim after each frame with new images) | Full size | RGBA8 | libcosmic: `mallopt` 128 KiB + `malloc_trim(0)` after each update and view |
| COSMIC Files | Same as libcosmic | Freed | Same as libcosmic | Thumbnail buckets 128/256/512/1024 px, on disk | RGBA8 | jemalloc as an opt-in feature |
| Tsukimi | GTK texture | GTK decides (not read) | **Only bound list items**; texture cleared on unbind | Server `maxWidth/maxHeight` 300 (posters) | glycin native format | System |
| Delfin | GTK texture | GTK decides | None: every tile of a page keeps its texture | Server `fillWidth 200`, then scaled to the tile size (133×200) | RGBA8 pixbuf | System |
| Fractal | GTK texture | GTK decides | None in the loader; widgets own textures | Server thumbnail, max 600×400 × scale | glycin native format | System |
| Amberol | GTK texture | GTK decides | One cover per album, cleared with the queue | 384 px | RGBA pixbuf | System |
| Shortwave | GTK texture | GTK decides | None in memory; disk cache of the drawn size | Drawn at display size, cached as PNG | — | System |
| psst | druid `ImageBuf` | Not read | LRU of 256 images (by count) | Smallest Spotify variant ≥ display size | RGBA8 | System |
| spotify-player | `DynamicImage` (terminal output) | n/a | TTL cache, 64 entries | Full size | RGB/RGBA | System |

No project uses GPU texture compression (BC/ETC/ASTC) for artwork. A search of the iced and Zed renderers for
those formats found nothing.

## GPUI 0.3.7 (what Relics runs on)

Where the pixels live:

- `RenderImage` holds the decoded frames in BGRA, in a private field `data` (`gpui-pre/src/assets.rs` L42-L49).
  There is no public way to empty that field and keep the `ImageId`.
- `paint_image` looks up the atlas by `ImageId`. On a miss it reads `data.as_bytes(frame_index)` and calls
  `.expect("It's the caller's job to pass a valid frame index")` (`window.rs` L4890-L4906). So the CPU bytes must
  exist whenever the atlas has no tile for the image.
- The atlas loses all tiles in two cases, and paint then uploads again from the CPU bytes:
  `WgpuAtlas::clear` after more than 5 GPU errors in a row (`gpui-pre-wgpu/src/wgpu_renderer.rs` L1154-L1160), and
  `handle_device_lost` (`wgpu_renderer.rs` L2265, `wgpu_atlas.rs` L102-L110). The comment says the atlas
  "will lazily recreate textures as needed on subsequent frames".
- Decoding: `ImageAssetLoader` reads the whole file and decodes it with the `image` crate at full size
  (`elements/img.rs` L619-L737). A static image goes through `DynamicImage::into_rgba8`, then an in-place swap to BGRA
  (`platform.rs` L2923-L2938). **Inferred:** a JPEG decodes to RGB8 first, so for a moment the decode needs 3 + 4
  bytes per pixel.
- Upload: `upload_texture` copies the bytes into a `pending_uploads` vector (`swizzle_upload_data` always calls
  `to_vec`), and `before_frame` writes them with `queue.write_texture` (`wgpu_atlas.rs` L256-L290, L381-L392).
  **Inferred:** each new poster has a third, short-lived copy until the next frame.

The atlas:

- Images go into the `Polychrome` kind, the same kind as color emoji (`platform.rs` L1390-L1402).
- A new atlas texture is at least 1024×1024 in the window's color format (`wgpu_atlas.rs` L183-L199), so 4 MiB at
  BGRA8.
- `remove` frees a tile. It frees the whole texture only when no tile in it is left (`wgpu_atlas.rs` L139-L157).
  **Inferred:** one poster or emoji that stays can keep a 4 MiB texture alive. A 300×450 poster (150 logical px at
  scale 2) fills about one sixth of a page, so up to six posters share one texture.
- `App::drop_image` removes the tiles of an image from every window (`app.rs` L2845-L2856). GPUI never evicts
  tiles by itself.

GPU memory is often system memory. A Zed user measured the atlas leak in their GTT memory (`drm-memory-gtt` in
`/proc/<pid>/fdinfo`) and wrote: "On my integrated GPU that is system RAM, so it showed up as ~23 GiB of RAM in use with
no visible owner" ([zed#67563](https://github.com/zed-industries/zed/issues/67563)). **Inferred:** on a laptop with
an integrated GPU, each poster that Relics shows uses system RAM twice: once in the `RenderImage` and once in the atlas.

## Zed and GPUI upstream

What Zed does in the app (`48293a7`):

- The image viewer keeps the encoded file (`gpui::Image`), the `RenderImage`, and the atlas tile. On close it
  calls `drop_image` and `remove_asset` (`crates/image_viewer/src/image_viewer.rs` L75-L95, L155-L163).
- Project images decode at full size (`crates/project/src/image_store.rs` L157-L186).
- The `image_gallery` example shows the intended pattern: an LRU by item count that calls `cx.drop_image` on
  eviction (`crates/gpui/examples/image_gallery.rs` L136-L230). `ImageCache` came in
  [#27774](https://github.com/zed-industries/zed/pull/27774) "so it can actively release its cached images".
- Allocator: `mimalloc` is an optional dependency behind `#[cfg(feature = "mimalloc")]`
  (`crates/zed/Cargo.toml` L166, `crates/zed/src/main.rs` L91-L93). **Inferred:** release builds use the system
  allocator, because no file in `script/` or `.github/` names the feature.

What upstream says about freeing memory:

- [#19772](https://github.com/zed-industries/zed/pull/19772) (merged 2024-11) added `drop_image`. Its author: before
  it, a sprite "would remain in video memory once added until the window was closed".
- [#46779](https://github.com/zed-industries/zed/pull/46779) (merged 2026-01) reverted a fix that dropped atlas entries
  when an image tab closed. Its author, who merged it, wrote that "the atlas entry needs to live as long as a particular
  `Arc<Image>` lives", and that "only `RetainAllImageCache` in Zed does any kind of image cleanup, and any other image
  usages will leak memory".
- [#67659](https://github.com/zed-industries/zed/pull/67659) (open, by the same author, created 2026-11-30) proposes:
  tiles over 512 px in their own exact-size textures, image pages apart from glyph pages, an
  "allocation-aware `64 MiB` LRU eviction for inactive image tiles/pages", and "`Weak<RenderImage>` auto-reaping".
  So the atlas tile would live as long as the `RenderImage`, and the LRU evicts tiles that GPUI can upload again
  from that `RenderImage`.
- [#60791](https://github.com/zed-industries/zed/pull/60791) (open) proposes `Image` and `ImageSmall` atlas kinds
  with 512×512 pages for tiles of 256 px or less, because emoji and glyph tiles kept image pages alive.
- [#67653](https://github.com/zed-industries/zed/pull/67653) (closed): "Removing a tile is safe when another view
  shares the image: `paint_image` re-uploads a tile on demand."
- No issue or pull request found proposes freeing the CPU copy of a `RenderImage` after upload. Every proposal above
  keeps the CPU copy as the source for a new upload.

## iced and libcosmic

iced (`280cd8f`) and the pop-os fork that libcosmic uses (`115018b`) have the same image cache.

- `raster::Memory` is an enum: `Host(Image)` holds the decoded pixels, `Device { entry, .. }` holds only an atlas
  entry (`wgpu/src/image/raster.rs` L13-L23).
- `upload_raster` uploads a `Host` image and then replaces the entry with `*memory = Memory::Device { .. }`
  (`wgpu/src/image/cache.rs` L191-L240). That drops the CPU pixels. Images of 2 MiB or more upload on a worker thread.
- The app keeps the encoded bytes or the path in its `image::Handle` (`core/src/image.rs` L74-L104). After a trim,
  the next draw decodes from the handle again.
- `Cache::trim` runs after each frame that inserted an image. It keeps an entry only if this frame drew it (`hits`)
  or an explicit `Allocation` holds it, and frees the atlas entry of every other image (`raster.rs` L78-L117; call in
  `wgpu/src/lib.rs` L150-L156).
- The atlas is a 2048×2048 texture array, RGBA8 (`wgpu/src/image/atlas.rs` L13-L14, L60-L73).
- Decoding is at full size, with EXIF rotation (`graphics/src/image.rs` L46-L140).

libcosmic adds allocator settings (`src/malloc.rs`):

- `mallopt(M_MMAP_THRESHOLD, 128 * 1024)` by default (`src/app/settings.rs` L44-L45, L103; applied in
  `src/app/mod.rs` L136-L137). The comment: "Prevents glibc from hoarding memory via memory fragmentation."
- `malloc_trim(0)` after every `update` and every `view` on glibc (`src/app/cosmic.rs` L543-L544, L757-L758,
  L770-L771).

COSMIC Files (`f120c0c`) builds thumbnails in freedesktop size buckets of 128, 256, 512 and 1024 px and stores them on
disk (`src/thumbnail_cacher.rs` L320-L352). It shows them with `Handle::from_path`, so the iced cache above
applies. The default is 4 thumbnail jobs and a 2000 MB limit for one job (`src/config.rs` L335-L350). jemalloc is an
optional feature that is not in the default set. With it, the app turns off libcosmic's `mallopt` call
(`Cargo.toml` L118-L134, `src/lib.rs` L236-L239).

## Tsukimi

Tsukimi (`7dbc627`) is a Jellyfin and Emby client with poster grids, so it is the closest match to Relics.

- Grids are `gtk::GridView` (`ui/widgets/tuview_scrolled.rs` L80). GTK makes widgets only for the visible rows and
  reuses them.
- On unbind, a list item resets its picture: it cancels the load and calls `set_paintable(None)`
  (`ui/widgets/utils.rs` L41-L47, `ui/widgets/tu_list_item.rs` L490-L495, `ui/widgets/picture_loader.rs` L192-L203).
  **Inferred:** a poster that leaves the screen has no remaining reference, so its texture is freed.
- No decoded-image cache exists. Each bind decodes again from the file on disk (`client/jellyfin_client.rs`
  L655-L700).
- Before it loads an item image, the loader waits 80 ms and checks whether the load was cancelled
  (`picture_loader.rs` L26, L256-L275). So posters that scroll past fast are never decoded. A semaphore limits
  decodes to the CPU count (L27-L32).
- Downloads ask the server for at most 300×300 for posters and 1280×800 for backdrops (`jellyfin_client.rs`
  L663-L690).
- Decoding uses glycin (`ui/widgets/image_paintable.rs` L115-L135).

## Delfin

Delfin (`820b466`, newest commit 2024-11-29):

- Each tile downloads the image, decodes it to a `Pixbuf`, scales it to the tile size in logical pixels
  (133×200 for a cover), and keeps a `gdk::Texture` (`delfin/src/library/media_tile.rs` L29-L47, L317-L390). Covers ask
  the server for `fillWidth=200` (`jellyfin_api/util/images.rs` L126-L127).
- The grid is a `gtk::FlowBox` that makes one tile for every item of the page and keeps them in a `Vec`
  (`library/media_grid.rs` L10-L60). **Inferred:** every texture of the page stays in memory while the page is open.
- **Inferred:** the scale ignores the display scale factor, so covers are blurry at scale 2 but use one quarter of
  the memory.

## Fractal, glycin and Loupe

Fractal (`c38d053`):

- Timeline thumbnails are at most 600×400, times the scale factor (`src/utils/media/image/mod.rs` L36-L40,
  L371-L375). Fractal asks the server for a thumbnail when the original is larger than that by 200 px or more, or larger
  than 1 MB (L47-L61).
- It also passes the wanted size to glycin with `FrameRequest::set_scale` (L116-L140, L404-L414).
- The request queue runs at most 20 requests at once and removes a request once it has sent the result
  (`src/utils/media/image/queue.rs` L31-L73, L432-L437). **Inferred:** it keeps no decoded cache, and widgets own
  their textures.

glycin (`e2ea3b3`):

- Only the SVG loader reads `frame_request.scale` (`glycin-loaders/glycin-svg/src/lib.rs` L220). No raster loader
  reads it. glycin's own thumbnailer resizes after the decode (`glycin-thumbnailer/src/lib.rs` L84-L110).
  **Inferred:** the scale request does not lower the decode memory of a JPEG or PNG.
- glycin keeps the decoder's pixel format: `image::ColorType::Rgb8` becomes `MemoryFormat::R8g8b8`
  (`glycin-utils/src/image_rs.rs` L189-L193). So an opaque JPEG stays at 3 bytes per pixel on the CPU side.
  A caller can limit the formats with `set_accepted_memory_formats` (`glycin-core/src/gobject/loader.rs` L116-L120).

Loupe (`b9fc214`) shows one large image, not a grid. It cuts the image into tiles per zoom level and keeps only the
tiles in an area a little larger than the viewport (`src/decoder/tiling.rs` L333-L370; called from
`src/widgets/image/loading.rs` L111).

## Amberol and Shortwave

- Amberol (`bf24055`) scales each cover to 384 px ("192px, but we need to account for HiDPI") with
  `scale_simple` (`src/utils.rs` L31-L65). It keeps one `CoverArt` per album in a global `HashMap`, keyed by album and
  artist, so the tracks of an album share one texture. The map is cleared with the queue
  (`src/audio/cover_cache.rs` L18-L40, L224-L226; cleared in `src/audio/queue.rs` L178-L180 and `src/audio/player.rs` L536-L537).
- Shortwave (`95d5ac5`) draws each station cover at the size it is shown, and caches the result on disk under a key
  that holds the size (`cover:favicon-{size}-{url}`) (`src/api/station_cover.rs` L172-L186, L214-L240). The next load
  decodes the small file. Downloads run `max(cpus / 2, 2)` at once (`src/api/texture_loader.rs` L38).

## psst and spotify-player

- psst (`2d684f2`) keeps decoded `ImageBuf`s in an LRU of 256 entries, with a disk copy of the encoded file
  (`psst-gui/src/webapi/cache.rs`, `IMAGE_CACHE_SIZE`). It picks the smallest image variant that Spotify offers
  that is at least the display size (`Image::at_least_of_size`, `psst-gui/src/data/album.rs` L58-L60). The bound
  is a count, not bytes.
- spotify-player (`8d17ede`) draws covers in the terminal. It keeps decoded `DynamicImage`s in a
  `TtlCache` with 64 entries (`spotify_player/src/state/data.rs` L62, L80) and decodes at full size
  (`spotify_player/src/client/mod.rs` L1818-L1827).

## What fits Relics

Relics today (`src/artwork.rs`, `src/allocator.rs`): an LRU of decoded images, at most 64 MB of decoded RGBA; a
disk copy shrunk to the target width (`shrink`, a JPEG at quality 90); eviction with `cx.drop_image`; an image
that this frame drew is never evicted (`evictions`); queued downloads that this frame did not draw are dropped
(`unwanted`); `mallopt(M_MMAP_THRESHOLD, 128 KiB)`, the same value as libcosmic. The poster grid is a
`uniform_list`, so it draws only the visible rows (`src/grid.rs` L359-L360).

Sizes, **inferred** from `POSTER_WIDTH` = 150 (`src/grid.rs` L25) and a 2:3 poster: 135 KB at scale 1 and 540 KB at
scale 2 for each copy. 64 MB holds about 120 posters at scale 2. One screen of a grid holds a few dozen.

Ranked by memory saved, then by risk:

1. **Keep only what is on screen, plus a small margin (option a).** Prior art: Tsukimi (texture cleared on unbind,
   no in-memory cache) and iced (anything not drawn in the last frame is trimmed). In Relics this is a smaller
   `MEMORY_LIMIT`, because `evictions` already keeps everything that the frame drew. Each eviction also frees the
   atlas tile, so it saves memory on both sides: up to about 64 MB minus one screen, on the CPU and in the atlas.
   Risk: low; no change to GPUI. Cost: scrolling back decodes again from the shrunk disk file. Copy Tsukimi's
   short wait before a decode, so posters that scroll past fast are never decoded.
2. **Call `malloc_trim(0)` after an eviction (libcosmic).** libcosmic calls it after every update and view. Relics
   already returns large buffers through the mmap threshold, so this only helps the small-allocation heap. Saving:
   not known; measure RSS before and after. Risk: low. Calling it once after an eviction, not every frame, avoids an
   unmeasured cost per frame.
3. **Drop the CPU copy once the atlas has the tile (option b).** Prior art: only iced (`Host` → `Device`). It saves
   the CPU copy of the posters on screen (inferred: a few MB to a few tens of MB). GPUI 0.3.7 cannot do it without a
   patch: `RenderImage::data` is private, `paint_image` needs the bytes on every atlas miss, and the atlas drops all
   tiles after a device loss or more than 5 GPU errors. A patch would need a way to decode again from the disk file
   inside paint. Upstream is moving the other way: #67659 ties the tile lifetime to the `RenderImage`. Risk: high,
   because the patch is a fork of gpui-pre to carry, and a mistake panics in paint.
4. **Image-only atlas pages and exact-size textures for big tiles.** These are open upstream pull requests
   (#67659, #60791). They save the slack of half-empty 4 MiB pages, which one emoji or poster can keep alive. Relics
   cannot get this without a fork; wait for a gpui-pre release with it. Risk for Relics: none until then.
5. **A smaller pixel format or texture compression.** No project found does this for artwork. GPUI uploads only
   BGRA8. glycin keeps 3-byte RGB on the CPU side only. Not worth a fork.

Already done in Relics, with prior art: decoding at the displayed width from a shrunk disk file (Shortwave caches the
drawn size; Delfin, Tsukimi and psst ask the server for a small variant), a byte-based bound (psst and spotify-player
bound by count, Zed #67659 proposes 64 MiB), and the 128 KiB mmap threshold (libcosmic).

## Not verified

- No app was run, so no memory figure here is measured. The sizes in "What fits Relics" are arithmetic.
- GTK's own texture handling (whether GSK keeps the CPU copy of a `GdkMemoryTexture` after upload) was not read.
  The GTK rows say "GTK decides".
- Whether atlas textures count in the RSS of Relics depends on the GPU driver. Only the Zed report above (amdgpu,
  GTT) was read.
- Zed #67659 and #60791 are open. Their design can change before a merge.
