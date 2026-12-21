import { useState } from "react";
import type { DbStatus } from "../lib/dbMode";

export const VIEW_ONLY_BANNER_COPY =
  "View-Only mode: the database file is syncing or locked. Changes cannot be saved right now.";

export const VIEW_ONLY_BLOCKED_COPY =
  "Changes cannot be saved in View-Only mode. Click Retry once syncing finishes.";

export function ViewOnlyBanner({
  status: _status,
  notice = "",
  onRetry,
}: {
  status: DbStatus;
  notice?: string;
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

  const text = notice || note || VIEW_ONLY_BANNER_COPY;

  return (
    <div className="view-only-banner" role="status" aria-live="polite">
      <p className="view-only-banner-text">{text}</p>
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
