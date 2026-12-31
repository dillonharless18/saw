import { SOURCES, type Source } from "../themes/sources";
import { noticesRead, type NoticesFile, type ThirdPartyNotice } from "./thirdParty/thirdPartyNotices";

export interface Notice {
  readonly name: string;
  readonly text: string;
}

export const SHIPPED_NOTICES: Readonly<Record<string, string>> = import.meta.glob<string>("../**/LICENSE", { query: "?raw", import: "default", eager: true });

const folderOf = (path: string) => path.split("/").at(-2) ?? path;

const inNameOrder = (notices: readonly Notice[]): Notice[] => [...notices].sort((a, b) => a.name.localeCompare(b.name));

export const noticesShown = (files: Readonly<Record<string, string>>): Notice[] => inNameOrder(Object.entries(files).map(([path, text]) => ({ name: folderOf(path), text })));

export const noticesCarried = (sources: readonly Pick<Source, "by" | "noticeToCarry">[]): Notice[] =>
  sources.flatMap(({ by, noticeToCarry }) => (noticeToCarry === null ? [] : [{ name: by, text: noticeToCarry }]));

export const NOTICES_SHIPPED: readonly Notice[] = inNameOrder([...noticesShown(SHIPPED_NOTICES), ...noticesCarried(SOURCES)]);

export const loadThirdPartyNotices = async (): Promise<ThirdPartyNotice[]> => noticesRead((await import("./thirdParty/notices.json")).default as NoticesFile);
