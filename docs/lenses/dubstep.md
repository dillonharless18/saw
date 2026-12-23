# The Dubstep lens: its sources

The card in `ui/model/lenses.ts` (id `dubstep`), part by part, with the sources behind each line and where they disagree. Every source was read on its own page on 2026-12-22; where a page's examples are only in audio, images or video, the card takes nothing from them. The card is in our own words: no source's text is quoted in it, and it names no one.

Dubstep is one of the genres the Electronic lens covers in general (loops, builds and drops, kick and bass apart, mixing by frequency). This card goes deeper, and nothing in it contradicts the Electronic card, so that card is unchanged. One tension is the Electronic card's own: it asks for risers and opening filters, which this card says SAW can't make; that line is left to a later ticket.

## Sources

- **[SOS-basics]** Peter Jenkins, "Dubstep Basics: An Introduction To Dubstep Production", Sound On Sound, July 2010. https://www.soundonsound.com/techniques/dubstep-basics
- **[SOS-drums]** Rob Talbott, "Dubstep Drums" (Cubase Tips & Techniques), Sound On Sound, January 2014. https://www.soundonsound.com/techniques/dubstep-drums
- **[SOS-secrets]** Geoff Smith, "Dubstep Secrets" (Apple Logic Tips & Techniques), Sound On Sound, November 2010. https://www.soundonsound.com/techniques/dubstep-secrets
- **[AT-mystik]** Matt Carfrae, "Mystik Dubstep" (Beat Dissected), Attack Magazine, 8 Oct 2012. https://www.attackmagazine.com/technique/beat-dissected/mystik-dubstep/
- **[MR-14tips]** "14 dubstep production tips", MusicRadar (Computer Music), 24 Oct 2008. https://www.musicradar.com/tuition/tech/14-dubstep-production-tips-178489
- **[MR-2011]** "How to make dubstep in 2011", MusicRadar (Computer Music), 20 Oct 2011. https://www.musicradar.com/tuition/tech/how-to-make-dubstep-in-2011-507561
- **[MR-az]** Jon Sherrard, "A-Z of Dubstep", MusicRadar, 14 Aug 2009. https://www.musicradar.com/news/tech/a-z-of-dubstep-216074
- **[MR-wobble]** Roland Schmidt, "How to build an LFO wobble bass", MusicRadar, 9 Jun 2024. https://musicradar.com/how-to/lfo-wobble-bass
- **[AB-tempo]** "Tempo and genre", Learning Music (Ableton's free course). https://learningmusic.ableton.com/make-beats/tempo-and-genre.html

## The card, part by part

Each part's lines, in the order the card reads, with the sources behind each.

### Harmony

- **Harmony is dark: minor keys, minor and diminished chords, black keys in chords and riffs.** MR-14tips: favour minor and diminished chords, and use black keys in chords and riffs for a darker sound. SOS-basics: minor keys, among other things, build tension and feeling.
- **Pads stay sparse, and silence builds tension.** SOS-basics: silence, pads and minor keys build tension; pads wide, made by layering, reverb and delay.

- **Besides the card, the voice-leading rules** (the Harmony part in `ui/model/lenses.ts`): Electronic's, the loose rule set with parallel and hidden fifths and octaves set aside. No page read teaches voice leading for dubstep. Schemata are not offered.

### Melody

- **Riffs take a few chosen notes of the scale, each part in a narrow range.** MR-2011: choose a restricted set of scale notes first, then work out their order and rhythm; keep each part's range narrow, layering octaves to fatten it.
- **The last bar of 4 or 8 may jump an octave up.** MR-14tips: let the last bar of every four or eight play an octave higher.

### Groove & drums

Tagged 135–145 bpm: AB-tempo gives 135–145 as dubstep's typical range. MR-14tips gives 138–142 as the standard, MR-az says nearly all of it is at 140 (some 138 or 142), SOS-basics says generally around 140 and SOS-drums usually 140; all sit inside. No feel tag: the sources disagree on swing (below).

**Half time and the tag.** The sources count dubstep at 140 with the snare on beat 3, a half-step feel that is, as SOS-drums and MR-az put it, an implied 70. The card follows that count, as the Hip-hop card does for trap: the song's tempo is set at about 140 and the snare written on beat 3. So the tag reads against the song's own tempo at full time: a song at 140 fits it, and a song written at 70 with the snare on 2 and 4 does not, though it can feel the same. *The full-time count* is the sources'; *the tag's reading* is SAW's.

- **Work at about 140 bpm (135–145) in half time, so it feels like 70: kick on beat 1 with a few off-beat kicks, snare on beat 3, layered with a clap.** SOS-drums: kick at the start of each bar at 140, snare between the kicks for the half-step groove, a sharp clap layered with the snare. AT-mystik: a snare and a high-passed clap together on beat 3 of each bar, the half-time feel; a simple kick with some off-beats near the loop's end. SOS-basics: half-step patterns with lazy off-beat kicks; layer a snare with a clap. MR-az: an implied 70 bpm groove.
- **Beats loop over two bars, copied on.** MR-az: beats are traditionally built on two-bar loops. MR-14tips: beats loop over two bars. *Copied on* is SAW's `copy_bars`, not a source's claim.
- **Hats sit on off-beats, syncopated and varied in velocity, resting around the snare; snares may land a touch late.** SOS-basics: hat placement is central to the shuffle, with many off-beat placements unlike house or techno, and velocity varied. AT-mystik: syncopated hats with velocity variation, pausing on beat 3 to give the snare room. MR-14tips: snares and hits land slightly later than in other breakbeat styles.
- **Straight or swung is a choice: triplets inside the beat swing it.** SOS-basics: building beats on a triplet grid within 4/4 adds swing. AT-mystik: its beat at 50 % swing, straight. SOS-drums: moderate swing on its tambourine layer. **Where the sources disagree:** from straight to triplet-swung, so the card calls it a choice, and a test pins the wording.
- **Keep the beat sparse while the bass is busy.** MR-14tips: sparse beats when the bass is busy, drum parts added when it drops.

### Bass

- **The bass leads, in 16-bar phrases.** SOS-basics: the genre is driven by sub-bass. MR-az: basslines are built on 16-bar phrases; bass is one of the genre's main ingredients.
- **Long low notes on the sub bass sound, overlapping to glide, answered by a brighter bass part, call and response.** SOS-basics: a sine sub around C0–C1; mono, overlapping notes with legato and portamento smooth the line; alternate two or more bass sounds in one line, as a call and response. *The sub bass sound* and *overlapping to glide* are SAW's: its sub bass glides between overlapping notes (`change_track`'s glide), but it is a boom that dies away, not the held sine the source builds, so a long note fades.
- **A line may climb an octave at a section's end.** MR-14tips: basslines that climb an octave, slowly over bars or as a flourish at the end of each four- or eight-bar section.

