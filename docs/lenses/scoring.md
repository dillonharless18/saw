# The Scoring lens: its sources

The card in `ui/model/lenses.ts` (id `scoring`), part by part, with the sources behind each line and where they disagree. Every source below was read on its own page on 2026-12-23. Where a page's examples are only in notation images, audio or video, the card takes nothing from them. The card is in our own words: no source's text is quoted in it, no book's text is used, and it names no one, no film and no game.

The lens covers music written for film, TV and games: underscore for scenes, and game music that loops, layers and changes with play. The sources are Sound On Sound's nine-part series on music for picture, Berklee pages (two Take Note excerpts from its courses, a news report of a composer's lecture, three course pages), an open music theory textbook and a college handout on developing a motif, Winifred Phillips's GDC 2021 talks as written up on Game Developer, Epic's documentation, Yamaha's page for music educators, and a Soundfly lesson on the pedal. Several pages are framed around a named composer or film; the card takes only the method.

## What SAW can and can't do for scoring today

SAW is a song tool. For scoring it has: one tempo and one meter for the whole song; bars that can be worked out from a scene's length in seconds (bars = seconds × bpm ÷ 60 ÷ beats a bar); themes transposed, lengthened or shortened and moved (`transform_notes`), repeated (`copy_bars`), reharmonised (`rewrite_chords`), put on another sound (`change_track`); strings, brass, flute, saxes, pads, bell, pluck, organ, electric piano, bass, sub bass and a drum kit (`crates/saw-core/src/sound.rs`); volume curves for swells; tracks and buses for layers; looped clips; one track's notes exported as MIDI (`export_track`); and, by the user's hand, File ▸ Export to Logic…, which writes a WAV stem for each track and one for the mix (Claude can't export).

It has no picture or timecode, no markers or hit points, no tempo or meter that changes within a song (so no tempo map), no playing along to picture, no stem for a bus (stems are per track), and no choir, harp, timpani, taiko, tam tam, celeste, oboe, clarinet, horn or trombone of its own (brass is one synth section). The card tells Claude to say so, and asks only for what fits: a hit landed by nudging the one tempo, and layers kept on their own tracks.

## Sources

