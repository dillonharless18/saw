# 129. The enlarged window picture belongs to the chat panel and gives the keys back to its line

## Context

Since bugs 512, the line "Claude looked at the window" shows under the
reply Claude is still writing, and a click on it enlarges the picture.
Each line kept which picture was enlarged in its own state. When the
reply ends, the live reply is replaced by the finished entry, which
draws its own line, so the open picture closed by itself (bugs 519).

Closing the picture took the keyboard nowhere: the picture's close
button went with it, and the line that opened it was, after the reply
ended, a different element from the one clicked. ADR 110's rule covers
three questions only.

## Decision

- **The chat panel holds the enlarged picture** (`useEnlargedLook` in
  `ui/chat/PictureParts.tsx`) and draws it beside the message list, not
  inside a reply. The live and the finished lines reach it through
  `CardsAt`. A reply ending, stopped or failing does not close it.
  Clear chat forgets it; opening another project draws a new panel.
- **It follows ADR 110's rule.** Escape, or the close button pressed by
  key, gives the keyboard back to the line for the picture last opened;
  a click, on the button or on the dark ground, leaves the keys with no
  control. The ref goes to the line whose `Picture` is the one opened,
  so after the reply ends it is the finished entry's line, which holds
  the same value.

## Consequences

- A picture the user sends (`SentPictures`) still keeps its own state:
  its entry never changes under it. Closing it gave the keyboard to no
  control until ADR 134, which gives it back to the thumbnail.
- If one `Picture` value were drawn on two lines, the ref would go to
  the last one drawn. Today each look is its own value.
