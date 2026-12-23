# The House lens: its sources

The card in `ui/model/lenses.ts` (id `house`), part by part, with the sources behind each line and where they disagree. Every source was read on its own page on 2026-12-22; where a page's examples are only in audio, images or video, this file says so and the card takes nothing from them. The card is in our own words: no source's text is quoted in it, and it names no one.

House is one of the genres the Electronic lens covers in a line ("four on the floor for house and techno"). This card goes deeper, and nothing in it contradicts the Electronic card, so that card is unchanged.

## Sources

- **[MR-house]** "Beat Building: how to make a classic house beat", MusicRadar (Future Music), updated 15 Aug 2022. https://www.musicradar.com/news/beat-building-how-to-make-classic-house
- **[AB-tempo]** "Tempo and genre", Learning Music (Ableton's free course). https://learningmusic.ableton.com/make-beats/tempo-and-genre.html
- **[MR-4floor]** "How to program 6 different four-to-the-floor grooves", MusicRadar (Future Music), 4 Sep 2018. https://www.musicradar.com/how-to/how-to-program-6-different-four-to-the-floor-grooves
- **[AT-chicago80s]** "80s-Style Chicago House" (Beat Dissected), Attack Magazine, 7 Feb 2014. https://www.attackmagazine.com/technique/beat-dissected/80s-style-chicago-house/
- **[AT-chicago21]** "21st-Century Chicago House" (Beat Dissected), Attack Magazine, 20 May 2014. https://www.attackmagazine.com/technique/beat-dissected/21st-century-chicago-house/
- **[AT-techhouse]** "Chugging Tech-House" (Beat Dissected), Attack Magazine, 4 Sep 2012. https://www.attackmagazine.com/technique/beat-dissected/chugging-tech-house/
- **[MR-techhouse]** Sara Simms, "How to make a banging tech house groove", MusicRadar, 3 Jan 2024. https://musicradar.com/how-to/tech-house-groove
- **[AT-deephouse]** Oliver Curry, "Deep House Chords" (Passing Notes), Attack Magazine, 27 Jun 2012. https://www.attackmagazine.com/technique/passing-notes/passing-notes-deep-house-chords/
- **[AT-stabs]** Aykan Esen, "Levelling Up Your Chord Stabs" (Passing Notes), Attack Magazine, 5 Apr 2022. https://www.attackmagazine.com/technique/passing-notes/levelling-up-your-chord-stabs/
- **[AT-basslines]** Bruce Aisher, "Low-End Theory: Exploring Eight Common Bassline Styles", Attack Magazine, 25 Jul 2015 (its pages 1–6, styles 1 to 6). https://www.attackmagazine.com/technique/tutorials/low-end-theory-exploring-eight-common-bassline-styles/
- **[BO-house]** Loudon Stearns, "How to Make Electronic House Music at Home", Berklee Online Take Note, 6 May 2020. https://online.berklee.edu/takenote/how-to-make-electronic-house-music-at-home/
- **[MR-club10]** "Creating a club track: 10 mix and arrangement tips", MusicRadar (Future Music), updated 11 Feb 2020. https://musicradar.com/tuition/tech/creating-a-club-track-10-mix-and-arrangement-tips-175793
- **[MR-anatomy]** "Anatomy of an arrangement: your guide to song sections", MusicRadar, 16 Mar 2022. https://musicradar.com/tuition/tech/anatomy-of-an-arrangement-song-sections-explained-636608
- **[MR-french]** "How to produce a funky French house track", MusicRadar (Computer Music), 14 Feb 2020. https://www.musicradar.com/how-to/how-to-produce-a-funky-french-house-track
- **[MR-frenchtouch]** "Everything you need to know about: French touch", MusicRadar (Future Music), 20 Sep 2019. https://www.musicradar.com/news/everything-you-need-to-know-about-french-touch

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **Chords are minor or major 7ths, often with a 9th or 11th, two or three looped over 4 or 8 bars, the root left to the bass.** AT-deephouse: major and minor 7th chords as the basis of deep house harmony; a four-bar loop of two 7th chords, and a loop of three minor 7ths. AT-stabs: minor 7th stabs with the 9th and the 4th (11th) added as colour, in an 8-bar loop of three chords at 120 bpm; the bass plays the roots and the keys leave them out. BO-house: diatonic chords (leaving out the diminished one), voiced so they aren't locked to the bass.
- **Stab them short and syncopated, clear of the main kick hits.** AT-stabs: one syncopated rhythm for every chord, leaving out the notes that fall on the main drum hits and stressing off-beat 16ths, some hits held and some short. BO-house: take the chords' rhythm from a rhythm already in the drums, and keep hits that land with the kick few.
- **Deep house leans on them most.** AT-deephouse: 7th chords are deep house's harmony.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): Electronic's, the loose rule set with parallel and hidden fifths and octaves set aside. House is one of Electronic's genres, and no page read teaches voice-leading rules for house; AT-stabs and BO-house move voicings freely (inversions, octaves moved). Schemata are not offered.

### Melody

- **One simple melody may carry a track; a second, in another octave, can enter alone and then join it.** BO-house: one simple, strong melody often runs through a whole track, kept interesting by layering and changing its sound; two melodies are common, the first introduced, then the second alone, then both together at the peak, in different octaves to fill the spectrum.

### Groove & drums

Tagged 115–130 bpm: MR-house gives 115–130 bpm as house's range since its start, and AB-tempo gives 115–130 as house's typical range. AT-chicago80s and AT-chicago21 (120–125) and AT-techhouse (122–128) fall inside it; MR-4floor's funkier house at about 120 too. No feel tag: the sources disagree on swing (below), so a blend's groove decides.

- **Four on the floor at 115–130 bpm: kick on every beat, clap on 2 and 4, open hat on each off-beat (write_pattern's house pattern), quiet ghost hats and snares on 16ths.** MR-house: a kick on every quarter note, a closed hat on every quarter, an open hat on every off-beat 8th between the kicks, a clap on 2 and 4, and quieter "feel" hats on 16ths, slightly behind the beat, with a quiet snare at the end of the cycle. MR-4floor: the basic house beat as kick on every beat, clap on 2 and 4 and open hat off the beat; jackin' house adds sparse ghost snares on even 16ths. AT-chicago80s: 16th closed hats with varied velocity under an off-beat open hat. *write_pattern's house pattern* is SAW's `four_on_the_floor`, taken from MR-house (`ui/model/drumPatterns/patterns.ts`).
- **Chicago house stays near straight (swing about 50–60) and tech house swings harder (about 60–75): how much the 16ths swing is a choice.** AT-chicago80s: 50–55 % swing, straight by default with swing an option. AT-chicago21: 55–60 %. AT-techhouse: 60–75 %, which it calls fairly high. MR-4floor: funkier house takes more swing. MR-house: 16th swing or placement by ear for the feel hats. **Where the sources disagree:** the amount runs from straight to heavy by style, so the card calls it a choice, and a test pins the wording. *The numbers* are the drum-machine swing percent the sources use, 50 straight; `transform_notes`'s swing uses the same scale (50 straight to 75), SAW's reading, not a source's claim.
- **Tech house keeps the kick short, and 16th snare rolls close 8- or 16-bar sections.** MR-techhouse: a short, punchy kick with a short tail leaves room for the bass. MR-4floor: in pumping tech house, 16th snare rolls build at the end of 8- or 16-bar sections.

### Bass

- **The bass sits on the off-beats between kicks, follows the roots with the kick or around it, or leads with a few notes jumping octaves; tech house keeps to one or two notes in a minor key.** AT-basslines: the off-beat bass between the kicks, so bass and kick don't clash (style 1); the root-rhythm bass following the chords' roots (style 2); the bass as lead, few notes alternating octaves, in early Chicago house (style 4). BO-house: start bass lines from the chords' roots, with inversions where they sound good. MR-techhouse: keep the bass in the track's key, tech house generally in minor keys, with one or two notes. **Where the sources disagree:** AT-basslines' root-rhythm bass lands with most kicks, while its off-beat bass, MR-techhouse's sidechain and the Electronic card keep kick and bass apart; so the card offers the roots with the kick or around it, a choice. AT-basslines also has a "no bass" style where the kick carries the low end, left out.

### Form & arrangement

- **Sections run 16 bars, changing every 4 or 8: copy a block on, then change what plays.** MR-club10: dance tracks move in 16-bar sections, with parts of 1, 2, 4 or 8 bars added, removed or changed every 4 or 8 bars. MR-french: its French house track is three 16-bar sections cut from one loop and duplicated. *Copy a block on* is SAW's `copy_bars`, not a source's claim.
- **Open and close on 16 bars or more of mostly drums, to mix in and out on.** MR-anatomy: a beat intro of 16 bars or more of drums and percussion gives a mix-in point, and a beat outro of simplified groove to mix out on. MR-club10: keep melodic parts away from a track's start and end, so it mixes easily. Both speak of club and dance tracks, not house by name.
- **Breakdowns drop the kick and bass.** MR-club10: strip a breakdown back, starting with the kick and bass. MR-anatomy: in a breakdown the drums often drop out entirely.
- **Chicago house mutes the clap for a few bars.** AT-chicago80s: muting sounds in different sections, such as the clap or snare for a few bars, is a classic Chicago technique.

### Sound & mix

- **There is no sidechain or filter curve here: say so (the rimshot, shaker and conga have pads), place the bass to clear the kick where needed, and build with parts and volume curves.** MR-house: congas and shakers to taste. AT-chicago80s and AT-chicago21: a rimshot for syncopation; AT-chicago21: a tambourine on the off-beats. MR-techhouse and MR-french: the bass or a loop ducked by the kick through a sidechain. MR-club10: filtering whole groups, a high-pass before a new section, a low-pass opening in a breakdown, and lowering everything a few dB in one. AT-basslines: the off-beat bass avoids the kick without a sidechain. SAW's kit is kick, rim, snare, clap, three toms, two hats, crash, ride, china, splash, tambourine, cowbell, two bongos, two congas, two timbales, shaker and clave (`crates/saw-core/src/sound.rs`; the hand percussion since musician-systems 56): the rimshot goes on the rim pad, the shaker and the congas have their pads, as has AT-chicago21's tambourine, which the card leaves out for length; its curves are volume, pan, sends and the master (`change_track`), and it has no sidechain: so *say so*, and *parts and volume curves* are SAW's stand-in for filter moves, not a source's method.
- **Chords suit organ or electric piano.** BO-house: plenty of organ sounds is one of house's marks. AT-stabs: its stabs on a piano layered with an electric piano. AT-deephouse: its last loop is captioned as a Rhodes loop.
- **French house loops a short disco phrase, filtered and pumping: write it as notes.** MR-french: French or filter house is built on a funk or disco sample, its loop the sample's first four bars, swung drums, the kick pumping the loop through a sidechain, the loop and drums filtered together in the breakdown. MR-frenchtouch: looped, filtered disco and soul samples are the scene's common ground, hence "filter house". *Write it as notes* is SAW's: it has no sampler, and the card copies no record.

## Left out

- **Words:** no teaching page read covers house lyrics or vocals, so the card has no Words part.
- **Deep house's own tempo:** only vendor and blog pages (Native Instruments, EDMProd, a beat-key site) give one, so no deep house range; the 115–130 tag covers it.
- **The reverse clap, crash and down and up sweeps** (MR-house), and the hall-reverb rebound on tech house's clap (AT-techhouse): effects SAW can't make from notes.
- **UK bassline house, acid and the 303** (MR-4floor, AT-basslines style 4): named in passing, and out for the token cap.
- **BO-house's grouping-of-three focal rhythm, and its sub-bass and bass bands:** out for the token cap; the Electronic card's mix advice covers kick and bass apart.
- **AT-basslines' styles 7 and 8:** its pages 7 and 8 were not read, so nothing is taken from them.
- **Search results not used:** Native Instruments' blog, Splice, EDMProd, Mixelite, Loopmasters and sample sites: vendor or blog pages, where the magazines and Berklee above cover the same ground.
