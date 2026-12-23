# The Latin lens: its sources

The card in `ui/model/lenses.ts` (id `latin`), part by part, with the sources behind each line and where they disagree. Every source was read on its own page on 2026-12-20; where a page's rhythms are only in notation images that could not be read, this file says so and the card takes nothing from them. The card is in our own words: no source's text is quoted in it, and it names no one.

The lens covers salsa and reggaeton. Regional Mexican music (corridos, banda, norteño) is left to a lens of its own: see *Left out*.

## Sources

- **[BP-clave]** Berklee PULSE, BANDED lesson "The Clave" (lesson plan, with stroke grids for 2–3 and 3–2 son and rumba clave). https://pulse.berklee.edu/content/public/pub_unit_assets/lessons/lesson5_banded/The%20Clave_lesson.pdf
- **[BP-groove]** Berklee PULSE, BANDED lesson "Create Your Own Afro-Latin Groove" (lesson plan: clave, shaker, bass drum, cascara, bell patterns, a bass line and a piano part, each on a grid or in notation). https://pulse.berklee.edu/content/public/pub_unit_assets/lessons/lesson6_banded/BANDED_Lesson_6_Create_Your_Own_Groove.pdf
- **[PS-clave]** *Music Theory for the 21st-Century Classroom* (University of Puget Sound, open textbook), section 14.6, "The 3–2 Son Clave". https://musictheory.pugetsound.edu/mt21c/ThreeTwoClave.html
- **[OAK-salsa]** Oak National Academy, "Salsa and merengue" (KS4 music lesson, Eduqas). https://www.thenational.academy/teachers/programmes/music-secondary-ks4-eduqas/units/rhythms-and-conventions-of-latin-and-caribbean-music/lessons/salsa-and-merengue
- **[OAK-dembow]** Oak National Academy, "The dembow beat" (KS3 music lesson). https://www.thenational.academy/teachers/programmes/music-secondary-ks3/units/recreating-the-sound-of-90s-grunge/lessons/the-dembow-beat
- **[OAK-reggaeton]** Oak National Academy, "The global reach of reggaeton" (KS3 music lesson). https://www.thenational.academy/teachers/lessons/the-global-reach-of-reggaeton
- **[CM-clave]** Computer Music, "How to program realistic-sounding clave and timbale percussion parts", MusicRadar, 24 Mar 2016. https://www.musicradar.com/tuition/tech/how-to-program-realistic-sounding-clave-and-timbale-percussion-parts-635968
- **[KB-montuno]** Keyboard Magazine, "Afro-Cuban piano tips: how to master the montuno", MusicRadar, 1 Apr 2020 (keyboardmag.com's copy redirects here). https://www.musicradar.com/how-to/afro-cuban-piano-tips-how-to-master-the-montuno
- **[PG-afrocuban]** Premier Guitar, "Digging Deeper: Intro to Afro-Cuban Guitar", 16 Jan 2016. https://www.premierguitar.com/digging-deeper-intro-to-afro-cuban-guitar
- **[BMM-tumbao]** Bass Musician Magazine, "Adventurous Bass Playing Part II" (Bass Lines column), March 2013. https://bassmusicianmagazine.com/2013/03/bass-lines-by-jaime-vazquez-adventurous-bass-playing-part-ii/amp
- **[FM-reggaeton]** Future Music, "Beat Building: how to make a reggaeton beat", MusicRadar, 17 Aug 2022. https://www.musicradar.com/news/beat-building-how-to-produce-a-reggaeton-beat
- **[RP-dj]** Richard Powers, "How to Be a Better Dance DJ", Stanford Social Dance. https://socialdance.stanford.edu/Syllabi/DJtips.htm

Corroboration only, not a teaching source:

- **[WP-dembow]** Wikipedia, "Dembow beat" (as read 2026-12-20). https://en.wikipedia.org/wiki/Dembow_beat

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **In salsa, the piano repeats a syncopated montuno of two to four bars that fits the clave, often in octaves over the chord's root, third and fifth, on a loop such as I–IV–V–IV; the electric piano is the nearest sound here.** OAK-salsa: a montuno is a repeating syncopated piano pattern, a key feature of salsa. PG-afrocuban: a montuno is usually two to four measures, written to fit the clave in either direction. KB-montuno: a montuno over I–IV–V–IV with octaves on root, third and fifth (it also gives seventh-chord montunos; left out for length). BP-groove's piano part repeats a two-bar syncopated rhythm. SAW has an Electric piano and no acoustic piano.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): the loose rule set with parallel and hidden fifths and octaves set aside, as for Rock and Hip-hop. The montuno above doubles its line in octaves, parallel by design.

