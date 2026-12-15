const carriesFiles = (event: DragEvent) => (event.dataTransfer?.types ?? []).includes("Files");

export function keepDroppedFilesFromOpening(target: Window): () => void {
  const refuse = (event: DragEvent) => {
    if (carriesFiles(event)) event.preventDefault();
  };
  target.addEventListener("dragover", refuse);
  target.addEventListener("drop", refuse);
  return () => {
    target.removeEventListener("dragover", refuse);
    target.removeEventListener("drop", refuse);
  };
}
