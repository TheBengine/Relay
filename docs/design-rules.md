# Relay design rules

Every screen in the Windows app is checked against these rules. They come from
established guidance: Nielsen's ten usability heuristics, Refactoring UI's
tactical rules, Microsoft's Windows spacing guidance and progressive disclosure.
They also borrow layout and spacing ideas from comparing with Fluxer (ideas only:
no Fluxer code, CSS or assets).

## 1. One clear job per screen
- Each screen or dialog has one primary action, shown as the only filled
  (accent) button. Other actions are secondary (subtle fill) or tertiary (text
  link). Destructive confirmations use `danger()`.
- A reader should be able to say within 3 seconds what the screen is for and
  what to click next. If they can't, the screen has too much on it.

## 2. Show less, reveal on demand (progressive disclosure)
- First show what most people need: the common choice and the main button.
  Advanced options, network details (routes, Tailscale, ports, budgets,
  fingerprints, device IDs) and diagnostics go behind an "Advanced" or
  "Details" expander, or move to Settings → Advanced.
- Never more than one level of "Advanced". Expanders say what is inside.
- Empty states say what the place is for and offer the one action that fills
  it ("No messages yet. Say hi to #general"), rather than staying blank.

## 3. Speak the person's language
- Plain words, not internal names: "Invite link", not invitation, route,
  ticket and code all at once. One name per thing, everywhere.
- Explain errors with what happened and what to do next, in one sentence each.
- Labels are short nouns ("Display name"). Help text sits under the field, in
  muted color, and only when needed.

## 4. Hierarchy from weight and color before size
- Text sizes: caption 12, body 14, heading 18, title 24 (`appearance.rs`).
  At most three sizes in one component.
- Primary text uses `text`, supporting text uses `muted`, and only actions,
  links, selection and status get saturated color.
- Uppercase captions are for section labels only, never for sentences.

## 5. Spacing on a 4-point grid
- Use `SPACE_2` (8) between related controls, `SPACE_3` (12) between a control
  group and its label or between cards, and `SPACE_4` (16) for surface padding
  and dialog padding. Larger gaps (24, 32) separate sections.
- Related things sit closer to each other than to unrelated things.
- Prefer spacing and background contrast over borders. A border is 1 px `line`.

## 6. Consistency
- Buttons are `CONTROL_HEIGHT` tall with `RADIUS_MD` corners. Cards and menus
  use `RADIUS_LG`, dialogs `RADIUS_XL`.
- Dialogs: title, body, then footer with actions right-aligned and the primary
  action last. The footer stays visible and the body scrolls.
- Same thing, same place: settings pages share one layout (title, short
  description, sections).

## 7. Fit the window
- Every screen works at 940×650 and at 140 % text size. Nothing important may
  be cut off; where content can't fit, it scrolls and the scrollbar is visible.
- Side panels give way first: the member list folds away before the
  conversation drops below a readable width (560 points).

## 8. Feedback and control
- Every action shows that it happened (pressed state, spinner, toast or
  inline result) within a moment.
- Anything that can't be undone asks first, in plain words, with a red button
  naming the action ("Delete channel"), not "OK".
- Nothing opens by itself on top of what the person is doing. Offer setup
  steps where they're needed (for example sound setup on the first voice join).

## Sources
- Nielsen Norman Group, [10 usability heuristics](https://www.nngroup.com/articles/ten-usability-heuristics/)
- Nielsen Norman Group, [Progressive disclosure](https://www.nngroup.com/articles/progressive-disclosure/)
- Wathan and Schoger, *Refactoring UI* ([summary](https://medium.com/refactoring-ui/7-practical-tips-for-cheating-at-design-40c736799886))
- Microsoft, [Spacing for Windows apps](https://learn.microsoft.com/windows/apps/design/style/spacing)
