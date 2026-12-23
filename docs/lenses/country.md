# The Country lens: its sources

The card in `ui/model/lenses.ts` (id `country`), part by part, with the sources behind each line and where they disagree. The card was first written from general knowledge (ticket 09); ticket 40 read every source below on its own page on 2026-12-22 and changed the lines no source backed as written. The card is in our own words: no source's text is quoted in it, and it names no one.

## Sources

- **[PG-nashville]** Annie Clements, "Everything You Need to Know About the Nashville Number System", Premier Guitar, 11 Apr 2020. https://www.premierguitar.com/lessons/chords/nashville-number-system
- **[GM-ii-v]** Chris Shofner, "Country II-V-I Progression", Guitar Masterclass (part of the lesson is for members only). https://guitarmasterclass.net/ls/Country-II-V-I-Progression/
- **[PG-swing]** Liz Lawrence, "Western Swing 101", Premier Guitar, 29 Oct 2016. https://www.premierguitar.com/articles/24873-western-swing-101
- **[NT-roots]** Ryan Madora, "Mastering Country Bass Lines: Roots, Fifths, and Chord Function Explained", No Treble, 21 May 2025. https://www.notreble.com/?p=108084
- **[NT-transitions]** Ryan Madora, "Country Bass Lesson: How to Use Transitions and Dead Notes to Connect a 1-4-5 Groove", No Treble, 14 Jan 2026. https://www.notreble.com/buzz/2026/01/14/country-bass-lesson-how-to-use-transitions-and-dead-notes-to-connect-a-1-4-5-groove/
- **[PAS-grooves]** Aaron Graham, "Country Music Grooves: Variations on the Classics", Percussive Arts Society blog, 31 May 2021. https://pas.org/pas-blog/country-music-grooves-variations-on-the-classics/
- **[DR-country]** Brandon Toews, "A Drummer's Guide To Country", Drumeo, updated 23 Mar 2023. https://www.drumeo.com/beat/?p=18125
- **[MD-train]** Jim Riley, "Drum Country: Train Beat Variations", Modern Drummer, May 2014. https://www.moderndrummer.com/?p=34263
- **[GW-twobeat]** Keith Wyatt, "Country-Funk—What Hank Williams and James Brown have in Common", Guitar World, 22 Aug 2018. https://guitarworld.com/acoustic-nation/lesson-country-funk-what-hank-williams-and-james-brown-have-common
- **[PG-accompanist]** Rich Eckhardt, "It's All in the Dynamics: How to Be a Great Solo Accompanist", Premier Guitar, 18 May 2010. https://www.premierguitar.com/articles/Its_All_in_the_Dynamics_How_to_Be_a_Great_Solo_Accompanist
- **[SOS-nashville]** Dan Daley, "Nashville Recording", Sound On Sound, October 2002. https://www.soundonsound.com/techniques/nashville-recording
- **[AS-verse]** Clay Mills, "The Music Lab: Conversational Verse Melodies", American Songwriter, 20 Jan 2021. https://americansongwriter.com/the-music-lab-conversational-verse-melodies
- **[AS-chorus]** Danny Arena, "Creating A 'Standout' Chorus", American Songwriter. https://americansongwriter.com/creating-a-standout-chorus-use-changes-and-variations-in-your-theme/
- **[DM-pitfalls]** Jason Blume, "Five lyric pitfalls to avoid when writing Country songs – or ANY songs!", Disc Makers Blog, 30 Nov 2015 (updated 21 Apr 2025). https://blog.discmakers.com/?p=18562
- **[AS-lyrics]** Dean Fields, "How To Write Lyrics", American Songwriter. https://americansongwriter.com/how-to-write-lyrics-2/
- **[PP-match]** Pat Pattison, "Looking for the Perfect Match", patpattison.com. https://www.patpattison.com/perfect-match
- **[RP-dj]** Richard Powers, "How to Be a Better Dance DJ", Stanford Social Dance. https://socialdance.stanford.edu/Syllabi/DJtips.htm
- **[AB-tempo]** "Tempo and genre", Learning Music (Ableton's free course). https://learningmusic.ableton.com/make-beats/tempo-and-genre.html
- **[IZ-tempo]** Nick Messitte, "Using different tempos to make beats for different genres", iZotope, 27 Oct 2021. https://www.izotope.com/en/learn/using-different-tempos-to-make-beats-for-different-genres

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **Harmony is diatonic and simple (I, IV, V, vi and ii), with the II made major, often II7, going to V for colour.** PG-nashville: the key's diatonic chords, ii and vi among them, and a major II used with taste. NT-transitions and NT-roots: 1–4–5 grooves that stay in the key. GM-ii-v: the country II–V–I, its II a major chord going to V. PG-swing: in a western swing tune, the II7 (V of V) resolving to V. *Changed:* the card said "a secondary dominant (II7 going to V)"; GM-ii-v plays the II as a plain major triad and PG-swing as II7, so the card now gives both.
- **Think and talk in Nashville numbers, so a chart moves to any key the singer needs.** PG-nashville: a number chart works in any key, and the whole town uses it. GM-ii-v: the system makes charts easy to play in other keys. `chart_in_numbers` and `write_from_numbers` read and write such charts.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): the loose rule set, nothing set aside. Schemata are not offered.

