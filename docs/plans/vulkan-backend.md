# Plan: a raw Vulkan backend (2026-12-02)

The founder wants to try a raw Vulkan backend for more FPS. This plan says what we know, what Vulkan could gain, what wgpu can already give us, and how to try it in small steps. wgpu stays the default.

Short answer: the numbers we have say most frames are GPU-bound or driver-bound, not wgpu-bound. Do the wgpu-side wins first. Start the Vulkan backend only if the go/no-go measurement in step 5 says so.

## 1. Where frame time goes today

### What one frame does (from the code, `crates/mako-render/src`)

- **Passes.** One `world` render pass for almost everything: sky, far terrain, terrain opaque and cutout, boxes, shadows, entities, block entities, cracks, outline, translucent terrain, weather, clouds, particles, beacon beams, and (when no blur is active) hand, water and screen overlays, HUD and GUI item models. With GPU culling the world pass is split in two (`world` and `world late`) around the late cull compute pass. Extra passes only when needed: `hand`, `ui`, `gui models`, `ui over models`, blur, motion blur, panorama. Two compute passes for culling (`cull_early`, `cull_late`) when GPU culling is on. Timestamp queries on one frame in eight, only in benchmark and frame stats runs.
- **Pipelines.** About 25 render pipelines and the cull compute pipelines, all built at start (`create_render_pipeline` in 18 modules). A typical frame switches pipeline about 15 to 25 times: terrain kinds (3), sky parts (4), clouds, entities, tiles, particles, weather, overlays, UI.
- **Bind groups.** One bind group per module, set once per module draw. About 15 to 20 `set_bind_group` calls per frame. Bind groups are created at start or when a texture changes, not per frame.
- **Draw calls.** Terrain uses `multi_draw_indexed_indirect` (or `multi_draw_indexed_indirect_count` with GPU culling): one call per vertex page and per terrain kind. A page holds 4 M vertices on a discrete GPU and 256 K on an iGPU, so a radius 12 world is a handful of multi-draw calls for opaque and cutout. Translucent terrain is still drawn per section, back to front. Entities, HUD and particles are batched (one or a few draws each). The bench counted 747 to 794 section draws per frame at radius 12 and 2750 at radius 32 before multi-draw; with multi-draw these become a few API calls, but the GPU still runs every sub-draw.
- **Buffer uploads.** A still frame makes 2 `write_buffer` calls: the shared frame uniform buffer and the frame arena (entity, HUD, particle and shadow vertices, about 123 KB at the founder's settings). Plus the indirect command upload for terrain and sky, fog and cull records when they change. Chunk meshes upload when sections change, budgeted by `MeshQueue`. Each `write_buffer` makes wgpu create a staging buffer and copy.
- **Threads.** Main thread: prepare and record. `mako-encode` thread: `encoder.finish()`. `mako-render` thread: apply queued writes, submit, present (with a 1 ms or 0.5 ms present pacer when VSync is off). At most two frames in flight.

### Numbers we already have (`docs/benchmarks.md`)

| Machine | What limits the frame | Source |
| --- | --- | --- |
| Laptop, Ryzen 5 PRO 5650U, Vega 7 iGPU, RADV | GPU: 1.4 to 3.5 ms per frame. Vertex work and triangle setup of tiny quads, then terrain cutout (leaves). CPU work is hidden behind the GPU | "Frame time round 3", "Laptop FPS at render distance 16" |
| PC, Ryzen 7 5800X, RX 6650 XT, D3D12, 1280x720 | GPU frame about 0.2 ms. CPU per frame: `finish` about 80 µs (encode thread), writes plus `submit` about 80 µs (render thread). 320x180 nearly doubles FPS, so even here the GPU is still part of the limit | "Windows FPS and world start (2026-11-15)" |
| Same PC, Vulkan instead of D3D12 | AMD driver acquire and present: 190 to 340 µs plus 285 to 325 µs per frame, 75 to 80 % of the frame. D3D12 is 36 to 52 % faster | "Windows FPS ceiling (2026-11-12)", decision 2026-11-15 |
| Same PC, wgpu cost alone | Empty encoder 1.6 µs, empty pass 10 µs, pass with depth 11 to 16 µs. The real frame costs 66 µs in `finish` with every draw skipped, so most of `finish` is fixed wgpu work per command buffer | "Windows FPS and world start" |
| Tried: one multi-draw-indirect per pass instead of 747 draws | No FPS gain on the laptop (787 vs 765 FPS) | "Tried and dropped" |

### What this means

- **wgpu CPU overhead** (our estimate): about 80 µs in `finish`, a part of the 80 µs of writes plus `submit`, and some of the 60 to 85 µs of prepare and encode. Roughly 100 to 150 µs per frame, spread over three threads. This matters only when the frame is shorter than about 300 µs, that is above about 3,000 FPS, on a fast GPU.
- **Our own design costs:** triangle count (tiny quads, no face merging), leaves (cutout with `discard`), clouds drawn twice, post and blur passes, translucent per-section draws. These are GPU costs. A new API does not change them.
- **Driver costs:** acquire and present. Raw Vulkan calls the same driver functions (`vkAcquireNextImageKHR`, `vkQueuePresentKHR`), so the AMD Windows Vulkan present cost stays. Raw Vulkan cannot make Vulkan on that PC faster than D3D12 in the present path.

### What we cannot know without running it

- How much of `finish` and `submit` is wgpu tracking, barriers and validation, and how much is the driver. Tracy with wgpu's own `profiling` spans can split it (step 0).
- NVIDIA and Intel numbers. We have no runs on them.
- Whether raw Vulkan's empty frame is faster than wgpu's empty frame (0.23 ms on the laptop, "nothing drawn"). This is the cheapest real test (step 6).

## 2. What raw Vulkan (`ash`) could gain, and what wgpu already allows

`ash` is MIT/Apache-2.0, so the license is fine. It is a thin unsafe binding; all safety is ours.

| Gain | Raw Vulkan | In wgpu 30 today | Worth it for us? |
| --- | --- | --- | --- |
| Less CPU per command buffer (no resource tracking, no automatic barriers, no validation) | Yes, the main real gain. We write barriers by hand | Partly: release builds already turn off indirect validation and instance validation. Render bundles (`RenderBundle`) record static draw lists once and replay them cheaply | Only above about 3,000 FPS |
| Multi-draw-indirect | `vkCmdDrawIndexedIndirectCount` | Already used (`MULTI_DRAW_INDIRECT_COUNT`, `INDIRECT_FIRST_INSTANCE`) | Already have it |
| Fewer multi-draw calls (one per kind, not per page) | One big buffer with device addresses or one large vertex buffer | Possible: bigger pages or one vertex buffer with `base_vertex`, inside `max_buffer_size` | Small CPU win, test it |
| Persistent mapped buffers (write the frame arena straight into GPU-visible memory) | Yes, `HOST_VISIBLE` memory mapped once | Not directly. `Queue::write_buffer_with` writes into wgpu's staging memory without our extra copy; `util::StagingBelt` reuses staging buffers; `MAPPABLE_PRIMARY_BUFFERS` (native only) lets iGPUs map vertex buffers | Small. 123 KB per frame is cheap |
| Bindless textures (descriptor indexing) | Yes | Native features: `TEXTURE_BINDING_ARRAY`, `PARTIALLY_BOUND_BINDING_ARRAY`, non-uniform indexing (Vulkan, D3D12, Metal) | Low: we already have one bind group per module and few switches |
| Push constants | Yes | Native feature (`PUSH_CONSTANTS`, called immediates in newer wgpu) | Low: we already use one shared uniform buffer |
| Pipeline cache on disk | `VkPipelineCache` | `wgpu::PipelineCache` with `Features::PIPELINE_CACHE` (Vulkan only) | Startup only (about 150 to 200 ms cold start, `2026-11-14-performance-ideas.md` item 2). No FPS change |
| Async transfer queue for chunk uploads | Yes, a separate transfer queue | No, wgpu has one queue | Helps loading and 1 % lows while chunks stream, not average FPS |
| Present control (`VK_EXT_swapchain_maintenance1`, `VK_KHR_present_wait`) | Yes | Partly hidden by wgpu | Maybe better pacing on Linux. Not more FPS |

**Expected gain of raw Vulkan:**

- iGPU laptops and any GPU-bound frame: about 0 %.
- Fast desktop GPU at 4,000 to 5,000 FPS on D3D12: if raw Vulkan cuts the 100 to 150 µs of wgpu work to about 30 µs, and the present path is as fast as D3D12's, best case +30 to +60 % top FPS. On AMD Windows the Vulkan driver's present path is slower than D3D12, so the real gain there may be zero or negative.
- Players do not see FPS above their refresh rate. The gain is mostly a benchmark number.

## 3. Design

### Rules

- wgpu stays the default and the fallback: D3D12 first on Windows, Metal on macOS, Vulkan and GL on Linux, as `backend_candidates()` does now.
- Raw Vulkan is opt-in: a new value in the launcher's Graphics API setting ("Vulkan (experimental)"), passed as `--prefer-backend vulkan-raw`. If it fails to start, the client falls back to the wgpu candidates. The existing rule (two failed sessions with a chosen API puts the launcher back on automatic, plus safe mode) covers crashes.
- Raw Vulkan is behind a cargo feature (`vulkan-raw`) and is not built for macOS.
- The 1.8.9 look stays pixel-identical. Scene shots (`.github/workflows/scene-shots.yml`, lavapipe on the Linux runner) must match the wgpu output byte for byte, or within the same small differences that D3D12 and Vulkan already have between them. lavapipe is a Vulkan driver, so the raw backend can run in the same CI job.
- One shader source. WGSL stays the source. For raw Vulkan, `naga` (MIT/Apache, already a wgpu dependency) turns WGSL into SPIR-V at build time. No second set of shaders.

### Shape: a frame description, two executors

A full "GPU backend" trait over every wgpu call would be huge (25 pipelines, textures, samplers, render targets, readback). Instead:

1. The renderer modules stop calling `wgpu::RenderPass` directly. Each module writes its part of the frame into a backend-neutral **frame description**: passes, attachments, pipeline ids, bind set ids, buffer ranges, draw and multi-draw commands, timestamp marks. Plain data, no API objects.
2. A small trait owns resources and runs a frame description:

   ```rust
   pub trait GpuExecutor {
       fn create_buffer(&mut self, desc: &BufferDesc) -> BufferId;
       fn create_texture(&mut self, desc: &TextureDesc) -> TextureId;
       fn create_pipeline(&mut self, desc: &PipelineDesc) -> PipelineId;
       fn write(&mut self, buffer: BufferId, offset: u64, bytes: &[u8]);
       fn run_frame(&mut self, frame: &FrameDesc) -> Result<FrameOutcome, RenderError>;
   }
   ```

3. `WgpuExecutor` is the current code, moved behind the trait. `VulkanExecutor` lives in a new crate `mako-render-vk`.

The frame description is also useful without Vulkan: it can be checked in tests (draw counts, pass order) with no GPU.

### Modules that change, in order

1. `gpu.rs`: device, surface and frame submission split from frame recording. Backend choice gets a third kind besides wgpu backends.
2. `frame_uniforms.rs`, `frame_arena.rs`, `queue_gate.rs`: writes go through `GpuExecutor::write`.
3. `world_renderer.rs`, `cull.rs`, `arena.rs`, `lod.rs`: terrain, culling and pages. The biggest and hottest part, done first in Vulkan.
4. `sky.rs`, `clouds.rs`, `entities.rs`, `boxes.rs`, `shadows.rs`, `tiles.rs`, `crack.rs`, `outline.rs`, `particles.rs`, `weather.rs`, `water_overlay.rs`, `screen_overlay.rs`.
5. `ui.rs`, `blur.rs`, `motion_blur.rs`, `panorama.rs`, `gpu_timing.rs`, screenshots and capture readback.
6. `mako-client` (backend flag, fallback), `mako-launcher` (setting, Quick setup includes `vulkan-raw` on Windows and Linux), `mako-bench` (`--backend vulkan-raw`).

### `unsafe`

The workspace forbids `unsafe_code`. `mako-render-vk` would be the only crate that opts out (its own `[lints]` instead of `lints.workspace = true`). Inside it, `unsafe` only in small modules (device, memory, swapchain, commands), each block with a one-line `// SAFETY:` reason. Everything else stays `forbid`. This needs its own decision row when step 6 starts.

## 4. Steps (small PRs)

Every step has a benchmark gate: `mako-bench` hills (radius 12, 1280x720, 3000 frames) and `mako-client --benchmark --no-mobs`, at least 4 interleaved pairs, foreground, before and after, on the RX 6650 XT PC and the Vega laptop when a run is possible there. Report FPS, 1 % low, GPU frame and the CPU stage times. A step that makes FPS worse on either machine is not merged. Steps that do not touch rendering output also run the scene shots and must match.

### Phase A: wgpu-side wins (no new backend)

0. **Measure wgpu's share.** Add `profiling` spans around record, `finish`, queued writes, `submit`, acquire and present, and a `cpu_wgpu_us` field in the benchmark JSON. Run Tracy once with wgpu's own spans on the PC (D3D12 and Vulkan) and the laptop. Write the split into `benchmarks.md`.
   Done when: the benchmark JSON shows how many µs per frame are wgpu work, on both machines. Gate: FPS unchanged within noise.
1. **Pipeline cache on disk (Vulkan).** `wgpu::PipelineCache` with `Features::PIPELINE_CACHE`, saved in the client cache folder, ignored if the driver or wgpu version changed.
   Done when: the second start on Vulkan creates pipelines faster (log `gpu_init`). Gate: startup time before/after; FPS unchanged.
2. **Render bundles for static draw lists.** Record terrain (opaque, cutout), sky and clouds into `RenderBundle`s, rebuilt only when pages, pipelines or the group list change. Indirect buffers still change every frame by content.
   Done when: `finish` time drops on the PC and scene shots match. Gate: `finish` µs and FPS on the PC; laptop not worse.
3. **Fewer terrain multi-draws.** One vertex buffer for all pages (or bigger pages), so each terrain kind is one multi-draw call.
   Done when: terrain is one multi-draw per kind, scene shots match. Gate: CPU encode µs and FPS.
4. **Cheaper uploads.** Frame arena and frame uniforms through `write_buffer_with` or a reused staging ring, so no staging buffer is created per write.
   Done when: no per-frame staging buffer creation in Tracy. Gate: render thread µs and FPS.
5. **Go/no-go review.** Repeat step 0's measurement on main after steps 1 to 4. Apply the rule in section 6. Record the result in `decisions.md`.
   Done when: a decision row says go or no-go, with the numbers.

### Phase B: raw Vulkan (only after "go")

6. **Spike: empty frame.** New crate `mako-render-vk` with `ash`: instance, device, swapchain on Windows, X11 and Wayland (`raw-window-handle`), clear and present, with the same present pacer. Not wired to the game. `mako-bench --empty --backend vulkan-raw` vs wgpu Vulkan and D3D12.
   Done when: the empty frame FPS of all three is in `benchmarks.md`. Stop here if raw Vulkan's empty frame is not at least 20 % faster than the best wgpu backend on the same machine.
7. **Frame description, wgpu only.** Move every module to the frame description and `WgpuExecutor`. No Vulkan code yet.
   Done when: scene shots are byte-identical to main and FPS is not worse (the frame description must not add cost).
8. **Terrain in Vulkan.** `VulkanExecutor` runs the world pass with sky, opaque, cutout and translucent terrain and GPU culling. SPIR-V from WGSL with `naga` at build time. Memory with `gpu-allocator` (MIT/Apache).
   Done when: the hills bench scene renders pixel-identical terrain to wgpu Vulkan on lavapipe and on the laptop. Gate: CPU µs per frame and FPS vs wgpu.
9. **Everything else in Vulkan.** Entities, block entities, particles, weather, clouds, hand, UI, blur, panorama, timestamps, screenshots.
   Done when: all scene shots match wgpu on lavapipe.
10. **Opt-in and fallback.** Launcher setting, `--prefer-backend vulkan-raw`, fallback to wgpu on any init error, Quick setup measures it, device-lost handling as on wgpu.
    Done when: a broken Vulkan driver (simulated by an init error) starts the game on wgpu, and two crashes put the launcher back on automatic.
11. **Vulkan-only extras.** Persistent mapped frame arena, transfer queue for chunk uploads, `VK_EXT_swapchain_maintenance1` and `present_wait` for pacing.
    Done when: each is measured on its own and kept only if FPS or 1 % low improves.
12. **Dev build for testers.** Vulkan raw stays "experimental" until testers on NVIDIA, AMD and Intel (Windows and Linux) report no problems.

## 5. Risks

- **Drivers.** Vulkan quality differs a lot. AMD Windows: the present path is already slower than D3D12. Intel iGPUs on Windows: older drivers have Vulkan bugs and slow paths. NVIDIA: usually good. Linux: RADV and NVIDIA are good; Intel ANV is good on new GPUs. Wayland: Mailbox only on GNOME, `tearing-control-v1` only on some compositors; X11 through XWayland behaves differently. wgpu has years of driver workarounds that we would lose and must find again.
- **Pixel drift.** Different depth clear, sampler or blend defaults can change pixels. Scene shots catch it only for the scenes we have.
- **`unsafe`.** Every Vulkan call is unsafe. Wrong barriers or lifetimes give flicker, hangs or device lost, often only on one vendor. Keep it to `mako-render-vk`, small modules, `// SAFETY:` lines, and the Vulkan validation layers in debug and CI (lavapipe).
- **Maintenance.** Two executors double the work for every new render feature (1.21.11 later, mods, shaders). The frame description limits this, but every new pass needs two implementations and two tests.
- **macOS.** The feature is off on macOS; Metal through wgpu stays. CI must keep the macOS build green.
- **Time.** Phase B is several weeks of work for a gain only fast PCs see. The closed beta (early December 2026, 1.8.9 only) comes first.

## 6. Recommendation and the go/no-go number

1. Do Phase A first (steps 0 to 5). These are small, safe, and help every backend, including D3D12 on Windows and Metal.
2. After step 5, measure on the RX 6650 XT PC, D3D12, founder's settings, 1280x720, foreground. Let **W** = wgpu CPU work on the busiest frame thread (record, `finish`, writes, `submit`; not acquire or present), and **F** = frame time.
   - **No-go** if W is under 25 % of F, or if the GPU frame is more than 70 % of F (GPU-bound). Then raw Vulkan can gain at most about 25 %, only on fast PCs, and the risk and upkeep are not worth it.
   - **Go to step 6 (the spike only)** if W is 25 % of F or more on that PC. Then continue to step 7 only if the spike's empty frame is at least 20 % faster than the best wgpu backend.
3. With today's numbers (W about 80 µs of a 200 to 300 µs frame, so about 25 to 40 % on the PC, but under 5 % on the laptop where the GPU takes 1.4 to 3.5 ms), Phase A will likely push W below 25 %. Expect a no-go unless step 0 shows that wgpu's share is larger than we think.
