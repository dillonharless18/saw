export interface LiveDragSends<Value> {
  live(value: Value): Promise<void>;
  end(): Promise<void>;
}

export interface LiveDrag<Value> {
  live(value: Value): Promise<void>;
  end(): Promise<void>;
}

export function liveDrag<Value>(sends: LiveDragSends<Value>): LiveDrag<Value> {
  let inOrder: Promise<void> = Promise.resolve();
  let latest: { value: Value } | null = null;
  let liveOnItsWay: Promise<void> | null = null;

  const after = (send: () => Promise<void>) => (inOrder = inOrder.then(send));

  const sendTheLatest = async () => {
    const wanted = latest;
    latest = null;
    liveOnItsWay = null;
    if (wanted) await sends.live(wanted.value);
  };

  return {
    live(value) {
      latest = { value };
      liveOnItsWay ??= after(sendTheLatest);
      return liveOnItsWay;
    },
    end() {
      return after(sends.end);
    },
  };
}
