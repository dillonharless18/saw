export const carriesFiles = (data: DataTransfer | null | undefined): data is DataTransfer => (data?.types ?? []).includes("Files");

export const carriesText = (data: DataTransfer) => data.types.includes("text/plain");

export function keepDroppedFilesFromOpening(target: Window): () => void {
  const refuse = (event: DragEvent) => {
    if (carriesFiles(event.dataTransfer)) event.preventDefault();
  };
  target.addEventListener("dragover", refuse);
  target.addEventListener("drop", refuse);
  return () => {
    target.removeEventListener("dragover", refuse);
    target.removeEventListener("drop", refuse);
  };
}
