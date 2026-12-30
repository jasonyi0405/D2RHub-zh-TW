import buildInfo from "../localization/buildInfo.json";

/** The revision of this edition, such as "r26". The author's version number does not change with it. */
export const CURRENT_REVISION = buildInfo.revision.replace(/^zh-TW-/, "");

// The author's build keeps its own version number under another key; the two must not mix.
const AVAILABLE_KEY = "d2rhub-zh-tw-available-revision";
const number = (revision: string | null) => Number(/^r(\d+)$/.exec(revision ?? "")?.[1] ?? 0);

export function rememberAvailableRevision(revision: string | null) {
  if (revision) localStorage.setItem(AVAILABLE_KEY, revision);
  else localStorage.removeItem(AVAILABLE_KEY);
}

/** False again once the remembered revision, or a later one, is installed. */
export function hasNewerRevision(): boolean {
  return number(localStorage.getItem(AVAILABLE_KEY)) > number(CURRENT_REVISION);
}
