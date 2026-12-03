import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";

import type { Bridge } from "../bridge";
import { SILENCE_ENDS_DICTATION_MS, dictatingAt, draftOf, heardInto, noticeFor, type Dictating } from "./dictation";

interface DictationOptions {
  bridge: Bridge;
  draft: string;
  setDraft(draft: string): void;
  inputRef: RefObject<HTMLTextAreaElement | HTMLInputElement | null>;
}

export interface DictationControls {
  listening: boolean;
  notice: string | null;
  toggle(): void;
  stop(): void;
}

export function useDictation({ bridge, draft, setDraft, inputRef }: DictationOptions): DictationControls {
  const [listening, setListening] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const live = useRef<Dictating | null>(null);
  const attempt = useRef(0);
  const latestDraft = useRef(draft);
  latestDraft.current = draft;
  const cursorAfterWords = useRef<number | null>(null);
  const silence = useRef<ReturnType<typeof setTimeout> | null>(null);
  const writeDraft = useRef(setDraft);
  writeDraft.current = setDraft;

  function quietTimer() {
    if (silence.current !== null) clearTimeout(silence.current);
    silence.current = null;
  }

  function listenForSilence() {
    quietTimer();
    silence.current = setTimeout(stop, SILENCE_ENDS_DICTATION_MS);
  }

  function endHere(): boolean {
    attempt.current += 1;
    quietTimer();
    const wasListening = live.current !== null;
    live.current = null;
    setListening(false);
    return wasListening;
  }

  function stop() {
    if (endHere()) void bridge.stopDictation();
  }

  async function start() {
    setNotice(null);
    const box = inputRef.current;
    const cursor = box?.selectionStart ?? latestDraft.current.length;
    box?.focus();
    const thisAttempt = ++attempt.current;
    const answer = await bridge.startDictation();
    if (thisAttempt !== attempt.current) {
      if (answer === "listening") void bridge.stopDictation();
      return;
    }
    if (answer !== "listening") {
      setNotice(noticeFor(answer));
      return;
    }
    live.current = dictatingAt(latestDraft.current, cursor);
    setListening(true);
    listenForSilence();
  }

  function toggle() {
    if (live.current) stop();
    else void start();
  }

  function heard(words: string) {
    if (!live.current) return;
    live.current = heardInto(live.current, words);
    const { draft: withWords, cursor } = draftOf(live.current);
    cursorAfterWords.current = cursor;
    writeDraft.current(withWords);
    listenForSilence();
  }

  const handlers = useRef({ heard, stop, endHere, toggle });
  handlers.current = { heard, stop, endHere, toggle };

  useEffect(
    function listenToTheRecogniser() {
      const unheard = bridge.onDictationHeard((words) => handlers.current.heard(words));
      const unended = bridge.onDictationEnded((why) => {
        if (handlers.current.endHere()) setNotice(noticeFor(why));
      });
      return () => {
        unheard();
        unended();
        handlers.current.stop();
      };
    },
    [bridge],
  );

  useLayoutEffect(
    function putTheCursorAfterTheWords() {
      const cursor = cursorAfterWords.current;
      const box = inputRef.current;
      if (cursor === null || !box) return;
      cursorAfterWords.current = null;
      box.setSelectionRange(cursor, cursor);
    },
    [draft, inputRef],
  );

  return { listening, notice, toggle: () => handlers.current.toggle(), stop: () => handlers.current.stop() };
}
