# The R&B & Gospel lens: its sources

The card in `ui/model/lenses.ts` (id `rnb-gospel`), part by part, with the sources behind each line and where they disagree. Every source was read on its own page on 2026-12-20. The card is in our own words: no source's text is quoted in it, and it names no one.

No school textbook on R&B or gospel harmony could be read on its page. The nearest are a DownBeat Jazz School lesson and a Berklee course page; a Berklee graduate paper on contemporary gospel harmony and Open Music Theory's substitutions chapter refused to load (HTTP 403), so neither is cited. Where only a teacher's site stands behind a line, the card calls it common, and this file marks it *Common practice*.

## Sources

- **[DB-gospel]** DownBeat Jazz School (Pro Session), "Bringing the Gospel to Jazz", Enoch Smith Jr., August 2016. https://downbeat.com/jazzschool/detail/bringing-the-gospel-to-jazz
- **[BO-gospel]** Berklee Online, "Gospel Music for Keyboard" (OPIAN-410), course page. https://online.berklee.edu/courses/gospel-music-for-keyboard
- **[CM-mediants]** Computer Music, "Songwriting basics: how to use chromatic mediants to add flavour to your chord progressions", MusicRadar, 6 Oct 2021. https://www.musicradar.com/how-to/chromatic-mediant-chord-progressions
- **[MR-neosoul]** "Learn 4 great guitar chords for neo-soul", MusicRadar, 9 Mar 2023. https://www.musicradar.com/how-to/learn-4-great-neo-soul-guitar-chords
- **[CM-gospelchords]** Computer Music, "How to create simple jazz, funk and gospel chords", MusicRadar, 18 Sep 2017. https://www.musicradar.com/how-to/how-to-create-simple-jazz-funk-and-gospel-chords
- **[CM-extended]** Computer Music, "How to use extended chords to add flavour to your music", MusicRadar, 11 Feb 2019. https://www.musicradar.com/how-to/how-to-use-extended-chords-to-add-flavour-to-your-music
- **[CM-epiano]** Computer Music, "Why an electric piano might be a better choice than an acoustic", MusicRadar, 6 Feb 2024. https://www.musicradar.com/news/electric-piano-better-choice
- **[SOS-passing]** Sound On Sound, "Passing Chords: Part 1", March 2014. https://www.soundonsound.com/techniques/passing-chords-part-1
- **[AT-808rnb]** Attack Magazine, "Beat Dissected: 808 R&B", 28 May 2015. https://www.attackmagazine.com/technique/beat-dissected/808-r-b/
- **[AT-darkrnb]** Attack Magazine, "Beat Dissected: Dark R&B", 11 Sep 2015. https://www.attackmagazine.com/technique/beat-dissected/dark-rb/
- **[AT-westcoast]** Attack Magazine, "Beat Dissected: West Coast R&B", 24 Mar 2016. https://www.attackmagazine.com/technique/beat-dissected/west-coast-rnb/
- **[AT-80ssoul]** Attack Magazine, "Beat Dissected: '80s Electronic Soul", 27 May 2021. https://www.attackmagazine.com/technique/beat-dissected/80s-electronic-soul/
- **[DR-soul]** DRUM! Magazine, "22 Essential Soul Beats For Drummers" (Feb/Mar 2004 issue, posted 8 Jul 2020). https://drummagazine.com/22-essential-soul-beats-for-drummers/
- **[DR-vital]** DRUM! Magazine, "Vital Beats Every Drummer Must Know", 16 Aug 2012. https://drummagazine.com/vital-beats-every-drummer-must-know/
- **[DR-49]** DRUM! Magazine, "Elements Of Style: 49 Beats Every Drummer Needs To Know" (May 2014 issue, posted 5 Jan 2021). https://drummagazine.com/elements-of-style-49-beats-every-drummer-needs-to-know/
- **[MD-ghost]** Modern Drummer, "In The Pocket: Ghost Notes 101" (web excerpt), 30 Oct 2015. https://www.moderndrummer.com/2015/10/video-lesson-in-the-pocket-ghost-notes-101-with-jim-riley/

Teacher sites, only behind lines the card calls common:

