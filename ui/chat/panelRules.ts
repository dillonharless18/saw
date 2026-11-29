export interface PanelState {
  answering: boolean;
  confirmingClear: boolean;
  conversationLength: number;
  keyReady: boolean;
}

export const canClear = ({ answering, confirmingClear, conversationLength }: PanelState) =>
  !answering && !confirmingClear && conversationLength > 0;

export const showsEmptyHint = ({ answering, conversationLength, keyReady }: PanelState) =>
  conversationLength === 0 && !answering && keyReady;
