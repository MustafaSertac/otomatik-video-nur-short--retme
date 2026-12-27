import type { NextConfig } from "next";

const api = process.env.STUDIO_API ?? "http://127.0.0.1:8000";

const config: NextConfig = {
  turbopack: { root: __dirname },
  allowedDevOrigins: ["127.0.0.1"],
  experimental: { proxyTimeout: 300_000 },
  rewrites: async () => [{ source: "/api/:path*", destination: `${api}/api/:path*` }],
};

export default config;
