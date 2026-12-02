export const SET_A_KEY_FIRST = "Set a key first";

export function KeySnapSwitch({ on, hasKey, onSet }: { on: boolean; hasKey: boolean; onSet: (on: boolean) => void }) {
  return (
    <>
      <button
        type="button"
        className="quiet toolbar-switch"
        aria-pressed={on}
        disabled={!hasKey}
        title={hasKey ? "A hum's notes go to the nearest note in the project's key" : SET_A_KEY_FIRST}
        onClick={() => onSet(!on)}
      >
        Snap to key
      </button>
      {!hasKey && (
        <p className="muted" style={{ margin: 0 }}>
          {SET_A_KEY_FIRST}
        </p>
      )}
    </>
  );
}
