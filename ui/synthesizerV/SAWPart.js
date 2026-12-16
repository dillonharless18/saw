var TITLE = "SAW Part";
var PART_FROM_SAW = "SAW part for Synthesizer V";
var PART_FOR_SAW = "Synthesizer V part for SAW";
var PART_VERSION = 1;
var SAW_TRACK_KEY = "sawTrack";
var FOLLOW_EVERY_MS = 1000;
var FOLLOW_OFFER =
  "\n\nKeep following SAW? Each part you copy in SAW will come in here by itself, " +
  "until you choose Scripts → Abort All Running Scripts.";

function getClientInfo() {
  return {
    name: TITLE,
    category: "SAW",
    author: "SAW",
    versionNumber: 1,
    minEditorVersion: 0x020101
  };
}

function bodyAfter(heading, text) {
  if (typeof text !== "string" || text.indexOf(heading + "\n") !== 0) {
    return null;
  }
  try {
    return JSON.parse(text.slice(heading.length + 1));
  } catch (error) {
    return null;
  }
}

function partIn(text) {
  var part = bodyAfter(PART_FROM_SAW, text);
  return part && part.version === PART_VERSION ? part : null;
}

function counted(count, what) {
  return count + " " + what + (count === 1 ? "" : "s");
}

function wantedNotes(part, timeOffset) {
  var blicksPerTick = SV.QUARTER / part.ticksPerQuarter;
  return part.notes.map(function (note) {
    return {
      onset: Math.round(note.startTick * blicksPerTick) - timeOffset,
      duration: Math.round(note.durationTicks * blicksPerTick),
      pitch: note.pitch,
      lyrics: note.lyric,
      language: part.language
    };
  });
}

function noteNow(note) {
  return {
    onset: note.getOnset(),
    duration: note.getDuration(),
    pitch: note.getPitch(),
    lyrics: note.getLyrics(),
    language: note.getLanguageOverride()
  };
}

function samePlace(a, b) {
  return a.onset === b.onset && a.pitch === b.pitch;
}

function differs(a, b) {
  return a.duration !== b.duration || a.lyrics !== b.lyrics;
}

function editsFor(existing, wanted) {
  var matched = [];
  var edits = { keep: [], add: [], remove: [] };
  wanted.forEach(function (want) {
    for (var index = 0; index < existing.length; index++) {
      if (!matched[index] && samePlace(existing[index], want)) {
        matched[index] = true;
        edits.keep.push({ index: index, want: want, changed: differs(existing[index], want) });
        return;
      }
    }
    edits.add.push(want);
  });
  existing.forEach(function (note, index) {
    if (!matched[index]) {
      edits.remove.unshift(index);
    }
  });
  return edits;
}

function trySetLanguage(note, language) {
  if (note.getLanguageOverride() !== language) {
    try {
      note.setLanguageOverride(language);
    } catch (error) {
      return false;
    }
  }
  return note.getLanguageOverride() === language;
}

function writeNote(note, want) {
  if (note.getDuration() !== want.duration) {
    note.setDuration(want.duration);
  }
  if (note.getLyrics() !== want.lyrics) {
    note.setLyrics(want.lyrics);
  }
  return trySetLanguage(note, want.language);
}

function notesOf(group) {
  var notes = [];
  for (var index = 0; index < group.getNumNotes(); index++) {
    notes.push(group.getNote(index));
  }
  return notes;
}

function sawGroup(project, track) {
  for (var index = 0; index < project.getNumNoteGroupsInLibrary(); index++) {
    var group = project.getNoteGroup(index);
    if (group.getScriptData(SAW_TRACK_KEY) === track) {
      return group;
    }
  }
  return null;
}

function referenceTo(project, group) {
  for (var trackIndex = 0; trackIndex < project.getNumTracks(); trackIndex++) {
    var track = project.getTrack(trackIndex);
    for (var index = 0; index < track.getNumGroups(); index++) {
      var reference = track.getGroupReference(index);
      var target = reference.getTarget();
      if (target && target.getUUID() === group.getUUID()) {
        return reference;
      }
    }
  }
  return null;
}

function newSawGroup(project, track) {
  var group = SV.create("NoteGroup");
  group.setName("SAW: " + track);
  group.setScriptData(SAW_TRACK_KEY, track);
  project.addNoteGroup(group);
  return group;
}

