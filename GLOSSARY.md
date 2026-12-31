# SAW

SAW is a chat-first composing tool: you write music in a piano roll, and Claude reads and changes it with you. This glossary holds the words the app, its docs and its code use for the music and for how it gets in.

## Language

### Voice input

**Hum**:
A melody sung or hummed into the mic, one note at a time, during a take. Only the notes found in it are kept, not the sound.
_Avoid_: Vocal, voice recording, singing take

**Sung note**:
One note heard in a hum, with a pitch that need not be a whole semitone and a loudness. It is not yet a note in the project.
_Avoid_: Detected note, pitch event, hummed note

**Hit**:
One percussive sound heard in a beatbox, from a voice, hands or a pencil: where it starts, how long and loud it is, and its **hit sound**, five numbers saying what it sounds like (brightness, low share, high share, noisiness, decay). It is not yet a note in the project. The code calls the five numbers `HitSound`.
_Avoid_: Onset, transient, drum event

**Beatbox take**:
A take recorded with Voice on a drum track: each hit lands as a short drum note (a 1/16, cut short by the next hit on its pad) on the pad of its taught sound, timed by the Snap switch, louder hits higher in velocity. Only the notes are kept, not the sound, and the hits that did not clearly match are counted and said after the take. The code calls the step `beatboxed_pass`, and a take's counts `HitsCounted`.
_Avoid_: Drum take (for a voice take), beatbox recording

