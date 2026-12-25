# 145. SAW's own colours are held to every check a colour theme is

## Context

Bugs 571 and 456. While you dictate, the Talk button's word "Listening" is written in the recording red on `--surface-raised`. The engine holds every gallery and made theme to 4.5:1 for it (`ALSO_HELD` in `ui/themes/checks.ts`), but SAW's own stylesheet was held only to `CONTRAST_RULES` and, since ADR 141, `KEPT_APART`: Dark read 4.39:1 and Light 4.08:1. 456's other two rows, Light's colour-blind pairs, were closed by ADR 141.

## Decision

- A test holds SAW's own Dark and Light to `failing(...)`, the one call a colour theme is held to: every contrast rule, `ALSO_HELD`, `KEPT_APART` and `KEPT_QUIETER`. It replaces ADR 141's `KEPT_APART`-only test.
- `--recording` moves in Oklch lightness only, the least that reaches 4.5:1: Dark `#ff4d4d` to `#ff5352` (4.52:1), Light `#d92d2d` to `#d02225` (4.53:1). The hue moves under 0.2°, so the engine's rule that a theme keeps the stylesheet's hue holds, and it reads as the same red. Dark's `--meter-clipped` stays `#ff4d4d`.
- `ALSO_HELD` gains "Recording in the toolbar": the transport's "Recording…" is the same red written as a word on `--surface`. Gallery themes passed it already, since their `--recording` is their `--meter-clipped`, which is held as words there; SAW's own two reds now differ, so it needs its own rule (5.13:1 Dark, 5.33:1 Light).
- `ALSO_HELD` stays in `ui/themes/checks.ts`.

Considered and not taken:
- **The word in the text colour with a red mark beside it.** Not needed: the red moves 0.009 (Dark) and 0.024 (Light) in Oklab.
- **Moving `ALSO_HELD` into `ui/themeContrast.ts`**, as 456 asked. With SAW's own colours held to `failing`, one call already covers both lists on every theme; the move would add no check and would make the general contrast module import the engine's tokens and yardsticks (`TRACK_TOKENS`, `KICK_SHELL_SHARE`).
- **Moving Dark's `--meter-clipped` with it.** It passes its own checks; the two reds are 0.009 apart, below what an eye tells apart.

## Consequences

- The record light ("Recording…" in the toolbar), the Talk button while listening and a missing clip's or plugin's red outline are a hair lighter in Dark and a little deeper in Light. Pictures: `local_documentation/bugs/571-shots/`.
- Any future rule added to the engine's checks is asserted on SAW's own two sides too.
