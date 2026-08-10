import { api } from "@velx-us/backend/convex/_generated/api";
import { Link } from "@tanstack/react-router";
import { useQuery } from "convex/react";

import UserMenu from "./user-menu";

export default function Header() {
  const isAdmin = useQuery(api.admins.isAdmin);
  const links = [
    { to: "/", label: "Home" },
    ...(isAdmin ? ([{ to: "/admin", label: "Admin" }] as const) : []),
    { to: "/user", label: "User" },
  ] as const;

  return (
    <header className="sticky top-0 z-20 border-b border-(--app-soft-border) bg-background/90 backdrop-blur-sm">
      <div className="mx-auto flex w-full max-w-6xl flex-wrap items-center gap-3 px-5 py-3 sm:grid sm:grid-cols-[auto_1fr_auto] sm:gap-5">
        <Link
          className="font-display text-xl leading-none text-foreground transition hover:text-primary"
          to="/"
        >
          velx.us
        </Link>
        <nav className="order-3 flex w-full flex-wrap items-center justify-center gap-3 sm:order-none sm:w-auto">
          {links.map(({ to, label }) => (
            <Link
              key={to}
              activeProps={{
                className: "border-primary/70 bg-primary/10 text-primary",
              }}
              className="border border-(--app-soft-border) bg-(--app-pill-bg) px-4 py-1.5 text-[0.7rem] font-semibold uppercase tracking-[0.11em] text-foreground transition hover:border-primary hover:text-primary"
              to={to}
            >
              {label}
            </Link>
          ))}
        </nav>
        <div className="ml-auto flex items-center gap-2 sm:ml-0">
          <UserMenu />
        </div>
      </div>
    </header>
  );
}
