import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";

import OVERRIDDEN from "./overrides.json";
import type { LicenceFile, Registry, ShippedItem } from "./thirdPartyNotices";

export interface CargoPackage {
  readonly id: string;
  readonly name: string;
  readonly version: string;
  readonly license: string | null;
  readonly license_file: string | null;
  readonly repository: string | null;
  readonly source: string | null;
  readonly manifest_path: string;
  readonly targets: readonly { readonly kind: readonly string[] }[];
}

export interface CargoMetadata {
  readonly packages: readonly CargoPackage[];
  readonly resolve: {
    readonly nodes: readonly { readonly id: string; readonly deps: readonly { readonly pkg: string; readonly dep_kinds: readonly { readonly kind: string | null }[] }[] }[];
  };
}

export interface Lockfile {
  readonly packages: Readonly<Record<string, { readonly version?: string; readonly license?: string; readonly dev?: boolean; readonly optional?: boolean }>>;
}

export interface Found {
  readonly name: string;
  readonly version: string;
  readonly licence: string;
  readonly repository: string | null;
  readonly folder: string;
  readonly licenceFile: string | null;
}

export const APP_PACKAGE = "saw";
const MAC = "aarch64-apple-darwin";

const isProcMacro = (crate: CargoPackage) => crate.targets.some((target) => target.kind.includes("proc-macro"));

export function cratesLinkedInto(app: string, metadata: CargoMetadata): Found[] {
  const byId = new Map(metadata.packages.map((crate) => [crate.id, crate]));
  const depsOf = new Map(metadata.resolve.nodes.map((node) => [node.id, node.deps]));
  const root = metadata.packages.find((crate) => crate.name === app && crate.source === null);
  if (root === undefined) throw new Error(`cargo metadata has no package ${app}`);
  const linked = new Set<string>();
  const toVisit = [root.id];
  for (let id = toVisit.pop(); id !== undefined; id = toVisit.pop()) {
    if (linked.has(id)) continue;
    linked.add(id);
    const normal = (depsOf.get(id) ?? []).filter((dep) => dep.dep_kinds.some((kind) => kind.kind === null)).map((dep) => byId.get(dep.pkg));
    toVisit.push(...normal.filter((crate): crate is CargoPackage => crate !== undefined && !isProcMacro(crate)).map((crate) => crate.id));
  }
  return [...linked]
    .map((id) => byId.get(id))
    .filter((crate): crate is CargoPackage => crate !== undefined && crate.source !== null)
    .map((crate) => ({
      name: crate.name,
      version: crate.version,
      licence: crate.license ?? "",
      repository: crate.repository,
      folder: dirname(crate.manifest_path),
      licenceFile: crate.license_file === null ? null : join(dirname(crate.manifest_path), crate.license_file),
    }));
}

const nameInLockfile = (path: string) => path.slice(path.lastIndexOf("node_modules/") + "node_modules/".length);

export function packagesBundledFrom(lockfile: Lockfile, root: string, installed: (folder: string) => boolean): Found[] {
  return Object.entries(lockfile.packages)
    .filter(([path, entry]) => path !== "" && entry.dev !== true)
    .filter(([path, entry]) => entry.optional !== true || installed(join(root, path)))
    .map(([path, entry]) => ({
      name: nameInLockfile(path),
      version: entry.version ?? "",
      licence: entry.license ?? "",
      repository: null,
      folder: join(root, path),
      licenceFile: null,
    }));
}

const LICENCE_FILE_NAME = /^(licen[cs]e|copying|copyright|unlicense|notice)/i;

export const OVERRIDES: Readonly<Record<Registry, Readonly<Record<string, readonly string[]>>>> = OVERRIDDEN;

const OVERRIDE_TEXTS = join(__dirname, "overrides");

function licenceFilesIn(registry: Registry, found: Found): LicenceFile[] {
  const own = readdirSync(found.folder, { withFileTypes: true })
    .filter((entry) => entry.isFile() && LICENCE_FILE_NAME.test(entry.name))
    .map((entry) => join(found.folder, entry.name));
  const named = found.licenceFile !== null && existsSync(found.licenceFile) ? [found.licenceFile] : [];
  const extra = (OVERRIDES[registry][found.name] ?? []).map((name) => join(OVERRIDE_TEXTS, name));
  const read = (writtenBySaw: boolean) => (path: string) => ({ name: basename(path), text: readFileSync(path, "utf8"), writtenBySaw });
  return [...[...new Set([...own, ...named])].map(read(false)), ...extra.map(read(true))];
}

const asItem = (registry: Registry) => (found: Found): ShippedItem => ({
  registry,
  name: found.name,
  version: found.version,
  licence: found.licence,
  repository: found.repository,
  files: licenceFilesIn(registry, found),
});

export function shippedItems(repo: string): ShippedItem[] {
  const metadata = JSON.parse(
    execFileSync("cargo", ["metadata", "--offline", "--format-version", "1", "--filter-platform", MAC], { cwd: repo, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 }),
  ) as CargoMetadata;
  const lockfile = JSON.parse(readFileSync(join(repo, "package-lock.json"), "utf8")) as Lockfile;
  return [
    ...cratesLinkedInto(APP_PACKAGE, metadata).map(asItem("crates.io")),
    ...packagesBundledFrom(lockfile, repo, existsSync).map(asItem("npm")),
  ];
}
