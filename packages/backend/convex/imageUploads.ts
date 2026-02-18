import { v } from "convex/values";

import {
  internalMutation,
  mutation,
  query,
  type MutationCtx,
  type QueryCtx,
} from "./_generated/server";
import { authComponent } from "./auth";

type DbCtx = QueryCtx | MutationCtx;

async function requireUserId(ctx: DbCtx): Promise<string> {
  const authUser = await authComponent.safeGetAuthUser(ctx);
  if (!authUser?._id) {
    throw new Error("Unauthorized");
  }
  return authUser._id;
}

async function requireAdmin(ctx: DbCtx): Promise<string> {
  const userId = await requireUserId(ctx);
  const admin = await ctx.db
    .query("admins")
    .withIndex("by_userId", (q) => q.eq("userId", userId))
    .first();
  if (!admin) {
    throw new Error("Forbidden");
  }
  return userId;
}

export const recordUpload = internalMutation({
  args: {
    userId: v.string(),
    storageId: v.id("_storage"),
  },
  handler: async (ctx, args) => {
    await ctx.db.insert("imageUploads", {
      userId: args.userId,
      storageId: args.storageId,
      createdAt: Date.now(),
    });
  },
});

export const listMineRecent = query({
  args: {
    limit: v.optional(v.number()),
  },
  handler: async (ctx, args) => {
    const userId = await requireUserId(ctx);

    const limit = Math.max(1, Math.min(args.limit ?? 3, 10));
    const rows = await ctx.db
      .query("imageUploads")
      .withIndex("by_userId_createdAt", (q) => q.eq("userId", userId))
      .order("desc")
      .take(limit);

    return rows.map((row) => ({
      id: row._id,
      storageId: row.storageId,
      userId: row.userId,
      createdAt: row.createdAt,
    }));
  },
});

export const listAllRecent = query({
  args: {
    limit: v.optional(v.number()),
  },
  handler: async (ctx, args) => {
    await requireAdmin(ctx);
    const limit = Math.max(1, Math.min(args.limit ?? 30, 100));
    const rows = await ctx.db.query("imageUploads").order("desc").take(limit);
    return rows.map((row) => ({
      id: row._id,
      userId: row.userId,
      storageId: row.storageId,
      createdAt: row.createdAt,
    }));
  },
});

export const deleteMine = mutation({
  args: {
    id: v.id("imageUploads"),
  },
  handler: async (ctx, args) => {
    const userId = await requireUserId(ctx);
    const existing = await ctx.db.get(args.id);
    if (!existing) {
      throw new Error("Upload not found");
    }
    if (existing.userId !== userId) {
      throw new Error("Forbidden");
    }
    await ctx.storage.delete(existing.storageId);
    await ctx.db.delete(args.id);
    return args.id;
  },
});

export const deleteAny = mutation({
  args: {
    id: v.id("imageUploads"),
  },
  handler: async (ctx, args) => {
    await requireAdmin(ctx);
    const existing = await ctx.db.get(args.id);
    if (!existing) {
      throw new Error("Upload not found");
    }
    await ctx.storage.delete(existing.storageId);
    await ctx.db.delete(args.id);
    return args.id;
  },
});
