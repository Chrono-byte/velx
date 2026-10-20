import { api } from "@velx-us/backend/convex/_generated/api";
import { Link } from "@tanstack/react-router";
import { useQuery } from "convex/react";
import { PenLine } from "lucide-react";

import UserMenu from "./user-menu";

export default function Header() {
  const isAdmin = useQuery(api.admins.isAdmin);
  const links = [
    { to: "/user", label: "Account" },
    ...(isAdmin ? ([{ to: "/admin", label: "Admin" }] as const) : []),
  ] as const;

  return (
    <header className="border-b border-border/70 bg-background">
      <div className="mx-auto flex w-full max-w-6xl flex-wrap items-center gap-5 px-6 py-6 sm:px-10">
        <Link
          className="flex items-center gap-2.5 text-2xl font-semibold tracking-tight"
          to="/"
          aria-label="Velx home"
        >
          <PenLine className="text-primary" size={25} />
          Velx<span className="text-primary">.</span>
        </Link>
        <nav aria-label="Main navigation" className="ml-auto flex items-center gap-2 text-sm">
          {links.map(({ to, label }) => (
            <Link
              key={to}
              activeProps={{ className: "border-primary/40 text-primary" }}
              className="rounded-full border border-transparent px-4 py-2 text-muted-foreground transition hover:border-border hover:text-foreground"
              to={to}
            >
              {label}
            </Link>
          ))}
        </nav>
        <UserMenu />
      </div>
    </header>
  );
}
