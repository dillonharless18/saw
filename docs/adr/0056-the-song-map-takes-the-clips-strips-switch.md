# 56. The song map takes the clips strip's switch

## Context

Each track head could show a clips strip: its clips across the whole song,
shown or hidden for the project by the track list's Show clips switch
(`clips_shown`, saved with the project, off by default) and by set_view's
`clips_strip`. ui-ux 21 puts the whole song in one slim strip above the
piano roll instead, the song map, and the user decided (2026-12-14) that it
replaces the strip in each head and is the overview of today's view, not a
first step of the arrangement view.

## Decision

- The song map is shown by the same project switch. The button is renamed
  Song map; the saved field `clips_shown` and the tool field `clips_strip`
  keep their names, so saved projects, the core's reading and the strict
  grammar's count are untouched. Only the words Claude and outside apps
  read change.
- It stays off by default, as the user chose for the strip (ui-ux 28).
- A click on a block shows that track, selects the clip and asks the piano
  roll for the clip's first bar at the zoom it has (`viewFromBar`), the
  same view request Claude's set_view uses.
- Where things sit on the map is pure (`ui/songMapPlaces.ts`); the
  component only draws it.

## Consequences

- The arrangement view, when it comes, is its own view and needs no map;
  it may reuse the map's clip blocks (`overviewBlocks`).
- A field name that no longer says what it shows (`clips_strip`) is the
  price of not migrating projects or the tool schema.