### Groove & drums

No tempo tag: the part covers salsa as well as reggaeton, and a part naming several styles is tagged only when every one has a sourced range (ticket 54). Reggaeton has one: FM-reggaeton gives 85–100 as its typical tempo, some recent tracks 110 or more, and the card's text keeps it. Salsa has none: the only figure read is RP-dj's chart for social dancers (best at 94, from 86 to 100), a DJ's recommendation for mixed-level dancers, and search results counting salsa by the quarter note (dance sites and Wikipedia, not read as sources) give about double, 160–220. *Our framing:* a tag of reggaeton's range would tell a salsa song at its own tempo that the groove runs at 85–100.

- **Two styles, salsa and reggaeton: tell them by the groove, or ask.** The lens's scope: salsa and reggaeton.
- **Salsa rests on clave, a two-bar rhythm of five strokes, a three-side and a two-side.** BP-clave: most Afro-Cuban styles are built around one clave pattern, fixed and repeated through the song, two measures long, one measure with two strokes and the other with three (the 2-side and the 3-side). PS-clave: three attacks in one bar, two in the other.
- **Son clave 3–2 strikes 1, the and of 2 and 4, then 2 and 3; 2–3 starts on its two-side; rumba clave moves the three-side's last stroke to the and of 4.** BP-clave's grids: 3–2 son clave on 1, the and of 2, 4 | 2, 3; 2–3 son clave on 2, 3 | 1, the and of 2, 4; rumba clave the same but for the three-side's last stroke, on the and of 4. CM-clave: son and rumba are the two most common claves, and either side can come first.
- **The three-side's 3+3+2 is the tresillo.** PS-clave: the first bar's rhythm groups 3+3+2, called the tresillo. OAK-salsa: the tresillo is a three-note rhythm matching the 3-side of son clave.
- **Keep every part in step with one clave through a song, though clave direction is a guide, not a rule.** BP-clave: a song is based on only one version of the clave. PG-afrocuban: phrasing with the clave is essential, and shows its patterns in both directions. **Where the sources stand:** every teaching page read keeps one direction; the statements found earlier that an arrangement *must* never change direction, and the doubts about it, are from a Wikipedia talk page and a dance site, not teaching texts. The card keeps it a guide because a contested rule goes in a lens, never a checker, and what the user asks for wins.
- **Reggaeton runs at about 85–100 bpm, some tracks faster.** FM-reggaeton: typically 85–100 bpm, some contemporary tracks 110 or above.
- **Its dembow is a kick on every beat with the snare three and six 16ths after beats 1 and 3, so each half bar groups 3+3+2.** FM-reggaeton's grid: kick on 16ths 1, 5, 9, 13; snare on 4, 7, 12, 15, with an optional extra on 10 for feel; a clap doubling the snare on 4. OAK-dembow: the dembow rests on the tresillo, 3+3+2, counted in 16ths as 1-2-3, 1-2-3, 1-2. WP-dembow: a 3+3+2 cross-rhythm. **Checking the steps:** a guide's snare numbers (4, 7, 12, 15) alone don't make 3+3+2; with the kick on 1 and 9 they do (1, 4, 7 | 9, 12, 15), which is OAK-dembow's count. That is a lesson's count, not a record's transcription: none could be read. `write_pattern`'s `dembow` programs FM-reggaeton's grid, including the optional snare on 10, which the card leaves out as it blurs the second half's 3+3+2.
- **The vocal is sung or rapped.** FM-reggaeton: the beat carries the mix of singing, rap and instruments popular in Latin music. The page implies the vocal style rather than teaching it.
- **Vary the beat with one or two additions, such as a tom fill or a snare fill closing each four bars, rather than many.** OAK-reggaeton: develop a dembow with timbales (high-pitched toms), extra percussion and drum rolls, choosing one or two additions; a good beat need not be complex. FM-reggaeton: a snare fill ends its four-bar cycle.

