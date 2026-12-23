# The Rock lens: its sources

The card in `ui/model/lenses.ts` (id `rock`), part by part, with the sources behind each line and where they disagree. The card was first written from general knowledge (ticket 09); ticket 40 read every source below on its own page on 2026-12-22 and changed the lines no source backed, and one the sources contradict. The card is in our own words: no source's text is quoted in it, and it names no one.

## Sources

- **[MTO-everett]** Walter Everett, "Making Sense of Rock's Tonal Systems", *Music Theory Online* 10.4 (Society for Music Theory), December 2004. https://mtosmt.org/issues/mto.04.10.4/mto.04.10.4.w_everett.html
- **[PG-borrow]** Levi Clay, "Obsessive Progressive: How to 'Borrow' Chords", Premier Guitar, 4 Nov 2017. https://www.premierguitar.com/obsessive-progressive-how-to-borrow-chords
- **[PG-interchange]** Nili Brosh, "Future Rock: Speeding Down the Modal Interchange Highway", Premier Guitar, 8 Aug 2015. https://www.premierguitar.com/future-rock-speeding-down-the-modal-interchange-highway
- **[GW-power]** Chris Bird, "How to play power chords", Guitar World, 5 Jul 2021. https://www.guitarworld.com/lessons/power-chords
- **[DR-rock]** Brandon Toews, "A Drummer's Guide To Rock", Drumeo, updated 10 Jul 2024. https://www.drumeo.com/beat/a-drummers-guide-to-rock/
- **[YH-beat]** E.E. Bradman, "How to Play Bass Guitar On (Or Around) The Beat", Yamaha Hub, 28 Dec 2023. https://hub.yamaha.com/guitars/bass/how-to-play-bass-guitar-on-or-around-the-beat
- **[SB-laidback]** "Laid-back feel", Soundbrenner, 21 Jun 2026. https://www.soundbrenner.com/blogs/articles/rhythm-library-laid-back-feel
- **[YH-groove]** E.E. Bradman, "Getting Your Bass Into the Groove", Yamaha Hub, 24 Feb 2023. https://hub.yamaha.com/guitars/bass/getting-your-bass-into-the-groove
- **[MR-kickbass]** "Beat programming: get your kick and bass working together", MusicRadar (Computer Music), 13 Jul 2021. https://www.musicradar.com/how-to/beat-programming-drums-bass-rhythm-section
- **[PG-eighths]** Victor Brodén, "Tools of the Trade for Bassists: Eighth-Notes", Premier Guitar, 11 May 2012. https://www.premierguitar.com/articles/Tools_of_the_Trade_for_Bassists_Eighth-Notes
- **[SF-lockin]** Efa Etoroma, "Rhythm Section Essentials Workshop: 'Locking in' with Bass and Drums", Flypaper (Soundfly), 11 Apr 2017. https://flypaper.soundfly.com/write/rhythm-section-locking-in-with-bass-and-drums/
- **[PG-double]** Jim Lill, "Double Trouble: Make Rhythm Guitar Parts Great Again!", Premier Guitar, 5 Aug 2017. https://www.premierguitar.com/double-trouble-make-rhythm-guitar-parts-great-again
- **[DU-unison]** Patrick Pfeiffer, "How to Create a Bass Line in Unison" (Bass Guitar For Dummies), Dummies, updated 11 Aug 2022. https://www.dummies.com/article/academics-the-arts/music/instruments/bass-guitar/how-to-create-a-bass-line-in-unison-154663/
- **[SOS-lcr]** Matt Houghton, "LCR Panning Pros And Cons", Sound On Sound, January 2021. https://www.soundonsound.com/techniques/lcr-panning-pros-and-cons
- **[SOS-mixing]** Duke Ashton, "Sympathetic Mixing: How To Set Up A Good Mix", Sound On Sound, August 1995. https://www.soundonsound.com/techniques/sympathetic-mixing-how-set-good-mix
- **[SOS-20tips]** Paul White, "20 Tips On Mixing", Sound On Sound, June 1998. https://www.soundonsound.com/sound-advice/20-tips-mixing
- **[MR-pan]** Jon Musgrave, "Panning for gold: How to pan properly for an engaging mix", MusicRadar, 8 Jul 2024. https://www.musicradar.com/how-to/pan-properly
- **[AB-tempo]** "Tempo and genre", Learning Music (Ableton's free course). https://learningmusic.ableton.com/make-beats/tempo-and-genre.html
- **[IZ-tempo]** Nick Messitte, "Using different tempos to make beats for different genres", iZotope, 27 Oct 2021. https://www.izotope.com/en/learn/using-different-tempos-to-make-beats-for-different-genres

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **Riffs and power chords drive rock: root and fifth, often with the octave, so parallel fifths are the sound itself, never a fault.** GW-power: a power chord is the root and fifth, with no third, used for riffs. MTO-everett: open-fifth power chords double rock's lines, non-functional parallels that the style keeps. The octave shape is backed by the Metal lens's sources (Guitar World's drop-D lesson and Premier Guitar's advanced metal rhythms, read on 2026-12-20; see `metal.md`); GW-power's "fatter" shape adds a note without naming it. *"Never a fault"* is our instruction to the voice-leading checker, which sets parallels aside for this lens; MTO-everett notes the style pays for it in voice leading.
- **Progressions borrow from the minor and mixolydian side of a major key (bVII, bVI, bIII) and from the blues.** MTO-everett: aeolian mixture (♭VI, ♭VII, ♭III) and mixolydian I–♭VII–I in rock songs; rock's blues borrowing, minor-pentatonic colour over a major-mode frame. PG-borrow: ♭VII from mixolydian, ♭VI, ♭VII and ♭III from aeolian. PG-interchange: ♭VI and ♭VII as borrowed chords, ♭VI–♭VII–I. **A qualifier:** MTO-everett warns against calling every ♭VII modal, and says the blues lends rock mostly melody, not harmony.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): the loose rule set with parallel and hidden fifths and octaves set aside, for the power chords above. Schemata are not offered.

### Melody

- **Melodies and leads use the minor pentatonic and blue notes over major chords.** MTO-everett: minor-pentatonic lines and bent blue notes in vocals and leads over a major-mode backing. **A qualifier:** MTO-everett calls it something that happens sometimes; PG-interchange prefers borrowed-chord tones to the parallel minor scale over major changes.

### Groove & drums

No tempo tag: no page read gives rock a usual range, and the genre-tempo tables read, AB-tempo and IZ-tempo, list none.

- **The drums keep a steady pulse; the bass or a vocal may sit a touch ahead of or behind it, by choice.** DR-rock: the drummer keeps a rock-solid pulse. YH-beat: playing ahead of the beat is common in rock bass, and the drummer keeps time. SB-laidback: a part, a vocal among them, may sit just behind the pulse while the tempo holds. SF-lockin: on top of, in the middle of or behind the beat is a deliberate choice. *Changed:* the card said drums and bass stay tight to the grid while vocals and leads push and pull; YH-beat has the rock bass ahead of the beat, and no page read says rock leads push and pull, so the line now names the bass and the vocal, by choice. `transform_notes` can nudge a part.

### Bass

- **The bass locks to the kick drum, mostly roots in eighth notes, and the drums keep a backbeat on 2 and 4.** MR-kickbass: the bass follows the kick. YH-groove: start by following the kick drum. PG-eighths: eighth notes on the root are the simplest and most common bass part. DR-rock: the snare on 2 and 4 in most rock, the backbeat. **Qualifiers:** SF-lockin says locking in is listening, not playing the same rhythm; DR-rock also gives the half-time backbeat on 3 of rock ballads.

### Form & arrangement

- **Guitars double a riff an octave apart, or play it with the bass in unison.** PG-double: one guitar low and one high, an octave apart, sounds bigger than unison. DU-unison: the bass doubles a guitar line in unison, common in hard rock.
- **Sections are marked by dynamics: quieter verses, then full choruses and solos.** PG-double: lay out or palm-mute in the verse, and save the full sound for the chorus or the solo. SF-lockin: quieter verses and louder choruses as a cue to the rhythm section. *Changed:* the card named a bridge for contrast; no page read mentions one, so it is dropped.

### Sound & mix

- **In the mix the guitars go wide, kick and bass stay centred with room for each, and the vocal stays forward.** SOS-lcr: doubled guitars panned hard apart, the bass in the centre. MR-pan: hard-panned double tracks suit guitars; centre anything with a lot of low end. SOS-mixing: kick and bass in the centre, EQ cuts to make room, the lead vocal centred and well forward. SOS-20tips: don't pan kick or bass to the sides; give each sound its own space. **Qualifiers:** SOS-lcr warns that hard panning sums badly to mono; MR-kickbass separates kick and bass with sidechain compression rather than EQ.

## Left out

- **Pages that would not load:** Open Music Theory's rock-harmony chapter on pressbooks (403); MusicRadar's power-chord and minor-pentatonic lessons (404); MasterClass's riff article (403).
