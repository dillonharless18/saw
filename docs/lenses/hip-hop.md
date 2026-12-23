# The Hip-hop lens: its sources

The card in `ui/model/lenses.ts` (id `hip-hop`), part by part, with the sources behind each line and where they disagree. Every source was read on its own page on 2026-12-20. The card is in our own words: no source's text is quoted in it, and it names no one.

## Sources

- **[CM-trap]** Computer Music, "10 tricks every trap producer should know", MusicRadar. https://www.musicradar.com/tuition/tech/10-tricks-every-trap-producer-should-know-638684
- **[FM-six]** Future Music, "How to program 6 classic hip-hop, trap and grime beats", MusicRadar, 11 Sep 2018. https://www.musicradar.com/how-to/how-to-program-6-classic-hip-hop-trap-and-grime-beats
- **[CM-hats]** Computer Music, "How to program mixed-resolution, trap-style hi-hat patterns", MusicRadar. https://www.musicradar.com/how-to/how-to-program-mixed-resolution-trap-style-hi-hat-patterns
- **[CM-nod]** Computer Music, "How to program a head-nodding hip-hop beat" (a lesson named after one producer; used for its method only), MusicRadar. https://www.musicradar.com/tuition/tech/how-to-program-a-head-nodding-j-dilla-style-hip-hop-beat-644491
- **[AT-boombap]** Attack Magazine, "Beat Dissected: 90s Boom Bap Hip Hop", 8 May 2021. https://www.attackmagazine.com/technique/beat-dissected/90s-boom-bap-hip-hop/
- **[AT-808]** Attack Magazine, "Creating 808-Style Basslines For Jungle, Trap And Footwork", 1 Sep 2021 (funded by a plugin maker; used for method only). https://www.attackmagazine.com/technique/tutorials/creating-808-style-basslines-for-jungle-trap-and-footwork/
- **[AT-swing]** Attack Magazine, "DAW Drum Machine Swing" (Passing Notes), 1 Jul 2013. https://www.attackmagazine.com/technique/passing-notes/daw-drum-machine-swing/
- **[IZ-tempo]** Nick Messitte, "Using different tempos to make beats for different genres", iZotope, 27 Oct 2021. https://www.izotope.com/en/learn/using-different-tempos-to-make-beats-for-different-genres
- **[AB-tempo]** "Tempo and genre", Learning Music (Ableton's free course). https://learningmusic.ableton.com/make-beats/tempo-and-genre.html
- **[BK-hiphop]** Prince Charles Alexander, "Essential Features of Hip-Hop Production: Tempo, Instrumentation, Rhythmic Feel and Sonic Density", Berklee Today, 2 Jun 2022. https://www.berklee.edu/news/essential-features-hip-hop-production-tempo-instrumentation-rhythmic-feel-and-sonic-density

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **Boom bap records loop a sample over the drums with a simple, round bass: write such a loop as notes.** AT-boombap: a sampled loop, and a simple sine bassline (or the sample doubled). FM-six step 1: breaks and hits sampled from records. SAW has no sampler to chop with, so the card asks for the loop as notes. *Our instruction.*

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`: the lens decides which rules apply): the loose rule set with parallel and hidden fifths and octaves set aside, as for Rock and Electronic, because the Bass part's bassline an octave above the 808 moves in parallel octaves by design. Every later lens sets its own on its Harmony part.

### Groove & drums

Tagged 85–95 bpm (boom bap) and 140–160 bpm (trap), on this part and on the parts that assume one of them. IZ-tempo gives 85–95 as hip-hop's typical tempo, which the card reads as boom bap's; CM-trap gives 140–160 as most trap's. **Wider and other ranges:** AB-tempo gives hip-hop 60–100, which holds boom bap's; BK-hiphop gives old-school East Coast hip-hop 100–120 and early West Coast 90–100, later 90–120, and names no boom bap. So the card says boom bap is "commonly" 85–95.

- **Two ways of working, boom bap and trap: tell them by tempo, or ask.** FM-six sets "golden era" sampled-break hip-hop beside the 808-based trap that now dominates; the two tempo ranges below don't overlap. *Our framing.*
- **Boom bap is slow, commonly 85–95 bpm.** *Common practice.* CM-nod sets 95 bpm; FM-six gives 80–140 bpm for hip-hop and its offshoots at large. The 85–95 range is IZ-tempo's typical tempo for hip-hop; other pages read give it wider or elsewhere (the tag line above), so the card says "commonly".
- **The kick lands hard on the beat, the snare on 2 and 4, the hats keep time.** AT-boombap (kick on the downbeats, snare on the upbeats, hats running through); CM-nod (snares on 2 and 4, the first kick of each bar on the grid). Hats: AT-boombap's text says 16ths, its piano roll shows 8ths, as `write_pattern`'s boom_bap writes them; the card leaves the rate open.
- **Its nod comes from swing, modest on kick and snare and stronger on the hats.** AT-boombap: one 8th-note swing setting at 57 % on kick and snare, a heavier 16th-note setting (74 %) on the hats. FM-six step 1: drum-machine groove templates for this style. AT-swing explains the percentages (50 % is straight). SAW's swing is `transform_notes`'s swing operation; `write_pattern`'s boom_bap already swings kick, snare and clap at 57 %.
- **From velocity (soft hits between the loud ones).** AT-boombap: velocity is what sets the feel, "don't skip this part"; its piano roll's velocity lane shows soft kicks and snares between the main hits, which `write_pattern`'s boom_bap writes. **A difference:** CM-nod evens out velocities that came out too loud or quiet after playing the beat in, a clean-up rather than a feel.
- **And from hits nudged off the grid by hand; a clap just ahead of the snare or just behind it is a choice.** **The sources disagree:** AT-boombap nudges its clap a few milliseconds late; CM-nod drags its clap just ahead of the snare for a bigger attack. Both nudge by hand with the grid off. FM-six step 2 also moves 8ths off the grid by hand, or uses a 16th-triplet grid.
- **Trap runs at about 140–160 bpm in half time, the snare on beat 3 of each bar.** CM-trap: most trap is made at around 140–160 bpm and feels slower, with a half-time snare on each bar's third beat instead of 2 and 4. So "half time" here means the snare on beat 3 in so many words. A 130–200 bpm range found earlier had only blogs behind it and is dropped.
- **With claps on 2 and 4 if the faster pulse should show.** CM-trap: claps on 2 and 4 against the half-time snare, to show the track's true speed.
- **The same groove written at half the tempo, snare on 2 and 4, is a choice too.** **The sources differ in how they write it:** FM-six puts the trap snare "on either the 2 and 4, or beat 3"; CM-hats writes its trap beat at 70 bpm. Same sound, two ways to write it.
- **Hats run in 8ths and change speed into 16th and 32nd rolls and triplets, often at a bar's end, sometimes several times within one.** FM-six step 4: an 8th-note hat with 16th and 32nd trills, no placement given. CM-trap: hats mostly at a steady 8th or quarter rate, shifting to triplets or dotted notes at the end of every bar or so. CM-hats: the rate changes between straight and triplet several times within a bar, down to 64ths. **The sources differ** on how often the rate changes; the card gives both. SAW has no triplet grid yet, so `write_pattern`'s trap_hats writes its one triplet as an 8th.

### Bass

- **In trap, the 808 is kick and bass in one, a long low note on the root (the sub bass sound suits it), or a deep boom with a bassline an octave above; the sub is often kept centred and dry.** CM-trap: the kick and bass are one low part, the 808, both hit and sub tail, on the track's root. AT-808 (trap): a long-tailed boom carries the weight and a separate bassline is written an octave higher. **Two approaches; the card offers both.** "Centred and dry": AT-808, in its footwork section, says it usually avoids widening subs or giving them reverb (and then does so there): a habit, hence "often". SAW's sub bass sound plays one note at a time, a deep boom that dies away (`crates/saw-core/src/sound.rs`).
- **On a track that plays one note at a time, two overlapping notes glide; a glide into a phrase's last note builds tension.** AT-808: glide turned on for the last two notes, for tension before the turnaround. CM-trap: mono mode, glide up, overlapping notes, all through a lead line. **The sources differ** in how much to glide; the card gives AT-808's use as one option, not a rule. SAW: a track whose sound plays one note at a time glides into an overlapping note, and `change_track` sets its glide time (system prompt).

### Form & arrangement

- **In trap, dropping the drums at a section's start and bringing them in on beat 3 makes an edit.** CM-trap (it also pitches a few 808 hits at a phrase's end; left out for length).
- **Trap is sparse: few parts, with a dark synth line or a dramatic brass part on top.** CM-trap calls trap one of the sparser genres and names its cinematic horns and bleak synths; the card puts this in its own words. SAW has a brass sound.

## Left out

- **A crash at each 4-bar section's start** (CM-trap): left out while SAW's kit had no crash; the kit has had a crash pad since musician-systems 55, so the card could take this line.
- **Sampling and chopping** as a method: SAW has no sampler.
- **Grime and UK bass** (FM-six steps 5–6): UK styles, outside boom bap and trap.
- **Pitched snare rolls, the 808 pitched at a phrase's end, sidechain pumping, vocal chops** (CM-trap): left out to keep the card within its tokens; a later edit could add them.
- **Glide times in milliseconds, a minor key for trap, the 85–95 range as a rule:** blogs only (Violet Recording, Audeobox, Unison, RouteNote, Splice, Native Instruments, LANDR).