### Bass

- **In salsa, the bass anticipates: it lands on the and of 2 and on 4, held across beat 3 and into the next bar, mostly on roots and fifths.** PG-afrocuban: an anticipated bass with its accent on 4 is the basis of most Afro-Cuban bass lines. BP-groove's bass line: notes on 1, the and of 2 (tied over 3) and 4 (tied over the barline), then the and of 1, 3 and 4 in the next bar. OAK-salsa calls salsa's bass a tresillo pattern, which is the same 1, and of 2, 4 in 8ths. BMM-tumbao: a salsa tumbao on root and fifth, common in tropical music (its rhythm is in notation that could not be read).

### Form & arrangement

- **In salsa, brass and saxes fill out the band.** OAK-salsa: salsa often uses a big-band line-up of saxophones, brass and a rhythm section. SAW has Brass, Alto, Tenor and Baritone sax sounds.

### Sound & mix

- **In salsa, the clave is often only implied by the other parts; played, it goes on the clave pad, and bell patterns go on the cowbell. The cascara is played on a timbale's shell, which the kit lacks: say so.** BP-clave: the clave is often the basis of the other parts' rhythms without being played itself. BP-groove: the cascara was first played on the shell or rim of the timbales, usually in soft sections, and bell patterns on a cowbell or agogo. CM-clave: cascara on a drum's shell, often in verses and quieter sections. SAW's kit is kick, rim, snare, clap, three toms, two hats, crash, ride, china, splash, tambourine, cowbell, two bongos, two congas, two timbales, shaker and clave (`crates/saw-core/src/sound.rs`; the hand percussion since musician-systems 56): the clave and cowbell have their pads, and the timbale pads are the two drums' heads, with no pad for a shell. The card names no stand-in for the cascara: no page read gives one for a kit without a shell.

## Left out

- **Salsa's song form** (a verse, then the montuno section of coro and pregón, call and response, with mambo sections for the horns): only Wikipedia was read on it; a City College of San Francisco course text on Cuban music was too large to load. Out until a teaching source is read.
- **A salsa tempo:** no page read gives one.
- **Seventh-chord montunos and the montuno's exact rhythm** (KB-montuno, PG-afrocuban): in notation that could not be read, beyond what the Harmony part says.
- **The conga's tumbao and the bongo's pattern:** no readable teaching page gave them. The kit has two congas and two bongos since musician-systems 56, so the parts can be written once a source for them is read.
- **Reggaeton's harmony and bass** (minor loops, a sub bass on the root): only on blogs; no teaching page read gives them.
- **Spanish guitar and piano over a dembow** (FM-reggaeton): SAW has no guitar sound; the electric piano is in the Harmony part's montuno line.
- **Dembow's history** (from a Jamaican dancehall riddim through Panama to Puerto Rico; Dominican dembow as faster and harder): from a Berklee News feature and Wikipedia, history rather than method.
- **Merengue** (OAK-salsa: the tambora and the quintillo): outside the lens's two styles.
- **Regional Mexican** (corridos, banda, norteño): Luminate's blog "Which Subgenre Is Driving the U.S. Latin Music Growth?" (23 Jul 2024, https://luminatedata.com/blog/which-subgenre-is-driving-the-u-s-latin-music-growth/) calls it the largest Latin subgenre in the US. No page read gave its share in figures (the 2024 midyear report's PDF was too large to load; the 2025 year-end report is behind a form). It is a different music from salsa and reggaeton, so it is left to its own lens, after its own research.
