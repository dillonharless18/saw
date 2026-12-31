import { inTextOrder } from "../../model/wordStress/inWordOrder";
import { acceptedChoices, type AcceptedLicence } from "./licenceChoice";
import { licenceOfText, licencesInText } from "./licenceText";

export type Registry = "crates.io" | "npm";

export interface LicenceFile {
  readonly name: string;
  readonly text: string;
  readonly writtenBySaw: boolean;
}

export interface ShippedItem {
  readonly registry: Registry;
  readonly name: string;
  readonly version: string;
  readonly licence: string;
  readonly repository: string | null;
  readonly files: readonly LicenceFile[];
}

export interface ThirdPartyNotice {
  readonly registry: Registry;
  readonly name: string;
  readonly version: string;
  readonly licence: string;
  readonly source: string | null;
  readonly note: string | null;
  readonly texts: readonly string[];
}

export interface Unshippable {
  readonly name: string;
  readonly version: string;
  readonly why: string;
}

const isNoticeFile = (file: LicenceFile) => /^notice/i.test(file.name);

const byFileName = (a: LicenceFile, b: LicenceFile) => inTextOrder(a.name, b.name);

function fileOf(licence: AcceptedLicence, files: readonly LicenceFile[]): LicenceFile | null {
  const texts = [...files].sort(byFileName).filter((file) => !isNoticeFile(file));
  const alone = texts.find((file) => licenceOfText(file.text) === licence);
  const withOthers = texts.find((file) => licencesInText(file.text).includes(licence));
  return alone ?? withOthers ?? null;
}

const repositoryPage = (repository: string | null) => (repository === null || repository === "" ? null : repository.replace(/\.git$/, ""));

const noteOf = ({ name, version }: ShippedItem, carried: readonly LicenceFile[]) =>
  carried.some((file) => file.writtenBySaw)
    ? `${name} ${version} ships no licence file of its own. This text is the licence its upstream repository gives, with the copyright line read there, written out by SAW.`
    : null;

const registryPage = ({ registry, name, version }: Pick<ShippedItem, "registry" | "name" | "version">) =>
  registry === "crates.io" ? `https://crates.io/crates/${name}/${version}` : `https://www.npmjs.com/package/${name}/v/${version}`;

function sourceOf(item: ShippedItem, choice: readonly AcceptedLicence[]): string | null {
  if (!choice.includes("MPL-2.0")) return null;
  const where = [registryPage(item), repositoryPage(item.repository)].filter((place): place is string => place !== null);
  return `The source of ${item.name} ${item.version}, under the Mozilla Public License 2.0, is at ${where.join(" and ")}. SAW uses it unchanged.`;
}

function readableChoices(licence: string) {
  try {
    return acceptedChoices(licence);
  } catch {
    return null;
  }
}

export function noticeFor(item: ShippedItem): ThirdPartyNotice | Unshippable {
  const { name, version, licence } = item;
  const choices = readableChoices(licence);
  if (choices === null) return { name, version, why: `its licence, ${licence}, cannot be read as a licence expression` };
  if (choices.length === 0) return { name, version, why: `its licence, ${licence}, is not one the licence audit accepted` };
  const carried = choices
    .map((choice) => ({ choice, files: choice.map((one) => fileOf(one, item.files)) }))
    .find(({ files }) => files.every((file) => file !== null));
  if (carried === undefined) return { name, version, why: `no text of ${choices.map((choice) => choice.join(" AND ")).join(" or ")} was found in its files` };
  const notices = item.files.filter(isNoticeFile).map((file) => file.text);
  const carriedFiles = carried.files.filter((file): file is LicenceFile => file !== null);
  return {
    registry: item.registry,
    name,
    version,
    licence: carried.choice.join(" AND "),
    source: sourceOf(item, carried.choice),
    note: noteOf(item, carriedFiles),
    texts: [...carriedFiles.map((file) => file.text), ...notices],
  };
}

export const isUnshippable = (made: ThirdPartyNotice | Unshippable): made is Unshippable => "why" in made;

export interface NoticesFile {
  readonly texts: readonly string[];
  readonly notices: readonly (Omit<ThirdPartyNotice, "texts"> & { readonly texts: readonly number[] })[];
}

const inOrder = (notices: readonly ThirdPartyNotice[]) =>
  [...notices].sort((a, b) => inTextOrder(a.registry, b.registry) || inTextOrder(a.name, b.name) || inTextOrder(a.version, b.version));

export function noticesFile(notices: readonly ThirdPartyNotice[]): NoticesFile {
  const ordered = inOrder(notices);
  const texts = [...new Set(ordered.flatMap((notice) => notice.texts))];
  return { texts, notices: ordered.map((notice) => ({ ...notice, texts: notice.texts.map((text) => texts.indexOf(text)) })) };
}

export function noticesRead(file: NoticesFile): ThirdPartyNotice[] {
  return file.notices.map((notice) => ({ ...notice, texts: notice.texts.map((at) => file.texts[at] ?? "") }));
}

const FENCE = "~~~~~~~~";

const itemRow = ({ registry, name, version, licence }: ThirdPartyNotice) => `| ${name} | ${version} | ${registry} | ${licence} |`;

export interface CarriedNotice {
  readonly name: string;
  readonly text: string;
}

export function noticesDocument(notices: readonly ThirdPartyNotice[], alsoCarried: readonly CarriedNotice[]): string {
  const ordered = inOrder(notices);
  const file = noticesFile(ordered);
  const carriedBy = (at: number) =>
    ordered.filter((notice) => notice.texts.includes(file.texts[at] ?? "")).map(({ name, version }) => `${name} ${version}`);
  const sources = ordered.flatMap((notice) => (notice.source === null ? [] : [`- ${notice.source}`]));
  const notes = ordered.flatMap((notice) => (notice.note === null ? [] : [`- ${notice.note}`]));
  return [
    "# Third-party notices",
    "",
    "SAW includes the open-source crates and packages below. Each is listed with the licence SAW takes it under, then each licence text with the items it covers. The data and material SAW ships with a notice of its own come last.",
    "This file is written from what SAW ships: `UPDATE_NOTICES=1 npx vitest run ui/about/thirdParty` writes it again, and the tests fail while it is out of date.",
    "",
    "| Name | Version | From | Licence |",
    "| --- | --- | --- | --- |",
    ...ordered.map(itemRow),
    "",
    "## Where the source is",
    "",
    ...sources,
    "",
    "## Texts written out by SAW",
    "",
    ...notes,
    "",
    "## Licence texts",
    ...file.texts.flatMap((text, at) => ["", `### Text ${at + 1}`, "", `For ${carriedBy(at).join(", ")}.`, "", FENCE, text.trimEnd(), FENCE]),
    "",
    "## Data and material SAW ships",
    ...alsoCarried.flatMap(({ name, text }) => ["", `### ${name}`, "", FENCE, text.trimEnd(), FENCE]),
    "",
  ].join("\n");
}
