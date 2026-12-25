# FastEnhancer 48 kHz streaming models

Relay's **Quality** (`mix90.onnx`) and **Balanced** (`small.onnx`) noise
suppression (`crates/relay-client/src/fastenhancer.rs`) runs these two ONNX
graphs with `tract-onnx`. They are embedded in `relay.exe` with
`include_bytes!`. Relay does not modify the files.

They are two of the FastEnhancer Students, trained by nglmercer with Inworld
Voice Isolator as the teacher, on the FastEnhancer architecture by AHN Sung
Hwan. Benjamin chose them in a blind listening test on 25 December 2026
(`docs/audio-low-delay-models-20261225.md`).

| file | bytes | sha256 |
| --- | ---: | --- |
| `mix90.onnx` | 2 089 274 | `5ccb219e92ca15ec3226d8f89745ef89f4c2abc4bf71465c1fd123ec9bf8b7e6` |
| `small.onnx` | 866 956 | `02986810bd4ecfa0b1faf3d69cf874739068ab8579f6e8ebf0671cd102f0bf86` |
| `LICENSE` | 1 070 | `38164c22720cdccceb5f0dbb8f7218dcf17bac97ac536cad2e77c33dfbc45a18` |
| `LICENSE-voice-isolator` | 11 358 | `cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30` |

Sources and licences:

- Models: `https://huggingface.co/melser/fastenhancer-students-onnx`, revision
  `d39ab84b9f56dc9f1f87bd5d8cd6a8b57bd7b6e2`, which mirrors FastEnhancer
  Students v1.4.0. Model card licence: `mit`. It names no copyright holder.
- `LICENSE`: the FastEnhancer architecture's MIT licence
  (`https://github.com/aask1357/fastenhancer`).
- `LICENSE-voice-isolator`: the teacher's Apache-2.0 licence
  (`https://github.com/inworld-ai/voice-isolator`). The teacher itself is not
  included.
- The model card does not say which recordings the models were trained on.

Graph facts: input one hop of raw 48 kHz samples `(1, 320)` for `mix90`,
`(1, 512)` for `small`, and caches that start at zero (`(1, 704)` twice and
four `(1, 72, 72)`; `(1, 512)` twice and three `(1, 48, 48)`). Output: one hop
of cleaned samples and the new caches. The output follows the input by 704 and
512 samples; Relay's 10 ms blocks add 160 and 480 more.

The test `fastenhancer::tests::embedded_models_are_the_vendored_files` checks
the embedded bytes against the table.
