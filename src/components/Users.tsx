import { useCallback, useEffect, useState } from "react";

import * as api from "../api";
import { bytes, errorText, decimal, percent } from "../format";
import type { UserGroup } from "../types";

/**
 * Processes grouped by the account that runs them.
 *
 * The totals come from the same reading the process list uses, so the two views
 * can never disagree. An account Windows would not name is shown as its own
 * group at the bottom, not hidden.
 */
export default function Users() {
  const [groups, setGroups] = useState<UserGroup[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(() => {
    api
      .getUsers()
      .then((next) => {
        setGroups(next);
        setError(null);
      })
      .catch((failure) => setError(errorText(failure)));
  }, []);

  useEffect(() => {
    load();
    const timer = window.setInterval(load, 5000);
    return () => window.clearInterval(timer);
  }, [load]);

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

  if (!groups) {
    return <p className="empty-inline">Reading the accounts on this PC…</p>;
  }

  const total = groups.reduce(
    (sum, group) => ({
      processes: sum.processes + group.processes,
      cpu: sum.cpu + group.cpu,
      memory: sum.memory + group.memory,
    }),
    { processes: 0, cpu: 0, memory: 0 },
  );

  return (
    <div className="view-stack">
      <section className="panel">
        <div className="panel-head">
          <h2>Accounts on this PC</h2>
          <span className="panel-hint">Live, from the same reading as the process list</span>
        </div>
        <p className="card-note">
          A shared PC runs programs for more than one account. Each row below is one
          account, with the processes it runs and what they use right now.
        </p>
        <table className="history-table wide">
          <thead>
            <tr>
              <th>Account</th>
              <th>Processes</th>
              <th>Processor</th>
              <th>Memory</th>
              <th>Share of memory</th>
            </tr>
          </thead>
          <tbody>
            {groups.map((group) => (
              <tr key={group.account ?? "unknown"}>
                <td>{group.account ?? "Account not available"}</td>
                <td>{group.processes}</td>
                <td>{percent(group.cpu)}</td>
                <td>{bytes(group.memory)}</td>
                <td>
                  {total.memory > 0 ? percent((group.memory / total.memory) * 100) : "—"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section className="panel">
        <div className="panel-head">
          <h2>All accounts together</h2>
          <span className="panel-hint">{groups.length} accounts</span>
        </div>
        <ul className="facts">
          <li>
            <strong>{total.processes}</strong> processes are running in total.
          </li>
          <li>
            <strong>{decimal(total.cpu)}%</strong> of the whole processor, added up.
          </li>
          <li>
            <strong>{bytes(total.memory)}</strong> of memory in use by all accounts.
          </li>
          <li>
            Windows hides some processes from a normal account. A process it will not
            name is still counted, in the "Account not available" row.
          </li>
        </ul>
      </section>
    </div>
  );
}
