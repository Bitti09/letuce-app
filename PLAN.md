# Remote-only cleanup and Windows/Android build plan

Goal: streamline the fork so text LLM, TTS voice, image generation, and speech
recognition are remote-only. Keep local embeddings (ONNX Runtime) and the local
companion emotion classifier (Thymos). Only Windows and Android are supported
build targets.

## Current state (WIP commit)

Leaf Rust crates compile (`lettuce-contracts`, `lettuce-database`,
`lettuce-image-generation`, `lettuce-model-hub`, `lettuce-models`,
`lettuce-platform`, `lettuce-providers`, `lettuce-settings`, `lettuce-speech`,
`lettuce-transfer`). `lettuce-app` has not been updated yet and does not compile.

Done so far:

- Deleted `lettuce-local-llm` and `lettuce-providers/src/providers/llama_cpp.rs`.
- Removed llama.cpp/whisper/eSpeak dependencies and feature flags from workspace
  and `lettuce-speech`/`lettuce-platform`; removed `ProviderProtocol::LlamaCpp`
  and llama resolution settings.
- Deleted Whisper runtime and Kokoro runtime/phonemizer/voice modules; removed
  Kokoro enums/config from `lettuce-speech`; removed eSpeak process/library code.
- Deleted local image runtime (`lettuce-image-generation/src/sd_runtime/`),
  local diffusion catalog, CivitAI client, HF image bundle helpers; moved the
  remaining pure helpers (`normalize_lora_keywords`, `parse_size_dimensions`) to
  `helpers.rs` and the LoRA storage port to `lora_library.rs`.
- Removed local-only contract modules (`kokoro`, `local_models`, `hugging_face`,
  image `engine`/`bundles`/`civitai`/`loras`), simplified speech/ASR/TTS
  contracts, removed local ModelLoading/Notice events and local job results.
- Updated database/transfer code for removed enum variants and legacy data:
  local provider kinds (`llamacpp`, `sdcpp`, `diffusers`, `stability`) and
  legacy Kokoro audio providers are skipped during legacy import; related tests
  removed/adapted.
- Build targets limited to Windows and Android:
  - `release.yml` builds only `windows-x64` + signed Android; removed CUDA-only,
    Linux/macOS matrix entries, AUR publishing and related inputs.
  - `build-desktop.yml` reduced to Windows build/bundle/installer collection.
  - Deleted `publish-aur.yml`, `tauri.macos.conf.json`, `entitlements.plist`,
    `apps/tauri/linux/`, GPU/CUDA/Vulkan scripts, and GPU package scripts.
  - `tauri.conf.json` bundle targets set to `["nsis", "msi"]`; Linux bundle
    config removed.
  - `configure-release` action no longer handles macOS/Linux/dev platform
    overrides.
  - `check.yml` no longer runs the Vulkan feature check.

## Remaining steps

### 1. Make `lettuce-app` compile (Rust)

Run `cargo check -p lettuce-app --all-targets --offline` and remove remaining
local-feature wiring rather than adding shims:

- Speech / TTS:
  - Delete `src/speech/kokoro_*.rs`, `src/speech/whisper_*.rs`,
    `src/api/speech/kokoro.rs`, `src/api/speech/whisper.rs`.
  - Replace local Kokoro `ApplicationTtsRuntime` with `RemoteTtsRuntime` in
    `composition.rs` / `api/speech/host.rs`; keep cloud TTS providers only.
  - Make ASR/dictation cloud-only (`CloudAsrRuntime`, `cloud_asr.rs`); keep
    dictation model selection for cloud accounts and remove Whisper-install
    commands (`whisper_catalog`, `whisper_download`, `whisper_delete`,
    `whisper_preload`, `whisper_clear_cache`, local `whisper_models_list`).
  - Remove Kokoro commands (`kokoro_*`, local `tts_*` catalog pieces) and local
    audio provider creation/verification branches.
  - Remove `api/jobs/speech.rs` Kokoro/Whisper lanes and local speech failure
    labels; keep remote TTS and cloud transcription retry logic.
  - Remove `api/jobs/install.rs` Whisper/Kokoro install work and download
    sources. Keep ONNX Runtime and embedding/Thymos installs.
  - Simplify `api/speech/state.rs` legacy-whisper admission state.
- Image:
  - Delete `src/image/local_diffusion*.rs`, `src/api/image/engine.rs`,
    `src/models/hf_image_bundles.rs`, `src/models/civitai_browser.rs`,
    `src/api/jobs/image_tools.rs` local upscale/LoRA pieces as applicable, and
    local image API handlers (`sd_*`, `hf_image_bundle_*`, `civitai_*`,
    `loras_*`, `image_upscale` if local-only).
  - Remove `LocalDiffusionEngine` from `composition.rs`, `api/context.rs`,
    `image/image_providers.rs`, `api/image/generate.rs`, scene image helpers.
  - Remove local `ProgressHandle`/`ImageProgress` plumbing and local-only job
    results; use remote `ImageProviderPort` adapters only.
  - Keep remote image providers (OpenAI-compatible, Gemini, ComfyUI/A1111
    HTTP endpoints if still wanted as remote/self-hosted providers).
