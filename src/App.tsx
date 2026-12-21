import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useFitToWidth } from "./dos/hooks";
import { MainMenu, MainAction } from "./screens/MainMenu";
import { Prompt } from "./dos/Shell";
import {
  QUIT_PROMPT,
  confirmAppQuit,
  subscribeQuitRequested,
} from "./lib/windowClose";
import { ProcessRouter } from "./screens/flow/ProcessRouter";
import { MaterialBrowse, MaterialSort } from "./screens/MaterialBrowse";
import { WagesReport } from "./screens/WagesReport";
import { ReportsScreen } from "./screens/ReportsScreen";
import { MiscScreen } from "./screens/MiscScreen";
import { SettingsScreen } from "./screens/SettingsScreen";
import { SubMenu } from "./screens/SubMenu";
import { UpdateDialog } from "./components/UpdateDialog";
import { PrintPreviewOverlay } from "./components/PrintPreviewOverlay";
import { closePrintPreview } from "./stores/printPreviewStore";
import {
  log,
  metrics,
  setCurrentScreen,
} from "./lib/observability";
import { APP_NAME, APP_VERSION } from "./lib/constants";
import { duplicateWorkerWarning } from "./lib/workerIds";
import { api } from "./api";
import {
  DEFAULT_DB_STATUS,
  getCachedDbStatus,
  isDbStatus,
  isWriteControl,
  setCachedDbStatus,
  subscribeDbStatus,
  type DbStatus,
} from "./lib/dbMode";
import { ViewOnlyBanner } from "./components/ViewOnlyBanner";
import { RecoveryScreen } from "./screens/RecoveryScreen";
import "./App.css";

/**
 * Original PROMAS menu tree (functionally identical):
 *
 *   Property Management System
 *    1 Estimate Process      → Company → Property → Proposal
 *    2 Work Order Process    → Company → Property → Orders
 *    3 Invoice Process       → Company → Property → Invoices
 *    4 Cash Receipts Process → Company → Ledger/Pay
 *    5 Material Process      → sub-menu
 *    6 Reports Menu          → sub-menu
 *    7 Miscellaneous         → Change System Date / Reindex / Form Management / Import Database / Workers / Job Descriptions
 *    8 Settings              → modern only (import/backup/db) — leave alone
 *    Quit (Y/N)
 */
type Screen =
  | { name: "main" }
  | { name: "estimate" }
  | { name: "workorder" }
  | { name: "invoice" }
  | { name: "cash" }
  | { name: "material" }
  | { name: "material-browse"; sort: MaterialSort }
  | { name: "wages" }
  | { name: "reports" }
  | { name: "misc" }
  | { name: "settings" };