- **[PWJ-neosoul]** Piano With Jonny, "4 Steps to Play Neo Soul Chords on Piano". https://pianowithjonny.com/piano-lessons/4-steps-to-play-neo-soul-chords-on-piano/
- **[PG-walkups]** PianoGroove, "Blues & Gospel Walk-Ups". https://www.pianogroove.com/blues-piano-lessons/gospel-walk-ups/
- **[PG-passing]** PianoGroove, "Gospel Passing Chords & Substitutions". https://pianogroove.com/blues-piano-lessons/gospel-passing-chords-substitutions/
- **[AB-tempo]** "Tempo and genre", Learning Music (Ableton's free course). https://learningmusic.ableton.com/make-beats/tempo-and-genre.html
- **[IZ-tempo]** Nick Messitte, "Using different tempos to make beats for different genres", iZotope, 27 Oct 2021. https://www.izotope.com/en/learn/using-different-tempos-to-make-beats-for-different-genres

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **Harmony is seventh chords and their extensions: a major 7th takes its 9th and 13th, a minor 7th its 9th and 11th, and a dominant its 9th or an altered 5th or 9th.** CM-extended builds 7ths, then 9ths, 11ths and 13ths by stacking (general, not tied to a genre). Majors with 9ths and 13ths: CM-mediants' neo-soul progression is of 6/9, major 13th and maj7/9 chords. Minors with 9ths and 11ths: MR-neosoul's minor 9 and minor 11; CM-gospelchords' minor 9ths. Dominants: MR-neosoul's 7b13 (the raised 5th, spelled as a flat 13th); CM-gospelchords' augmented 7th and augmented 7#9; CM-mediants' 7#9 passing chord; PG-passing adds the 9th to a dominant passing chord. PWJ-neosoul gives the same major (9, 13) and minor (9, 11) colours. `voice_chords` voices all of these.
- **A minor 11th can stand in for any minor chord, and a voicing may leave out the 3rd or 5th to make room.** MR-neosoul: its minor 11 is offered as a substitute for any minor chord; shell chords drop the 3rd or 5th to leave room in an arrangement.
- **Holding one top note across chords, borrowed ones too, is common.** *Common practice:* PWJ-neosoul only, a teacher's site (one top note over several chords, some borrowed from outside the key). No magazine or school text found.
- **Roots may also move by thirds to chords outside the key.** CM-mediants: chromatic mediants (a chord a third away, its third raised or the whole chord flattened) as a neo-soul progression in which the root movement matters more than the chord shapes. SAW's key rule in the system prompt lets a picked lens's card name notes that belong outside the key.
- **Gospel ends a form with the turnaround iii–vi–ii–V into I, and may turn some of its minor chords into dominants.** DB-gospel: the turnaround at the end of the form, first kept in the key, then with substitutions; gospel recordings often put dominants in place of some minor chords. `rewrite_chords`'s gospel_turnaround writes this lesson's turnaround, kept in the key. No method turns a minor chord into a dominant: applied_dominants adds each chord's own V7 before it, which is the nearest, and otherwise Claude writes the chords.
- **Passing chords are brief: a chord a half step above or below the next, on the beat before it, often a dominant 7th.** SOS-passing: passing chords connect two chords of the sequence and are generally played briefly (general). CM-mediants: a 7#9 on the last beat before the chord a half step above it, the passing chord tied to a gospel sound (the page doesn't tie the 7#9 quality itself to gospel). CM-gospelchords: a 6th chord a semitone above the minor 9th it leads into. PG-walkups: a dominant 7th a half step above or below the next chord. **The sources differ** on the passing chord's quality (dominant 7th, 7#9, a 6th chord); the card says "often a dominant 7th".
- **A diminished 7th on the raised 4th leading to I over its 5th.** DB-gospel: a diminished chord on the raised 4th, a staple in its pickups, resolving to I over its 5th. PG-passing: a diminished 7th connecting IV to I over its 5th, with a stepwise bass.
- **A chain of dominant 7ths walking up by half steps into IV is common too.** *Common practice:* PG-walkups and PG-passing (teacher sites): a walk-up is a string of chromatic dominant 7ths into the next chord, in their example into IV. These are teacher pages, not a school or magazine text, so the walk-up stays a lens line and is not a `rewrite_chords` method.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): common practice with parallel and hidden fifths and octaves and the leading tone set aside, as for Jazz. The walk-up above moves one dominant shape by half steps, parallel by design, and the first line's altered dominants don't resolve the leading tone as common practice does.

