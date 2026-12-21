import { useState } from "react";
import type { DbStatus } from "../lib/dbMode";

export function ViewOnlyBanner({
  status,
  onRetry,
}: {
  status: DbStatus;
  onRetry: () => Promise<DbStatus | void>;
}) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");

  async function retry() {
    if (busy) return;
    setBusy(true);
    setNote("");
    try {
      const next = await onRetry();
      if (next && next.mode === "read-only") {
        setNote("Still View-Only. The database is not writable yet.");
      } else if (next && next.mode === "unreadable") {
        setNote(next.reason || "The database still cannot be read.");
      }
    } catch (e) {
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="view-only-banner" role="status" aria-live="polite">
      <p className="view-only-banner-text">
        View-Only: the database is read-only
        {status.reason ? ` — ${status.reason}` : " (it may be syncing or locked)."}{" "}
        Changes cannot be saved right now.
      </p>
      <button
        type="button"
        className="dos-btn view-only-retry"
        onClick={() => void retry()}
        disabled={busy}
      >
        {busy ? "Retrying…" : "Retry"}
      </button>
      {note ? <p className="view-only-banner-note">{note}</p> : null}
    </div>
  );
}
