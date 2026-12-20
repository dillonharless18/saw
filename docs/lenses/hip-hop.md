# The Hip-hop lens: its sources

The card in `ui/model/lenses.ts` (id `hip-hop`), line by line, with the sources behind each line and where they disagree. Every source was read on its own page on 2026-12-20. The card is in our own words: no source's text is quoted in it, and it names no one.

## Sources

- **[CM-trap]** Computer Music, "10 tricks every trap producer should know", MusicRadar. https://www.musicradar.com/tuition/tech/10-tricks-every-trap-producer-should-know-638684
- **[FM-six]** Future Music, "How to program 6 classic hip-hop, trap and grime beats", MusicRadar, 11 Sep 2018. https://www.musicradar.com/how-to/how-to-program-6-classic-hip-hop-trap-and-grime-beats
- **[CM-hats]** Computer Music, "How to program mixed-resolution, trap-style hi-hat patterns", MusicRadar. https://www.musicradar.com/how-to/how-to-program-mixed-resolution-trap-style-hi-hat-patterns
- **[CM-nod]** Computer Music, "How to program a head-nodding hip-hop beat" (a lesson named after one producer; used for its method only), MusicRadar. https://www.musicradar.com/tuition/tech/how-to-program-a-head-nodding-j-dilla-style-hip-hop-beat-644491
- **[AT-boombap]** Attack Magazine, "Beat Dissected: 90s Boom Bap Hip Hop", 8 May 2021. https://www.attackmagazine.com/technique/beat-dissected/90s-boom-bap-hip-hop/
- **[AT-808]** Attack Magazine, "Creating 808-Style Basslines For Jungle, Trap And Footwork", 1 Sep 2021 (funded by a plugin maker; used for method only). https://www.attackmagazine.com/technique/tutorials/creating-808-style-basslines-for-jungle-trap-and-footwork/
- **[AT-swing]** Attack Magazine, "DAW Drum Machine Swing" (Passing Notes), 1 Jul 2013. https://www.attackmagazine.com/technique/passing-notes/daw-drum-machine-swing/

## The card, line by line

1. **Two ways of working, boom bap and trap: tell them by tempo, or ask.** FM-six sets "golden era" sampled-break hip-hop beside the 808-based trap that now dominates; the two tempo ranges below don't overlap. *Our framing.*
2. **Boom bap is slow, commonly 85–95 bpm.** *Common practice.* CM-nod sets 95 bpm; FM-six gives 80–140 bpm for hip-hop and its offshoots at large. The 85–95 range itself comes only from vendor and sample-pack blogs (Native Instruments, Beatstorapon), so the card says "commonly".
3. **A hard kick on the downbeats, a snare on 2 and 4, steady hats.** AT-boombap (kick on the downbeats, snare on the upbeats, hats running through); CM-nod (snares on 2 and 4, the first kick of each bar on the grid). Hats: AT-boombap's text says 16ths, its piano roll shows 8ths (see ticket 27's plan); the card says "steady" to leave it open.
4. **Its nod comes from swing, modest on kick and snare and stronger on the hats.** AT-boombap: one 8th-note swing setting at 57 % on kick and snare, a heavier 16th-note setting (74 %) on the hats. FM-six step 1: drum-machine groove templates for this style. AT-swing explains the percentages (50 % is straight). SAW's swing is `transform_notes`'s swing operation; `write_pattern`'s boom_bap already writes 57 % on the kick.
5. **From accents and soft ghost notes.** AT-boombap stresses velocity as what sets the feel; CM-nod evens out velocities after playing the beat in.
6. **And from hits nudged off the grid by hand; a clap just ahead of the snare or just behind it is a choice.** **The sources disagree:** AT-boombap nudges its clap a few milliseconds late; CM-nod drags its clap just ahead of the snare for a bigger attack. Both nudge by hand with the grid off. FM-six step 2 also moves 8ths off the grid by hand, or uses a 16th-triplet grid.
7. **Its records loop a sample over the drums with a simple, round bass: write such a loop as notes.** AT-boombap: a sampled loop, and a simple sine bassline (or the sample doubled). FM-six step 1: breaks and hits sampled from records. SAW has no sampler to chop with, so the card asks for the loop as notes. *Our instruction.*
8. **Trap runs at about 140–160 bpm in half time, the snare on beat 3 of each bar.** CM-trap: most trap is made at around 140–160 bpm and feels slower, with a half-time snare on each bar's third beat instead of 2 and 4. This is the source spike 19 could not find for "half time" meaning the snare on beat 3. Spike 19's 130–200 bpm came from blogs only and is dropped.
9. **With claps on 2 and 4 if the faster pulse should show.** CM-trap: claps on 2 and 4 against the half-time snare, to show the track's true speed.
10. **The same groove written at half the tempo, snare on 2 and 4, is a choice too.** **The sources differ in how they write it:** FM-six puts the trap snare "on either the 2 and 4, or beat 3"; CM-hats writes its trap beat at 70 bpm. Same sound, two ways to write it.
11. **Hats run in 8ths and change speed into 16th and 32nd rolls and triplets, mostly near the end of a bar or phrase.** FM-six step 4: an 8th-note hat with 16th and 32nd trills. CM-trap: hats mostly at a steady 8th or quarter rate, shifting to triplets or dotted notes at the end of a bar or so. CM-hats: rates shift between straight and triplet several times in a bar, down to 64ths. SAW has no triplet grid yet, so `write_pattern`'s trap_hats writes its one triplet as an 8th (ticket 27).
12. **The 808 is kick and bass in one, a long low note on the root, kept centred and dry, or a deep boom with a bassline an octave above.** CM-trap: the kick and bass are one low part, the 808, both hit and sub tail, on the track's root. AT-808 (trap): a long-tailed boom carries the weight and a separate bassline is written an octave higher. **Two approaches; the card offers both.** "Centred and dry": AT-808 says subs are usually not widened or given reverb.
13. **On a track that plays one note at a time, two overlapping notes glide: save glides for a phrase's last notes.** AT-808: glide turned on for the last two notes, for tension before the turnaround. CM-trap: mono mode, glide up, overlapping notes (shown on a lead). SAW: a track whose sound plays one note at a time glides into an overlapping note, and `change_track` sets its glide time (system prompt).
14. **A crash marks each 4-bar section's start.** CM-trap.
15. **Dropping the drums at a section's start and bringing them in on beat 3 makes an edit.** CM-trap (it also pitches a few 808 hits at a phrase's end; left out for length).
16. **Melodies stay sparse: bleak synth lines, cinematic horns.** CM-trap names cinematic horns and bleak synths, and calls trap one of the sparser genres.

## What the lens changes besides the card

- **Voice-leading rules** (`ui/model/counterpoint/rules.ts`, decision 7: the lens decides which rules apply): the loose rule set with parallel and hidden fifths and octaves set aside, as for Rock and Electronic, because line 12's bassline an octave above the 808 moves in parallel octaves by design. Every later lens needs its own entry there too.

## Left out

- **Sampling and chopping** as a method: SAW has no sampler (spike 19).
- **Grime and UK bass** (FM-six steps 5–6): not hip-hop as the ticket frames it.
- **Pitched snare rolls, the 808 pitched at a phrase's end, sidechain pumping, vocal chops** (CM-trap): left out to keep the card within its tokens; a later edit could add them.
- **Glide times in milliseconds, a minor key for trap, the 85–95 range as a rule:** blogs only (Violet Recording, Audeobox, Unison, RouteNote, Splice, Native Instruments, LANDR).
