# The Prog Metal lens: its sources

The card in `ui/model/lenses.ts` (id `prog-metal`), part by part, with the sources behind each line and where they disagree. Every source was read on its own page on 2026-12-23; where a page's examples are only in notation, tab, audio or video, this file says so and the card takes nothing from them. The card is in our own words: no source's text is quoted in it, and it names no one.

The lens builds on Metal's (`docs/lenses/metal.md`): low riffs, power chords and pedal notes are described there. This one adds what sets prog metal apart: odd and changing meters, polymeter, coloured chords, long forms, and clean against heavy.

**Terms, plainly** (the card says them the same way):
- **Odd meter:** a bar of 5, 7 or 11 beats (or 8ths), heard as groups of 2, 3 or 4 rather than as one even count.
- **Changing meters:** bars of different lengths one after another, such as a bar of 4/4 then a bar of 7/8.
- **Polymeter:** a riff of one length repeating over a beat of another length (a seven-8th riff over 4/4 drums), so the two drift apart and meet again only after a whole cycle.
- **Half time:** the snare once a bar, on beat 3, instead of on 2 and 4, so the music feels half as fast at the same tempo.
- **Breakdown:** a heavy section that feels slower, usually low notes in half time.

## What SAW can and can't do

A song in SAW has one tempo and one meter. The meter is picked in New Project from 4/4, 3/4, 2/4, 5/4, 6/8 and 12/8 (`ui/NewProjectDialog.tsx`), and is fixed once the project is made; `set_project` has no meter, and Claude can't create a project. Claude sees the meter in the project's notation. So:

- **5/4** can be written in 5/4 bars, if the user made the song in 5/4.
- **7/8, 11/8, other odd meters, changing meters and polymeters** can be written as riffs of their own length running across the song's bars. They play as written; the bar lines and the grid don't show their grouping. A polymeter is exactly this (a riff looping across bars of another length), so it fits SAW best.
- `write_pattern` writes 4/4 only, so drums in another meter are written as notes.
- There is no guitar sound and no built-in distortion; a distortion effect plugin the user has can drive a part.

The card says this, and asks for nothing else. Missing for prog metal, as follow-ups (not built): meter changes within a song, a meter chosen or changed after the project is made (by Claude too), more meters in New Project (7/8, 7/4, 9/8, 11/8, 13/8), a grid that shows a riff's own grouping, a tempo that changes, a guitar sound, a built-in distortion.

## Sources

- **[PG-oddmeter]** Levi Clay, "Obsessive Progressive: Get a Grip on Odd-Meter Time Signatures", Premier Guitar, 29 Jul 2017. https://www.premierguitar.com/obsessive-progressive-get-a-grip-on-odd-meter-time-signatures
- **[PG-polymeters]** Levi Clay, "Obsessive Progressive: How to Decode Advanced Polymeters", Premier Guitar, 26 Aug 2017. https://www.premierguitar.com/obsessive-progressive-how-to-decode-advanced-polymeters
- **[PG-polymetric]** Nili Brosh, "Future Rock: Polymetric Prog-Rock Licks", Premier Guitar, 2 May 2015. https://www.premierguitar.com/lessons/future-rock-polymetric-prog-rock-licks
- **[PG-openstring]** Levi Clay, "Obsessive Progressive: Open-String Chords", Premier Guitar, 7 Apr 2018. https://www.premierguitar.com/obsessive-progressive-open-string-chords
- **[PG-periphery]** Levi Clay, "Obsessive Progressive: Periphery", Premier Guitar, 13 Jan 2018. https://www.premierguitar.com/lessons/obsessive-progressive-periphery
- **[PG-styleguide]** Pete Weise, "Style Guide: Progressive Rock", Premier Guitar, 26 Jun 2012. https://www.premierguitar.com/lessons/style-guide-progressive-rock
- **[TG-cross]** Total Guitar, "Easy guitar theory: cross rhythms", MusicRadar, 17 Aug 2020. https://www.musicradar.com/how-to/easy-guitar-theory-cross-rhythms
- **[GW-odd]** Dave Davidson, "Soloing in Odd Meters", Guitar World, 4 Jan 2019. https://www.guitarworld.com/lessons/soloing-odd-meters
- **[GW-licks]** Charlie Griffiths, "5 cutting-edge prog guitar licks you need to learn", Guitar World, 26 Aug 2022. https://www.guitarworld.com/lessons/cutting-edge-prog-guitar
- **[GW-stacking]** "Stacking Harmony to Achieve Modern, Progressive Sounds", Guitar World, 27 Jun 2019. https://www.guitarworld.com/lessons/stacking-harmony-to-achieve-modern-progressive-sounds
- **[MTO-mccandless]** Gregory R. McCandless, "Metal as a Gradual Process: Additive Rhythmic Structures in the Music of Dream Theater", *Music Theory Online* 19.2, June 2013. https://www.mtosmt.org/issues/mto.13.19.2/mto.13.19.2.mccandless.php
- **[MTO-garza]** Jose M. Garza Jr., "Transcending Time (Feels): Riff Types, Timekeeping Cymbals, and Time Feels in Contemporary Metal Music", *Music Theory Online* 27.1, March 2021. https://mtosmt.org/ojs/index.php/mto/article/view/648/144
- **[MTO-hudson]** Stephen S. Hudson, "Compound AABA Form and Style Distinction in Heavy Metal", *Music Theory Online* 27.1, March 2021. https://www.mtosmt.org/ojs/index.php/mto/article/view/639/143
- **[MTO-hannan]** Calder Hannan, "Structural Density and Clarity, Technical Death Metal, and Anomalous's 'Ohmnivalent'", *Music Theory Online* 28.1, March 2022. https://mtosmt.org/ojs/index.php/mto/article/view/805/181
- **[MTO-cohen]** Gilad Cohen, "Expansive Form in Pink Floyd's 'Dogs'", *Music Theory Online* 21.2, June 2015. https://mtosmt.org/issues/mto.15.21.2/mto.15.21.2.cohen.html
- **[MD-78]** Michael Packer, "Rhythm Vocabulary Development Series Part 5: Playing in 7/8", Modern Drummer, August 2025 (only its free opening read; the rest is for subscribers). https://www.moderndrummer.com/?p=510316
- **[BK-math]** Andy Shoniker, "Working with the Math", Berklee College of Music (undated). https://college.berklee.edu/node/1030793
- **[DR-78]** Adam Tuminaro, "How To Groove Freely In 7/8", Drumeo, updated 22 Aug 2022. https://www.drumeo.com/beat/?p=1724

