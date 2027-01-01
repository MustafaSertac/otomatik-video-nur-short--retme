"use client";
import { usePathname, useRouter } from "next/navigation";

/** Bir önceki sayfaya döner; stüdyoda geride sayfa kalmadıysa video üretim ekranını açar. */
export function Back() {
  const path = usePathname();
  const router = useRouter();
  if (path === "/") return null;
  function back() {
    // canGoBack yalnız stüdyonun kendi sayfalarını sayar; başka bir siteye dönülmez.
    const { navigation } = window as { navigation?: { canGoBack: boolean } };
    if (navigation?.canGoBack) router.back(); else router.replace("/");
  }
  return <button type="button" className="back" onClick={back}><span aria-hidden="true">←</span> Geri</button>;
}