- **[SOS-2]** Hilgrove Kenrick, "Making A Living From Music For Picture: Part 2" (Creating Your Showreel), Sound On Sound, January 2006. https://www.soundonsound.com/techniques/making-living-music-picture-part-2
- **[SOS-4]** Hilgrove Kenrick, "Making A Living From Music For Picture: Part 4" (How To Make A Pitch), Sound On Sound, March 2006. https://www.soundonsound.com/techniques/making-living-music-picture-part-4
- **[SOS-5]** Bill Lacey, "Making A Living From Music For Picture: Part 5" (You Got The Commission — Now What?), Sound On Sound, April 2006. https://www.soundonsound.com/techniques/making-living-music-picture-part-5
- **[SOS-6]** Bill Lacey, "Making A Living From Music For Picture: Part 6", Sound On Sound, May 2006. https://www.soundonsound.com/techniques/making-living-music-picture-part-6
- **[SOS-7]** Bill Lacey, "Making A Living From Music For Picture: Part 7" (How To Cope With Revisions), Sound On Sound, June 2006. https://www.soundonsound.com/techniques/making-living-music-picture-part-7
- **[SOS-8]** Bill Lacey, "Making A Living From Music For Picture: Part 8" (Being Creative Under Pressure), Sound On Sound, July 2006. https://www.soundonsound.com/techniques/making-living-music-picture-part-8
- **[SOS-9]** Bill Lacey, "Making A Living From Music For Picture: Part 9 of 9" (Roll Credits...), Sound On Sound, August 2006. https://www.soundonsound.com/techniques/making-living-music-picture-part-9-9
- **[BK-history]** Jack Freeman, an excerpt from Berklee Online's course The History of Film Music, Berklee Online Take Note, 3 Apr 2025. https://online.berklee.edu/takenote/john-williams-and-the-music-of-star-wars/
- **[BK-lecture]** John Mirisola, a report of a film composer's lecture on reworking one theme across a film, Berklee News, 7 Nov 2019. https://www.berklee.edu/news/harry-gregson-williams-making-and-remaking-shrek-theme
- **[BK-ftv2]** "Music Composition for Film and TV 2", Berklee Online course page (OCOMP-491). https://online.berklee.edu/courses/music-composition-for-film-and-tv-2
- **[BK-analysis]** "Film Score Analysis", Berklee Online course page (OCOMP-525). https://online.berklee.edu/courses/film-score-analysis
- **[BK-101]** "Film Scoring 101", Berklee Online course page (OCWPR-260). https://online.berklee.edu/courses/film-scoring-101?pid=8023
- **[BK-game]** "How to Make Your Interactive Game Soundscapes Come Alive", an excerpt from Berklee Online's course Video Game Sound Design, Berklee Online Take Note, 8 Oct 2026. https://online.berklee.edu/takenote/how-to-make-your-interactive-game-soundscapes-come-alive/
- **[MT21-alter]** Robert Hutchinson, "Melodic Alteration" (section 11.2), Music Theory for the 21st-Century Classroom, University of Puget Sound (an open textbook). https://musictheory.pugetsound.edu/mt21c/MelodicAlteration.html (its last subsections reached the reader only as a summary; the card takes nothing from them alone)
- **[MT21-frag]** Robert Hutchinson, "Fragment" (section 11.3), the same textbook. https://musictheory.pugetsound.edu/mt21c/FragmentSection.html
- **[IC-dev]** "Basic Developmental Techniques", Ithaca College music handout. https://musictech.ithaca.edu/MusicTech/Form/Handouts/DevTech.html
- **[FI-process]** Olajide Paris, "The Composing Process, How Does it Work?", Film Independent, 2018, reposted 22 Aug 2022. https://www.filmindependent.org/blog/know-score-composing-process-work/
- **[SF-pedal]** Dale McGowan, "When Truman Touches the Wall", Flypaper by Soundfly (an online music school), 21 May 2020. https://flypaper.soundfly.com/write/when-truman-touches-the-wall/
- **[GD-vertical]** Winifred Phillips, "Pure vertical layering for game music composers" (GDC 2021, part 3 of 6), Game Developer, 20 Oct 2021. https://www.gamedeveloper.com/game-platforms/pure-vertical-layering-for-game-music-composers-from-spyder-to-sackboy-gdc-2021-
- **[GD-horizontal]** Winifred Phillips, "Horizontal resequencing and dynamic transitions for game music composers" (part 2 of 6), Game Developer, 15 Sep 2021. https://www.gamedeveloper.com/audio/horizontal-resequencing-and-dynamic-transitions-for-game-music-composers
- **[GD-hybrid]** Winifred Phillips, "Hybrid horizontal-vertical structure for game music composers" (part 4 of 6), Game Developer, 18 Nov 2021. https://www.gamedeveloper.com/game-platforms/hybrid-horizontal-vertical-structure-for-game-music-composers-from-spyder-to-sackboy-gdc-2021-
- **[EP-horizontal]** "horizontal composition", Fortnite documentation, Epic Developer Community. https://dev.epicgames.com/documentation/fortnite/horizontal-composition
- **[EP-vertical]** "vertical composition", Fortnite documentation, Epic Developer Community. https://dev.epicgames.com/documentation/fortnite/vertical-composition
- **[YM-game]** Aleah Fitzwater, "Video Game Music Composition: An Art Form", Yamaha Music's hub for music educators, 12 Jul 2023. https://hub.yamaha.com/music-educators/prof-dev/teaching-tips/video-game-music

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **A pedal, one low note held or pulsed under moving chords, steadies a scene;** SF-pedal: a pedal is a note held on under changing chords, sustained or pulsed in quarters or 8ths; in its example a low string pedal gives a scene its sense of steadiness and finality.
- **chords that clash with it, or turn from major to minor, raise tension, and a return to rest releases it.** SF-pedal: the note may belong to the chord above it or clash with it, and the harmony over it moves between major and minor and between dissonance and consonance, the pedal the stable core. BK-history: suspense builds to a release. SOS-2: transitions from major to minor as part of a composer's range. *Raise tension* and *releases it* are our framing of SF-pedal's clash and rest.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): Pop's, the loose rule set with parallels still checked. No page read teaches voice leading for scoring. SOS-6's doublings (the harp and pizzicato violins on the bass line) are octaves of one line, not parallel voices, so nothing read asks for parallels to be set aside. Schemata are not offered. The Harmony part leans on `rewrite_chords`, for a theme reharmonised (Melody).

### Melody

