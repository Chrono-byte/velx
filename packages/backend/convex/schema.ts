import { defineSchema, defineTable } from "convex/server";
import { v } from "convex/values";

export default defineSchema({
  admins: defineTable({
    userId: v.string(),
    createdAt: v.number(),
  }).index("by_userId", ["userId"]),
  signupCodes: defineTable({
    code: v.string(),
    createdByUserId: v.string(),
    createdAt: v.number(),
    expiresAt: v.optional(v.number()),
    reservedAt: v.optional(v.number()),
    reservationToken: v.optional(v.string()),
    usedAt: v.optional(v.number()),
    usedByUserId: v.optional(v.string()),
  })
    .index("by_code", ["code"])
    .index("by_reservationToken", ["reservationToken"])
    .index("by_createdAt", ["createdAt"]),
  links: defineTable({
    ownerUserId: v.optional(v.string()),
    folders: v.array(v.string()),
    folderPath: v.string(),
    slug: v.string(),
    destinationUrl: v.string(),
    enabled: v.boolean(),
    statusCode: v.union(v.literal(307), v.literal(308)),
    expiresAt: v.optional(v.number()),
    createdAt: v.number(),
    updatedAt: v.number(),
  })
    .index("by_folderPath_slug", ["folderPath", "slug"])
    .index("by_ownerUserId_updatedAt", ["ownerUserId", "updatedAt"])
    .index("by_updatedAt", ["updatedAt"]),
  linkPathClaims: defineTable({
    pathKey: v.string(),
    folderPath: v.string(),
    slug: v.string(),
    ownerUserId: v.optional(v.string()),
    linkId: v.optional(v.id("links")),
    updatedAt: v.number(),
  })
    .index("by_pathKey", ["pathKey"])
    .index("by_linkId", ["linkId"]),
  imageUploadTokens: defineTable({
    userId: v.string(),
    tokenId: v.string(),
    expiresAt: v.number(),
    createdAt: v.number(),
  })
    .index("by_userId", ["userId"])
    .index("by_userId_tokenId", ["userId", "tokenId"]),
  imageUploads: defineTable({
    userId: v.string(),
    storageId: v.id("_storage"),
    createdAt: v.number(),
  }).index("by_userId_createdAt", ["userId", "createdAt"]),
  userProfiles: defineTable({
    userId: v.string(),
    profileImageStorageId: v.id("_storage"),
    updatedAt: v.number(),
  }).index("by_userId", ["userId"]),
});
