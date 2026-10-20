import {
  HeadContent,
  Outlet,
  createRootRouteWithContext,
  useRouterState,
} from "@tanstack/react-router";
import { TanStackRouterDevtools } from "@tanstack/react-router-devtools";
import { useEffect } from "react";

import Header from "@/components/header";
import { Toaster } from "@/components/ui/sonner";

import "../index.css";

export type RouterAppContext = Record<string, never>;

export const Route = createRootRouteWithContext<RouterAppContext>()({
  component: RootComponent,
  head: () => ({
    meta: [
      {
        title: "Velx — The screen drawing app",
      },
      {
        name: "description",
        content:
          "Draw, highlight, and explain over your apps with Velx, the screen drawing app for Linux and Windows.",
      },
      {
        property: "og:title",
        content: "Velx — The screen drawing app",
      },
      {
        property: "og:description",
        content:
          "Draw, highlight, and explain over your apps with Velx, the screen drawing app for Linux and Windows.",
      },
      {
        property: "og:type",
        content: "website",
      },
      {
        property: "og:url",
        content: "https://velx.us",
      },
      {
        name: "twitter:card",
        content: "summary",
      },
      {
        name: "twitter:title",
        content: "Velx — The screen drawing app",
      },
      {
        name: "twitter:description",
        content:
          "Draw, highlight, and explain over your apps with Velx, the screen drawing app for Linux and Windows.",
      },
    ],
    links: [
      {
        rel: "icon",
        href: "/favicon.ico",
      },
    ],
  }),
});

function RootComponent() {
  const pathname = useRouterState({ select: (state) => state.location.pathname });
  const showHeader = pathname !== "/";

  useEffect(() => {
    document.documentElement.classList.remove("light");
    document.documentElement.classList.add("dark");
  }, []);

  return (
    <>
      <HeadContent />
      <div className="flex min-h-svh flex-col bg-background text-foreground">
        {showHeader ? <Header /> : null}
        <Outlet />
      </div>
      <Toaster richColors />
      {import.meta.env.DEV ? <TanStackRouterDevtools position="bottom-left" /> : null}
    </>
  );
}
