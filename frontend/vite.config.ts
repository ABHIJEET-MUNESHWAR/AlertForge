import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// The GraphQL API is proxied to the fleethelm-node during local development.
export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      "/graphql": "http://localhost:8080",
    },
  },
});
