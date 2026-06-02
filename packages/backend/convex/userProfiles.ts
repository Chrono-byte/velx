import { v } from "convex/values";

import type { Id } from "./_generated/dataModel";
import { mutation } from "./_generated/server";
import { authComponent } from "./auth";

async function requireUserId(ctx: Parameters<typeof authComponent.safeGetAuthUser>[0]) {
  const authUser = await authComponent.safeGetAuthUser(ctx);
  if (!authUser?._id) {
    throw new Error("Unauthorized");
  }
  return authUser._id;
}

export const generateProfileImageUploadUrl = mutation({
  args: {},
  handler: async (ctx) => {
    await requireUserId(ctx);
    return await ctx.storage.generateUploadUrl();
  },
});

export const setMineProfileImage = mutation({
  args: {
    storageId: v.id("_storage"),
  },
  handler: async (ctx, args) => {
    const userId = await requireUserId(ctx);
    const existing = await ctx.db
      .query("userProfiles")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();

    if (existing) {
      const previousStorageId = existing.profileImageStorageId;
      await ctx.db.patch(existing._id, {
        profileImageStorageId: args.storageId,
        updatedAt: Date.now(),
      });
      if (previousStorageId !== args.storageId) {
        await ctx.storage.delete(previousStorageId as Id<"_storage">);
      }
    } else {
      await ctx.db.insert("userProfiles", {
        userId,
        profileImageStorageId: args.storageId,
        updatedAt: Date.now(),
      });
    }

    return {
      profileImageStorageId: args.storageId,
      profileImageUrl: `/upload/image?id=${encodeURIComponent(args.storageId)}`,
    };
  },
});

export const removeMineProfileImage = mutation({
  args: {},
  handler: async (ctx) => {
    const userId = await requireUserId(ctx);
    const existing = await ctx.db
      .query("userProfiles")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();

    if (!existing) {
      return { removed: false };
    }

    await ctx.db.delete(existing._id);
    await ctx.storage.delete(existing.profileImageStorageId);
    return { removed: true };
  },
});
