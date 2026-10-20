import { WorkspaceNav } from "@/components/layout/workspace-nav";
import { AuthBoundary } from "@/components/layout/auth-boundary";
import { createFileRoute } from "@tanstack/react-router";

import { Panel, PageShell, PageHeading } from "@/components/layout/surface";
import { UserImagesPanel } from "@/components/user-images-panel";

export const Route = createFileRoute("/user/images")({
  component: UserImagesRoute,
});

function UserImagesRoute() {
  return (
    <AuthBoundary>
      <PageShell>
        <Panel className="p-8">
          <PageHeading>Images</PageHeading>
          <div className="mt-5">
            <WorkspaceNav section="user" />
          </div>
          <div className="mt-6">
            <UserImagesPanel />
          </div>
        </Panel>
      </PageShell>
    </AuthBoundary>
  );
}