### Form & arrangement

- **Build with rolled drums and rising lines into the drop, where the bass comes in and the drums fill out.** MR-2011: builds from rolled drums, reverb build-ups, rising synths, filtered white noise and reversed reverb, tailored to each track. MR-14tips: add drum parts when the bass drops. SOS-basics: breaks and bass drops, with no set song structure. *Rising lines* are notes SAW can write; noise, reverb build-ups and reversed reverb are left out (below).
- **A breakdown is optional and may sit mid-track.** MR-2011: not every track needs a breakdown; try one in an unexpected place, such as the middle.
- **Tracks run four minutes or more, for mixing.** MR-2011: at least four minutes, to give a DJ room to mix; much longer needs a musical reason.

### Sound & mix

- **There is no wobble (a filter swept in time), growl, sidechain or filter curve here: say so (rimshots go on the rim, a tambourine on its pad), and write the bass's notes and rhythm for a wobble added later.** SOS-basics: the wobble is an oscillator sweeping a low-pass filter's cutoff, best synced to tempo; sidechain ducking of the sub is popular but not essential; rimshots add shuffle. SOS-secrets: the wobble synced to 8th notes, with distortion, modulation effects and bit crushing on the bass. MR-wobble: a wobble at an 8th-note triplet rate, with distortion and heavy compression. MR-az: automate the wobble's rate, its cutoff the target. AT-mystik and SOS-drums: tambourines; AT-mystik: shakers and other hand percussion in mellower dubstep. SAW's kit is kick, rim, snare, clap, three toms, two hats, crash, ride, china, splash, tambourine, cowbell, two bongos, two congas, two timbales, shaker and clave (`crates/saw-core/src/sound.rs`; the hand percussion since musician-systems 56): the rimshot and the tambourine have their pads, as has AT-mystik's shaker, which the card leaves out for length; its curves are volume, pan, sends and the master (`change_track`), and it has no oscillator to sweep a filter and no curve for a plugin's controls: so *say so*, and *the notes and rhythm for a wobble added later* is SAW's, not a source's method.
- **Keep the kick above the sub and leads in the mids.** SOS-basics: start from a kick that sits higher than the sub, as a bassy kick and a sine sub muddy each other; leads around 200–800 Hz.
- **Dub's reverb and delay, and distortion, need effect plugins found here: send to a bus with them.** SOS-basics: dubstep takes heavy delay and reverb from dub reggae, used as sends. AT-mystik: a dub delay on one snare hit per loop. SOS-drums: reverb on the clap layer. SOS-secrets and MR-wobble: distortion on the bass. *Effect plugins found here* is SAW's: it has no built-in reverb, delay or distortion; `change_track`'s add_effect puts a found plugin on a bus, and set_send feeds it.

## Tags in a blend

Only the groove carries a tempo tag, as in House: no source ties the other parts' methods to a tempo. So in a blend, Dubstep's groove clashes with another lens's tagged part outside 135–145 (Hip-hop's boom bap harmony, 85–95), overlaps Hip-hop's trap parts (140–160) with no clash, and Dubstep's untagged parts clash with no groove.

## Left out

- **Words:** MR-14tips calls dubstep largely instrumental, with vocals and MCs at times; no page read teaches its words, so the card has no Words part.
- **Subgenres:** AT-mystik contrasts mellower, percussive dubstep with harder styles only by naming artists, and MR-az lists regional and stylistic variants by name; the card names no one, and no page read teaches a subgenre's methods.
- **The older two-step beat** (SOS-basics: the genre moved from garage's two-step kick and snare to half-step) and **four-to-the-floor variants** (MR-az, MR-14tips): out for the token cap; the card teaches the half-step most sources describe.
- **Wobble rates and settings** (SOS-secrets' 8ths, MR-wobble's 8th-note triplets, its onset delay): SAW can't make a wobble, so the card asks only for the notes and rhythm.
- **Stutter edits, resampling, time-stretching and degraded samples** (MR-14tips), **stereo widths** (MR-2011), **drum EQ figures** (SOS-drums, SOS-basics), **sub frequencies** (MR-az): effects SAW can't make from notes, or mix detail out for the token cap.
- **Risers, filtered white noise, reverb build-ups and reversed reverb** (MR-2011): SAW can't make them.
- **Search results not used:** Native Instruments' blog, Soundtrap, Mode Audio, EDMProd, Splice, Dubspot, VIPZone, Cymatics and sample sites: vendor or blog pages. The arrangement bar counts they give (intros and builds of 16–32 bars, drops of 32–64) had no teaching source behind them, so the card gives none.
