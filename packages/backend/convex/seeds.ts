import { mutation } from "./_generated/server";

export const seedBap = mutation({
  args: {},
  handler: async (ctx) => {
    const now = Date.now();
    const existing = await ctx.db
      .query("links")
      .withIndex("by_folderPath_slug", (q) => q.eq("folderPath", "go").eq("slug", "bap"))
      .first();

    if (existing) {
      return existing._id;
    }

    return ctx.db.insert("links", {
      folders: ["go"],
      folderPath: "go",
      slug: "bap",
      destinationUrl: "https://en.wikipedia.org/wiki/Bap",
      enabled: true,
      statusCode: 307,
      createdAt: now,
      updatedAt: now,
    });
  },
});
