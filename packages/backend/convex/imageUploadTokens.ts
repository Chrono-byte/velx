import { mutation, query } from "./_generated/server";
import { authComponent } from "./auth";
import { createUploadAuthToken } from "./uploadAuthToken";
import { v } from "convex/values";

export const roll = mutation({
  args: {},
  handler: async (ctx) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    if (!authUser?._id) {
      throw new Error("Unauthorized");
    }

    const salt = process.env.UPLOAD_TOKEN_SALT?.trim();
    if (!salt) {
      throw new Error("UPLOAD_TOKEN_SALT is not configured");
    }

    const existingTokens = await ctx.db
      .query("imageUploadTokens")
      .withIndex("by_userId", (q) => q.eq("userId", authUser._id))
      .collect();

    for (const existingToken of existingTokens) {
      await ctx.db.delete(existingToken._id);
    }

    const issued = await createUploadAuthToken(authUser._id, salt);
    await ctx.db.insert("imageUploadTokens", {
      userId: authUser._id,
      tokenId: issued.tokenId,
      expiresAt: issued.expiresAt,
      createdAt: Date.now(),
    });

    return {
      token: issued.token,
      expiresAt: issued.expiresAt,
    };
  },
});

export const isActive = query({
  args: {
    userId: v.string(),
    tokenId: v.string(),
  },
  handler: async (ctx, args) => {
    const now = Date.now();
    const record = await ctx.db
      .query("imageUploadTokens")
      .withIndex("by_userId_tokenId", (q) =>
        q.eq("userId", args.userId).eq("tokenId", args.tokenId),
      )
      .first();

    return Boolean(record && record.expiresAt > now);
  },
});