The Premier Guitar and Guitar World lessons give their riffs in notation, tab and audio; the card takes only what their text teaches. PG-styleguide is a progressive *rock* lesson, and MTO-cohen writes about progressive rock: the card uses them for methods the metal lessons share or don't contradict, and this file says where a line rests on them alone. The *Music Theory Online* articles were read on their pages through about the first 40,000 characters each; claims from later in them are not used.

## The card, part by part

### Harmony

- **Colour power chords with a 7th, 9th, minor 3rd or major 7th.** GW-stacking: a power-chord progression given 7ths, then 9ths, then both. PG-periphery: extra notes on power-chord shapes, a minor 3rd added over a power chord, and a minor voicing with a major 7th.
- **Let high notes ring over a moving bass.** PG-openstring: open top strings kept ringing while the bass note moves, and open-string pedals tying chords outside the key together. PG-styleguide (progressive rock): the top notes of a minor-11 voicing held while its bass moves by half and whole steps.
- **Modes join minor: dorian (minor with a major 6th), lydian (major with a raised 4th), phrygian (minor with a flat 2nd).** Each mode is named with the note that sets it apart, so the user needn't know the term. PG-styleguide (progressive rock): a phrase turned dorian by its major 7th chord, and phrygian in a solo. GW-licks: a dorian lick. PG-openstring: lydian chords built as major-13 shapes. Metal's card covers natural minor and phrygian. **A qualifier:** these are lesson examples, not counts of how often each mode is used.

- **Besides the card, the voice-leading rules:** Metal's (loose, parallel and hidden fifths and octaves set aside), as the riffs start from the same power chords.

### Melody

- **A lead may float on held notes over changing meters.** GW-odd: a solo over riffs that shift meter, played with held and tied notes rather than following each accent. One writer's solo over one riff, so the card says *may*.
- **A 3rds or 6ths line harmonises it.** PG-styleguide (progressive rock): lines harmonised in 3rds and 6ths.

### Groove & drums

No tempo tag and no feel tag. No page read gives prog metal a usual tempo range: none of the guitar or drum lessons gives a tempo, and MTO-garza's 220 and about 58 bpm are one extreme each (¶8, ¶24). No page says prog metal is straight or swung as a style: its lessons mix straight 16ths with 16th triplets (GW-licks), accents felt as 8th-note triplets (GW-odd), and bars of 3/8, 6/8 or 9/8 among quarter-note bars (PG-styleguide). So Set the Tone never suggests this groove from a measurement, and the card names no tempo.

