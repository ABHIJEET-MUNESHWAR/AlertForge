import { useCallback, useEffect, useState } from "react";
import {
  Comparator,
  Incident,
  Rule,
  Severity,
  ackIncident,
  defineRule,
  ingestSample,
  listIncidents,
  listRules,
  resolveIncident,
} from "./api";

const box: React.CSSProperties = {
  border: "1px solid #d0d7de",
  borderRadius: 8,
  padding: 16,
  marginBottom: 16,
};

const sevColor: Record<Severity, string> = {
  INFO: "#0969da",
  WARNING: "#9a6700",
  CRITICAL: "#cf222e",
};

export function App() {
  const [rules, setRules] = useState<Rule[]>([]);
  const [incidents, setIncidents] = useState<Incident[]>([]);
  const [error, setError] = useState<string | null>(null);

  // define-rule form
  const [name, setName] = useState("High CPU");
  const [metric, setMetric] = useState("cpu.usage");
  const [comparator, setComparator] = useState<Comparator>("GREATER_THAN");
  const [threshold, setThreshold] = useState(80);
  const [severity, setSeverity] = useState<Severity>("CRITICAL");
  const [env, setEnv] = useState("prod");

  // ingest form
  const [sampleValue, setSampleValue] = useState(95);

  const refresh = useCallback(async () => {
    try {
      const [r, i] = await Promise.all([listRules(), listIncidents()]);
      setRules(r);
      setIncidents(i);
      setError(null);
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    refresh();
    const t = setInterval(refresh, 4000);
    return () => clearInterval(t);
  }, [refresh]);

  const onDefine = async () => {
    await defineRule(name, metric, comparator, threshold, severity, env).catch((e) =>
      setError(String(e)),
    );
    refresh();
  };
  const onIngest = async () => {
    await ingestSample(metric, sampleValue, env).catch((e) => setError(String(e)));
    refresh();
  };
  const onAck = async (id: string) => {
    await ackIncident(id).catch((e) => setError(String(e)));
    refresh();
  };
  const onResolve = async (id: string) => {
    await resolveIncident(id).catch((e) => setError(String(e)));
    refresh();
  };

  const active = incidents.filter((i) => i.state !== "RESOLVED");

  return (
    <main style={{ fontFamily: "system-ui, sans-serif", maxWidth: 900, margin: "24px auto", padding: 16 }}>
      <h1>AlertForge Console</h1>
      <p style={{ color: "#57606a" }}>Alert-rule evaluation & incident management</p>
      {error && <div style={{ ...box, color: "#cf222e" }}>Error: {error}</div>}

      <section style={box}>
        <h2>Define rule</h2>
        <input value={name} onChange={(e) => setName(e.target.value)} placeholder="name" />{" "}
        <input value={metric} onChange={(e) => setMetric(e.target.value)} placeholder="metric" />{" "}
        <select value={comparator} onChange={(e) => setComparator(e.target.value as Comparator)}>
          <option value="GREATER_THAN">&gt;</option>
          <option value="GREATER_OR_EQUAL">&ge;</option>
          <option value="LESS_THAN">&lt;</option>
          <option value="LESS_OR_EQUAL">&le;</option>
        </select>{" "}
        <input
          type="number"
          value={threshold}
          onChange={(e) => setThreshold(Number(e.target.value))}
          style={{ width: 80 }}
        />{" "}
        <select value={severity} onChange={(e) => setSeverity(e.target.value as Severity)}>
          <option value="INFO">info</option>
          <option value="WARNING">warning</option>
          <option value="CRITICAL">critical</option>
        </select>{" "}
        <input value={env} onChange={(e) => setEnv(e.target.value)} placeholder="env" style={{ width: 80 }} />{" "}
        <button onClick={onDefine}>Define</button>
      </section>

      <section style={box}>
        <h2>Ingest sample</h2>
        <span>
          {metric} = {" "}
          <input
            type="number"
            value={sampleValue}
            onChange={(e) => setSampleValue(Number(e.target.value))}
            style={{ width: 90 }}
          />{" "}
          (env={env})
        </span>{" "}
        <button onClick={onIngest}>Ingest</button>
      </section>

      <section style={box}>
        <h2>Active incidents ({active.length})</h2>
        <table style={{ width: "100%", borderCollapse: "collapse" }}>
          <thead>
            <tr>
              <th align="left">Metric</th>
              <th>Severity</th>
              <th>Value</th>
              <th>State</th>
              <th>Actions</th>
            </tr>
          </thead>
          <tbody>
            {active.map((i) => (
              <tr key={i.id}>
                <td>{i.metric}</td>
                <td align="center" style={{ color: sevColor[i.severity], fontWeight: 600 }}>
                  {i.severity}
                </td>
                <td align="center">{i.value}</td>
                <td align="center">{i.state}</td>
                <td align="center">
                  {i.state === "FIRING" && <button onClick={() => onAck(i.id)}>Ack</button>}{" "}
                  <button onClick={() => onResolve(i.id)}>Resolve</button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </section>

      <section style={box}>
        <h2>Rules ({rules.length})</h2>
        <ul>
          {rules.map((r) => (
            <li key={r.id} style={{ color: sevColor[r.severity] }}>
              {r.name}: {r.metric} {r.comparator.replace("GREATER_THAN", ">").replace("GREATER_OR_EQUAL", "≥").replace("LESS_THAN", "<").replace("LESS_OR_EQUAL", "≤")} {r.threshold} [{r.severity}]
            </li>
          ))}
        </ul>
      </section>
    </main>
  );
}
