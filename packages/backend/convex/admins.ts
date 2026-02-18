import { v } from "convex/values";

import { mutation, query } from "./_generated/server";
import { authComponent } from "./auth";

type AuthCtx = Parameters<typeof authComponent.safeGetAuthUser>[0];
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

function getAuthUserId(authUser: unknown): string | null {
  if (!authUser || typeof authUser !== "object") {
    return null;
  }
  const user = authUser as AuthUserLike;
  if (typeof user.userId === "string") {
    return user.userId;
  }
  if (typeof user.id === "string") {
    return user.id;
  }
  if (typeof user._id === "string") {
    return user._id;
  }
  if (user.user && typeof user.user.id === "string") {
    return user.user.id;
  }
  if (user.user && typeof user.user.userId === "string") {
    return user.user.userId;
  }
  if (user.session && typeof user.session.userId === "string") {
    return user.session.userId;
  }
  if (user.session && user.session.user && typeof user.session.user.id === "string") {
    return user.session.user.id;
  }
  if (user.session && user.session.user && typeof user.session.user.userId === "string") {
    return user.session.user.userId;
  }
  return null;
}

async function requireAuth(ctx: AuthCtx): Promise<string> {
  const authUser = await authComponent.safeGetAuthUser(ctx);
  const userId = getAuthUserId(authUser);
  if (!userId) {
    throw new Error("Unauthorized");
  }
  return userId;
}

export const isAdmin = query({
  args: {},
  handler: async (ctx) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      return false;
    }
    const record = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();
    return Boolean(record);
  },
});

export const hasAnyAdmin = query({
  args: {},
  handler: async (ctx) => {
    const record = await ctx.db.query("admins").first();
    return Boolean(record);
  },
});

export const grantAdmin = mutation({
  args: {
    userId: v.string(),
  },
  handler: async (ctx, args) => {
    const callerId = await requireAuth(ctx);
    const isCallerAdmin = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", callerId))
      .first();
    if (!isCallerAdmin) {
      throw new Error("Forbidden");
    }

    const existing = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", args.userId))
      .first();
    if (existing) {
      return existing._id;
    }

    return ctx.db.insert("admins", {
      userId: args.userId,
      createdAt: Date.now(),
    });
  },
});
