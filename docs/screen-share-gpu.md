# Screen sharing on Windows

In Auto mode, Relay tries H.264 on supported NVIDIA and AMD devices in Windows high-performance order, then tries Windows Media Foundation. A driver must open a session for the requested size and frame rate. Software rendering adapters are skipped during direct selection. Layered screen sharing in Auto mode uses software VP9.

If a hardware encoder fails or receives frames continuously for 1.5 seconds without output, Auto requests a protected software publication. Explicit Hardware mode reports the failure. A source that stops producing frames is a separate issue.

## Check the active share

Open the advanced Troubleshooting section in Voice settings while sharing. The encoder label identifies the direct backend and device when available. Capture FPS counts frames accepted into the capture queue. Queue drops count frames rejected at that queue. Encoder time covers submission through local output. Sent dimensions, FPS and upload rate come from recent WebRTC samples when available. The recipient's experience also depends on transport, decoding and display.

## Run a local hardware check

From the installed Relay folder, use PowerShell to invoke the client inside the dist directory.

```powershell
.\dist\relay.exe --benchmark-gpu | Out-String
```

The check generates moving NV12 frames locally. It runs one second of warmup and five seconds of measurement at each resolution. It does not record your screen or open a call. It bypasses capture and RGBA conversion. Review the encoder name for each resolution, any errors, submitted and encoded frame counts, median and p95 latency, and whether an IDR arrived after the refresh request.

An NVIDIA validation run should identify NVENC on the intended card. Also test with two machines in a real call, including joining an ongoing stream, changing resolution, sharing game audio and reconnecting after a network interruption. Compare sender statistics with the received video and audio. Repeat with the game running to check the impact on frame times.
