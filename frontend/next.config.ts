import type { NextConfig } from "next";

const api = process.env.STUDIO_API ?? "http://127.0.0.1:8000";

const config: NextConfig = {
  turbopack: { root: __dirname },
  allowedDevOrigins: ["127.0.0.1"],
  experimental: { proxyTimeout: 300_000 },
  // İletirken Host başlığı değiştiği için API yabancı adı göremez; kendi alan adını bu bilgisayara yönlendiren
  // bir site verileri okuyamasın diye denetim burada yapılır. proxy.ts büyük yüklemeleri keseceği için kullanılmaz.
  rewrites: async () => [{ source: "/api/:path*", has: [{ type: "host", value: "(?:localhost|127\\.0\\.0\\.1)" }], destination: `${api}/api/:path*` }],
};

export default config;
