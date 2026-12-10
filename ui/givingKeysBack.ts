const isPointerClick = (event: React.MouseEvent) => event.detail > 0;

export const clickGivingKeysBack = (action: () => void) => (event: React.MouseEvent<HTMLButtonElement>) => {
  if (isPointerClick(event)) event.currentTarget.blur();
  action();
};

export const choiceGivingKeysBack = (action: (chosen: string) => void) => (event: React.ChangeEvent<HTMLSelectElement>) => {
  event.target.blur();
  action(event.target.value);
};
