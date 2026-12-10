import type { Tip, TipAction } from "../types";

interface Props {
  tips: Tip[];
  onAction: (action: TipAction) => void;
}

function actionLabel(action: TipAction): string | null {
  switch (action.kind) {
    case "end_process":
      return "End this task";
    case "end_app":
      return "End this app";
    case "open_startup":
      return "Open startup settings";
    case "open_fixes":
      return "Open fixes";
    case "restart_explorer":
      return "Restart Explorer";
    default:
      return null;
  }
}

export default function Tips({ tips, onAction }: Props) {
  if (tips.length === 0) {
    return (
      <div className="panel">
        <h2>No problems found</h2>
        <p className="empty-inline">
          This PC looks healthy right now. These checks run again every second, so come back
          if it starts to feel slow.
        </p>
      </div>
    );
  }

  return (
    <div className="tips">
      {tips.map((tip) => {
        const label = actionLabel(tip.action);
        return (
          <article key={tip.id} className={`tip ${tip.severity}`}>
            <div className="tip-head">
              <span className={`dot ${tip.severity}`} aria-hidden="true" />
              <h2>{tip.title}</h2>
              <span className="tip-severity">{tip.severity}</span>
            </div>
            <p className="tip-why">{tip.why}</p>
            <div className="evidence">
              <span className="evidence-label">What Quadton Doctor saw</span>
              <ul>
                {tip.evidence.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
            <p className="suggestion">{tip.suggestion}</p>
            {label && (
              <button
                type="button"
                className={`button small ${tip.action.kind === "end_process" ? "danger" : "primary"}`}
                onClick={() => onAction(tip.action)}
              >
                {label}
              </button>
            )}
          </article>
        );
      })}
    </div>
  );
}
