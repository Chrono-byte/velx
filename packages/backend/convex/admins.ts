import { v } from "convex/values";

import { mutation, query } from "./_generated/server";
import { getAdminByUserId, getCurrentUserId, requireUserId } from "./authHelpers";

export const isAdmin = query({
  args: {},
  handler: async (ctx) => {
    const userId = await getCurrentUserId(ctx);
    if (!userId) {
      return false;
    }
    return Boolean(await getAdminByUserId(ctx, userId));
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
    const callerId = await requireUserId(ctx);
    const isCallerAdmin = await getAdminByUserId(ctx, callerId);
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