- Text LLM:
  - Delete `src/api/models/local.rs`, `src/models/gguf_library.rs`,
    `src/models/gguf_downloads.rs`, `src/models/hf_canonical_preview.rs`,
    `src/models/local_provider_accounts.rs`, HF browser/model download/install
    commands (`hf_*`, `local_model*`, `llama_*`, local `models_dir_*`).
  - Remove local Llama wiring from `generation/provider_runtime.rs`,
    `composition.rs`, `api/context.rs`, `api/worker.rs`, `generation/feature_parameters.rs`,
    `creation`/`companion`/`lorebook` model resolution paths and job install
    handlers (`InstallWork` GGUF/model downloads). Keep Ollama/LM Studio/custom
    remote endpoints and Ollama pull/hub flows.
  - Remove `src/api/models/local_runtime_events.rs` call sites in API/events
    and `files/model_files.rs` local model folder blocking.
- Contracts/DB leftovers:
  - Finish removing local-only DTOs/jobs (`JobResultDto`/`JobSubjectDetail`
    image/LLM leftovers, `local_models` remnants) once app handlers are gone.
  - Decide whether to remove dormant local settings fields from
    `lettuce-models` (`LlamaCppSettings`, `StableDiffusionSettings`,
    `FeatureParameters`, local provider constants) and corresponding DB/sync/
    legacy conversion code. If removed, update stored-data compatibility and
    tests in `lettuce-database`, `lettuce-transfer`, `lettuce-contracts`, and
    `lettuce-app`; otherwise document them as retained storage compatibility
    and delete unused runtime paths only.
  - Remove remaining whisper storage adapter/DB compatibility code if fully
    dropping Whisper (`lettuce-database/src/media/whisper_model_adapter.rs`,
    `lettuce-model-hub/src/whisper.rs`, purge/sync/relocation references).
  - Check `lettuce-model-hub` leftovers (`gguf_*.rs`, `download_planner.rs`,
    `sprout.rs`; keep Ollama/Sprout only if still used).
- Update crate dependencies and unused-dep warnings (`lettuce-image-generation`
  no longer needs model-hub/zip/regex if unused, workspace `windows`/`sysinfo`
  decisions, etc.).

### 2. Android / Gradle cleanup

- Remove eSpeak download task, `prepareEspeakAndroidLibraries`, `preBuild`
  dependency, `espeak-android-bundle.properties`, and `libttsespeak.so` from
  `apps/tauri/gen/android/app/build.gradle.kts` (`jniLibs`).
- Keep `onnxruntime-android` (local embeddings + Thymos still need ONNX).
- Remove stale CMake/GGML env vars (`GGML_NATIVE`) from
  `.github/workflows/build-android.yml` / build scripts if no C++ build remains
  (verify sqlite/ort needs).
- Keep the lean debug APK changes (`isJniDebuggable = false`, no debug-symbol
  packaging) and consider stripping `libc++_shared.so` for another ~7 MiB.

### 3. Frontend and generated bindings

- After `lettuce-app` and `lettuce-tauri` compile, regenerate TypeScript
  bindings (`bun run bindings:generate`) and update checked-in
  `apps/ui/src/api/generated/bindings.ts`.
- Remove UI for removed features and fix TypeScript errors:
  - Kokoro voices pages (`features/settings/voices/*`, `Kokoro*`, voice design
    local pieces), voices settings section/route/tests.
  - Local image UI (`features/settings/image/*` Engine/Catalog/Bundle/Civitai/
    LoRA/ComputePolicy/LocalImageSettings, `LoraSection`, scene image/upscale
    local controls).
  - Whisper/local speech UI (`features/settings/speech/ModelTab.tsx`,
    `ModelPicker.tsx`, `SpeechDownload.tsx`, whisper-language target remnants);
    keep cloud dictation provider/model selection and ASR learning library.
  - Local LLM/model browser UI: `model-browser/*`, `ModelFilePicker.tsx`,
    `ModelLayerPlacement.tsx`, `ModelMemoryFit.tsx`, runtime defaults/editor
    llama.cpp/stable-diffusion panels, onboarding local model paths,
    provider logos/types for removed local kinds.
  - Remove now-unused i18n keys across locales or at least English source
    keys; run UI lint/typecheck/tests.
- Update `apps/ui` tests and fixtures that reference removed commands/types.

### 4. Docs and project metadata

- Update `README.md`, `CONTRIBUTING.md`, `apps/tauri/README.md` (if present) to
  state Windows + Android only, remote-only LLM/TTS/image/STT with local
  embeddings/Thymos, and remove Linux/macOS/iOS/CUDA/Vulkan instructions and
  references to deleted scripts.
- Check `.github/workflows/check.yml` (keep Linux CI checks or move to Windows
  runner if stricter target disablement is desired); validate workflows with
  actionlint.
- Verify `architecture.toml` crate list/count and `scripts/check-architecture.sh`.
- Decide whether to remove `apps/tauri` cfg support/deps for Linux/macOS/iOS
  and `apps/tauri/README` platform docs.

### 5. Verification

- `cargo check -p lettuce-app --all-targets --offline`
- `cargo test -p lettuce-speech -p lettuce-providers -p lettuce-image-generation -p lettuce-database -p lettuce-transfer -p lettuce-app` (or workspace tests on Windows/Android-supported host setup)
- `cargo clippy --workspace --all-targets -- -D warnings` on a machine with
  Tauri deps available
- UI: `bun run typecheck:ui`, `bun run lint`, `bun run test`, `bun run build`
- Android lean build (`./build-android-lean.sh` or equivalent debug APK) and
  inspect APK contents to confirm no llama/whisper/sd/Kokoro/eSpeak pieces.
- Windows build/package via release workflow config (`nsis`/`msi`) and confirm
  only Windows + Android artifacts are produced.
