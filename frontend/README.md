# AlertForge Web Console

A minimal **React + Vite + TypeScript** console for the AlertForge control plane.

## Features
- Live rules list and active-incidents table (auto-refresh every 4s)
- Severity colour-coding (info / warning / critical)
- Forms to define a rule, ingest a sample, and ack / resolve incidents

## Develop

```bash
cd frontend
npm install
npm run dev     # http://localhost:5173  (proxies /graphql -> :8080)
```

Start the backend first: `cargo run -p alertforge-node -- serve`.

## Build

```bash
npm run build   # type-checks and emits dist/
```

The client talks to the GraphQL API in [`src/api.ts`](src/api.ts) with no external
GraphQL dependency — plain `fetch`.
