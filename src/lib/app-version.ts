import { getVersion } from "@tauri-apps/api/app";
import { getContext, setContext } from "svelte";

type VersionGetter = () => string | null;

const appVersion = Symbol("app version");

export async function readAppVersion(): Promise<string | null> {
  try {
    return (await getVersion()) || null;
  } catch {
    return null;
  }
}

export function setAppVersionContext(version: VersionGetter): void {
  setContext(appVersion, version);
}

export function getAppVersionContext(): VersionGetter {
  return getContext<VersionGetter | undefined>(appVersion) ?? (() => null);
}
