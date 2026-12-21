export type DbMode = "read-write" | "read-only" | "unreadable";

export interface DbStatus {
  mode: DbMode;
  dbPath: string;
  reason: string;
}

export const VIEW_ONLY_WRITE_ERROR =
  "Promas is in View-Only mode because the database is read-only. Click Retry once syncing finishes to make changes.";

export const UNREADABLE_WRITE_ERROR =
  "Promas cannot change data because the database cannot be read. Use Retry or Change Database on the recovery screen.";

export const DEFAULT_DB_STATUS: DbStatus = {
  mode: "read-write",
  dbPath: "",
  reason: "",
};

const WRITE_COMMANDS = new Set([
  "save_sysdata",
  "save_company",
  "delete_company",
  "save_property",
  "save_employee",
  "delete_employee",
  "save_work_person",
  "delete_work_person",
  "save_job_description",
  "delete_job_description",
  "save_paint_supply_co",
  "delete_paint_supply_co",
  "save_unit_size",
  "delete_unit_size",
  "save_work_type",
  "delete_work_type",
  "save_invoice",
  "void_invoice",
  "save_cash_receipt",
  "delete_cash_receipt",
  "save_work_order",
  "void_work_order",
  "save_material",
  "delete_material",
  "save_estimate",
  "void_estimate",
  "save_form",
  "reindex_data_files",
  "import_dbf_folder",
  "import_database",
]);

let cached: DbStatus = { ...DEFAULT_DB_STATUS };
const listeners = new Set<() => void>();

export function getCachedDbStatus(): DbStatus {
  return cached;
}

export function setCachedDbStatus(status: DbStatus) {
  cached = status;
  listeners.forEach((listener) => listener());
}

export function subscribeDbStatus(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function resetDbStatusForTests() {
  cached = { ...DEFAULT_DB_STATUS };
  listeners.forEach((listener) => listener());
}

const WRITE_STATUS_KEYS = new Set([
  "Ins",
  "Del",
  "Delete",
  "Ctrl-S",
  "Cntr_S",
]);

export function isViewOnlyMode(): boolean {
  return cached.mode === "read-only";
}

export function filterViewOnlyStatusKeys<T extends { key: string }>(keys: T[]): T[] {
  if (!isViewOnlyMode()) return keys;
  return keys.filter((k) => !WRITE_STATUS_KEYS.has(k.key.trim()));
}

export function viewOnlyMessage(text: string): string {
  if (!isViewOnlyMode() || !text) return text;
  return text
    .replace(/\s*Ins=Add(?:\s+Proposal)?/gi, "")
    .replace(/\s*Delete=Void/gi, "")
    .replace(/\s*Ctrl-S=Save/gi, "")
    .replace(/\s{2,}/g, " ")
    .replace(/\s+—\s+$/g, "")
    .trim();
}

export function isDbStatus(value: unknown): value is DbStatus {
  if (!value || typeof value !== "object") return false;
  const row = value as Record<string, unknown>;
  return (
    (row.mode === "read-write" ||
      row.mode === "read-only" ||
      row.mode === "unreadable") &&
    typeof row.dbPath === "string" &&
    typeof row.reason === "string"
  );
}

export function writeGuardMessage(mode: DbMode): string | null {
  if (mode === "read-only") return VIEW_ONLY_WRITE_ERROR;
  if (mode === "unreadable") return UNREADABLE_WRITE_ERROR;
  return null;
}

export function guardWriteCommand(cmd: string): void {
  if (!WRITE_COMMANDS.has(cmd)) return;
  const message = writeGuardMessage(cached.mode);
  if (message) throw new Error(message);
}

export function isWriteCommand(cmd: string): boolean {
  return WRITE_COMMANDS.has(cmd);
}

const WRITE_LABEL =
  /\b(save|delete|void|import|reindex|remove|new invoice|new work order|new estimate|ins add|ctrl-s)\b/i;

const SAFE_LABEL =
  /\b(retry|change database|esc|back|print|export|backup|diagnostics|help|quit)\b/i;

/** True when a visible control would change the database. */
export function isWriteControl(el: Element | null): boolean {
  if (!(el instanceof HTMLElement)) return false;
  const node = el.closest("button, [role='button']");
  if (!(node instanceof HTMLElement)) return false;
  if (node.closest(".view-only-banner, .db-recovery, .dos-prompt, .dos-help")) {
    return false;
  }
  const label = `${node.getAttribute("aria-label") ?? ""} ${node.textContent ?? ""}`
    .replace(/\s+/g, " ")
    .trim();
  if (!label) return false;
  if (SAFE_LABEL.test(label) && !WRITE_LABEL.test(label)) return false;
  return WRITE_LABEL.test(label);
}
