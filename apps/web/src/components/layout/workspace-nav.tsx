import { Link } from "@tanstack/react-router";

import { buttonVariants } from "@/components/ui/button";

const destinations = {
  user: [
    { to: "/user", label: "Overview" },
    { to: "/user/links", label: "Links" },
    { to: "/user/images", label: "Images" },
    { to: "/user/settings", label: "Settings" },
  ],
  admin: [
    { to: "/admin", label: "Overview" },
    { to: "/admin/links", label: "Links" },
    { to: "/admin/images", label: "Images" },
  ],
} as const;

export function WorkspaceNav({ section }: { section: keyof typeof destinations }) {
  return (
    <nav
      aria-label={section === "admin" ? "Admin navigation" : "Account navigation"}
      className="flex flex-wrap gap-2"
    >
      {destinations[section].map(({ to, label }) => (
        <Link
          key={to}
          to={to}
          activeOptions={{ exact: true }}
          className={buttonVariants({ variant: "outline", size: "sm" })}
          activeProps={{ className: "border-primary/40 bg-primary/10 text-primary" }}
        >
          {label}
        </Link>
      ))}
    </nav>
  );
}
