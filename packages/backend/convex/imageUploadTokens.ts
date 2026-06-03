import { mutation, query } from "./_generated/server";
import { requireUserId } from "./authHelpers";
import { createUploadAuthToken } from "./uploadAuthToken";
import { v } from "convex/values";

export const roll = mutation({
  args: {},
  handler: async (ctx) => {
    const userId = await requireUserId(ctx);

    const salt = process.env.UPLOAD_TOKEN_SALT?.trim();
    if (!salt) {
      throw new Error("UPLOAD_TOKEN_SALT is not configured");
    }

    const existingTokens = await ctx.db
      .query("imageUploadTokens")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .collect();

    for (const existingToken of existingTokens) {
      await ctx.db.delete(existingToken._id);
    }

    const issued = await createUploadAuthToken(userId, salt);
    await ctx.db.insert("imageUploadTokens", {
      userId,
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
