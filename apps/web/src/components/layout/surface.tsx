import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

type PageShellProps = {
  children: ReactNode;
  className?: string;
  maxWidthClassName?: string;
};

export function PageShell({
  children,
  className,
  maxWidthClassName = "max-w-6xl",
}: PageShellProps) {
  return (
    <main className={cn("mx-auto w-full px-6 py-10 sm:py-12", maxWidthClassName, className)}>
      {children}
    </main>
  );
}

type AtmosCardProps = {
  children: ReactNode;
  className?: string;
  contentClassName?: string;
  subtle?: boolean;
};

export function AtmosCard({
  children,
  className,
  contentClassName,
  subtle = false,
}: AtmosCardProps) {
  return (
    <section
      className={cn(
        subtle
          ? "relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))]"
          : "relative overflow-hidden border border-[var(--app-border)] bg-[linear-gradient(145deg,var(--app-surface-start),var(--app-surface-end))]",
        className,
      )}
    >
      <div className={cn("relative z-10", contentClassName)}>{children}</div>
    </section>
  );
}

type PanelProps = {
  children: ReactNode;
  className?: string;
};

export function Panel({ children, className }: PanelProps) {
  return (
    <section
      className={cn(
        "relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] p-4",
        className,
      )}
    >
      {children}
    </section>
  );
}
