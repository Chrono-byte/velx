import { Link } from "@tanstack/react-router";

import { Container } from "@/components/layout/surface";
import { site } from "@/lib/site";

export default function Footer() {
  return (
    <footer className="mt-auto border-t border-border/70">
      <Container className="flex flex-wrap items-center justify-between gap-6 py-7 text-sm">
        <span className="font-medium">{site.name}</span>
        <nav aria-label="Footer navigation" className="flex gap-6 text-muted-foreground">
          <a href={site.guideUrl} className="hover:text-foreground">
            Guide
          </a>
          <a href={site.sourceUrl} className="hover:text-foreground">
            Source
          </a>
          <Link to="/user" className="hover:text-foreground">
            Account
          </Link>
        </nav>
      </Container>
    </footer>
  );
}
