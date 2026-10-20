import { WorkspaceNav } from "@/components/layout/workspace-nav";
import { AuthBoundary } from "@/components/layout/auth-boundary";
import { createFileRoute } from "@tanstack/react-router";

import { UserLinksPanel } from "@/components/user-links-panel";
import { Panel, PageShell, PageHeading } from "@/components/layout/surface";

export const Route = createFileRoute("/user/links")({
  component: UserLinksRoute,
});

function UserLinksRoute() {
  return (
    <AuthBoundary>
      <PageShell>
        <Panel className="p-8">
          <PageHeading>Links</PageHeading>
          <div className="mt-5">
            <WorkspaceNav section="user" />
          </div>
          <div className="mt-6">
            <UserLinksPanel />
          </div>
        </Panel>
      </PageShell>
    </AuthBoundary>
  );
}
