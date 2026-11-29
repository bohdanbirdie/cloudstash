# Mac app tooltips follow Linear's

Status: accepted

## Context

The Mac app showed AppKit's own tooltips: a long first wait, no warm state
between neighbouring controls, nothing on keyboard focus, and shortcuts typed
into the text ("Back  Esc"). The maintainer asked for a tooltip like Linear's,
where hovering a control teaches its shortcut.

## Evidence and Argument

- Linear shows a small label with the shortcut as keycaps, waits once, then
  shows neighbours at once, and hides on any input. Its exact timings are not
  published; 0.5 s and a 0.4 s warm window sit between Radix's (0.7 s, 0.3 s)
  and React Aria's defaults.
- Rune already draws its own tooltip with a delay, a warm window, keyboard
  focus, side and flip, fade and keycaps (`HelpLook`), so one look set per
  window covers every control, rune-kit's included, with no new widget.
- Keyboard focus showing the tooltip at once serves the Mac app's full
  keyboard navigation (decision 0004).

## Options

| Option                        | Tradeoff                                                      |
| ----------------------------- | ------------------------------------------------------------- |
| AppKit's tooltips (previous)  | Native, but no warm state, no keycaps, nothing on focus.      |
| Rune's tooltip, our look      | One place to change; timing is Rune's machine, tested here.   |
| Our own overlay widget        | Full control, but repeats Rune's timing, hit-testing and a11y. |

## Decision

Rune draws every tooltip with the look in `apps/native/src/tooltip.rs`,
installed in each window's view. Controls get one through `.tip(Tip::new(..))`,
never `El::help` directly. The rules are kept in the product spec's Tooltips
section.
