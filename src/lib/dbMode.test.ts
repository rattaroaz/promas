import { describe, expect, it, beforeEach } from "vitest";
import {
  guardWriteCommand,
  isDbStatus,
  isWriteControl,
  isWriteCommand,
  getCachedDbStatus,
  resetDbStatusForTests,
  setCachedDbStatus,
  VIEW_ONLY_WRITE_ERROR,
  writeGuardMessage,
  filterViewOnlyStatusKeys,
  viewOnlyMessage,
} from "./dbMode";

describe("dbMode write guard", () => {
  beforeEach(() => {
    resetDbStatusForTests();
  });

  it("accepts a well-formed status object", () => {
    expect(
      isDbStatus({ mode: "read-only", dbPath: "C:\\promas.db", reason: "syncing" })
    ).toBe(true);
    expect(isDbStatus({ mode: "broken" })).toBe(false);
    expect(isDbStatus(undefined)).toBe(false);
  });

  it("blocks mutating commands in view-only mode", () => {
    setCachedDbStatus({
      mode: "read-only",
      dbPath: "C:\\promas.db",
      reason: "locked",
    });
    expect(() => guardWriteCommand("save_invoice")).toThrow(VIEW_ONLY_WRITE_ERROR);
    expect(() => guardWriteCommand("list_invoices")).not.toThrow();
  });

  it("recognizes save buttons and leaves Retry alone", () => {
    const save = document.createElement("button");
    save.textContent = "Ctrl-S Save";
    const retry = document.createElement("button");
    retry.textContent = "Retry";
    document.body.append(save, retry);
    expect(isWriteControl(save)).toBe(true);
    expect(isWriteControl(retry)).toBe(false);
    expect(isWriteControl(null)).toBe(false);
    save.remove();
    retry.remove();
  });

  it("blocks writes when the database is unreadable and allows read-write", () => {
    setCachedDbStatus({
      mode: "unreadable",
      dbPath: "C:\\missing.db",
      reason: "missing",
    });
    expect(() => guardWriteCommand("delete_company")).toThrow(/cannot be read/i);
    setCachedDbStatus({
      mode: "read-write",
      dbPath: "C:\\promas.db",
      reason: "",
    });
    expect(() => guardWriteCommand("save_company")).not.toThrow();
    expect(getCachedDbStatus().mode).toBe("read-write");
    expect(isWriteCommand("list_companies")).toBe(false);
    expect(writeGuardMessage("read-write")).toBeNull();
  });

  it("hides write status keys and Ins=Add hints in view-only mode", () => {
    setCachedDbStatus({
      mode: "read-only",
      dbPath: "C:\\promas.db",
      reason: "locked",
    });
    expect(
      filterViewOnlyStatusKeys([
        { key: "Esc" },
        { key: "Ins" },
        { key: "Del" },
        { key: "Ctrl-S" },
      ]).map((k) => k.key)
    ).toEqual(["Esc"]);
    expect(viewOnlyMessage("Enter=Select  Ins=Add  Esc=Back")).toBe(
      "Enter=Select Esc=Back"
    );
  });
});
