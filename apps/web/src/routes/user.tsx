import { buttonVariants } from "@/components/ui/button";
import { WorkspaceNav } from "@/components/layout/workspace-nav";
import { AuthBoundary } from "@/components/layout/auth-boundary";
import { Link, Outlet, createFileRoute, useRouterState } from "@tanstack/react-router";

import { Panel, PageShell, PageHeading } from "@/components/layout/surface";

export const Route = createFileRoute("/user")({
  component: UserRoute,
});

function UserRoute() {
  const pathname = useRouterState({ select: (state) => state.location.pathname });

  if (pathname !== "/user") {
    return <Outlet />;
  }

  return (
    <AuthBoundary>
      <PageShell>
        <Panel className="p-8">
          <PageHeading>Workspace</PageHeading>
          <div className="mt-5">
            <WorkspaceNav section="user" />
          </div>

          <div className="mt-8 grid gap-4 sm:grid-cols-2">
            <Panel className="p-4">
              <p className="text-xs font-semibold text-muted-foreground">Links</p>
              <Link
                className={buttonVariants({ variant: "outline", size: "sm", className: "mt-4" })}
                to="/user/links"
              >
                Manage links
              </Link>
            </Panel>

            <Panel className="p-4">
              <p className="text-xs font-semibold text-muted-foreground">Images</p>
              <p className="mt-2 text-sm text-muted-foreground">
                Manage uploads and upload tokens.
              </p>
              <Link
                className={buttonVariants({ variant: "outline", size: "sm", className: "mt-4" })}
                to="/user/images"
              >
                Manage images
              </Link>
            </Panel>
          </div>
        </Panel>
      </PageShell>
    </AuthBoundary>
  );
}
