import { WorkspaceNav } from "@/components/layout/workspace-nav";
import { AdminBoundary, AuthBoundary } from "@/components/layout/auth-boundary";
import { createFileRoute } from "@tanstack/react-router";

import { AdminPanel } from "@/components/admin-panel";
import { Panel, PageShell, PageHeading } from "@/components/layout/surface";

export const Route = createFileRoute("/admin/images")({
  component: AdminImagesRoute,
});

function AdminImagesRoute() {
  return (
    <AuthBoundary>
      <AdminBoundary>
        <AdminImagesAuthed />
      </AdminBoundary>
    </AuthBoundary>
  );
}

function AdminImagesAuthed() {
  return (
    <PageShell maxWidthClassName="max-w-7xl">
      <Panel className="mb-6 p-6 sm:p-8">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <PageHeading>Images</PageHeading>
          <WorkspaceNav section="admin" />
        </div>
      </Panel>
      <AdminPanel section="images" />
    </PageShell>
  );
}
