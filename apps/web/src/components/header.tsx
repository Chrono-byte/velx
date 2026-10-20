import { api } from "@velx-us/backend/convex/_generated/api";
import { Link } from "@tanstack/react-router";
import { Authenticated, useQuery } from "convex/react";
import { ArrowDown, PenLine } from "lucide-react";

import { Container } from "@/components/layout/surface";
import { buttonVariants } from "@/components/ui/button";
import UserMenu from "@/components/user-menu";
import { site } from "@/lib/site";

function AdminLink() {
  const isAdmin = useQuery(api.admins.isAdmin);
  return isAdmin ? (
    <Link
      to="/admin"
      className="text-muted-foreground hover:text-foreground"
      activeProps={{ className: "text-primary" }}
    >
      Admin
    </Link>
  ) : null;
}

export default function Header() {
  return (
    <header className="border-b border-border/70 bg-background">
      <Container className="flex flex-wrap items-center gap-5 py-6">
        <Link
          className="flex items-center gap-2.5 text-2xl font-semibold tracking-tight"
          to="/"
          aria-label="Velx home"
        >
          <PenLine className="text-primary" size={25} />
          {site.name}
        </Link>
        <nav
          aria-label="Main navigation"
          className="ml-auto flex flex-wrap items-center gap-4 text-sm sm:gap-6"
        >
          <Link
            to="/"
            hash="features"
            className="hidden text-muted-foreground hover:text-foreground sm:block"
          >
            Features
          </Link>
          <a href={site.guideUrl} className="text-muted-foreground hover:text-foreground">
            Guide
          </a>
          <Link
            to="/user"
            className="text-muted-foreground hover:text-foreground"
            activeProps={{ className: "text-primary" }}
          >
            Account
          </Link>
          <Authenticated>
            <AdminLink />
          </Authenticated>
          <Link
            to="/"
            hash="get-started"
            className={buttonVariants({ variant: "outline", size: "sm" })}
          >
            Get Velx <ArrowDown />
          </Link>
        </nav>
        <UserMenu />
      </Container>
    </header>
  );
}
