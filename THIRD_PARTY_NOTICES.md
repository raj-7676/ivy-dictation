# Third-party notices

Ivy's own code is under the MIT License with the Commons Clause condition: free to use, change and share,
not for sale (see [LICENSE](LICENSE)). It is built on the open-source work below. Everything listed allows
free use, changes and redistribution, as long as the notices are kept.

## The speech model

`ivy-lite-Q8_0.gguf` and `mmproj-ivy-lite-f16.gguf` are a fine-tuned version of
**Qwen3-ASR-1.7B** by the Qwen team, Alibaba Cloud, licensed under the **Apache License 2.0**
(full text: [LICENSES/Apache-2.0.txt](LICENSES/Apache-2.0.txt)).

Changes made by the Ivy project: the model was fine-tuned with LoRA on real human speech (with
human-made transcripts) and scripted self-correction paragraphs, so that it writes what the speaker
means. The fine-tune was merged into the weights and converted to GGUF (Q8_0 language model,
F16 audio projector) for llama.cpp. The fine-tuned model is distributed under the Apache 2.0 license with the
Commons Clause condition (free to use, not for sale; [LICENSES/IVY-MODEL-LICENSE.txt](LICENSES/IVY-MODEL-LICENSE.txt)).
The original Qwen3-ASR-1.7B stays under the plain Apache 2.0 license from its authors.

## The helper model

`ivy-helper-Q4_K_M.gguf` guesses the next words, which the speech model then checks. It is
[Qwen3-ASR-1.7B-dflash2](https://huggingface.co/wilsonzheng0327/Qwen3-ASR-1.7B-dflash2) by wilsonzheng0327, licensed under
the **Apache License 2.0** ([LICENSES/Apache-2.0.txt](LICENSES/Apache-2.0.txt)). Change made by the Ivy project: converted to
GGUF and quantized to Q4_K_M. Its method, DFlash2, is described at [inco.ai](https://inco.ai/blog/dflash2/); Ivy's code for it
follows llama.cpp's.

## The Grammar and Formal model (downloaded only when the user asks)

`ivy-rewrite-Q4_K_M.gguf` is **og-tone-qwen3.5-4b v1.0.0** by the [OGrammar](https://github.com/zazzn/ogrammar)
project ([model page](https://huggingface.co/zazzn/og-tone-qwen3.5-4b)), licensed under the
**Apache License 2.0** ([LICENSES/Apache-2.0.txt](LICENSES/Apache-2.0.txt)). It is itself a modified version of
[Qwen3.5-4B](https://huggingface.co/Qwen/Qwen3.5-4B), Copyright (c) Alibaba Cloud / Qwen team, Apache License 2.0.

Change made by the Ivy project: the file's tensor layout was converted for the llama.cpp version Ivy ships.
The weights are unchanged.

From the model's own notice: the base weights were fine-tuned with QLoRA on tone-rewrite and proofreading data,
merged and quantized to Q4_K_M. Its training inputs include sentences from the Leipzig Corpora Collection
(https://wortschatz.uni-leipzig.de, CC BY 4.0; Wikipedia-derived text CC BY-SA) and Tatoeba
(https://tatoeba.org, CC BY 2.0 FR), and synthetic texts and targets generated with the DeepSeek and Qwen models.

## Bundled in the installer

Setup carries Microsoft's **Visual C++ Redistributable for Visual Studio 2015-2022 (x64)**, unmodified and
signed by Microsoft, and runs it only on PCs that lack a recent enough Visual C++ runtime. It is
redistributed under the Visual Studio redistribution terms; its own license is shown and accepted when it
installs.

## Libraries and data

| Component | Used for | License |
|---|---|---|
| [llama.cpp](https://github.com/ggml-org/llama.cpp) (via the `llama-cpp-2` / `llama-cpp-sys-2` crates, vendored with patches) | Running the models on GPU (Vulkan) or CPU | MIT |
| llama.cpp pull requests [30036](https://github.com/ggml-org/llama.cpp/pull/30036) (Yiwei Shao) and [33343](https://github.com/ggml-org/llama.cpp/pull/33343) (RonaldS-8) | Faster matrix multiplication on processors with VNNI instructions | MIT |
| [Tauri](https://tauri.app) | Desktop app framework and installer | MIT or Apache 2.0 |
| [React](https://react.dev), [Vite](https://vite.dev), [Tailwind CSS](https://tailwindcss.com), [Motion](https://motion.dev), [Lucide](https://lucide.dev) | User interface | MIT / ISC |
| "English Animals in Snow" by C. J. Cornish, read by a LibriVox volunteer ([LibriVox](https://librivox.org), Short Nonfiction Collection Vol. 101) | One minute of it, played a little faster and with the sound of a room, is the speech Ivy times a PC with | Public domain |
| [cpal](https://github.com/RustAudio/cpal) | Microphone capture | Apache 2.0 |
| SymSpell English frequency dictionary by Wolf Garbe | Tells English from other languages before a Formal rewrite | MIT ([src-tauri/data/en-80k.LICENSE.txt](src-tauri/data/en-80k.LICENSE.txt)) |
| Unbounded, Gabarito (via Fontsource) | Fonts | SIL Open Font License 1.1 |
| [kbsim](https://github.com/tplai/kbsim), Copyright (c) Thomas Lai | The sound of the keys in the setup (`src/assets/sounds`) | MIT |
| [ThreeJSFerrofluid](https://github.com/SUDARSHANCHAUDHARI/ThreeJSFerrofluid) | The honeycomb of spikes in the setup's rendered films (`scripts/machines/magnet.py`) | MIT |
| [Poly Haven](https://polyhaven.com), HDRI "White Studio 01" | Studio light in the rendered films and pictures | CC0 |

The complete list of Rust and npm dependencies, with versions, is in `src-tauri/Cargo.lock` and
`package-lock.json`. Each package's own license file is included in its source.