- **Give each character, place or idea a short theme;** FI-process: themes sketched for characters and events. BK-history: a theme for each main character and for an idea, recurring and developed across films. BK-analysis: theme attribution, who or what gets a theme, and leitmotif. SOS-5: think of the cues as a few musical characters, each developed. YM-game: a main melody set out early in a game.
- **a rhythm or a chord sequence can be one.** SOS-4: a theme need not be melodic; it can be rhythmic or a chord sequence.
- **Bring it back changed as the story moves: in another key or mode, inverted, in longer or shorter notes, cut to a fragment, reharmonised, or on another instrument.** This is the motif development the ticket found no source for in spike 19. The film sources say themes are varied; the theory sources say how:
  - *That it changes with the story:* BK-ftv2: develop and vary themes through harmony, melody, rhythm and orchestration as the story's arcs evolve. BK-101: adapting thematic material with variation techniques, three lessons on it. BK-analysis: a lesson on methods of transformation. YM-game: the theme is transformed as the characters' circumstances change. SOS-4: restate a theme through orchestration, tempo or genre.
  - *Another key:* SOS-6: a motif brought back and moved down a minor third. IC-dev: sequence, the idea repeated at another pitch.
  - *Mode:* SOS-2: major to minor. BK-lecture: one theme changed in instruments and countermelodies to fit each scene.
  - *Meter and tempo, left out:* BK-lecture turns one theme from a waltz into a four-count rock figure, IC-dev lists change of meter and SOS-4 restates a theme through tempo, but SAW has one meter and one tempo a song and Claude can't change the meter, so the card asks only for what fits inside a song: longer or shorter notes, which change a theme's feel.
  - *Inverted; longer or shorter notes; a fragment:* MT21-alter: inversion, augmentation and diminution, rhythmic change, extension, retrograde. MT21-frag: a compound motive split into fragments, each developed on its own (one augmented, another inverted). IC-dev: fragmentation, inversion, augmentation and diminution, interval expansion and contraction.
  - *Reharmonised; on another instrument:* BK-ftv2 (harmony, orchestration); BK-lecture (instruments); SOS-4 (orchestration).
  
  In SAW: `transform_notes` transposes and scales note lengths, `copy_bars` repeats, `rewrite_chords` reharmonises, `change_track` changes the sound (the Melody part leans on all four); an inversion or a fragment is written as notes. Retrograde is left out: MT21-alter's text on it reached the reader only as a summary, which called it rare in tonal music.

### Form & arrangement

- **Spot first: agree where each cue starts and stops and what it does.** SOS-5: watch the film, then go through it scene by scene with the director, deciding whether music is needed, what kind, and where it starts and stops. FI-process: a spotting session logs each cue's in and out. *Agree* is with the user, who stands where the director would.
- **Not every moment needs music; a pause can stay silent.** SOS-6: not every second gets music; leave room for the picture and after a cue; a pause in the dialogue is sometimes best left without music. SOS-5: don't fill every moment.
- **Under dialogue, stay out of the voice's way.** SOS-6: dialogue comes first; music supports it rather than competing, unless the director wants the music forward. SOS-2 and SOS-4: underscore should not be noticed as foreground, and turning busy music down is not enough. SOS-8 and SOS-9: under narration keep the part light, not stepping on the voice.
- **A sting of a few seconds marks a moment or states the theme.** SOS-4: stings run up to about ten seconds and state the theme or punctuate the start or end of underscore. SOS-9: closing-credit motifs reused as 3- to 15-second cues at scene changes.
- **Build suspense with a figure that climbs as it repeats or with parts added; thin them to release.** BK-history: an ostinato that rises with each repetition builds suspense to the moment of release. SOS-6: a cue gains and loses intensity as instruments are added and taken away. SOS-8: a build of staccato cellos and overlapping flutes over a low bass, then horns and thicker strings. YM-game: plan where tension builds and where release lands.
- **For a game: loops whose end leads back to their start;** YM-game: game music repeats, so it must loop with its end joining its start seamlessly. BK-game (on ambience): loops with loop points, and a tail past the loop's end for the reverb; avoid a single event that repeats where the ear can catch it.
- **layers on one tempo, key and length, each a group of instruments, right in any mix;** GD-vertical: layers recorded apart play in sync, and the game turns each on or off, so they are not always heard together; each is a group of instruments, added to build intensity. GD-hybrid: a layer laid over segments must agree in harmony with whichever segment plays. EP-vertical: a track plays on while elements are added or taken away, such as percussion fading in for combat. *One tempo, key and length* is our summary of playing in sync and agreeing in harmony.
- **or segments starting on bar lines,** GD-horizontal: a track is a set of segments, a few bars to many, with switch points on beats, at the start of measures or at chosen places. EP-horizontal: segments rearranged by the player's actions.
- **joined audibly or seamlessly, a choice.** **Where the sources disagree:** GD-horizontal shows one game with deliberately audible joins between randomly ordered segments, and another with hidden joins, and says both can work; YM-game asks for seamless loops. The card calls it a choice, and a test pins the words. GD-hybrid: vertical layers avoid cutting the music up, segments show progress; no method is best (GD-vertical).