export default function App() {
  const [screen, setScreen] = useState<Screen>({ name: "main" });
  const [quitAsk, setQuitAsk] = useState(false);
  const [workerWarning, setWorkerWarning] = useState("");
  const [dbStatus, setDbStatus] = useState<DbStatus>(DEFAULT_DB_STATUS);
  const [writeNotice, setWriteNotice] = useState("");
  const quitAskRef = useRef(quitAsk);
  quitAskRef.current = quitAsk;
  const appRef = useRef<HTMLDivElement>(null);
  useFitToWidth(appRef);

  function applyStatus(next: DbStatus) {
    setCachedDbStatus(next);
    setDbStatus(next);
    if (next.mode === "read-write") setWriteNotice("");
  }

  useEffect(() => {
    let cancel = false;
    api
      .getDbStatus()
      .then((status) => {
        if (!cancel && isDbStatus(status)) applyStatus(status);
      })
      .catch(() => {
        /* Older mocks and a missing command leave the app in read-write. */
      });
    const unsub = subscribeDbStatus(() => {
      const cached = getCachedDbStatus();
      setDbStatus(cached);
      if (cached.mode === "read-write") setWriteNotice("");
    });
    return () => {
      cancel = true;
      unsub();
    };
  }, []);

  useEffect(() => {
    log.info("app", "session start", {
      app: APP_NAME,
      version: APP_VERSION,
    });
    metrics.inc("app.session_start");
  }, []);

  // Existing databases can already contain a shared Worker ID. The uniqueness
  // rule would otherwise refuse every save of those people. Detect that at
  // startup and again whenever the user comes back to the menu.
  useEffect(() => {
    let cancel = false;
    if (dbStatus.mode === "unreadable") {
      setWorkerWarning("");
      return;
    }
    api
      .listWorkPersons()
      .then((list) => {
        if (!cancel) setWorkerWarning(duplicateWorkerWarning(list ?? []));
      })
      .catch(() => {
        /* The menu still opens when the catalog cannot be read. */
      });
    return () => {
      cancel = true;
    };
  }, [screen.name, dbStatus.mode]);

  useEffect(() => {
    if (dbStatus.mode !== "read-only") return;
    const block = (e: Event) => {
      const target = e.target;
      if (!(target instanceof Element) || !isWriteControl(target)) return;
      e.preventDefault();
      e.stopPropagation();
      setWriteNotice(
        "Changes cannot be saved in View-Only mode. Click Retry once syncing finishes."
      );
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setWriteNotice("");
        return;
      }
      if ((e.ctrlKey || e.metaKey) && (e.key === "s" || e.key === "S")) {
        e.preventDefault();
        e.stopPropagation();
        setWriteNotice(
          "Changes cannot be saved in View-Only mode. Click Retry once syncing finishes."
        );
      }
    };
    document.addEventListener("click", block, true);
    window.addEventListener("keydown", onKey, true);
    const disableWrites = () => {
      document.querySelectorAll("button").forEach((btn) => {
        if (isWriteControl(btn)) {
          btn.setAttribute("disabled", "true");
          btn.setAttribute("aria-disabled", "true");
          btn.setAttribute("data-view-only-guard", "1");
        }
      });
    };
    disableWrites();
    const observer = new MutationObserver(disableWrites);
    observer.observe(document.body, { childList: true, subtree: true });
    return () => {
      document.removeEventListener("click", block, true);
      window.removeEventListener("keydown", onKey, true);
      observer.disconnect();
      document.querySelectorAll("[data-view-only-guard]").forEach((btn) => {
        btn.removeAttribute("disabled");
        btn.removeAttribute("aria-disabled");
        btn.removeAttribute("data-view-only-guard");
      });
    };
  }, [dbStatus.mode, screen.name]);

  useEffect(() => {
    setWriteNotice("");
  }, [screen.name]);

  useEffect(() => {
    const onPointerDown = (e: PointerEvent) => {
      const target = e.target;
      if (!(target instanceof HTMLInputElement) || target.type !== "date") return;
      if (target.disabled || target.readOnly) return;
      const rect = target.getBoundingClientRect();
      const icon = Math.max(16, rect.height * 0.95);
      if (e.clientX < rect.right - icon) return;
      e.preventDefault();
      target.focus();
      try {
        target.showPicker();
      } catch {
        /* The engine opens the picker from the indicator click instead. */
      }
    };
    document.addEventListener("pointerdown", onPointerDown, true);
    return () => document.removeEventListener("pointerdown", onPointerDown, true);
  }, []);

  useEffect(
    () =>
      subscribeQuitRequested(() => {
        if (closePrintPreview()) return;
        setQuitAsk(true);
      }),
    []
  );

  // Registered for the life of the app, ahead of each screen's key handler
  // (as UpdateDialog does). Binding when the prompt opens would run after
  // them, so Esc or Enter would also act on the screen behind the prompt.
  // Tab still moves between Y and N, and Enter presses the one with focus;
  // Alt shortcuts belong to the system.
  useLayoutEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!quitAskRef.current || e.key === "Tab" || e.altKey) return;
      e.stopImmediatePropagation();
      const answer =
        e.target instanceof HTMLButtonElement && e.target.closest(".dos-prompt");
      if (e.key === "Enter" && answer) return;
      e.preventDefault();
      const ch = e.key;
      if (ch === "y" || ch === "Y" || ch === "Enter") void doQuit();
      else if (ch === "n" || ch === "N" || ch === "Escape") setQuitAsk(false);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  useEffect(() => {
    setCurrentScreen(screen.name);
    log.info("ui", `navigate → ${screen.name}`);
    metrics.inc("ui.navigate", { screen: screen.name });
  }, [screen.name]);

  function goMain() {
    setScreen({ name: "main" });
  }

  async function doQuit() {
    setQuitAsk(false);
    log.info("app", "quit confirmed");
    await confirmAppQuit();
  }

  async function handleMain(action: MainAction) {
    log.debug("ui", `main action=${action}`);
    switch (action) {
      case "estimate":
        setScreen({ name: "estimate" });
        break;
      case "workorder":
        setScreen({ name: "workorder" });
        break;
      case "invoice":
        setScreen({ name: "invoice" });
        break;
      case "cash":
        setScreen({ name: "cash" });
        break;
      case "material":
        setScreen({ name: "material" });
        break;
      case "reports":
        setScreen({ name: "reports" });
        break;
      case "misc":
        setScreen({ name: "misc" });
        break;
      case "settings":
        setScreen({ name: "settings" });
        break;
      case "quit":
        await doQuit();
        break;
    }
  }

  async function retryOpen() {
    const next = await api.retryDbOpen();
    if (isDbStatus(next)) applyStatus(next);
    return next;
  }

  if (dbStatus.mode === "unreadable") {
    return (
      <div className="dos-app" ref={appRef} data-db-mode="unreadable">
        <RecoveryScreen status={dbStatus} onStatus={applyStatus} />
      </div>
    );
  }

  return (
    <div className="dos-app" ref={appRef} data-db-mode={dbStatus.mode}>
      <UpdateDialog />
      <PrintPreviewOverlay />
      {dbStatus.mode === "read-only" && (
        <ViewOnlyBanner
          status={dbStatus}
          notice={writeNotice}
          onRetry={retryOpen}
        />
      )}
      {screen.name === "main" && (
        <MainMenu onSelect={handleMain} alert={workerWarning} />
      )}

      {screen.name === "estimate" && (
        <ProcessRouter process="estimate" onBack={goMain} />
      )}
      {screen.name === "workorder" && (
        <ProcessRouter process="workorder" onBack={goMain} />
      )}
      {screen.name === "invoice" && (
        <ProcessRouter process="invoice" onBack={goMain} />
      )}
      {screen.name === "cash" && (
        <ProcessRouter process="cash" onBack={goMain} />
      )}

      {screen.name === "material" && (
        <SubMenu
          title=" Material Process "
          items={[
            {
              id: "trans",
              num: "1",
              label: "Material Transaction (Add,Modification)",
            },
            {
              id: "worker",
              num: "2",
              label: "Material Transaction in Worker Name",
            },
            {
              id: "date",
              num: "3",
              label: "Material Transaction in Date",
            },
            {
              id: "desc",
              num: "4",
              label: "Material Transaction in Descript",
            },
            {
              id: "wages",
              num: "5",
              label: "Worker Wages Calculation",
            },
          ]}
          onBack={goMain}
          onSelect={(id) => {
            if (id === "wages") setScreen({ name: "wages" });
            else if (id === "worker")
              setScreen({ name: "material-browse", sort: "worker" });
            else if (id === "date")
              setScreen({ name: "material-browse", sort: "date" });
            else if (id === "desc")
              setScreen({ name: "material-browse", sort: "desc" });
            else setScreen({ name: "material-browse", sort: "default" });
          }}
        />
      )}

      {screen.name === "material-browse" && (
        <MaterialBrowse
          sort={screen.sort}
          onBack={() => setScreen({ name: "material" })}
        />
      )}

      {screen.name === "wages" && (
        <WagesReport onBack={() => setScreen({ name: "material" })} />
      )}

      {screen.name === "reports" && <ReportsScreen onBack={goMain} />}

      {screen.name === "misc" && <MiscScreen onBack={goMain} />}

      {screen.name === "settings" && <SettingsScreen onBack={goMain} />}

      {quitAsk && (
        <Prompt
          question={QUIT_PROMPT}
          onYes={() => void doQuit()}
          onNo={() => setQuitAsk(false)}
        />
      )}
    </div>
  );
}