### Melody

- **Verse melodies sit in the voice's speaking range and the chorus climbs.** AS-verse: a conversational verse in a narrow range leaves the chorus room to go up. AS-chorus: write the verse low so the chorus can rise. **A qualifier:** both are general songwriting advice, not country's alone; no country-only page read covers melody range.

### Groove & drums

No tempo tag: no page read gives country a usual range. RP-dj gives tempos for social dances, a club two-step and waltzes among them, as a DJ's chart for dancers rather than a style's range; AB-tempo and IZ-tempo list no country.

- **The feel is a train beat, a two-beat, a shuffle, a waltz or a ballad.** PAS-grooves: the train beat, the country waltz and the classic shuffle as country's core grooves. DR-country and MD-train: the train beat is the most common country groove; DR-country plays country ballads with a cross-stick. GW-twobeat: the two-beat "boom-chick" is the classic country rhythm (shown on guitar). *Changed:* the card said "a two-step or a straight ballad"; the pages call the feel a two-beat, name the waltz, and say nothing of a straight ballad, so the line follows them.

### Bass

- **The bass plays root and fifth on alternate beats, walking up or down into chord changes.** NT-transitions: alternate the root and fifth on each chord, with walk-ups and walk-downs into the next. NT-roots: a walk up into the IV, and other patterns than root–fifth. GM-ii-v: a chromatic walk-up into the II.

### Form & arrangement

- **Fills from fiddle, steel or guitar answer the vocal between its lines, never over them.** PG-accompanist: put fills between the vocal lines and stay out of the singer's way. SOS-nashville: Nashville players leave space round the vocal for an instrument to answer it.

### Words

- **A song tells a story in plain, specific words: the verses move it on, and the chorus sums it up around the title, its hook.** DM-pitfalls (on country lyrics): show through action, images and detail rather than telling; the verses carry the story, each moving it on, and the chorus sums up the idea and drives home the title. AS-lyrics: write as the narrator would speak, every line moving the story, every line pointing to the hook. *Changed:* the card said the song turns in the chorus; no page read puts a turn there (DM-pitfalls has the chorus sum up, and the verses move on), so the line now says what the sources do.
- **Each stressed syllable falls on a strong beat, so the words read as speech.** AS-lyrics: commit to one stress pattern for each line so it sits in the groove. PP-match: stressed syllables on stressed notes. `check_lyric_stress` checks this line.

## Left out

- **Folk modes in country melodies** (from spike 19): the only pages read that mention them were about folk tunes in general, not country; Open Music Theory's modal chapter would not load. Out until a teaching source is read.
- **Pages that would not load:** Sweetwater's Nashville number guide (403), BMI's story-song and twist pages (403), Open Music Theory on pressbooks (403), Berklee's country-lyric article (404), Rolling Stone's country-writing pages (redirected to another host, not followed).