### Groove & drums

No tempo tag: no page read gives R&B's usual range. The card's 95–115 bpm is the spread of four Attack tutorials' own tempos (below), one track each, which ticket 54's rule does not count as a style's range. Production blogs found by search put R&B at 60–100 or 65–110; none was read as a teaching source. AB-tempo and IZ-tempo list no R&B.

- **Drum-machine grooves run about 95–115 bpm, their 16ths straight or swung up to about 70 %.** AT-808rnb and AT-darkrnb: 105–115 bpm, swing 60–70 % and 55–70 %; AT-westcoast: 100–110 bpm, no swing; AT-80ssoul: 94 bpm, 52 % on the 16th grid. **The sources differ** from straight to heavily swung, so the card gives the range. Attack's R&B pages don't say which parts the swing is on. SAW's swing is `transform_notes`'s swing operation.
- **The clap on 2 and 4 or, in half time, on beat 3.** AT-808rnb and AT-darkrnb: clap and snare on beat 3 of each bar (AT-808rnb with the snare just ahead of the clap); AT-80ssoul: claps on 2 and 4 (its model record has one a bar). **A choice, not a rule.** "Half time" is our word for the snare on beat 3, as in the Hip-hop lens.
- **Slower grooves take a busier, syncopated kick, and the snare may add soft hits between the backbeats.** DR-49: in R&B grooves, the slower the tempo the busier the kick, often on the "e" or "a" of the beat; the snare can carry ghost notes. MD-ghost: ghost notes are quiet hits in the middle of the drum against loud backbeats.
- **Ballads are slow, a hair behind the beat, often felt in 6/8 or 3/4, and build from sparse to full.** DR-vital: ballads slow, just behind the beat, even or lightly swung. DR-soul: soul ballads in 6/8 and 3/4, and ballads that start sparse and build to the full kit at the climax. DR-49 lists gospel songs among 3/4 (waltz) uses. **Not placed:** DR-soul counts one 6/8 ballad's backbeat as if in 3/4, so the card doesn't say where the backbeat falls.

### Form & arrangement

- **A phrase is often a call and a shorter answer, between the lead and a group or an instrument.** DB-gospel: a syncopated call answered by a shorter group response. BO-gospel: call-and-response cadences, and backing up a preacher, as course topics.
- **A repeated vamp may lift up a key, a minor third or a whole step, to build.** DB-gospel: in its worked example the call and response climbs a minor third, then a whole step. One example, so the card says "may".

### Sound & mix

- **The keyboard is an electric piano; in gospel, the organ.** CM-epiano: the tine electric piano became bound up with jazz and soul (its tremolo and phaser are common too, but SAW's Electric piano has no tremolo, so the card leaves it out). PWJ-neosoul also prefers an electric piano for neo-soul. DB-gospel names the organ, with drums and bass, as the church's sound. SAW has an Electric piano and an Organ sound; it has no reed electric piano, so the card names no make.

## Left out

- **ii–V–I as R&B's own progression** (found earlier only on blogs): no R&B or soul page read gives it; the gospel turnaround (Harmony) carries the ii–V–I that DB-gospel does give.
- **Suspended dominants (9sus) resolving to the 7th, tritone subs inside a 1–6–2–5** (PG-passing): teacher site only, and left out for length.
- **Shout music, talk music, backing a preacher in detail** (BO-gospel): topic titles only, no method on the page.
- **A half-step key change through a suspended IV over V** (Berklee graduate paper): the paper could not be read on its page.
- **Tremolo and filter settings for an electric piano** (Attack's disco electric piano, Sound On Sound's Rhodes review): synth patches and equipment, not SAW's sounds.
- **The reed electric piano:** SAW has no such sound.
- **The bass locked to the kick:** DR-soul shows it on one band and one record, not as a method; DownBeat speaks of drums and bass syncopating, not locking. Cut until a source says it.
- **Vocal runs and melisma:** a singing question, not researched here.
- **Vendor and teacher blogs found earlier** (Native Instruments, Hear and Play): replaced by the sources above.
