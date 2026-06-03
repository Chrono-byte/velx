import type { ActionCtx, MutationCtx, QueryCtx } from "./_generated/server";
import { authComponent } from "./auth";

type AuthCtx = QueryCtx | MutationCtx | ActionCtx;
type DbCtx = QueryCtx | MutationCtx;

type AuthUserLike = {
  userId?: string;
  id?: string;
  _id?: string;
  user?: {
    id?: string;
    userId?: string;
  };
  session?: {
    userId?: string;
    user?: {
      id?: string;
      userId?: string;
    };
  };
};

export function getAuthUserId(authUser: unknown): string | null {
  if (!authUser || typeof authUser !== "object") {
    return null;
  }

  const user = authUser as AuthUserLike;
  return (
    user.userId ??
    user.id ??
    user._id ??
    user.user?.id ??
    user.user?.userId ??
    user.session?.userId ??
    user.session?.user?.id ??
    user.session?.user?.userId ??
    null
  );
}

export async function requireUserId(ctx: AuthCtx): Promise<string> {
  const authUser = await authComponent.safeGetAuthUser(ctx);
  const userId = getAuthUserId(authUser);
  if (!userId) {
    throw new Error("Unauthorized");
  }
  return userId;
}

export async function getCurrentUserId(ctx: AuthCtx): Promise<string | null> {
  const authUser = await authComponent.safeGetAuthUser(ctx);
  return getAuthUserId(authUser);
}

export async function getAdminByUserId(ctx: DbCtx, userId: string) {
  return await ctx.db
    .query("admins")
    .withIndex("by_userId", (q) => q.eq("userId", userId))
    .first();
}

export async function requireAdminUserId(ctx: DbCtx): Promise<string> {
  const userId = await requireUserId(ctx);
  const admin = await getAdminByUserId(ctx, userId);
  if (!admin) {
    throw new Error("Forbidden");
  }
  return userId;
}