### Sound & mix

- **There's no picture, timecode, hit point, or tempo or meter change here: say so.** What SAW lacks (above). SOS-5 and SOS-7: timecode and hit points locked as markers; SOS-7: odd bars of 3/4, 6/8 or 2/4 so the next hit falls on a downbeat.
- **For a choir, harp, timpani or celeste, use an instrument plugin found here, or say so.** SOS-6: harp, tam tam and celeste; SOS-8: taiko and tam tam. SAW's own sounds have none of them, but `change_track`'s set_plugin puts any instrument plugin SAW has found on a track, so the card points there first. The card names the ones a cue most often asks for.
- **Work a scene's seconds into bars at the tempo; to land one hit, nudge the tempo so it falls on a bar line.** SOS-7: a hit point lands on a downbeat by adjusting the tempo slightly. SOS-6: a program works out the tempo that lands a cue's start and end points. With one tempo a song, SAW can land one hit per cue this way, and the card asks for no more. *Seconds to bars* is SAW's arithmetic, not a source's method.
- **Keep at most three independent parts, the rest doubling them.** SOS-6: its rule of three, no more than three independent parts at once with the other instruments doubling; SOS-8 applies it in a build.
- **Give each layer or stem its own track: the user's export writes a sound file for each.** GD-vertical: each layer separately recorded, so the game can turn it on or off. SOS-9: stems split by section, sub-stems routed to a main stem. SAW's Export to Logic writes one WAV a track (above), so a layer or stem that must come out on its own needs a track of its own; a bus groups tracks in the mix but gets no file.

## Left out

- **No Groove & drums part, so no tempo tag.** Scoring has no groove of its own: it takes the scene's pulse. No teaching or professional page read gives film or game music a usual tempo range: SOS-7's tempos (about 119, 85 and 100 bpm) are one cue's, chosen to land a hit, and Epic's Fortnite glossary gives 60 and 150 bpm only as examples of slow and lively. Set the Tone suggests a groove only from lenses with a Groove & drums part, so its picks are unchanged.
- **Bass and Words:** no page read teaches a scoring bass line or words. No such parts.
- **Hit points, tempo maps, markers, meter changes, playing to picture, timecode, delivery formats:** SAW can't do them (above). Follow-ups in the leg's report.
- **Mickey-mousing, diegetic and source music:** no page read teaches them.
- **Orchestral colour for moods** (YM-game's whispery horror, string-heavy puzzle music; SOS-6's tremolo strings for suspense, called a cliché there; BK-history's fanfares; SOS-8's low horns over a bass ostinato): out for the token cap, and several need sounds SAW lacks.
- **Shifting accents and meters in action** (BK-history), **a theme moved to another meter or tempo** (BK-lecture, IC-dev, SOS-4): SAW has one meter and one tempo a song (Melody).
- **Playing without a click for a human feel** (SOS-6, SOS-9): SAW's notes can be moved off the grid, but the method is a performance at picture.
- **Mix levels and loudness** (SOS-4 masters loud for a pitch, SOS-8 leaves headroom and avoids heavy limiting, a disagreement; BK-game's LUFS for ambience): delivery detail beyond the card.
- **Temp tracks** (SOS-4, SOS-5, SOS-6): a director's tool, not a method SAW can act on.
- **Retrograde:** reached the reader only as a summary (Melody).
- **Not read:** Oak National Academy's film music lessons (their URLs returned 404); MusicTech's music-for-picture guide (403); Audiokinetic's blog and Wwise documentation (403); FMOD's manual (blank to the reader); Unreal's Quartz pages (403, or a landing page only); a Packt book's spotting and tempo-map sections (a book, spike 19's source, not quoted); Wikipedia's leitmotif and pedal articles (an encyclopedia, not a teaching page); Wikiversity's spotting page (an exercise, no method).
