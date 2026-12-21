import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { api } from "../api";
import type { DbStatus } from "../lib/dbMode";
import { APP_NAME, APP_VERSION } from "../lib/constants";

export function reasonWithoutDbPath(reason: string, dbPath: string): string {
  if (!reason) return "";
  if (!dbPath) return reason;
  let text = reason;
  const escaped = dbPath.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  text = text.replace(new RegExp(`[:\\s]*${escaped}\\.?\\s*$`), "");
  text = text.split(dbPath).join("");
  return text.replace(/[:\s]+$/g, "").trim();
}

export function RecoveryScreen({
  status,
  onStatus,
}: {
  status: DbStatus;
  onStatus: (next: DbStatus) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [note, setNote] = useState("");

  async function retry() {
    if (busy) return;
    setBusy(true);
    setNote("");
    try {
      const next = await api.retryDbOpen();
      onStatus(next);
      if (next.mode === "unreadable") {
        setNote("Retry failed — the database file is still unreadable.");
      }
    } catch {
      setNote("Retry failed — the database file is still unreadable.");
    } finally {
      setBusy(false);
    }
  }

  async function changeDatabase() {
    if (busy) return;
    setNote("");
    try {
      const selected = await open({
        multiple: false,
        title: "Choose a PROMAS database file",
        filters: [{ name: "SQLite Database", extensions: ["db", "sqlite"] }],
      });
      if (!selected || Array.isArray(selected)) return;
      setBusy(true);
      await api.setDbLocation(selected);
      const next = await api.getDbStatus();
      onStatus(next);
      if (next.mode === "unreadable") {
        setNote("That file could not be opened. The database is still unreadable.");
      }
    } catch (e) {
      setNote(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="db-recovery" role="main">
      <div className="db-recovery-card">
        <h1 className="db-recovery-title">Cannot open the database</h1>
        <p className="db-recovery-copy">
          {APP_NAME} {APP_VERSION} could not read the database file. The file
          may be missing, damaged, or blocked by permissions. You can retry, or
          point Promas at a different database.
        </p>
        {reasonWithoutDbPath(status.reason, status.dbPath) ? (
          <p className="db-recovery-reason">
            {reasonWithoutDbPath(status.reason, status.dbPath)}
          </p>
        ) : null}
        <p className="db-recovery-path">
          <span className="db-recovery-path-label">Database file</span>
          <span className="db-recovery-path-value">{status.dbPath || "(unknown path)"}</span>
        </p>
        <div className="db-recovery-actions">
          <button
            type="button"
            className="dos-btn db-recovery-primary"
            onClick={() => void retry()}
            disabled={busy}
          >
            Retry
          </button>
          <button
            type="button"
            className="dos-btn"
            onClick={() => void changeDatabase()}
            disabled={busy}
          >
            Change Database
          </button>
        </div>
        {note ? <p className="db-recovery-note">{note}</p> : null}
      </div>
    </div>
  );
}
