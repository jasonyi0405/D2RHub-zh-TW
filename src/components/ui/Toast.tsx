import { useEffect, useState, useSyncExternalStore, type ReactNode } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { CheckCircle, AlertCircle, XCircle, Info, X } from "lucide-react";
import { createPortal } from "react-dom";
import { useI18n } from "../../i18n";
import { formatToastMessage } from "../../localization/toastMessages";

type ToastType = "success" | "warning" | "error" | "info";

interface ToastItem {
  id: number;
  type: ToastType;
  message: string;
  /** Bumped when the same error is reported again, so its countdown restarts. */
  revision: number;
}

/** Errors stay longer because they are read, not glanced at; hovering keeps any toast open. */
const TOAST_DURATION: Record<ToastType, number> = { success: 4000, info: 4000, warning: 4000, error: 10000 };

let nextId = 0;
const listeners = new Set<() => void>();
let toasts: ToastItem[] = [];

function setToasts(next: ToastItem[]) {
  toasts = next;
  listeners.forEach(listener => listener());
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => { listeners.delete(listener); };
}

function getSnapshot() { return toasts; }

function dismissToast(id: number) {
  if (toasts.some(toast => toast.id === id)) setToasts(toasts.filter(toast => toast.id !== id));
}

export function showToast(type: ToastType, message: string) {
  const repeated = type === "error" && toasts.find(toast => toast.type === type && toast.message === message);
  if (repeated) {
    setToasts(toasts.map(toast => toast === repeated ? { ...toast, revision: toast.revision + 1 } : toast));
    return;
  }
  setToasts([...toasts, { id: nextId++, type, message, revision: 0 }]);
}

/** The Hub usually sits in the tray while playing; do not let an unseen error expire there. */
function useWindowShown(active: boolean): boolean {
  const [shown, setShown] = useState(true);
  useEffect(() => {
    if (!active) return;
    let disposed = false;
    const check = async () => {
      let visible = !document.hidden;
      try {
        const current = getCurrentWindow();
        visible = visible && await current.isVisible() && !await current.isMinimized();
      } catch { /* Outside Tauri the page visibility is all there is. */ }
      if (!disposed) setShown(visible);
    };
    const refresh = () => { void check(); };
    refresh();
    // Hiding to the tray does not reliably change the page visibility in WebView2.
    const poll = setInterval(refresh, 2000);
    document.addEventListener("visibilitychange", refresh);
    window.addEventListener("focus", refresh);
    return () => {
      disposed = true;
      clearInterval(poll);
      document.removeEventListener("visibilitychange", refresh);
      window.removeEventListener("focus", refresh);
    };
  }, [active]);
  return shown;
}

function useAutoDismiss(toast: ToastItem, paused: boolean) {
  const { id, type, revision } = toast;
  useEffect(() => {
    if (paused) return;
    const timer = setTimeout(() => dismissToast(id), TOAST_DURATION[type]);
    return () => clearTimeout(timer);
  }, [id, type, revision, paused]);
}

const iconMap: Record<ToastType, ReactNode> = {
  success: <CheckCircle size={16} />,
  warning: <AlertCircle size={16} />,
  error: <XCircle size={16} />,
  info: <Info size={16} />,
};

function Toast({ toast, language, windowShown }: { toast: ToastItem; language: string; windowShown: boolean }) {
  const [held, setHeld] = useState(false);
  // Hiding the window under the pointer can skip mouseleave.
  useEffect(() => { if (!windowShown) setHeld(false); }, [windowShown]);
  useAutoDismiss(toast, held || (toast.type === "error" && !windowShown));
  return (
    <div
      role={toast.type === "error" ? "alert" : "status"}
      className={`toast-enter toast-item toast-${toast.type}`}
      onMouseEnter={() => setHeld(true)}
      onMouseLeave={() => setHeld(false)}
    >
      <span className="shrink-0 toast-icon">{iconMap[toast.type]}</span>
      {/* Already final in Taiwan Chinese: the DOM translator must not rewrite names in it again. */}
      <p key={language} className="toast-message" data-i18n-skip={language === "zh-TW" ? "" : undefined}>
        {formatToastMessage(toast.message, language)}
      </p>
      <button
        type="button"
        aria-label={language === "en-US" ? "Dismiss notification" : "关闭提示"}
        onClick={() => dismissToast(toast.id)}
        className="toast-close-btn"
      >
        <X size={14} />
      </button>
    </div>
  );
}

export function ToastContainer() {
  const { language } = useI18n();
  const toasts = useSyncExternalStore(subscribe, getSnapshot);
  const windowShown = useWindowShown(toasts.some(toast => toast.type === "error"));

  if (toasts.length === 0) return null;

  return createPortal(
    <div className="fixed bottom-4 right-4 z-[100] flex flex-col-reverse gap-2 max-w-xs" style={{ maxWidth: "min(320px, calc(100vw - 32px))", maxHeight: "calc(100vh - 32px)", overflowY: "auto" }}>
      {toasts.map(toast => <Toast key={toast.id} toast={toast} language={language} windowShown={windowShown} />)}
    </div>, document.body
  );
}
