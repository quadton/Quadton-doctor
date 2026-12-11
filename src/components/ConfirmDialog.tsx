import { useEffect, useRef, useState } from "react";

import { errorText } from "../format";
import type { ConfirmRequest } from "../types";

interface Props {
  request: ConfirmRequest;
  onClose: () => void;
  onFinished: (ok: boolean, text: string) => void;
}

export default function ConfirmDialog({ request, onClose, onFinished }: Props) {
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

  // Focus starts on Cancel. Escape cancels. Enter alone never runs the action.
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
      if (
        event.key === "Enter" &&
        event.target instanceof HTMLElement &&
        event.target.tagName !== "BUTTON"
      ) {
        event.preventDefault();
      }
    };
    document.addEventListener("keydown", onKey);
    const opener = openerRef.current;
    return () => {
      document.removeEventListener("keydown", onKey);
      opener?.focus();
    };
  }, []);

  const confirm = async () => {
    setBusy(true);
    try {
      const outcome = await request.run();
      onFinished(true, outcome.text);
    } catch (error) {
      onFinished(false, errorText(error));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="overlay" role="presentation">
      <div
        className="dialog"
        role="dialog"
        aria-modal="true"
        aria-label={request.title}
      >
        <h2>{request.title}</h2>
        <p className="dialog-body">{request.body}</p>
        {request.detail && request.detail.length > 0 && (
          <ul className="dialog-detail">
            {request.detail.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        )}
        <div className="dialog-actions">
          <button
            type="button"
            className="button ghost"
            onClick={onClose}
            disabled={busy}
            autoFocus
          >
            Cancel
          </button>
          <button
            type="button"
            className={`button ${request.danger ? "danger" : "primary"}`}
            onClick={() => void confirm()}
            disabled={busy}
          >
            {busy ? "Working…" : request.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  );
}
