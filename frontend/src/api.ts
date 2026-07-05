// Tiny GraphQL client (no external deps) for the AlertForge API.

export async function gql<T>(query: string, variables?: Record<string, unknown>): Promise<T> {
  const res = await fetch("/graphql", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ query, variables }),
  });
  const json = await res.json();
  if (json.errors) {
    throw new Error(json.errors.map((e: { message: string }) => e.message).join("; "));
  }
  return json.data as T;
}

export type Comparator = "GREATER_THAN" | "GREATER_OR_EQUAL" | "LESS_THAN" | "LESS_OR_EQUAL";
export type Severity = "INFO" | "WARNING" | "CRITICAL";
export type IncidentState = "FIRING" | "ACKED" | "RESOLVED";

export interface Rule {
  id: string;
  name: string;
  metric: string;
  comparator: Comparator;
  threshold: number;
  severity: Severity;
}

export interface Incident {
  id: string;
  metric: string;
  severity: Severity;
  state: IncidentState;
  value: number;
  firedAt: string;
}

export const listRules = () =>
  gql<{ rules: Rule[] }>(
    `{ rules { id name metric comparator threshold severity } }`,
  ).then((d) => d.rules);

export const listIncidents = () =>
  gql<{ incidents: Incident[] }>(
    `{ incidents { id metric severity state value firedAt } }`,
  ).then((d) => d.incidents);

export const defineRule = (
  name: string,
  metric: string,
  comparator: Comparator,
  threshold: number,
  severity: Severity,
  env: string,
) =>
  gql(
    `mutation($n:String!,$m:String!,$c:Comparator!,$t:Float!,$s:Severity!,$sel:[KeyValueInput!]){
       defineRule(name:$n, metric:$m, comparator:$c, threshold:$t, severity:$s, selector:$sel){ id } }`,
    { n: name, m: metric, c: comparator, t: threshold, s: severity, sel: [{ key: "env", value: env }] },
  );

export const ingestSample = (metric: string, value: number, env: string) =>
  gql<{ ingestSample: string[] }>(
    `mutation($m:String!,$v:Float!,$l:[KeyValueInput!]){ ingestSample(metric:$m, value:$v, labels:$l) }`,
    { m: metric, v: value, l: [{ key: "env", value: env }] },
  );

export const ackIncident = (id: string) =>
  gql(`mutation($id:String!){ ackIncident(id:$id){ id state } }`, { id });

export const resolveIncident = (id: string) =>
  gql(`mutation($id:String!){ resolveIncident(id:$id){ id state } }`, { id });
