import type { Metadata } from "next";
import "@fontsource-variable/instrument-sans";
import "./globals.css";
import { Nav } from "@/components/Nav";

export const metadata: Metadata = { title: "Video Ekibi Stüdyo", description: "Ders kaydından dikey video" };

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="tr">
      <body>
        <Nav />
        <main>{children}</main>
      </body>
    </html>
  );
}
