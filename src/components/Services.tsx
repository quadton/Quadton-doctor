import { useCallback, useEffect, useMemo, useState } from "react";

import * as api from "../api";
import { errorText } from "../format";
import type { ConfirmRequest, ServiceInfo, ServiceState, StartType } from "../types";

interface Props {
  requestConfirm: (request: ConfirmRequest) => void;
}

const STATE_LABEL: Record<ServiceState, string> = {
  running: "Running",
  stopped: "Stopped",
  paused: "Paused",
  starting: "Starting",
  stopping: "Stopping",
  unknown: "Not available",
};

const START_LABEL: Record<StartType, string> = {
  automatic: "Automatic",
  automatic_delayed: "Automatic, delayed",
  manual: "Manual",
  disabled: "Disabled",
  unknown: "Not available",
};

const VERBS = {
  stop: { title: "Stop", label: "Stop service", done: "stopped" },
  start: { title: "Start", label: "Start service", done: "started" },
  restart: { title: "Restart", label: "Restart service", done: "restarted" },
} as const;

/**
 * Windows services, read from the service manager.
 *
 * Stop, start and restart are the only controls, each behind the confirm dialog,
 * and each offered only when Windows says the service accepts it. There is no
 * disable and no delete here.
 */
export default function Services({ requestConfirm }: Props) {
  const [services, setServices] = useState<ServiceInfo[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    setBusy(true);
    api
      .getServices()
      .then((next) => {
        setServices(next);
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
    if (!services) {
      return [];
    }
    if (search.length === 0) {
      return services;
    }
    return services.filter(
      (service) =>
        service.name.toLowerCase().includes(search) ||
        service.display_name.toLowerCase().includes(search) ||
        (service.account ?? "").toLowerCase().includes(search),
    );
  }, [services, search]);

  const running = services?.filter((service) => service.state === "running").length ?? 0;

  const ask = (service: ServiceInfo, action: "stop" | "start" | "restart") => {
    const verb = VERBS[action];
    const detail = [
      `Service: ${service.display_name} (${service.name})`,
      `State now: ${STATE_LABEL[service.state]}`,
      `Starts: ${START_LABEL[service.start_type]}`,
    ];
    if (service.account) {
      detail.push(`Runs as: ${service.account}`);
    }
    requestConfirm({
      title: `${verb.title} ${service.display_name}?`,
      body:
        action === "stop"
          ? "The service stops now. Other programs that depend on it may stop working until it starts again."
          : action === "start"
            ? "The service starts now. Windows will report the real error if it is refused."
            : "The service stops and then starts again. Anything it handles is interrupted for a few seconds.",
      detail,
      confirmLabel: verb.label,
      danger: action !== "start",
      run: async () => ({ text: await api.serviceControl(service.name, action) }),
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

  if (!services) {
    return <p className="empty-inline">Reading the service list…</p>;
  }

  return (
    <div className="view-stack">
      <div className="view-toolbar">
        <input
          className="search"
          type="search"
          value={query}
          placeholder="Search services by name or account"
          onChange={(event) => setQuery(event.target.value)}
          aria-label="Search services"
        />
        <span className="muted small-text">
          {running} of {services.length} running
        </span>
        <button type="button" className="button ghost small" onClick={load} disabled={busy}>
          {busy ? "Reading…" : "Refresh"}
        </button>
      </div>

      <section className="panel flush-top">
        <table className="history-table wide services-table">
          <thead>
            <tr>
              <th>Service</th>
              <th>State</th>
              <th>Starts</th>
              <th>Runs as</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {shown.map((service) => (
              <tr key={service.name}>
                <td>
                  <span className="cell-title">{service.display_name}</span>
                  <span className="cell-sub">{service.name}</span>
                </td>
                <td>
                  <span className={`state ${service.state === "running" ? "good" : ""}`}>
                    {STATE_LABEL[service.state]}
                  </span>
                </td>
                <td>{START_LABEL[service.start_type]}</td>
                <td>{service.account ?? "Not available"}</td>
                <td className="row-actions">
                  {service.can_stop && service.state === "running" && (
                    <>
                      <button
                        type="button"
                        className="button ghost small"
                        onClick={() => ask(service, "stop")}
                      >
                        Stop
                      </button>
                      <button
                        type="button"
                        className="button ghost small"
                        onClick={() => ask(service, "restart")}
                      >
                        Restart
                      </button>
                    </>
                  )}
                  {service.can_start && service.state === "stopped" && (
                    <button
                      type="button"
                      className="button ghost small"
                      onClick={() => ask(service, "start")}
                    >
                      Start
                    </button>
                  )}
                  {!service.can_stop && !service.can_start && (
                    <span className="muted small-text">Windows does not allow it</span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {shown.length === 0 && <p className="empty-state">No service matches that search.</p>}
      </section>

      <section className="panel">
        <div className="panel-head">
          <h2>What this list can and cannot do</h2>
        </div>
        <ul className="facts">
          <li>
            Every service Windows shows this account is listed, with its state, how it
            starts and the account it runs as.
          </li>
          <li>
            Stop, start and restart appear only where Windows says the service accepts
            them. A refusal is reported with the real Windows error text.
          </li>
          <li>
            Turning a service off at startup, or deleting it, is not offered here. Those
            change Windows itself, and the Settings page stays the place for that.
          </li>
        </ul>
      </section>
    </div>
  );
}