function referenceFor(project, track) {
  var group = sawGroup(project, track) || newSawGroup(project, track);
  var reference = referenceTo(project, group);
  if (!reference) {
    reference = SV.create("NoteGroupReference");
    reference.setTarget(group);
    SV.getMainEditor().getCurrentTrack().addGroupReference(reference);
  }
  return reference;
}

function matchTempo(project, bpm) {
  var timeAxis = project.getTimeAxis();
  if (timeAxis.getTempoMarkAt(0).bpm !== bpm) {
    timeAxis.addTempoMark(0, bpm);
  }
}

function applyPart(part) {
  var project = SV.getProject();
  var reference = referenceFor(project, part.track);
  var group = reference.getTarget();
  var notes = notesOf(group);
  var edits = editsFor(notes.map(noteNow), wantedNotes(part, reference.getTimeOffset()));
  var everyLanguageTaken = true;
  edits.keep.forEach(function (kept) {
    everyLanguageTaken = writeNote(notes[kept.index], kept.want) && everyLanguageTaken;
  });
  edits.remove.forEach(function (index) {
    group.removeNote(index);
  });
  edits.add.forEach(function (want) {
    var note = SV.create("Note");
    note.setTimeRange(want.onset, want.duration);
    note.setPitch(want.pitch);
    group.addNote(note);
    everyLanguageTaken = writeNote(note, want) && everyLanguageTaken;
  });
  matchTempo(project, part.tempoBpm);
  return {
    track: part.track,
    tempoBpm: part.tempoBpm,
    language: part.language,
    added: edits.add.length,
    changed: edits.keep.filter(function (kept) { return kept.changed; }).length,
    removed: edits.remove.length,
    languageTaken: everyLanguageTaken
  };
}

function broughtIn(summary) {
  var language = summary.languageTaken
    ? "Each note sings in " + summary.language + "."
    : "Synthesizer V would not take “" + summary.language +
      "” from a script: set the group's language in the Voice Panel.";
  return "Brought in SAW's " + summary.track + ": " +
    counted(summary.added, "note") + " added, " + summary.changed + " changed, " +
    summary.removed + " taken out. The tempo is now " + summary.tempoBpm + " BPM, as in SAW. " +
    language;
}

function follow(lastText) {
  SV.setTimeout(FOLLOW_EVERY_MS, function () {
    var text = SV.getHostClipboard();
    var part = text === lastText ? null : partIn(text);
    if (part) {
      SV.getProject().newUndoRecord();
      applyPart(part);
    }
    follow(part ? text : lastText);
  });
}

function partText(track, tempoBpm, timeOffset, notes) {
  return PART_FOR_SAW + "\n" + JSON.stringify({
    version: PART_VERSION,
    blicksPerQuarter: SV.QUARTER,
    track: track,
    tempoBpm: tempoBpm,
    notes: notes.map(function (note) {
      return {
        pitch: note.pitch,
        onsetBlicks: note.onset + timeOffset,
        durationBlicks: note.duration,
        lyric: note.lyrics,
        language: note.language
      };
    })
  });
}

function partOut(reference) {
  var group = reference.getTarget();
  return partText(
    group.getScriptData(SAW_TRACK_KEY) || group.getName(),
    SV.getProject().getTimeAxis().getTempoMarkAt(0).bpm,
    reference.getTimeOffset(),
    notesOf(group).map(noteNow)
  );
}

function sendBack() {
  var reference = SV.getMainEditor().getCurrentGroup();
  var group = reference.getTarget();
  var asked = "There is no SAW part on the clipboard. Copy the open group, “" +
    group.getName() + "”, for SAW?";
  if (SV.showOkCancelBox(TITLE, asked)) {
    SV.setHostClipboard(partOut(reference));
    SV.showMessageBox(TITLE, "Copied " + counted(group.getNumNotes(), "note") + " of “" +
      group.getName() + "” for SAW. Paste them into SAW's chat.");
  }
  SV.finish();
}

function main() {
  var text = SV.getHostClipboard();
  var part = partIn(text);
  if (!part) {
    sendBack();
    return;
  }
  if (SV.showOkCancelBox(TITLE, broughtIn(applyPart(part)) + FOLLOW_OFFER)) {
    follow(text);
    return;
  }
  SV.finish();
}
