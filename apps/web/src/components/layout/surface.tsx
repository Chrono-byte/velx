import type { ComponentProps, ReactNode } from "react";

import { cn } from "@/lib/utils";

export function Container({ className, ...props }: ComponentProps<"div">) {
  return <div className={cn("mx-auto w-full max-w-6xl px-6 sm:px-10", className)} {...props} />;
}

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
    <main className={cn("w-full py-10 sm:py-16", className)}>
      <Container className={maxWidthClassName}>{children}</Container>
    </main>
  );
}

export function Panel({
  className,
  subtle = false,
  ...props
}: ComponentProps<"section"> & { subtle?: boolean }) {
  return (
    <section
      className={cn(
        "relative overflow-hidden rounded-2xl border bg-card p-5",
        subtle ? "border-border/70" : "border-border",
        className,
      )}
      {...props}
    />
  );
}

export function PageHeading({ children, className, ...props }: ComponentProps<"h1">) {
  return (
    <h1
      className={cn("text-3xl font-semibold tracking-tight text-foreground sm:text-4xl", className)}
      {...props}
    >
      {children}
    </h1>
  );
}
