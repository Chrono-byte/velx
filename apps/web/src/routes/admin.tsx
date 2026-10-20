import { buttonVariants } from "@/components/ui/button";
import { WorkspaceNav } from "@/components/layout/workspace-nav";
import { AdminBoundary, AuthBoundary } from "@/components/layout/auth-boundary";
import { Link, Outlet, createFileRoute, useRouterState } from "@tanstack/react-router";

import { Panel, PageShell, PageHeading } from "@/components/layout/surface";

export const Route = createFileRoute("/admin")({
  component: AdminRoute,
});

function AdminRoute() {
  const pathname = useRouterState({ select: (state) => state.location.pathname });

  if (pathname !== "/admin") {
    return <Outlet />;
  }

  return (
    <AuthBoundary>
      <AdminBoundary>
        <AdminAuthed />
      </AdminBoundary>
    </AuthBoundary>
  );
}

function AdminAuthed() {
  return (
    <PageShell maxWidthClassName="max-w-7xl">
      <Panel className="mb-6 p-6 sm:p-8">
        <div>
          <PageHeading>Admin</PageHeading>
          <div className="mt-5">
            <WorkspaceNav section="admin" />
          </div>
        </div>
      </Panel>

      <div className="grid gap-4 sm:grid-cols-2">
        <Panel className="p-5">
          <p className="text-xs font-semibold text-muted-foreground">Links</p>
          <p className="mt-2 text-sm text-muted-foreground">
            Create and maintain redirect paths for all users.
          </p>
          <Link
            className={buttonVariants({ variant: "outline", size: "sm", className: "mt-4" })}
            to="/admin/links"
          >
            Manage links
          </Link>
        </Panel>
        <Panel className="p-5">
          <p className="text-xs font-semibold text-muted-foreground">Images</p>
          <p className="mt-2 text-sm text-muted-foreground">
            Review and delete uploaded media across users.
          </p>
          <Link
            className={buttonVariants({ variant: "outline", size: "sm", className: "mt-4" })}
            to="/admin/images"
          >
            Manage images
          </Link>
        </Panel>
      </div>
    </PageShell>
  );
}
