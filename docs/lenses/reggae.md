# The Reggae lens: its sources

The card in `ui/model/lenses.ts` (id `reggae`), part by part, with the sources behind each line and where they disagree. Every source below was read on its own page on 2026-12-23. Where a page's examples are only in notation images, audio or video, the card takes nothing from them. The card is in our own words: no source's text is quoted in it, and it names no one.

The lens covers roots reggae, with its three drum grooves (one drop, rockers, steppers) and its dub versions. The sources are guitar, bass, drum and keyboard lessons from magazines (Guitar World, Premier Guitar, MusicRadar's Computer Music and Total Guitar, Modern Drummer, Bonedo), a Berklee professor's column, a UK school lesson (Oak National Academy) and Sound On Sound's guide to dub mixing. Several guitar lessons are framed as a named band's or player's style; the card takes only the method and names no one.

The Dubstep lens also asks for dub's reverb and delay as plugins; nothing in this card contradicts it or the Electronic card, so both are unchanged.

## Sources

- **[MR-onedrop]** Computer Music, "How to program a typical one drop reggae beat and add fills", MusicRadar, 10 Nov 2017. https://www.musicradar.com/how-to/how-to-program-a-typical-one-drop-reggae-beat-and-add-fills (the source of write_pattern's `one_drop`)
- **[MD-steppers]** Tommy Benedetti, "Reggae 101: The Steppers Beat", Modern Drummer, February 2019. https://www.moderndrummer.com/article/february-2019-reggae-101-the-steppers-beat/ (paywalled after its opening paragraphs; only those are used)
- **[BO-drums]** Max Gebhardt, "Reggae am Schlagzeug: die wichtigsten Grooves, Geschichte und Equipment", Bonedo, 26 Apr 2026. https://www.bonedo.de/artikel/reggae-am-schlagzeug-die-wichtigsten-grooves-geschichte-und-equipment/ (German; read in translation, its count note confirmed on the page in review)
- **[DR-hats]** Gil Sharone, "13 Must Know Reggae Hi-Hat Combinations", Drumeo (an online drum school), updated 20 Aug 2022. https://www.drumeo.com/beat/?p=20699
- **[OAK]** "The development of reggae", Oak National Academy, KS4 AQA music lesson. https://www.thenational.academy/teachers/programmes/music-secondary-ks4-aqa/units/rhythms-and-conventions-of-latin-and-caribbean-music/lessons/the-development-of-reggae (the lesson page; its downloads need a UK school sign-in and were not read)
- **[BK-bubble]** Matt Jenson (Berklee assistant professor), "Bubblin'", Berklee Today, The Woodshed, 1 Feb 2015. https://www.berklee.edu/berklee-today/spring-2015/The-Woodshed-Bubblin
- **[GW-rhythm]** Simon Barnard, "Learn Bob Marley's essential reggae rhythm styles", Guitar World, 26 Apr 2022. https://www.guitarworld.com/lessons/bob-marley-reggae-rhythm-guitar
- **[GW-rockers]** Simon Barnard, "How to play reggae guitar in the style of Black Uhuru", Guitar World, 7 Jun 2022. https://www.guitarworld.com/lessons/reggae-guitar-black-uhuru
- **[GW-strum]** Gabe Bendana, "Reggae Guitar Lessons: Beginner Reggae Strumming Patterns", Guitar World, 8 Nov 2012. https://www.guitarworld.com/lessons/reggae-guitar-lessons-beginner-reggae-strumming-patterns
- **[TG-offbeats]** Total Guitar, "Guitar basics: getting started with offbeats", MusicRadar, 4 May 2018. https://www.musicradar.com/how-to/guitar-basics-getting-started-with-offbeats
- **[PG-chop]** Joshua Ray Gooch, "Rhythm Is King: Bob Marley's Hypnotic Pulse", Premier Guitar, 14 Jan 2017. https://www.premierguitar.com/articles/25150-rhythm-is-king-bob-marleys-hypnotic-pulse
- **[GW-bass]** Matt Scharfglass, "A Crash Course in Reggae Bass", Guitar World, 30 Jun 2016. https://www.guitarworld.com/lessons/crash-course-reggae-bass
- **[PG-bass]** Victor Brodén, "On Bass: Island Bass", Premier Guitar, 20 Jun 2018. https://www.premierguitar.com/articles/27304-on-bass-island-bass
- **[SOS-dub]** Andrea Terrano, "Dub Mixing", Sound On Sound, July 2007. https://www.soundonsound.com/techniques/dub-mixing
- **[MR-dub]** Future Music, "The beginner's guide to: dub", MusicRadar, 11 Feb 2021. https://www.musicradar.com/news/the-beginners-guide-to-dub
- **[MR-dubtips]** MusicRadar, "25 dub tips", 28 Nov 2007. https://www.musicradar.com/tuition/tech/25-dub-tips-34138
- **[SP-reggae]** Reuben Raman, "5 characteristics of reggae music", Splice (a sample seller's blog), 26 Jan 2023. https://splice.com/blog/5-core-elements-reggae (corroboration only, and its tempo, below)
- **[AB-tempo]** Ableton, "Tempo and genre", Learning Music. https://learningmusic.ableton.com/make-beats/tempo-and-genre.html (for the tempo only)
- **[IZ-tempo]** Nick Messitte, "Using Different Tempos To Make Beats For Different Genres", iZotope, 27 Oct 2021. https://www.izotope.com/en/learn/using-different-tempos-to-make-beats-for-different-genres (for the tempo only)

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **Chords are plain major and minor triads, often a vamp of two (I and bVII, i and iv, vi and V).** PG-chop: only major and minor chords, no 7ths, 9ths or 13ths; a single chop over I–bVII, a double chop over vi–V. Its note that some songs never play I, to keep tension, was cut for the token cap. GW-rockers: a study piece on i and iv (Am and Dm). SP-reggae: straightforward progressions, one of them two chords (corroboration).
- **Major and minor keys are equally common.** GW-rhythm says so in as many words. GW-rockers says the band it studies favours minor keys: one band's taste, so the card keeps GW-rhythm's general line.
- **Keep the skank's chords short, mid-register, clear of the bass.** GW-rhythm: short, staccato chords on the top three or four strings, so they cut through the organ and keys. PG-chop: leave the 5th string's notes out, as they sound fat and bassy; the inner three strings carry it. GW-strum: the top three strings only. *Middle register* is the card's summary for a keyboard, as SAW has no guitar.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): Electronic's, the loose rule set with parallel and hidden fifths and octaves set aside, as House, Dubstep and Afrobeats have. No page read teaches voice leading for reggae, and the skank moves its triads as fixed shapes (GW-rhythm's barre shapes, PG-chop's chord shapes), so parallels are its sound. Schemata are not offered.

### Melody

- **Leads (brass, flute, or lead for a melodica) stay bluesy,** SOS-dub: lead guitar, flute, brass, melodica and percussion come up in a dub mix, the lead and brass kept bluesy. MR-dub: the melodica as one of dub's three essentials. SAW has brass and flute; the lead stands in for the melodica (Sound & mix).
- **from the minor pentatonic;** GW-rockers: its single-note lines are almost all minor pentatonic, the main melodic tool. One lesson, so the card says *lines*, not that melodies must.
- **the vocal phrases freely.** SOS-dub: the voice's phrasing is free.

### Groove & drums

No tempo tag: no teaching or professional page read gives reggae's usual range. SP-reggae, a sample seller's blog, gives 80–110 bpm as reggae's average and does not say which count it is in; AB-tempo gives dub 60–90 bpm (its typical range) and no reggae; IZ-tempo lists neither. By ticket 54's rule a range needs a teaching or professional source, so the card gives no figure, and as reggae is often counted in half time, a figure without its count would mislead: SP-reggae's 80–110 can't be placed in the card's count. The card also says nothing of reggae being slow, though GW-rhythm calls it slower even than rocksteady and SP-reggae slightly slower than pop: neither says in which count, and the card's count, the drop on 3, runs at twice the bpm of the count with the drop on 2 and 4 (BO-drums: reggae's quarter notes feel twice as fast as usual), so "slow" beside it would have Claude halve the groove. No feel tag: the sources disagree on swing (below). Set the Tone's measured picks are unchanged, as no tag changed; Claude's own groove pick, which it keeps when no tag contradicts it, may now be reggae.

- **Write the drop on beat 3, as write_pattern's one drop does: beat 1 empty, kick and snare together on 3.** MR-onedrop: the kick is left off beat 1 and lands with a sidestick or snare on beat 3, and the page calls the one drop a half-time groove. BO-drums: no kick or snare on 1, kick and rim click together on 3. The snare standing in for the rim is SAW's (Sound & mix), as in write_pattern's `one_drop`.
- **Rockers: kick on 1 and 3. Steppers: kick on every beat.** MR-onedrop: rockers puts kicks on 1 and 3; steppers puts them on every beat, for a more driving feel; it presents both as variations of the one drop. GW-rockers: rockers has the kick on 1 and the snare on 3, unlike the one drop. MD-steppers: steppers is a four-on-the-floor kick on every quarter note, its exercises on straight 8th hats (the hats can vary); it names one drop, rockers and steppers as roots reggae's foundation grooves. **The ticket's disagreement** (rockers as a kick on every 8th, or on 1 and 3): no teaching or magazine page read puts rockers' kick on every 8th. MR-onedrop, a professional source, gives kicks on 1 and 3; GW-rockers gives the kick on 1 and the snare on 3, agreeing that rockers brings beat 1 back but saying nothing of a kick on 3. A kick on every beat is steppers. Settled: 1 and 3, from MR-onedrop.
- **The skank, short chords, hits 2 and 4; at half this tempo, two bars as one, the drop falls on 2 and 4 and the skank on every and, the same groove.** **The ticket's disagreement** (the skank on the ands, or on 2 and 4) is the same placement counted two ways, and the sources say which count each uses:
  - *With the drop on 3:* BO-drums puts the kick and rim on 3 (in each half of its double-speed bar) and has the skank, not the drums, mark 2 and 4, and says reggae's quarter notes feel twice as fast as usual. BK-bubble: the keyboard's right hand chops on 2 and 4, doubling the guitar. GW-rockers: the skank is an off-beat strum on 2 and 4. MR-onedrop calls this count half time.
  - *With the drop on 2 and 4:* OAK: the one drop rests on beat 1 and stresses 2 and 4, and the skank stresses the off-beat quavers. PG-bass names a "two-drop" groove with the kick only on 2 and 4; that it is the one drop counted this way is our reading, and OAK carries this count on its own. GW-strum and TG-offbeats teach the skank on the and of each beat, with no drums named.
  Two bars of the first count are one bar of the second: the drop on 3 becomes 2 and 4, and 2 and 4 become the ands. The card writes in the first count, as write_pattern's one drop does, and names the second so Claude can follow a user who counts that way.
- **Single or double chop is a choice.** PG-chop: the single chop is the most minimal, the double chop a two-hand "chicka" sound. GW-strum: a downstroke on the off-beat, or a down- and upstroke there. GW-rhythm's fourth example adds a strum after each beat-2 and beat-4 chord. A test pins the words.
- **The organ bubbles low on the 8ths between beats.** BK-bubble: the left hand plays a low, soft tone on the upbeats, beneath the right hand's chop on 2 and 4, and the bubble decides whether a tune's 8ths are straight or swung. OAK: the bubble is a typical organ pattern stressing the off-beats. SOS-dub: an organ shuffle played double time.
- **Hats are usually swung; straight is a choice.** MR-onedrop: the hats need not swing but usually do. BO-drums: shuffled 8ths. DR-hats: teaches each pattern straight and swung alike. MD-steppers: straight 8ths in its steppers exercises. BK-bubble: the bubble sets straight or swing. The card says *usually swung*, as write_pattern's one drop swings its hats, and calls straight a choice. A test pins the words.
- **A snare on the last 8th closes each four bars.** MR-onedrop: a sidestick on the last 8th of each four-bar phrase, the fourth moved to the snare with a crash. SAW's snare stands in for the sidestick and there's no crash; the card keeps the last-8th hit.

Left out of this part: MR-onedrop's open hat on the bar's last 8th, already in write_pattern's one drop; DR-hats's thirteen hat patterns (notation images only).

### Bass

- **The bass carries the tune: a short repeated riff with rests, on roots, 3rds and 5ths,** GW-bass: space and rests run through every example; a line may start on the root, 3rd or 5th. PG-bass: simplicity and repetition, the bass sometimes doubling the vocal's melody. SOS-dub: bass lines sit high in the mix. SP-reggae: repeating riffs (corroboration). *Carries the tune* is the card's summary of PG-bass's doubling and SOS-dub's level.
- **starting on 1 or after it,** GW-bass: the groove may start on the one or leave it silent and start off the beat. MR-dubtips: the bass on the kick's note for impact, or moved off the beat for a laid-back feel. OAK says the bass plays on the strong beats: a school summary; the card gives both, as GW-bass does.
- **a touch behind the beat.** GW-bass: slightly behind the beat. PG-chop: lay back.

### Form & arrangement

- **A riddim (drums and bass) loops and is reused under versions.** SOS-dub: rhythm tracks reused for other artists and reshuffled into versions. MR-dub: riddims as instrumental backing tracks reused by deejays and singers.
- **A dub drops the vocal and brings parts in and out a fraction before the beat, then drums and bass back together.** SOS-dub: a dub often mutes the vocal; build a 16-bar loop of every part, loop eight bars and bring parts in and out with mutes, switched a fraction before the beat. MR-dubtips: cut the other tracks during a feedback sweep, then bring bass and drums back in together. MR-dub: the first dub was a record with its vocal left off. In SAW, parts come in and out by copying blocks (`copy_bars`) and changing what plays, as no mute is automated.

### Sound & mix

- **No guitar, rim, crash, melodica, tape echo or spring reverb here: say so.** SAW's sounds and kit (`crates/saw-core/src/sound.rs`): no guitar, no rim or sidestick, no crash, no melodica. Tape echo and spring reverb are dub's (MR-dub, MR-dubtips); SAW has none built in.
- **Skank on electric piano or organ, bubble on organ, snare for the rim.** SOS-dub and SP-reggae: the chop is played on piano and/or guitar. BK-bubble: the bubble is the organ's left hand (the right hand doubles the guitar's chop). The snare for the rim is write_pattern's one drop's stand-in.
- **Keep the bass loud.** SOS-dub: bass lines high in the mix. SP-reggae: the bass upfront with low subs (corroboration). GW-bass: plenty of low end.
- **Dub's echoes and reverb need effect plugins found here, on a bus: echoes in triplets, reverb thrown on one snare hit.** SOS-dub: a delay on an aux send, its feedback raised until each repeat sounds four or five times, its time in triplets; reverb raised on an aux for a single snare or chop hit and then brought back. MR-dubtips: a big reverb on only one snare; delay and spring reverb as plugins. As the Dubstep card says, effects come from plugins found here, sent from a bus.

## Left out

- **Words:** no page read teaches reggae's words. No Words part.
- **Cut for the 450-token cap:** that some songs never sound I (PG-chop); the bass's round, dull tone (GW-bass: dead strings, plenty of low end); a short muted single-note line doubling the bass (GW-rhythm, PG-chop); SOS-dub's 8- and 16-bar loops of every part before the dub.
- **A tempo figure** (above): SP-reggae's 80–110 is a sample seller's, with no count; AB-tempo's 60–90 is dub's. Spike 19's figures came from blogs.
- **Stroke direction:** PG-chop calls upstrokes wrong for reggae, GW-rhythm's third example uses one, TG-offbeats starts with upstrokes. A guitarist's technique, with no meaning for SAW's keyboards.
- **SOS-dub's feedback-loop routing, noise gate and flanger on returns**, and **MR-dubtips' mixer test tone and overdrive:** mixing-desk techniques beyond what the card can ask of SAW's buses; the card keeps the delay and the reverb hit.
- **Fills** beyond the last-8th snare: BO-drums's fills were in the half of the page the reader saw only as a summary.
- **Ska, rocksteady and lovers rock:** named on OAK and GW-rhythm as reggae's forerunners or neighbours, not taught.
- **Not read:** MasterClass's reggae guide (refused the reader, 403); Modern Drummer's Reggae 101 after its opening paragraphs (paywalled); the Dummies bass page (a book's site, passed over); Drumeo's full course (paywalled).
- **Passed over as vendor, sample-pack or forum pages:** zZounds, Violet Recording, BeatKey, Beatstorapon, Production Expert's summary, Dubroom's tutorials, Gearspace and TalkBass threads, Wikipedia's one-drop article (an encyclopedia, not a teaching page; seen only as a search summary, which may be where spike 19's "every 8th" came from).
