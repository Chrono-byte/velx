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
    <main
      className={cn("mx-auto w-full px-6 py-10 sm:px-10 sm:py-16", maxWidthClassName, className)}
    >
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
          ? "relative overflow-hidden rounded-2xl border border-(--app-soft-border) bg-card"
          : "relative overflow-hidden rounded-2xl border border-(--app-border) bg-card",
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
        "relative overflow-hidden rounded-2xl border border-(--app-soft-border) bg-card p-5",
        className,
      )}
    >
      {children}
    </section>
  );
}
