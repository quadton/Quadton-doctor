import { useEffect, useRef, useState } from "react";

import * as api from "../api";
import { errorText } from "../format";
import type { AdminRequest } from "../types";

interface Props {
  request: AdminRequest;
  onClose: () => void;
  onFinished: (ok: boolean, text: string) => void;
}

export default function AdminDialog({ request, onClose, onFinished }: Props) {
  const [busy, setBusy] = useState(false);
  const openerRef = useRef<HTMLElement | null>(null);
  const closeRef = useRef(onClose);
  const busyRef = useRef(busy);

  useEffect(() => {
    closeRef.current = onClose;
  }, [onClose]);

  useEffect(() => {
    busyRef.current = busy;
  }, [busy]);

  useEffect(() => {
    openerRef.current =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !busyRef.current) {
        event.preventDefault();
        closeRef.current();
      }
    };
    document.addEventListener("keydown", onKey);
    const opener = openerRef.current;
    return () => {
      document.removeEventListener("keydown", onKey);
      opener?.focus();
    };
  }, []);

  const relaunch = async () => {
    setBusy(true);
    try {
      const text = await api.relaunchAsAdmin();
      onFinished(true, text);
    } catch (error) {
      onFinished(false, errorText(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="overlay" role="presentation">
      <div className="dialog" role="dialog" aria-modal="true" aria-label={request.title}>
        <h2>{request.title}</h2>
        <p className="dialog-body">{request.reason}</p>
        <p className="dialog-note">
          Windows will ask you to allow the new window. Quadton Doctor does not keep
          administrator rights after it closes.
        </p>
        <div className="dialog-actions">
          <button
            type="button"
            className="button ghost"
            onClick={onClose}
            disabled={busy}
            autoFocus
          >
            Not now
          </button>
          <button
            type="button"
            className="button primary"
            onClick={() => void relaunch()}
            disabled={busy}
          >
            {busy ? "Opening…" : "Restart with admin"}
          </button>
        </div>
      </div>
    </div>
  );
}
