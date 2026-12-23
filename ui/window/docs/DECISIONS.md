# Decisions

Made in the night of 23 December 2026, while Benjamin slept and had said to
decide. Each can be looked at again.

## 1. Keep HTML and CSS in WebView2, replace all TypeScript

Measured (headless Chromium/Linux, software drawing, #general):

- **Servo 0.9.0** draws the page with 2.9-4.1 % of the pixels wrong, needs as
  much memory as Chromium, and loses text typed in the composer.
- **Blitz** (main, December 2026): 1.4-3.4 % wrong with about a quarter of the
  memory, but it has no rich text editing, ellipsis, container queries or
  sticky positions.
- **GPUI, Slint, Iced, Xilem, Makepad, Freya**: all CSS would be drawn again by
  hand; text comes close to Chromium's, never equal. That was the old window.

"Exactly the same" is only possible with the browser engine that draws it
today. Blitz is worth a new test in a year; the page is made by `view`, whose
DOM layer is small.

## 2. An own small React in Rust (`view`) instead of Dioxus or Leptos

A trial built the message list and 300 synthetic components four ways.

- Speed is the same within noise for all of them (38-52 ms CPU for a channel
  switch; the present window needs 142-164 ms).
- Leptos: heaviest builds, run-time panics with many attributes.
- Dioxus: a debug file of about 1 GB at this size, and it differs from React
  where it matters here: an input keeps text its state refused, portals lose
  context and events, no capture handlers, `stopPropagation` does not reach
  the page's listeners.
- `view` keeps React's rules, so a component is carried over line by line and
  behaves the same, and compiles 2-6 times faster.

The price: about 2,500 lines we maintain ourselves, tested in `tests-page`.

## 3. The bridge stays

The Rust page speaks to Relay's core through the same bridge as the present
one (REST, gateway, `relay.invoke`). So the shipped app needs no change, both
windows run against the same program and can be compared, and one can replace
the other at any time. Reading the core directly is a later, separate step.

## 4. Same DOM, checked by a program

`compare/` drives both windows through 404 screens and compares the elements
line by line and the pictures. Names of classes and `data-flx` stay as they are.

## What Benjamin wins and loses

Wins: quicker channel switches and start, less memory in the page (not in the
browser around it), a much smaller download, one language. Much of the speed
comes from doing less work and could also be won in TypeScript.

Loses: Fluxer's updates can no longer be merged; every new feature of theirs
must be written by us. About 390,000 lines are needed today (another 360,000
never run in Relay), and new code has new faults.

## 5. Message text

- Colours in code (Arborium) and formulas (KaTeX) stay the libraries they are, in files of their own
  that are fetched when a message needs them (`libraries/README.md`). Only `worker.js` there is ours.
- `markdown` knows no store. It asks `markdown::lookup`, filled once at the start, for names, colours, pictures
  and what a link leads to; what a click opens goes through `state::slots`. Reads are tracked, so a changed name is drawn again.
- Differs on purpose: `:constructor:` and the like (names every JavaScript object has) make the original throw, here they are text.
  A code block in an unknown language counts as unknown at once; the original treats it as known until its library is loaded.
- Left out: the kept parses and highlights over a restart, the phone's forms, and joining a community from a link to it
  (discovery is not part of Relay, so such a link says "No access" as the original does then).
