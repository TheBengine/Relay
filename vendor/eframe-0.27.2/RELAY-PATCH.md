# Relay patch to eframe 0.27.2

Source: the already locked local crates.io 0.27.2 source. Original file hashes
are recorded in UPSTREAM-SHA256.json. No dependency versions were upgraded.

The native repaint scheduler retained expired requests for hidden Windows
windows even though winit cannot deliver their normal redraws. ControlFlow::Poll
then spun until Relay's explicit background pump painted a frame. Both native
run paths now drop undeliverable requests and compute Wait / WaitUntil / Poll
from the remaining deadlines. Visible redraws and future deadlines are retained.
Relay's tray pump continues handling background work and wakes explicitly on
restore/quit. The iOS workaround is retained; non-Windows visibility is unchanged.

A window that is only moved is no longer painted anew (native/epi_integration.rs,
`leaves_picture_as_is`). Each paint waited for the screen on the thread that also
moves the window, so Relay's window lagged behind the mouse while it was dragged.

On Windows a frame that would show exactly what the window shows is not painted
(native/glow_integration.rs, `Picture`). Relay's window wakes for every message and
every call picture for the page, twice each, and each paint waited for the screen.
Anything that touches the window, and a return to the screen, still paints.

Focused scheduling regressions are in native/run.rs (relay_repaint_tests) and
native/epi_integration.rs (relay_move_tests).
The upstream MIT OR Apache-2.0 license still applies to this modified dependency.
