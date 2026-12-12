import { useCallback, useEffect, useMemo, useState } from "react";

import * as api from "../api";
import { errorText } from "../format";
import type { ConfirmRequest, StartupApp, StartupImpact } from "../types";

interface Props {
  requestConfirm: (request: ConfirmRequest) => void;
}

const IMPACT_LABEL: Record<StartupImpact, string> = {
  none: "None",
  low: "Low",
  medium: "Medium",
  high: "High",
  notmeasured: "Not measured",
};

const IMPACT_TONE: Record<StartupImpact, string> = {
  none: "",
  low: "good",
  medium: "hung",
  high: "hung",
  notmeasured: "",
};

/**
 * Startup apps, with the impact Windows measured and the on/off switch Windows
 * itself uses.
 *
 * Turning an entry off writes only the approval record, never the Run value and
 * never the shortcut. An entry Windows keeps no record for is listed read-only,
 * and the row says so.
 */
export default function Startup({ requestConfirm }: Props) {
  const [apps, setApps] = useState<StartupApp[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    setBusy(true);
    api
      .getStartupApps()
      .then((next) => {
        setApps(next);
        setError(null);
      })
      .catch((failure) => setError(errorText(failure)))
      .finally(() => setBusy(false));
  }, []);

  useEffect(() => {
    load();
  }, [load]);

  const search = query.trim().toLowerCase();
  const shown = useMemo(() => {
    if (!apps) {
      return [];
    }
    if (search.length === 0) {
      return apps;
    }
    return apps.filter(
      (app) =>
        app.name.toLowerCase().includes(search) ||
        (app.publisher ?? "").toLowerCase().includes(search) ||
        app.source.toLowerCase().includes(search),
    );
  }, [apps, search]);

  const on = apps?.filter((app) => app.enabled !== false).length ?? 0;

  const ask = (app: StartupApp) => {
    const enabling = app.enabled === false;
    requestConfirm({
      title: `${enabling ? "Turn on" : "Turn off"} ${app.name}?`,
      body: enabling
        ? "Windows will start this app again the next time you sign in. Nothing starts right now."
        : "Windows will skip this app the next time you sign in. The app stays installed and nothing is deleted.",
      detail: [
        `Entry: ${app.name}`,
        `Source: ${app.source}`,
        `Impact: ${IMPACT_LABEL[app.impact]}`,
      ],
      confirmLabel: enabling ? "Turn on" : "Turn off",
      danger: !enabling,
      run: async () => ({
        text: await api.setStartup(app.name, app.source, enabling),
      }),
    });
  };

  if (error) {
    return (
      <div className="panel">
        <p className="empty-inline">{error}</p>
        <button type="button" className="button ghost small" onClick={load}>
          Try again
        </button>
      </div>
    );
  }

  if (!apps) {
    return <p className="empty-inline">Reading the startup list…</p>;
  }

  return (
    <div className="view-stack">
      <div className="view-toolbar">
        <input
          className="search"
          type="search"
          value={query}
          placeholder="Search startup apps"
          onChange={(event) => setQuery(event.target.value)}
          aria-label="Search startup apps"
        />
        <span className="muted small-text">
          {on} of {apps.length} on
        </span>
        <button type="button" className="button ghost small" onClick={load} disabled={busy}>
          {busy ? "Reading…" : "Refresh"}
        </button>
      </div>

      <section className="panel flush-top">
        <table className="history-table wide startup-table">
          <thead>
            <tr>
              <th>App</th>
              <th>Publisher</th>
              <th>Status</th>
              <th>Start impact</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {shown.map((app) => (
              <tr key={`${app.source}-${app.name}`}>
                <td>
                  <span className="cell-title">{app.name}</span>
                  <span className="cell-sub">{app.source}</span>
                </td>
                <td>{app.publisher ?? "Not available"}</td>
                <td>
                  <span
                    className={`state ${app.enabled === false ? "" : app.enabled ? "good" : ""}`}
                  >
                    {app.enabled === null
                      ? "Unknown"
                      : app.enabled
                        ? "On"
                        : "Off"}
                  </span>
                </td>
                <td>
                  <span className={`state ${IMPACT_TONE[app.impact]}`}>
                    {IMPACT_LABEL[app.impact]}
                  </span>
                  {app.impact_measure && (
                    <span className="cell-sub">{app.impact_measure}</span>
                  )}
                </td>
                <td className="row-actions">
                  {app.can_toggle ? (
                    <button
                      type="button"
                      className="button ghost small"
                      onClick={() => ask(app)}
                    >
                      {app.enabled === false ? "Turn on" : "Turn off"}
                    </button>
                  ) : (
                    <span className="muted small-text">Read-only</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {shown.length === 0 && <p className="empty-state">No startup app matches that search.</p>}
      </section>

      <section className="panel">
        <div className="panel-head">
          <h2>Where these numbers come from</h2>
        </div>
        <ul className="facts">
          <li>
            <strong>Status</strong> comes from the same approval record Windows writes
            when Task Manager turns an app off. The Run value and the shortcut are never
            touched.
          </li>
          <li>
            <strong>Start impact</strong> comes from the startup diagnostics log Windows
            writes at boot, using the same bands Task Manager uses: low is under 300 ms of
            processor time and 300 KB of disk, high is over 1 second or 3 MB, medium is
            between them.
          </li>
          <li>
            An app with no record yet shows <strong>Not measured</strong>, which is what
            Windows shows too. An entry with no approval record is read-only here: use
            Windows' own startup settings for it.
          </li>
        </ul>
      </section>
    </div>
  );
}
