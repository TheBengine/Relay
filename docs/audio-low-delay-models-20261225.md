# Low-delay noise removal models, 2026-12-25

Question: is any freely licensed model better than the default (Enhanced,
RNNoise in `nnnoiseless`) without adding voice delay? Nothing in Relay changes
with this document. The user's listening test decides.

## Outcome

- **No model found is both faster and better.** The only 48 kHz models with
  less delay (DAW Vocal Denoiser, 10 to 15 ms) score below RNNoise.
- **DeepFilterNet 3 Low Latency scores better at the same delay as today**, if
  it runs without the 10 ms worker hand-off that the comparison models have.
  Its costs are 36 MB and about 16 % of a core here. It leaves more keyboard
  and steady fan noise in pauses than Enhanced.
- **FastEnhancer Students score best**, but add delay: `mix90` 3 to 8 ms,
  `small` 3 to 11 ms.

## The choice, and what Relay does with it

After a blind listening test on 2026-12-25 the user chose `mix90` as
**Quality** and `small` as **Balanced**. Today's **Enhanced** stays the
default and the lightest; nobody's saved choice changes. The code is
`crates/relay-client/src/fastenhancer.rs`, the models are in
`vendor/models/fastenhancer`.

Measured in Relay's own microphone chain (tract, one thread of a 4-core cloud
machine, 14 noise rows; other work was running at the same time):

| choice | delay after the 10 ms block | more than Enhanced | CPU, ms per 10 ms: mean / p99 |
| --- | ---: | ---: | ---: |
| Enhanced | 10 ms | | |
| Balanced | 20.7 ms | 11 ms | 1.5 / 1.8 |
| Quality | 18 ms | 8 ms | 4.9 / 6.8 |

tract takes about twice as long as ONNX Runtime did in the table below; its
output is the same (RMS difference under 1e-7). Not measured on a gaming PC.
On a PC where the model takes more than 70 % of the time for half a second,
Relay goes from Quality to Balanced, then to RNNoise, until it is restarted.

Enhanced remains the better choice against mouse clicks and a steady fan.

## Figures

Mean of seven rows (café, bar, keyboard recordings; bench fan 10 dB, music
12 dB, keys on words, second talker). All chains except Enhanced are the
Standard send chain (automatic volume and gate) around the model.

| model | total delay, 10 ms blocks | with 2.5 ms feeding | eSTOI | DNSMOS SIG | BAK | OVRL | CPU, ms per 10 ms | size | licence |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| no processing | 0 | 0 | 64.3 | 2.79 | 2.30 | 2.12 | 0 | | |
| RNNoise (Standard) | 20.0 | 20.0 | 65.3 | 3.17 | 3.23 | 2.60 | 0.05 | built in | |
| Enhanced (default) | 20.0 | 20.0 | 60.2 | 3.09 | 3.39 | 2.59 | 0.05 | built in | |
| DeepFilterNet 3 LL, no hand-off | 20.0 | 20.0 | 76.1 | 3.38 | 3.62 | 2.92 | 1.62 | 36 MB | MIT / Apache-2.0 |
| DAW Vocal Denoiser v1b | 15.0 | 10.0 | 63.3 | 2.86 | 2.82 | 2.27 | about 1.4 | 10 MB | MIT |
| DAW Vocal Denoiser v1c | 15.0 | 10.0 | 62.3 | 2.87 | 2.89 | 2.29 | 0.60 | 5 MB | MIT |
| DAW Vocal Denoiser v1d | 20.0 | 15.0 | 63.5 | 2.85 | 2.97 | 2.32 | about 0.8 | 5 MB | MIT |
| DAW Vocal Denoiser v1e | 20.0 | 15.0 | 62.9 | 2.82 | 3.05 | 2.33 | about 1.3 | 10 MB | MIT |
| FastEnhancer tiny | 30.7 | 23.7 | 67.9 | 3.09 | 3.72 | 2.73 | 0.24 | 0.15 MB | MIT |
| FastEnhancer base | 30.7 | 23.7 | 70.3 | 3.22 | 3.83 | 2.88 | 0.42 | 0.44 MB | MIT |
| FastEnhancer small | 30.7 | 23.7 | 73.1 | 3.32 | 3.88 | 2.99 | 0.65 | 0.87 MB | MIT |
| FastEnhancer medium-speech-v9 | 28.0 | 23.0 | 76.6 | 3.38 | 3.81 | 3.02 | about 2.3 | 2.1 MB | MIT |
| FastEnhancer rts | 28.0 | 23.0 | 75.6 | 3.44 | 4.00 | 3.15 | about 2.3 | 2.1 MB | MIT |
| FastEnhancer mix90 | 28.0 | 23.0 | 75.3 | 3.46 | 4.03 | 3.18 | 2.33 | 2.1 MB | MIT |
| FastEnhancer tono9 | 28.0 | 23.0 | 75.8 | 3.46 | 4.01 | 3.17 | 2.3 to 5.5 | 2.1 MB | MIT |

Residual noise in pauses (dB, lower is better):

| row | Enhanced | DFN 3 LL | small | mix90 |
| --- | ---: | ---: | ---: | ---: |
| café | -14.7 | -17.2 | -23.9 | -10.4 |
| bar | -2.8 | -3.9 | -11.2 | -2.5 |
| keyboard recording | -10.4 | -17.2 | -10.5 | -19.0 |
| keys between words | -25.6 | -6.9 | -12.2 | -43.7 |
| mouse clicks | -31.6 | -15.5 | -6.4 | -16.3 |
| fan 10 dB | -32.2 | -10.3 | -25.7 | -16.5 |
| music 12 dB | +3.4 | -19.5 | -25.7 | -49.4 |

Enhanced still wins on mouse clicks and the steady fan.

## How to read the numbers

- **Delay is calculated**, not measured in the app: filling one block, plus
  the model's own delay, plus what a hop that does not divide the block adds.
  FastEnhancer's hops are 320 and 512 samples and Relay hands over 480, hence
  the higher column. The lower one needs a changed microphone path.
- **CPU** is one thread of a 4-core cloud machine. The new models ran in ONNX
  Runtime from Python and DeepFilterNet in tract, so they are not a fair race.
  Values with "about" were taken while other work was running. DeepFilterNet
  measured 0.27 ms on the user's PC on 2026-11-06.
- DNSMOS and eSTOI are computer scores. DNSMOS sees only up to 8 kHz.
- Two voices, English speech, no Danish and no real microphone.
- FastEnhancer Students were trained from Inworld Voice Isolator (Apache-2.0).
  Their evaluation report
  (https://github.com/hernan-lc/fastenhancer-students/blob/ce43457df4972d99a1b379c1e97b5c6000712c89/docs/informe-iter3-tono9.md)
  names VCTK voices among the training data, but not the full list or its
  licences. The weights themselves are published under MIT.

## Looked at and left out

- Inworld Voice Isolator: 63 ms, 58 million parameters.
- HarmoChrono: 53 ms, non-commercial weights.
- OpenNC: scores below DeepFilterNet 3 on its own page and dulls quiet treble.
- Hush, Call Denoiser V4, Alkove Focus, voice-isolator-cpu, LBMCRN: 16 kHz.
- Klyra VoiceClear: 24 kHz. DPDFNet: already in Relay as Studio, 60 ms.
- PacketHush, Clear: licences that do not allow free shipping.

## Sources

https://huggingface.co/melser/fastenhancer-students-onnx ,
https://huggingface.co/Stavion-Colquitt/DAW_Vocal_Denoiser_v1e ,
https://github.com/aask1357/fastenhancer .
