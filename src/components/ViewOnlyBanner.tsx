import { useState } from "react";
import type { DbStatus } from "../lib/dbMode";

const BASE_COPY =
  "View-Only mode: the database file is syncing or locked. Changes cannot be saved right now.";

export function ViewOnlyBanner({
  status: _status,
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
        setNote("Retry did not restore writes. Still View-Only.");
      } else if (next && next.mode === "unreadable") {
        setNote("Retry failed — the database file is still unreadable.");
      }
    } catch {
      setNote("Retry failed — the database is still not writable.");
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="view-only-banner" role="status" aria-live="polite">
      <p className="view-only-banner-text">{note || BASE_COPY}</p>
      <button
        type="button"
        className="dos-btn view-only-retry"
        onClick={() => void retry()}
        disabled={busy}
      >
        {busy ? "Retrying…" : "Retry"}
      </button>
    </div>
  );
}