**Taught sound**:
A sound you beatboxed into the teaching screen (the **Teach Your Sounds** window: View ▸ Teach Your Sounds…, the last entry of Settings' list, or the line after a beatbox take) and put on a drum pad, kept as the hit sounds of its examples; more examples sharpen it, and two may share a pad. A take's hits each go to the pad of the nearest taught sound, and one far from all of them is counted as not clearly matched. Before any is taught, SAW's **starting guesses** (a low chest boom and a lip kick on the kick, a click on the rim, a "k" on the snare, a "ts" on the closed hat, a long "tsss" on the open hat, a long "kssshhh" on the crash) stand in. A **heard sound** is one of the distinct sounds SAW groups a teaching phrase's hits into; it joins the taught sound it is like, or is taught as a new one. Each taught sound has a **colour** and a name ("Snare · blue" until you rename it), and each of its examples remembers the phrase it was heard in and when, so the teaching screen can show each phrase as a drum track of its own. On screen a phrase is a **recording** (Recording 1, 2, … by order; hits with no phrase, taught from a take or before phrases were remembered, are one group), and removing one takes out its hits and their clips only (ADR 161). Teaching **one drum at a time** puts every hit of a phrase on the drum picked, with no grouping. Taught sounds are SAW's, for every project, never a project's: they are kept in SAW's own folder under `taught-sounds/`, each with its **teaching clips**, the short recordings of its hits, kept so it can be played back. The code calls them `TaughtSound`, `HeardSound` and `starting_guess`, an example `Example` and where it was heard `HeardAt`, and the store's reading and keeping `taught_sounds_in`, `keep_taught_sounds` and `clips_of`, and a recording removed `without_recording` and `keep_recording_removed`.
_Avoid_: Mapping (for one sound), drum sample

### Playing live

**Key**:
The project's musical key, a tonic and a scale, which the toolbar's Key and Scale show and key snap moves a hum to. Besides a key pressed (a shortcut, or a **live key** on a keyboard), "key" in SAW's words means only this: the Anthropic secret is always the **API key**, and the record-input switch is **Keyboard**.
_Avoid_: Key for the API key or for the Keyboard switch

**Record input**:
What R records on an instrument or drum track, picked by the toolbar's joined **Keyboard** / **Voice** switch: Keyboard records the MIDI keyboard, Voice a hum from the mic on an instrument track or a **beatbox take** on a drum track. Saved with the project; the code and Claude's `set_view record_input` call the two `keys` and `voice`.
_Avoid_: Keys (as the switch's name), input source

**Live key**:
A key pressed or let go on a keyboard, for one track, heard at once through that track's sound and strip whether the transport is stopped or playing. It sounds until its key-up and is not a note in the project.
_Avoid_: Live note event, MIDI note, input note

**MIDI keyboard**:
Any MIDI input SAW has open, a virtual one included, whose keys play as live keys: those there at launch, and any plugged in since, until it is pulled out. The toolbar names it; the code calls the inputs opened `Keyboards` and the log says `midi input`.
_Avoid_: MIDI device, controller, port

**Live notes**:
The notes of a take's current pass drawn on the track being recorded as they are played, each held key's note reaching the playhead, before the pass joins the project. Drawn dimmer than notes and only on that track, under the words of the notes they lie on (ADR 114); nothing selects or edits them, and a hum shows none. The engine sends a held mark (`Recorded::Held`) when a key goes down while recording; the shell sends the page `live-notes`.
_Avoid_: ghost notes, preview notes, pending notes

**Time signature**:
The song's one meter, such as 4/4, 3/4 or 6/8: how many beats make a bar and which note is the beat. It is chosen in New Project and changed in the toolbar's Project zone or by Claude's `set_project`; a change moves nothing, since every note, clip, curve and the cycle are held in ticks, and only the bar lines, the grid and the bar numbers are drawn afresh. The song's length, held in bars, rounds up to whole bars of the new meter, so nothing is cut (ADR 193). A song has no change of meter partway through. The core's command is `SetTimeSignature`.
_Avoid_: meter change (there is one meter a song), metre

**Beat**:
One count of the meter: a quarter note in 4/4, an eighth note in 6/8 (`ticks_per_beat`). A position inside a bar, for the cycle and for a selection Claude makes in bars, is given as a beat counted from 1, the last beat included; Claude gives 0 for the bar line at the start or the whole bar at the end. The core reads bars and beats into ticks with `BarsAndBeats`, and refuses a beat past the meter or a start after the end within one bar.
_Avoid_: Count (the metronome's word for the beat it clicks), step (a Grid step)

**Metronome**:
A click on every count of the meter while the transport runs (quarters in 4/4, eighths in 6/8), the first count of each bar louder and higher. It is heard through the master volume and the limiter only: no track's fader, mute, solo, pan or send reaches it, and it is never in an export. It is switched on and off with K or the Metronome button; the switch is saved with the project, off in a new one, and is not an undo step. The engine calls each beat a `Count`, accented or plain, and the sound struck on it a `Click`.
_Avoid_: Click track, beat, tick (a tick is the project's smallest step of time)

**Count-in**:
The one bar of metronome clicks, first count accented, that R gives from stopped before the take begins while the Count-in switch is on, whatever the metronome switch says. The switch, beside the Metronome button with no key, is saved with the project, on in a new one and in older files, and is not an undo step; with it off, R from stopped records at once. The core holds the switch as `CountInSwitch`. The transport and the playhead hold still during it, and the toolbar shows `Count-in` and the beat. Keys played during it sound but are not recorded. With Voice, the mic is open during it and the toolbar's readout follows the hum, but nothing hummed during the bar lands in the take. Stop or Space during it cancels it: nothing is recorded and no undo step is made. Play, and R while playing, never count in. The engine calls the bar itself `CountIn` and publishes its beat as `count_in_beat`.
_Avoid_: Pre-roll, lead-in

**Pass**:
One run through the music while recording, from where recording began or the cycle's start to the cycle's end (a wrap), to Stop, or with the cycle off to the project's end. The engine ends each pass when it is heard and sends an end-of-pass marker after its notes.
_Avoid_: Loop, lap, round

**Take**:
Everything recorded from R to Stop, or with the cycle off to the project's end, every pass of it. The engine marks its end with an end-of-take marker where the last pass ends, and the take joins the track it was recorded onto as one undo step.
_Avoid_: Recording (for the notes), session

**Snap (recording)**:
The toolbar switch that lands each pass's note starts on the editor's Grid step as it joins the track, by the rule Q uses with the whole project as its range, keeping each note's length, inside the pass's own undo step; the timing as played is not kept. Off, a take keeps its timing exactly. The switch is saved with the project (`record_snap`), off in a new one and in older files, has no key, and is not an undo step. The Grid step lives on the page, which sends it to the shell whenever Snap is on and Snap or the Grid changes; each pass uses the step last sent. Not the same as key snap, which moves a hum's pitches to the key, nor as Snap Lengths.
_Avoid_: Quantise (Q, which moves notes already on the track), record quantise

**Snap Lengths**:
The editor's ⌥Q: each selected note's end, or with nothing selected each end on the track shown, moves to the nearest line of the Grid step after its start, the start staying, by the rule of Claude's `snap_ends`; an overlap it makes is left. Notes on a drum track have no length to snap. One undo step. The code calls it `SnapNoteEnds`.
_Avoid_: quantise ends

### Sounds

**Glide time**:
How long a track whose sound plays one note at a time takes to slide its pitch into a note that starts before the one before it ends: a whole number of milliseconds from 0 to 1000, 50 at first, 0 for no slide. Each track keeps its own, even while its sound plays chords; setting it is an undo step. The code calls it `GlideTime`, the file `glide_ms`, and change_track's set_glide gives it as `amount`.
_Avoid_: Portamento, slide time, legato time

**Sound settings**:
The settings one of SAW's own sounds plays with: its wave, loudness, attack, decay, sustain, release, brightness, the brightness at the start of a note and how fast it fades, a sine underneath, vibrato and breath. Each track with a built-in sound keeps its own, starting at its sound's defaults; changing them is an undo step, and changing the track's sound puts them back to the new sound's defaults. The drum kit and audio tracks have none. They are changed in the track's **Sound settings window**, or by Claude with change_track's set_sound_settings, which names each by a word (`breath`, `start_brightness`) and is refused on a track that plays a plugin. The code calls them `SoundSettings` (a track keeps only a tweak, `settings_tweaked`, none meaning the defaults), and the file `sound_settings`, written only when tweaked.
_Avoid_: Patch, preset

**Sound settings window**:
The window of a track's **Sound settings**, which SAW draws itself: a slider for each setting with Default beside it, a Wave menu, and Back to default for the whole sound. It opens from the track's sound name button, or from Edit sound under the sound menu in the Sound menus way, as a plugin track's name opens its **Plugin window**. It floats inside SAW's window, one at a time, and leaves the rest of SAW in reach (ADR 51). A slider drag is heard as it moves and is one undo step. The code calls it `SoundSettingsWindow`.
_Avoid_: Patch editor, sound editor

**Customize Toolbar**:
View ▸ Customize Toolbar…, also on a right-click of the toolbar: a sheet inside SAW's window with a checkbox for each toolbar control that may be hidden, grouped by zone, and Restore Defaults. A hidden control leaves the toolbar; the rest keep their zones and order, and a zone with every control hidden is left out. Play, Record and the status are always shown. A hidden control's key still works, since the keys belong to the window. The hidden controls are saved with the project (`toolbar_hidden`), and a change marks it Edited without an undo step. They are part of the project's **Layout**, and a new project starts with the layout last used. The code calls each control a `ToolbarItem`.
_Avoid_: Layout (the whole set of view choices, below), control bar

**Layout**:
The set of view choices a project keeps together: the toolbar's hidden controls, the track-head parts shown (View ▸ Track Heads), the Song map, the Sound menus, whether other tracks' notes show behind, and the **pane widths**: how wide the track list and the chat are, set by dragging a pane's edge (each within its least and most width), and the **song map's height**, the most it grows to, set by dragging its bottom edge. Each project keeps its own and reopens with it; changing any part marks it Edited without an undo step. A new project starts with the layout last used: the one in the window, or at launch the one `settings.json` keeps. A **saved layout** is a named copy kept for SAW as a whole, in View ▸ Layouts, which saves, updates and deletes them; applying one to a project sets every part at once. Claude applies one by name with set_view's `layout`, and saves, updates or deletes one with its `layout_action`.
_Avoid_: Screenset, workspace (other DAWs' window arrangements)

**Write and Mix**:
SAW's own two layouts, the window's two arrangements of the same parts, on ⌘1 and ⌘2 and at the top of View ▸ Layouts. **Write** shows the track list and the piano roll. **Mix** shows the song map above a **channel strip** for each track, side by side (its effects, sends, pan, fader with its meter, solo and mute), with the bus strips and the Master strip at the right end. The choice is kept for SAW as a whole, not with the project, and switching marks nothing Edited (ADR 63). A saved layout records which of the two it was in. The code calls the choice an `Arrangement`.
_Avoid_: Mixer window, console (Mix is the same window, rearranged)

**Settings window**:
The window for settings that belong to SAW as a whole, not to a project: SAW ▸ Settings… (⌘,), with panes General, Sound, Appearance, Claude, Claude's Memory and AI Apps, listed down the left of a box that is one size on every pane, and under them an entry that opens the Teach Your Sounds window (ADR 111); the pane's name is the box's title. Settings that belong to a project stay in the toolbar. It is drawn inside SAW's window, one at a time, and the song's keys wait while it is open (ADR 53). The settings are kept in `settings.json` in SAW's own folder. The code calls it `SettingsWindow` and each change a `SettingChange`.
_Avoid_: Preferences, app settings dialog

**Theme**:
Whether SAW is light or dark: **System** (follows macOS's light or dark appearance as it changes, as built), **Light** or **Dark**, picked in the Settings window's **Appearance** pane, where it is headed Brightness and System reads Follow My Mac, or by Claude with set_view's `theme`, whose description calls it Brightness. It chooses the side of the **Colour theme**. It is kept for SAW as a whole in `settings.json`, not with the project, and is not an undo step. The page shows it by `data-theme` on `<html>` (ADR 55). The code calls it `Theme`.
_Avoid_: skin, colour scheme, dark mode (for the setting itself)

**Colour theme**:
A set of colours for SAW, held as seven whole numbers: the background's hue, how much colour is in it, its depth, the accent's hue and strength, the hue of notes, and normal or bolder contrast. SAW works every colour out from them, for a dark side and a light side, so that words can be read, edges and everything drawn can be seen, and the warning red, the proposal green, a chosen note, your notes and Claude's stay apart (ADR 102); the **Theme** goes on choosing the side. The first of the sixteen in the gallery, "SAW", has no numbers: it is the stylesheet as built. A colour theme travels as one line of text, `saw-theme:1:345:60:-20:55:100:330:n`. The user picks one from the gallery under Colours in the Settings window's **Appearance** pane: pointing at one tries it on the window, clicking keeps it. The kept one is kept by its name for SAW as a whole in `settings.json`, not with the project, and is not an undo step (ADR 107). "Make your own…" under the gallery makes one from five strips (Background, Accent, then How much colour in the background, Deeper or softer and Notes), Bolder contrast and Surprise me; Save as… keeps it, under a name of the user's, as one of **your colour themes**, after the sixteen, where it can be renamed and deleted (ADR 116). Claude picks one by name, or makes one from the user's words, with set_view's `colours`; a theme Claude made is kept as its line, shown in Settings as "Made by Claude", until Save as… on its card in the chat names it (ADR 120). The code calls it `ColourTheme`, in `ui/themes/`.
_Avoid_: palette, skin; "theme" alone, which is System, Light or Dark

**Played through**:
A track is played through an instrument when the engine sends its notes, as note-ons and note-offs, to something other than the built-in sounds, which writes the track's sound into its channel strip in blocks. A plugin does it, from its plugin helper; so does the engine's test instrument, a sine per note. The code's shape for it is `Instrument` in `saw-engine`. This is not the same thing as an instrument track, which is any track that plays notes rather than audio.
_Avoid_: Calling the thing a track plays through "an instrument" where "instrument track" could be meant.

### Clips

**Audio clip**:
A clip that plays part of an audio file in the project folder, instead of holding notes. It lives only on an audio track, stays on its bars and plays at the file's own speed whatever the tempo. It is saved with `"kind": "audio"`, the file's path inside the project folder, and the frames it plays; Claude is told its name and bars, never the file. The code holds it as `ClipContent::Audio(AudioSource)`.
_Avoid_: Region, sample clip, wave clip

**Audio track**:
A track that holds audio and no notes, beside the instrument tracks that play their notes with a sound. It has no sound, starts with no clip, and stays empty until audio is imported; no clip of notes is ever made on it. The code holds a track's kind as `TrackKind`, and the page and Claude name an audio track by the word `audio` where a sound's word would go.
_Avoid_: Sample track, recording track, wave track

**Import (audio)**:
Bringing a WAV file into a saved project as an audio clip. The user picks the file in SAW's own file panel (File > Import Audio…, or when Claude's `change_clip` import opens it); SAW copies it into the project folder's `audio/` folder, under a number when the name is taken, and the clip plays that copy. The clip goes on an audio track, or a new one, from a bar, named after the file and as many whole bars long as hold it. Placing it is one undo step, and undoing it leaves the copied file. A project never saved is saved first. The page and Claude are told only the clip's name, never the file. The shell holds the picked file as `PickedAudio`, and the edit is `Command::PlaceAudio`.
_Avoid_: Load, add file, drag in

**Missing audio**:
An audio clip whose file could not be read when its project was opened: the file is gone, is not an ordinary file inside the project folder, or does not decode. The project opens anyway. The clip stays in the project and in the saved file, plays nothing, and is drawn with a dashed outline, and the notice line names it with its file. Claude is told that "its file is missing" (never the file's name). The session holds these files as `MissingAudio`, which is never saved. A file put back plays from the next open.
_Avoid_: Offline clip, broken clip

**Waveform**:
The shape of an audio clip's sound, drawn in the audio lane and on the clip's block, lined up with the bars at any zoom. It is drawn from the file's **peaks**: the lowest and highest sample of every 256 frames, worked out once per file in the audio pool, off the main thread, the first time the clip is shown. The page names the file by a key (`fileKey`), never by its name, and draws one upright line a pixel from the peaks under it. A missing audio clip has none. Claude is not told of it.

**Duplicate**:
A new clip made from another on the same track, with its name, length and notes, under its own id, so its notes change apart from the original's. It is placed straight after the original or at a bar asked for, and cuts what it lands on as a moved clip does. A duplicate of an audio clip plays the same file, which stays one file in the project folder. Not a second placement of the same clip, and not a repeat.
_Avoid_: Linked copy, clone, repeat

**Resize**:
Moving where a clip ends, where it starts, or both, by bars, while every note stays where it sounds on the timeline. Shortening hides the clip's notes past the new end without deleting them, and lengthening it again plays the same notes; resized over another clip, it cuts that one as a moved clip does. Moving the start is **trimming** it: a later start hides the notes before it, and moving the start back brings them back. Claude's card says a clip was trimmed or extended (its start later or earlier), and shortened or lengthened (its end earlier or later).
_Avoid_: Stretch

**Crossfade**:
Where two audio clips touch on a track, the first fades out while the second fades in, so the join between two takes isn't heard. It is centred on the join: each clip plays half of it past its own edge, from audio its trim has hidden, so the clips themselves never overlap. It belongs to the first clip, held as its whole length in frames of that clip's file, and replaces the first clip's fade out and the second's fade in. Each half is no longer than the hidden audio on its side and what the clip's other edge leaves. Moving, trimming or deleting either clip so they no longer touch takes it off. Two different sounds cross with equal power; a split's two parts, reading on through one file, cross with equal gain, so the take comes out as it was. Where two audio clips touch is their **join**: a round handle at the bottom of the audio lane sits there, dragged out to widen the crossfade, and Fades… types its length. Claude and the page are told it as heard, which after a faster tempo may be shorter than the length held. The code calls it `crossfade_frames`, and the file the same; what a join offers is `crossfade_join`.

**Fade**:
A fade in rises from silence over the start of an audio clip, a fade out falls to silence over its end, ending where its sound stops (the clip's end, its file's end or the project's end, whichever comes first), each along an equal-power curve (a quarter sine, so the middle of it is 3 dB down). Each is none to start with and is held in frames of the clip's file, so a tempo change leaves it as long as it was. The two together are no longer than the clip; trimming or shortening keeps each at its edge, shortened if it no longer fits, the fade out giving way first. A split gives the fade in to the first part and the fade out to the second; on a loop they are heard at the very start and the very end, never at the seams. A clip of notes has none. Not the engine's 3 ms **edge fade**, which every clip's edges get against clicks. The code calls them `Fades`, and the file `fade_in_frames` and `fade_out_frames`.
_Avoid_: Envelope, volume curve (a whole track's)

**Loop**:
A clip placed to play again and again from where it starts, over a span set on its placement that includes its first time through. What it plays after that first time are its repeats. The code holds the span as a placement's `loop_ticks`. The upper half of a clip block's right edge is its loop corner: dragged out, it loops the clip; dragged back to the clip's end, it unloops it. A loop stops where the next clip on its track starts, and a clip later moved, drawn, copied or lengthened onto its repeats cuts the loop short to end there for good. The project's playback range is the cycle, never a loop.
_Avoid_: Repeat (for the whole), cycle, pass

**Repeat**:
One more time through a looped clip after its first, heard as the clip's own notes again. It holds no notes of its own: changing the clip changes every repeat, and nothing can be written into one. `Project::heard_notes` gives every time through with each repeat marked; `Project::timeline_notes` gives a clip's notes once.
_Avoid_: Copy, ghost, echo (an echo is a delay), pass

**Song map**:
A slim strip above the piano roll that shows the whole song at once: one thin row per track with its clips as blocks, the showing track's row lit, the cycle as a bracket and the playhead. A click on a block shows that track at that clip's bar, with the clip selected. It is the overview of the piano roll's view, not the arrangement view. The track list's Song map switch shows it; it is saved with the project as `clips_shown`, and Claude switches it with set_view's `clips_strip`.
_Avoid_: Clips strip, clips bar, overview, arrangement (the arrangement view is another view)

**Section**:
A named stretch of the song (Intro, Verse 1, Chorus 2), held in ticks from where it starts to where it ends. It belongs to the song, not to a track. Sections are kept in song order and never overlap; a gap between two is allowed, and so are two with one name, told apart by their bars. Its **kind** (intro, verse, pre-chorus, chorus, bridge, break, tag, outro or other) comes from its name, without its number, and gives its colour. Adding, renaming, changing the range of or removing one is one Undo each and never touches the music. Saved with the song from file version 20 (ADR 199). The code calls them `Section`, `SectionKind` and `Sections`.
_Avoid_: Marker, arrangement marker (Logic's word), region, part

### Mixing

**Effect**:
A stage the stereo sound passes through and is changed by, such as the master limiter. It is made off the audio thread, with all the memory it needs, so it never allocates while it plays. The code's shape for it is `Effect` in `saw-engine`.
_Avoid_: FX, processor, plugin (a plugin is someone else's program, which may be an effect or an instrument)

**Effect chain**:
A strip's effects (a track's, a bus's or the master's), in the order added, which its sound passes through before its fader, pan and send; the master's chain comes after the buses and before the master fader. The engine holds it as `EffectChain` and swaps a track's whole chain at once.
_Avoid_: Insert chain, rack

**Switched off (an effect)**:
An effect on a track that its sound skips, from the effect's On switch or Claude's `effect_off`. It is still on the track with its settings, saved with the project, and its latency is kept, so the track stays in time; switching fades over the engine's fade. The plugin is not told: it is not reloaded and is sent no state. The code keeps it as `Strip.effects_on`.
_Avoid_: bypass (a plugin's own control, which the plugin may offer among its settings), mute (a whole track's)

**Effect kind**:
Which of nine groups an effect plugin is listed under in the Effects menu and in Claude's list: EQ, Dynamics, Delay, Reverb, Modulation, Distortion, Filter, Pitch or Other. It comes only from what the plugin declares about itself (an Audio Unit's tags in its bundle's Info.plist, a VST3's sub-categories), never from its name; a plugin declaring several goes under the one first in that order, and one declaring none under Other. The code's shape is `EffectKind` in `saw-core`. Not to be confused with a plugin's type, instrument or effect.
_Avoid_: category, effect type

**Worked ahead**:
Made before the playhead reaches it, by a latency, so that what comes out late lines up with the rest. A plugin instrument is sent its notes early by its latency (ADR 42), and a track whose effects report a latency has its own sound made ahead by it (ADR 49). Live keys cannot be worked ahead.
_Avoid_: Delay compensation, PDC (those delay everything else to match)

**Callback**:
One call from the audio device for the next frames to play, made of one or more runs. The plugin helpers waited on in a callback share three quarters of its time (ADR 67).
_Avoid_: Block (except in the code that names a helper's run), buffer

**Run**:
A stretch of up to 512 frames that the engine works at once, so a track's effects (and a plugin's helper) are asked once a run, not once a frame (ADR 46). A callback is made of one or more runs.
_Avoid_: Block (except in the code that names a helper's run), buffer, pass (a pass is one time through while recording)

**Owed**:
A plugin instrument's frame of a run that it has been asked for but not yet rendered. The engine notes where the sample goes and settles it once the instrument is collected, after the effects on tracks with no plugin instrument are asked (ADR 71).
_Avoid_: pending, deferred

**Plugin**:
A program from another maker that SAW loads to play a track's notes (its instrument) or to change its sound (one of its effects). The project keeps each one as its id and its saved state, `PluginRef` in `saw-core`, and never looks inside the state. A track's plugin instrument is not the same thing as an instrument track.
_Avoid_: AU, VST (formats a plugin comes in), extension

**Plugin id**:
The text that says which plugin a track uses, its format first and then that format's own parts, such as `au:aumu:dls :appl` for an Audio Unit (its type, subtype and maker). The core reads it as `PluginId` and, for now, refuses any format but Audio Units with a reason.

**Plugin host**:
The part of SAW that loads one plugin by its id and plays it a block at a time: it hands the plugin the block's notes, each at its frame, and gets and sets the plugin's state as bytes. It knows a format only by the prefix of the id, so its interface and its messages name no format. The code is the `saw-plugin-host` crate, whose fake format (`fake:tone`) plays a plain tone per note for tests.
_Avoid_: plugin server, sandbox

**Plugin helper**:
The small program, `saw-plugin-helper`, run from its own app, `SAW Plugin Helper.app` (ADR 60), that SAW starts once for each plugin, so a plugin that crashes takes only its own process down. It runs the plugin host. SAW asks it for each run through shared memory, handing an effect the run's audio in with the question, and waits for the answer up to a deadline; a run it misses is silent on that track only.
_Avoid_: sandbox, plugin server, bridge

**Plugin window**:
The plugin's own window, opened from its track's row with Open plugin and shown by its helper; SAW draws no controls of its own for it. A change made there becomes one undo step holding the plugin's whole state after it, and is saved with the project (ADR 43).
_Avoid_: plugin editor, plugin UI

**Plugin scan**:
SAW's look for the plugins installed, instruments and effects, on its own thread at launch and from Rescan plugins in a track's sound menu or its Effects menu, never on the audio thread. For Audio Units it reads the list macOS keeps of the standard plugin folders and app extensions, without loading any plugin: a music device (`aumu`) is an instrument and an effect (`aufx`) an effect; other types are not listed. Each one found has its id, its name, its maker, whether it is an instrument or an effect, and the tags it declares, from which an effect gets its effect kind. The instruments are listed under Plugins in the sound menu; the effects are kept apart from them, for a track's effects. A plugin's notices call it by its name.
_Avoid_: plugin discovery, plugin index

**Missing plugin**:
A track's plugin that is not installed or does not load in its helper. The track is silent and shows Plugin missing; the project still opens, and the plugin's id and saved state stay in it and are saved again, so the plugin comes back when it is installed (a rescan that finds it starts it).
_Avoid_: broken plugin, dead plugin

**Effect slot**:
One place in a strip's effect chain, holding one effect. Each has an id that never changes and is saved with the project: moving the effect in the chain or to another strip takes its slot along, and switching it to another plugin keeps the slot but drops its knobs' curves. Projects from before slots were saved get ids when they are opened.
_Avoid_: insert (Logic's word), effect place (its position, which changes when it moves)

**Automation curve**:
How one setting changes over the song: a track's volume or pan, one send of a track or bus, the master volume, or one knob of one effect on a track, bus or the master (SAW's own effects and plugins alike). A send's curve belongs to the send: it goes when the send, its bus or its strip goes, and undo brings it back with them. A knob's curve belongs to its effect's slot (see **Effect slot**): it moves with the effect, goes when the effect is removed or switched to another plugin, and undo brings it back; a missing plugin keeps its curves. A knob's curve runs from the knob's least (0) to its most (1), along the knob as drawn. A track's send to a bus has its lane named "Send to" and the bus's name. Points, each a tick and a value in the setting's own range, at most two per tick (an instant jump), joined by ramps and flat before the first and after the last. A ramp is straight unless bent (see **Bend**). With no points the setting itself applies. Adding, moving or deleting a point, moving one onto another (which replaces it), bending or straightening a ramp, drawing over a stretch with Pencil, Line or Shape (which replaces the points under it), or clearing the curve, is one undo step.

**Bend**:
How far a ramp between two points of an automation curve bows away from the straight line, from -1 (fully below) to 1 (fully above), 0 straight. It belongs to the point the ramp leaves, so it moves with that point. On a lane, Option-drag a ramp up or down to bend it and Option-double-click it to straighten it. SAW's assistant writes it as a whole percent, -100 to 100, on each point it writes or changes.
_Avoid_: envelope, automation lane (the lane is where a curve is drawn), breakpoint

**Instant jump**:
Two points of an automation curve at one moment: the curve holds the first's value up to it and the second's from it, so the second is heard at the moment itself. On the lane the two dots are "before the jump" and "after the jump". A moment holds no third point.
_Avoid_: step, discontinuity

**Automation lane**:
The strip under the note editor where one automation curve of the shown track (or the master volume) is drawn and edited, lined up with the bars above. Each setting has its own lane, shown or hidden on its own; which are shown is a view setting, not an undo step, and a hidden lane's curve still plays. The lanes' tool, Pointer, Pencil (freehand, thinned to the few points that keep its shape), Line (a straight ramp) or Shape (a square, triangle, sine or saw repeating once per grid step, as high as dragged around where it was pressed; the square's and saw's edges are instant jumps), and the picked shape, are view settings too. A lane is headed by its setting's name, a knob's own name first and its effect after it, and has a line at its top and its bottom value, each read out beside it (a knob with named steps has a line for each step where there is room); the curve is drawn between them, clear of the lane's edges, and a lane with no points shows the setting as it is now as a dashed line. A point's value reads beside it while the pointer or the keyboard is on it, and a point is taken hold of from anywhere within 12 px of its middle, the nearest point winning. A plugin's knobs have lanes as SAW's own effects' knobs do, in the units the plugin reports; an effect with more than eight knobs shows switches only for its knobs with a curve or a lane showing, and a menu for the rest. A lane whose plugin is missing or isn't running, or whose knob the plugin no longer offers, is greyed and read-only, named by the knob's number, and says why: its curve is kept and not played.
_Avoid_: track (a lane belongs to a track), envelope

**Level meter**:
The thin bar under a track's Vol slider that shows how loud the track is playing: the loudest sample of either side, after its effects, fader, pan, mute and solo, on a scale from -60 dBFS to full scale. A new peak shows at once and is held half a second, then the bar falls 20 dB a second; under -60 dBFS the track reads silent and the bar is empty, so a muted or silent track shows none. A peak at full scale (0 dBFS) turns the bar the warning red and lights its end for a second and a half. The engine keeps each track's peaks (`PeaksSoFar`) and hands them over through `Meters`; the shell holds and lets them fall (`MeterHold`) and sends the page `levels`.
_Avoid_: meter on its own (the meter is the time signature's count), VU meter, volume meter

**Master volume**:
The Master fader at the foot of the track list, from 0 (silent) to 100 (as written, where it rests). It turns down everything heard, the pad preview included, ahead of the limiter, and cannot make anything louder. A drag of it is one undo step. Exported stems leave it out.
_Avoid_: main volume, output gain, master level (the level is what the engine hears from the volume)

**Pan**:
Where a track sits between the left and right speakers: a whole number from -100 (hard left) through 0 (the centre, where it rests) to 100 (hard right), shown as "L30", "C" or "R30" by the slider under the track's fader. An instrument track keeps its loudness wherever it is panned; an audio track's pan turns its far side down. A drag of the slider is one undo step.
_Avoid_: balance (the engine's name for how an audio track is panned), position, stereo width

**Reverb**:
An effect of the Reverb kind: a plugin, or SAW's Reverb, put on a bus that tracks send to, or on any strip. The shared reverb, with its Size and Mix and a reverb send on every track, was taken out in file version 16. A project saved before then opens without it, sounding drier, and tells once which tracks and buses sent to it and how much (the code reads that as `ReverbLeftBehind`, apart from the project); saving it again leaves the old reverb out for good.
_Avoid_: room, echo (an echo is a delay), FX return, reverb send (gone with SAW's own reverb)

**SAW's Filter**:
SAW's own filter, an effect like a filter plugin that needs nothing installed: listed as "Filter (SAW)" under Filter in the effect picker, kept on a strip as a plugin reference with the reserved id `saw:filter`, and run inside SAW (ADR 77). Its controls are Mode (low-pass, band-pass or high-pass), Cutoff (20 Hz to 20 kHz) and Resonance (0 to 100, a peak at the cutoff that sings but never feeds back by itself); Claude reads and sets them as an effect's controls. A new one is a low-pass fully open with no resonance, so it changes nothing audible until a knob moves; switching its Mode while the Cutoff is still fully open moves the Cutoff to the new mode's open end. It can wobble: Wobble Rate (off, 1/1 to 1/16, the triplets 1/4T, 1/8T, 1/16T and the dotted 1/8.), Wobble Depth (0 to 100, up to eight octaves below the Cutoff) and Wobble Shape (sine, triangle, saw down, square) move its cutoff in step with the song's beat, counted from each bar line, so a bar sounds the same however it is reached; stopped, it rests at its Cutoff. A filter saved before it could wobble opens with its wobble off. Clicking its slot opens a small window SAW draws, with its Mode as three switches above a Cutoff knob, which moves evenly in octaves and reads in Hz or kHz, and a Resonance knob, and the wobble's three knobs in a row under them.
_Avoid_: brightness (a built-in sound's own, set as each note starts), EQ (shapes bands rather than cutting off above or below one point)

**SAW's Reverb**:
SAW's own reverb, an effect like a reverb plugin that needs nothing installed: listed as "Reverb (SAW)" under Reverb in the effect picker, kept on a strip as a plugin reference with the reserved id `saw:reverb` and its Size and Mix in the reference's state, and run inside SAW (ADR 77). Clicking its slot opens a small window SAW draws, with a Size knob and a Mix knob; Claude reads and sets the same two as an effect's controls. A new one starts at Size 50 and Mix 40, which Option-click on a knob returns to; one saved without its settings written keeps Size 50 and Mix 50.
_Avoid_: the built-in reverb (any strip's reverb could be called that), the shared reverb (the one taken out in file version 16)

**Send**:
A strip's feed to a bus, taken after its fader: a track or a bus keeps a list of them, each to a different bus with an amount from 0 to 100, and a send that would reach back to its own bus is refused. A track on a muted bus sends nothing until the bus is unmuted; the bus's fader leaves its sends as they are. The code calls it `Send`.
_Avoid_: aux, wet amount

### Saving

**Backup**:
A saved version of a song that a later Save replaced, kept with its conversation inside the song's `.saw` folder, in `Backups/`, named by the date and time it was saved (ADR 82). The newest 10 are kept. File ▸ Revert to lists them newest first; choosing one asks, then opens the song as it was, marked unsaved, leaving the saved song as it is until you save. The code calls it `Backup`.
_Avoid_: version history, snapshot, safety copy (written before a save, for a crash)

**Safety copy**:
A copy of a song's music and its conversation together, written a few seconds after you stop changing an unsaved song, so a crash, force quit or power cut loses no more than that (ADR 79). It is never the song itself: Save still means "keep this". A saved song's is inside its `.saw` folder, in `Autosave/`, which an open ignores; a never-saved song's is in SAW's own folder. Save, Don't Save and a quit with nothing unsaved remove it. Opening a song whose safety copy is newer than its saved file asks **Use the autosaved version?**: Use It opens the copy, marked unsaved; Don't Use opens the saved song and removes the copy. A never-saved song's is offered at launch. The code calls it `SafetyCopy`, and bringing one back `brought_back`.
_Avoid_: Autosave file, backup (a saved older version), recovery file

### Export

**Stem**:
One track rendered by itself, from bar 1 to the project's end and its ring-out, with no other track's notes or audio. It is stereo, heard at the track's own volume and pan, as in playback, whatever its mute and solo and every other track's. The master volume is not applied to it, but it still goes through the master's limiter. The code renders it with `render_stem`, playing `Sequence::for_a_stem`: `Project::track_alone`, before the master. An export renders each stem block by block straight to its file (`render_stem_into`, `WavFileWriter`), then pads each with silence to the longest of them, so all are one length. Every track has one, instrument or audio, except a track left out of the export: unless the user includes them, a track they cannot hear (muted, or silenced by another track's solo) gets no stem and no MIDI track (`export_of`, `SilentTracks`). Each stem keeps its track's number in the track list, so the numbers may skip one left out. An audio track's stem plays its clips from the project's audio files decoded at the render's 48 kHz, not from the audio pool, which holds them at the device's rate.
_Avoid_: Track bounce, track export, solo render

**Mix file**:
The stereo WAV of the whole song an export writes beside the stems, named "<project> Mix.wav": every exported track through its instrument, effects, fader and pan, the buses with their effects and faders, then the master's effects, master volume and limiter, as playback sounds, with a latent master effect's delay cut so bar 1 starts the file. It is rendered at 48 kHz like the stems and padded to their length. With silent tracks left out it is the exported project as heard; with them included, every track's mute and solo are off, so an included track is heard in it as in its stem. There is none when no track is exported. The code chooses its project in `export::export_of` (`Export::mix`), and renders it with `render_to_the_end_playing_through_into`, its plugins started by `playing_the_mix_through`, one that cannot start stopping the export.
_Avoid_: bounce, mixdown file, master file

**Song WAV**:
The one stereo WAV File ▸ Export Song as WAV… writes where you choose, named "<project>.wav" at first: the Mix file by itself, with every track you cannot hear (muted, or silenced by another track's solo) left out and nothing asked, so it is the song as playback sounds it. 48 kHz, 24-bit, from bar 1 to the song's end and its ring-out, the cycle ignored, not padded. It works on a song never saved and saves nothing; it is refused when no track would be heard. The code chooses its project with `export::song_wav_of` (the Mix file's project with `SilentTracks::LeaveOut`), and renders it with `render_to_the_end_playing_through_into` straight into place with `wav_rendered_into_place`, so the file appears only when whole.
_Avoid_: bounce (a track rendered back into the song), mixdown, master

**Bounce**:
A track rendered to a new audio track, by **Bounce to Audio** in its menu. The new track, "<track> (audio)", goes straight under it with one clip from bar 1 playing a 32-bit float WAV in the project's `audio/` folder; the original is muted, not deleted, and one undo takes it all back but the file. The file holds the track before its fader: its instrument or clips and its effects with their curves, to its ring-out, with no volume, pan, sends, bus or master limiter. Those, with the curves for them, mute, solo and colour, are copied to the new track, its effects are not, so the song sounds the same. Its clip rings on past the song's end, where other audio stops, while the song ends inside its ring-out, and its file's first frame is not faded in (`AudioSource::rings_out_from`, ADR 171). It is refused on a song never saved, on a track with nothing to play or silent, and lands nothing if what the track plays changed while it rendered (ADR 167). The code takes it with `Project::bounce_source` and `track_bounced`, renders it with `render_bounce_playing_through_into`, and places it with `bounce_placed`.
_Avoid_: freeze (the track is not kept frozen in place), stem (one track at its own level, for an export), render in place, flatten

### Chat

**API key**:
The Anthropic API key Claude's requests are sent with, kept in the macOS Keychain. The chat header's **API key…** opens the form to change it.
_Avoid_: Key, Change key

**Step list**:
The list folded under Claude's reply of what it did while answering, one line per tool call in the words of what was done ("Wrote Drums, bars 1 to 16"), or, for a call the tool turned down, of what was not ("Couldn't write Drums, bars 1 to 16"). The code calls a call's result its `ToolOutcome`, `done` or `refused`. It is saved with the chat. The code calls it `steps` on an entry; it is not an undo step.
_Avoid_: activity log, tool log

**Lyrics card**:
Lyrics shown in the chat under Claude's reply and kept in the **Lyrics list**, with a number, the time it was made and the user's words as they are now. Claude's cards, from `propose_lyrics`, also keep **Claude's original**; a card the user started, with **New Lyrics** or by asking Claude to make a card of their words, has none (ADR 194). Its title, section names and words are edited in place, in the chat and in the Lyrics list, where sections can also be added, removed and moved. Clear chat does not remove it. The code calls it `LyricsCard`; a chat entry holds its cards' numbers.
_Avoid_: lyrics widget, lyrics panel

**Lyrics list**:
Every lyrics card in the project, newest first, opened from the chat's header; **New Lyrics** there starts an empty card of the user's own. Opening a card shows its current words, editable, then its history: **Claude's original** for Claude's cards, then each saved **version** with its time. A version is saved when the user leaves the card, not on each keystroke, and before a section is removed. Making an old version **current** adds it as a new version, so nothing is lost.
_Avoid_: lyrics history panel, revisions

**Lyric**:
The words a note is sung to: a syllable, a word or a few, at most 31 bytes, held on the note (ADR 57). Claude reads and writes it at the end of the note's line, in quotes; a proposal that changes only a note's lyric counts it as **with other words** (kind `words`).
_Avoid_: sung note (a note heard in a hum), syllable event

**Put on notes**:
Matching words onto a melody's notes, a syllable to each, a run held with `-` or a long note shared, as a proposal (ADR 58): the lyrics card's button and Claude's `put_words_on_notes`.
_Avoid_: align, auto-lyric

**Stress mark**:
The user's own word for how a word is said in this song: its syllables, as many as the notes it is sung on unless the user typed them (see Typed syllables), and which one is stressed. After Claude checks a line's stress, a mark sits over each sung syllable in the piano roll; clicking it makes that syllable the word's strong one, or weak if it was; ⌥-clicking it does so at that place only (see Place mark). Marks are kept with the project, per language, outside undo, listed and cleared under Lyrics, and win over every dictionary and Claude (ADR 83). Claude's `mark_word_stress` lists, sets and clears them. The code calls them `StressOverride` and `stress_overrides`, and the clickable marks `StressMark`.
_Avoid_: override (in words for the user), stress edit

**Word stress list**:
SAW's one list, per language, of how words are stressed in every song's lyric checks: Claude's answers for words SAW's dictionaries don't know (ADR 84), and words the user added or changed by hand in Settings ▸ Word Stresses, where words are also removed and a language's list cleared. It is trusted after the song's stress marks and ahead of the dictionaries (ADR 156). Kept in `word-stresses.json` in SAW's own folder; the code calls it `WordStresses`, `learned_stresses` and `change_word_stresses`.
_Avoid_: dictionary (it is not one), memory (that is the preferences)

**Song's own stresses**:
Word stresses an older SAW saved inside a song's file (`word_stresses`). They stay with that song and are used only for it, after the dictionaries; they never join the word stress list (ADR 156). The code calls them `song_stresses` and `songStresses`.
_Avoid_: stresses to move

**Typed syllables**:
How the user says a word splits into syllables, typed with hyphens ("to-mor-row"), in place of the notes it is sung on. Set for any word under Lyrics, marked or not (ADR 112), or by Claude (`mark_word_stress`'s `split`), kept with the project beside the stress marks, removed by switching back to the notes. The check judges the word by them and says plainly where they don't match its notes (ADR 85). The code calls them `SyllableSplit` and `syllable_splits`.
_Avoid_: hyphenation, syllable override

**Place mark**:
A stress mark that holds at one place in the song only: the word's first sung note, on its track. Set by ⌥-clicking a mark in the piano roll (or ⌥-Return on it), or by Claude (`mark_word_stress` with a `place`); framed in the roll, listed under the word in Lyrics with its bar, beat and track, and cleared there. Lyrics says "not in use" when another word is sung on its note now. It wins at its place over the word's stress mark (ADR 121). The code calls it `PlaceMark` in the page, `PlaceStress` for a change asked of the core, and `place_stresses`.
_Avoid_: local override, instance mark

**Way a word is said**:
One of the ways CMUdict says an English word ("either" as EE-ther or EYE-ther, "record" as ruh-KORD or REK-erd), with its stresses. The check judges a word by its first way unless the user chose another, under Lyrics or through Claude (`mark_word_stress`'s `way`); a stress mark still wins. The choice is kept with the project per word, as the way's sounds (ADR 115). Shown spelled for reading, never as the dictionary's symbols.
_Avoid_: pronunciation variant, alternate, phonemes (in words for the user)

**Voicing group**:
Ted Greene's sorting of a four-note chord of four different notes by how its notes are spread, V-1 (close position) to V-14 (ADR 76). Claude's `voice_chords` gives each voicing's group, and its `style` can ask for one. A triad, with its root doubled, has none. The code calls it `VoicingGroup`.
_Avoid_: drop voicing (drop-2 is one way to reach V-2), density

**Galant schema**:
A stock phrase pattern of the galant style, as Robert Gjerdingen names them: a melody over a bass, each a short line of scale degrees, such as the Prinner (6 5 4 3 over 4 3 2 1). The Romanesca comes in three kinds, told apart by the bass: the galant kind (1 7 6 3), the Pachelbel kind (1 5 6 3) and the stepwise kind (1 7 6 5). Claude's `find_schemata` finds them on tracks in any key and rhythm, and `insert_schema` proposes one as notes (ADR 80). Offered only under a lens they fit. The code calls it `Schema`; each step of the pattern is a `Stage`.
_Avoid_: galant pattern, formula

**Lens**:
A genre's way of working, picked per project, that Claude reads as a card of prose and that decides which voice-leading rules apply and whether galant schemata are offered. A lens is made of Lens parts; its card is their texts in a fixed order. The code calls it `Lens`.
_Avoid_: style, preset, genre setting

**Lens part**:
One kind of a lens's guidance: Harmony, Melody, Groove & drums, Bass, Form & arrangement, Sound & mix or Words, each with its text, the tools it leans on and a heading in the lens's sources file (`docs/lenses/<id>.md`). A lens has at most one part of each kind. The Harmony part also carries the voice-leading rules and whether schemata are offered. The code calls it `LensPart`; the list of kinds is `PART_KINDS`.
_Avoid_: feature (the user's first word for it), section, facet

**Blend**:
A lens made of Lens parts taken from several lenses, at most one of each kind, kept in the project as a name and its parts' ids (`<lens>.<kind>`, such as `jazz.harmony`). Its card heads each part with its kind and lens. Where its parts disagree on feel or tempo, Groove & drums wins; Claude settles anything else and says so. A blend's block may be up to 600 tokens. The code calls it `LensBlend` in the project and `ProjectLens` for either a built-in lens's id or a blend.
_Avoid_: hybrid, mix (a mix is the sound)

**Saved lens**:
A Blend the user has named and kept in SAW's own folder (`saved-lenses.json`), listed under "Your lenses" in every project. A project that uses one keeps its own copy (the name and parts at the time), so renaming or deleting the saved lens never changes a project. A part that no longer exists is left out, with a note. Claude saves them with `save_lens`; a rename or a delete happens only when the user accepts a card.

**Drum pattern**:
A genre's standard beat on a drum kit's pads, as a magazine lesson programs it, with its accents and soft hits as velocities and any swing written into the times: dembow, one drop, trap hats, boom bap and four on the floor, each in 4/4 and one to four bars long, repeating over the bars asked for. Written over bars, it replaces the hits on the pads it plays there and leaves the other pads alone. Claude's `write_pattern` proposes one; by hand, B on a drum kit's track opens the Pattern box, which writes it as one step. The code calls it `DrumPattern`; each hit of it is a `Hit`.
_Avoid_: Groove, preset, loop

**Preference**:
One short fact about the user's taste that Claude remembers across projects, at most 200 characters, with the day it was added ("Likes swung drums"). Preferences are kept only while **Remember My Preferences** is on in Settings → Claude's Memory, which lists them to edit or delete; they live in `preferences.json` in SAW's own folder, never in a project, and with the switch on each message sends them to Claude (ADR 66). Claude proposes one with its `remember` tool (whose field is `fact`) as a **remember card**, a "Remember this?" card in the chat kept only if the user presses Accept. The code calls one a `Preference`.
_Avoid_: memory, fact (except the tool's field), Preferences (for the Settings window)

### Proposals

**Keep AI Out**:
A switch on a track (after M and S on its head, and in its right-click menu, with a robot face crossed out) that keeps Claude and every outside app from changing the track: its notes, clips, sound, effects, plugin controls, mix and name. AI can still read it. A change by AI that would touch a kept-out track is refused whole, and the reason names the track; the user's own edits work as always. Only the user's switch lets AI back in. A proposal already open when it is switched on stays open; the track's part is **kept out** of it (it cannot be taken in, and Accept takes the rest). Saved with the song from file version 21. The code calls it `Track::locked`, read through `Locks` (ADRs 202, 207).
_Avoid_: lock, padlock, Claude (on screen: the switch says AI; "lock" is the code's word only)

**Left out**:
A track of an open proposal the user has switched off on its card row (the switch is named **Take** and the track): it plays and stays as it is, and Accept takes the other tracks. What was left out is set aside under the same number and can be brought back. Only a proposal on more than one track has the switch. The code keeps it with the picks, `Picks::left_out` (ADR 196).
_Avoid_: excluded, skipped, unchecked

**Only bars**:
A stretch of bars marked on an open proposal (from the cycle, then typed in the card's two bar fields, or by Claude with `pick_variation` "only bars 5 to 8"): the proposal is heard changed only there, and Accept takes only those bars, as one undo step, while the rest stays open under the same number; undoing that step puts the proposal back as it was before (ADR 204). A note goes with the bar it starts in; a note a transform moves across the edge is taken away with its old bar and put on with its new one. The code keeps it with the picks, `Picks::bars`, and cuts the parts in `some_bars.rs` (ADR 198).
_Avoid_: partial accept, range, selection

**Proposer**:
Who made a proposal: SAW's assistant, or an outside app by the name it announced. A write joins only a proposal by the same proposer. The code calls it `Proposer`.
_Avoid_: author, owner, source

**Outside app**:
An AI app the user already uses that composes in SAW through its MCP server, such as Claude Desktop or Cursor. In the core it acts through `Session::outside_agent`. Its writes join its open proposal until it says it's finished.
_Avoid_: client, external agent, plugin

**Helper**:
The tiny program SAW ships, `saw-mcp-helper`, that an outside app starts and speaks MCP to. It passes each message to SAW over a private socket, and answers for SAW when SAW is closed or "Let AI Apps Connect" is off.
_Avoid_: bridge (that is the page's link to the shell), proxy, sidecar

### Copies of SAW

**Stable copy**:
`SAW.app`, built in release from the main checkout at a relay milestone by `scripts/build-stable-saw.sh` and put in `~/Applications`. A merge does not change it. Its identifier is `com.saw.app`, so the user's settings, taught sounds and autosaves are its. About SAW names the commit it was built from. A milestone's build is held beside it and goes in only once SAW Check, built from the same commit, has passed (ADR 158).
_Avoid_: release, production, installed SAW

**Dev copy**:
"SAW Dev", what `npm run tauri dev` runs from a checkout, under the identifier `com.saw.app.dev`, with its own settings and its own channel to outside apps. Merges reload or restart it.
_Avoid_: debug build, dev server

**SAW Check**:
A third copy, `com.saw.app.check`, built with the `check-copy` feature (ADR 152) for agents to check a build unattended: no keychain, no sound output, Apple's own Audio Units only, a scripted Claude, songs only in the folder given at launch, and a window that never comes forward.
_Avoid_: test build, CI copy
