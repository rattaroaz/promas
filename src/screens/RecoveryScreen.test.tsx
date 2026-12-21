import { beforeEach, describe, expect, it, vi } from "vitest";
import { render, screen, userEvent } from "../test/render";
import { RecoveryScreen, reasonWithoutDbPath } from "./RecoveryScreen";

const retryDbOpen = vi.fn();
const getDbStatus = vi.fn();
const setDbLocation = vi.fn();
const open = vi.fn();

vi.mock("../api", () => ({
  api: {
    retryDbOpen: (...args: unknown[]) => retryDbOpen(...args),
    getDbStatus: (...args: unknown[]) => getDbStatus(...args),
    setDbLocation: (...args: unknown[]) => setDbLocation(...args),
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => open(...args),
}));

describe("RecoveryScreen", () => {
  beforeEach(() => {
    retryDbOpen.mockReset();
    getDbStatus.mockReset();
    setDbLocation.mockReset();
    open.mockReset();
  });

  it("shows the path and recovery actions", () => {
    render(
      <RecoveryScreen
        status={{
          mode: "unreadable",
          dbPath: "C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db",
          reason: "The database file is missing or cannot be created.",
        }}
        onStatus={() => undefined}
      />
    );
    expect(screen.getByRole("main")).toHaveTextContent(/Cannot open the database/i);
    expect(
      screen.getByText("C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db")
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Retry" })).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "Change Database" })
    ).toBeInTheDocument();
  });

  it("shows the database path only in the Database file box", () => {
    const path = "C:\\Users\\dkskm\\Dropbox\\dksk\\promas.db";
    render(
      <RecoveryScreen
        status={{
          mode: "unreadable",
          dbPath: path,
          reason: `The database file is missing or cannot be created: ${path}.`,
        }}
        onStatus={() => undefined}
      />
    );
    expect(screen.getByText(path)).toBeInTheDocument();
    expect(screen.getByText(path).closest(".db-recovery-path-value")).not.toBeNull();
    expect(document.querySelector(".db-recovery-reason")).toHaveTextContent(
      "The database file is missing or cannot be created"
    );
    expect(document.querySelector(".db-recovery-reason")).not.toHaveTextContent(path);
    expect(reasonWithoutDbPath(`missing: ${path}.`, path)).toBe("missing");
  });

  it("changes the database after the picker returns a file", async () => {
    const onStatus = vi.fn();
    open.mockResolvedValue("D:\\data\\promas.db");
    setDbLocation.mockResolvedValue({ path: "D:\\data\\promas.db", created: false });
    getDbStatus.mockResolvedValue({
      mode: "read-write",
      dbPath: "D:\\data\\promas.db",
      reason: "",
    });
    render(
      <RecoveryScreen
        status={{ mode: "unreadable", dbPath: "C:\\missing.db", reason: "missing" }}
        onStatus={onStatus}
      />
    );
    await userEvent.click(screen.getByRole("button", { name: "Change Database" }));
    expect(setDbLocation).toHaveBeenCalledWith("D:\\data\\promas.db");
    expect(onStatus).toHaveBeenCalledWith({
      mode: "read-write",
      dbPath: "D:\\data\\promas.db",
      reason: "",
    });
  });

  it("shows retry errors in plain language", async () => {
    retryDbOpen.mockRejectedValue(new Error("still locked"));
    render(
      <RecoveryScreen
        status={{ mode: "unreadable", dbPath: "C:\\missing.db", reason: "missing" }}
        onStatus={() => undefined}
      />
    );
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText(/Retry failed/i)).toBeInTheDocument();
  });

  it("retries and reports a still-unreadable database", async () => {
    const onStatus = vi.fn();
    retryDbOpen.mockResolvedValue({
      mode: "unreadable",
      dbPath: "C:\\missing.db",
      reason: "still missing",
    });
    render(
      <RecoveryScreen
        status={{ mode: "unreadable", dbPath: "C:\\missing.db", reason: "missing" }}
        onStatus={onStatus}
      />
    );
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(onStatus).toHaveBeenCalled();
    expect(
      await screen.findByText("Retry failed — the database file is still unreadable.")
    ).toBeInTheDocument();
    expect(screen.queryByText("still missing")).not.toBeInTheDocument();
  });
});
