import type { Tip, TipAction } from "../types";

interface Props {
  tips: Tip[];
  onAction: (action: TipAction) => void;
}

const LABEL: Record<Tip["severity"], string> = {
  critical: "Look at this now",
  warning: "Worth fixing",
  info: "Just so you know",
};

/** One ranked list: what is wrong, the numbers behind it, and the next step. */
export default function Tips({ tips, onAction }: Props) {
  if (tips.length === 0) {
    return (
      <div className="ranked">
        <p className="empty-state">
          Nothing needs attention right now. This list fills only from numbers read on this
          PC, and it is checked again as often as your refresh rate.
        </p>
      </div>
    );
  }

  return (
    <div className="ranked">
      {tips.map((tip, index) => (
        <article key={tip.id} className={`ranked-item ${tip.severity}`}>
          <div className="ranked-head">
            <span className="rank">{index + 1}</span>
            <div>
              <span className="badge">{LABEL[tip.severity]}</span>
              <h3>{tip.title}</h3>
            </div>
          </div>
          <p className="ranked-why">{tip.why}</p>
          {tip.evidence.length > 0 && (
            <ul className="ranked-numbers">
              {tip.evidence.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
          <div className="ranked-next">
            <p className="step">
              <strong>Next step: </strong>
              {tip.suggestion}
            </p>
            <ActionButton action={tip.action} onAction={onAction} />
          </div>
        </article>
      ))}
    </div>
  );
}

function ActionButton({
  action,
  onAction,
}: {
  action: TipAction;
  onAction: (action: TipAction) => void;
}) {
  const label =
    action.kind === "end_process"
      ? "Review and end task"
      : action.kind === "end_app"
        ? "Review and end app"
        : action.kind === "open_startup"
          ? "Open startup settings"
          : action.kind === "open_fixes"
            ? "Open fixes"
            : action.kind === "restart_explorer"
              ? "Review restart"
              : null;

  if (!label) {
    return null;
  }

  const danger = action.kind === "end_process" || action.kind === "end_app";

  return (
    <button
      type="button"
      className={`button small${danger ? " danger" : " ghost"}`}
      onClick={() => onAction(action)}
    >
      {label}
    </button>
  );
}
