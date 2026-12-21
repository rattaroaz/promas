import { describe, expect, it, vi } from "vitest";
import { render, screen, userEvent } from "../test/render";
import { ViewOnlyBanner } from "./ViewOnlyBanner";

describe("ViewOnlyBanner", () => {
  it("explains view-only mode and retries", async () => {
    const onRetry = vi.fn().mockResolvedValue({
      mode: "read-write",
      dbPath: "C:\\promas.db",
      reason: "",
    });
    render(
      <ViewOnlyBanner
        status={{
          mode: "read-only",
          dbPath: "C:\\promas.db",
          reason: "The database file is read-only.",
        }}
        onRetry={onRetry}
      />
    );
    expect(screen.getByRole("status")).toHaveTextContent(/View-Only mode/i);
    expect(screen.getByRole("status")).toHaveTextContent(/cannot be saved/i);
    expect(screen.getByRole("status").textContent).not.toMatch(/read-only.*read-only/i);
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("updates the banner text in place when retry stays read-only", async () => {
    const onRetry = vi.fn().mockResolvedValue({
      mode: "read-only",
      dbPath: "C:\\promas.db",
      reason: "still locked",
    });
    render(
      <ViewOnlyBanner
        status={{ mode: "read-only", dbPath: "C:\\promas.db", reason: "locked" }}
        onRetry={onRetry}
      />
    );
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(
      await screen.findByText(/Retry did not restore writes/i)
    ).toBeInTheDocument();
    expect(screen.queryByText(/Still View-Only. The database is not writable yet./i)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(screen.getAllByText(/Retry did not restore writes/i)).toHaveLength(1);
  });

  it("shows a blocked-write notice in the same banner", () => {
    render(
      <ViewOnlyBanner
        status={{ mode: "read-only", dbPath: "C:\\promas.db", reason: "" }}
        notice="Changes cannot be saved in View-Only mode. Click Retry once syncing finishes."
        onRetry={vi.fn()}
      />
    );
    expect(screen.getByRole("status")).toHaveTextContent(
      /Changes cannot be saved in View-Only mode/i
    );
    expect(document.querySelector(".view-only-toast")).toBeNull();
  });

  it("shows a retry error without adding a second banner", async () => {
    const onRetry = vi.fn().mockRejectedValue(new Error("network"));
    render(
      <ViewOnlyBanner
        status={{ mode: "read-only", dbPath: "C:\\promas.db", reason: "" }}
        onRetry={onRetry}
      />
    );
    await userEvent.click(screen.getByRole("button", { name: "Retry" }));
    expect(await screen.findByText(/Retry failed/i)).toBeInTheDocument();
    expect(screen.getAllByRole("status")).toHaveLength(1);
  });
});