- **An odd meter has 5, 7 or 11 beats or 8ths a bar, felt in groups of 2, 3 or 4: 7/8 as 2+2+3 or 4+3.** PG-oddmeter: odd meters counted in groups of 2, 3 or 4; 7/8 as four then three, rather than to seven; 11/8 as 3+3+3+2; 5/4 and 7/4. MD-78: 7/8 grouped 3+4, 4+3, 2+2+3 or 3+2+2. BK-math: 7/8 as a 4/4 bar less an 8th. DR-78: any 4/4 groove cut down to 7/8.
- **Changing meters vary bar lengths, as 4/4 then 7/8.** PG-oddmeter: bars moving between 4/4 and 7/8 (which can be written as 15/8). GW-odd: the writer's own habit of switching between 4/4 and 7/8 in his band's riffs, one example beside others. PG-styleguide (progressive rock): a riff in 6/4, 7/4, 6/4 and 5/4 bars. MTO-mccandless: an introduction whose meter changes nearly every bar (¶31–35).
- **In a polymeter a riff of one length loops over a beat of another until both meet: seven 8ths over 4/4 meet every 7 bars.** PG-polymetric: line the two meters up by a common unit (8ths) and they meet again after a whole cycle (28 8ths for 7 against 4). TG-cross: a three-beat riff over 4/4 returns to beat 1 after three bars. PG-polymeters: odd-length riffs over a 4/4 drum part, felt rather than counted. GW-licks: a riff repeating every five 8ths against a 4/4 backbeat. *Every 7 bars* is PG-polymetric's method worked for a seven-8th riff over 8-8th bars (56 8ths). **A qualifier:** MTO-mccandless describes odd riffs over steady drums but doesn't call them polymeter.
- **A cymbal on the beat holds the pulse.** MTO-garza: timekeeping cymbals keep a steady pulse while kick and snare vary or syncopate (¶19–20). MTO-mccandless: the drums supply strong and weak beats, so odd lengths are heard as meter (¶29).
- **Half time (snare on 3) under low notes makes a breakdown: heavy, slower-feeling.** MTO-garza: the rate at which kick and snare alternate sets the feel while the tempo stays (¶5); breakdowns are slow-feel riffs in half time with low notes (¶6, ¶12). *Snare on 3* is half time in a 4/4 bar, the snare once a bar instead of twice; Garza places the half-time snare on beat 3 (¶14).
- **A song here has one tempo and one meter for the whole song (4/4, 3/4, 2/4, 5/4, 6/8 or 12/8): say so. Write other meters, meter changes and polymeters as riffs of their length across its bars, which won't show them.** SAW's own limits (above), not a source's.

### Form & arrangement

- **Long songs mostly rotate verse and chorus, a long middle of solos, breakdowns or new riffs, and a shortened return.** MTO-hudson: compound AABA, verse and chorus rotations, a contrasting middle and a return, or a close variant is metal's default form, in 87% of his 195 tracks from 20 heavy metal albums (¶1.1, ¶2.0.1); the last return is often shortened or altered (¶2.0.2); many metal bands write middles over a minute long, holding solos, breakdowns and riff variations (¶2.5.0–2.5.1). Hudson's corpus is heavy metal at large, not prog metal; the card says *mostly*.
- **Opening on riffs heard once each before repeats is a choice.** MTO-hannan: a song that opens on riffs used once each and later settles into repeated riffs (¶2, ¶4, ¶12, ¶14–15). **Where they differ:** MTO-hudson's default against MTO-hannan's one song; the card calls it a choice.
- **Repeat riffs 2, 4 or 8 times.** MTO-hudson: riffs are units usually repeated two, four or eight times, and a new unit starts when the riff, texture or instruments change (¶2.1.0–2.1.1). MTO-hannan: repetition is the strongest sign of a section (¶14–15).
- **Contrast sections, clean against heavy.** MTO-hannan: clean guitar against distortion, and other changes of texture, mark section edges (¶19–22). PG-periphery: very low heavy riffs set against clean, ringing parts.
- **Bring an early riff or solo back, changed.** MTO-hannan: the opening idea returns late in the song with a backbeat (¶27–28). MTO-cohen: a third solo develops the first (¶31–37), and a shortened return of earlier sections (¶22, ¶24, ¶38).
- **Changing key by section or holding one is a choice.** SAW's transform_notes transposes a copied section. MTO-cohen: long progressive pieces usually move through several keys for contrast (¶4–6, ¶11); the song he studies stays in one key, held together by key and pulse (¶33, ¶39). Cohen writes about progressive rock, not metal.

### Sound & mix

- **No guitar sound or built-in distortion here: say so; use a distortion plugin found here. Heavy parts on bass, or lead an octave up; clean parts on electric piano, pluck or pad.** SAW's own sounds (`crates/saw-core/src/sound.rs`): no guitar; distortion only as a kind of effect plugin (`crates/saw-core/src/effect_kind.rs`). The lead's range starts at C3, so a low riff goes on the bass, or on the lead an octave up, as in Metal's card. Electric piano, pluck and pad standing in for clean guitar is SAW's choice, not a source's. Mix advice for heavy parts is in Metal's card.

## Left out

- **Tempos:** no page read gives prog metal's usual range.
- **Grouping a 4/4 bar's 16ths (6+6+4, 3+7+6) and phrases that grow a beat at a time (short, longer, short, longest):** taught by PG-polymeters and MTO-mccandless (¶9–10), cut for the 450-token cap.
- **Riff rotation** (a riff restarted an 8th later): MTO-mccandless finds it once (¶25), too little for a method.
- **Clean against harsh vocals:** no teaching page read covers them.
- **Seven- and eight-string range:** PG-periphery and PG-openstring play in low tunings; Metal's card covers low tunings.
- **Two Premier Guitar lessons on one player and one band** ("Obsessive Progressive: John Petrucci", "How Opeth Tosses Out the Rules"): read, not used, as PG-oddmeter, PG-styleguide and PG-openstring already teach their meter changes and modes. Lessons that study a band (PG-periphery) are used only for the method; the card names no one.
- **Not read:** the *Music Theory Online* article on rotated riffs (its link redirected); Hack Music Theory's polymeter drum pages (a blog); the lesson PDFs (downloads).
