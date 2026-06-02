import { v } from "convex/values";

import type { Doc } from "./_generated/dataModel";
import { api } from "./_generated/api";
import { httpAction, mutation, query, type MutationCtx, type QueryCtx } from "./_generated/server";
import { authComponent } from "./auth";
type AuthUserLike = {
  userId?: string;
  id?: string; // our id
  _id?: string; // convex internal id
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

const SEGMENT_PATTERN = /^[a-z0-9-]+$/;
const RESERVED_FOLDERS = new Set(["api", "admin", "user", "dashboard", "favicon.ico"]);

type LinkDoc = Doc<"links">;
type LinkClaimDoc = Doc<"linkPathClaims">;
type DbCtx = QueryCtx | MutationCtx;

function normalizeSegment(value: string): string {
  return value.trim().toLowerCase();
}

function normalizeFolders(values: string[]): string[] {
  return values.map((value) => normalizeSegment(value)).filter(Boolean);
}

function assertValidSegment(name: "folder" | "slug", value: string): void {
  if (!value || !SEGMENT_PATTERN.test(value)) {
    throw new Error(`${name} must match ${SEGMENT_PATTERN.source}`);
  }
}

function assertHttpUrl(value: string): string {
  const parsed = new URL(value);
  if (parsed.protocol !== "https:" && parsed.protocol !== "http:") {
    throw new Error("destinationUrl must use http or https");
  }
  return parsed.toString();
}

function assertValidExpiresAt(value: number | undefined, now: number): number | undefined {
  if (value === undefined) {
    return undefined;
  }
  if (!Number.isFinite(value) || !Number.isInteger(value)) {
    throw new Error("expiresAt must be a finite integer timestamp in milliseconds");
  }
  if (value <= now) {
    throw new Error("expiresAt must be in the future");
  }
  return value;
}

function getPathKey(folderPath: string, slug: string): string {
  return `${folderPath}/${slug}`;
}

function sortLinksCanonical(a: LinkDoc, b: LinkDoc): number {
  if (a.updatedAt !== b.updatedAt) {
    return b.updatedAt - a.updatedAt;
  }
  if (a._creationTime !== b._creationTime) {
    return b._creationTime - a._creationTime;
  }
  return String(b._id).localeCompare(String(a._id));
}

async function getLinksByPath(ctx: DbCtx, folderPath: string, slug: string): Promise<LinkDoc[]> {
  return await ctx.db
    .query("links")
    .withIndex("by_folderPath_slug", (q) => q.eq("folderPath", folderPath).eq("slug", slug))
    .collect();
}

async function findCanonicalLinkByPath(
  ctx: DbCtx,
  folderPath: string,
  slug: string,
): Promise<{ canonical: LinkDoc | null; all: LinkDoc[] }> {
  const all = await getLinksByPath(ctx, folderPath, slug);
  if (all.length === 0) {
    return { canonical: null, all };
  }
  const canonical = [...all].sort(sortLinksCanonical)[0] ?? null;
  return { canonical, all };
}

async function cleanupDuplicateLinks(
  ctx: MutationCtx,
  canonical: LinkDoc,
  all: LinkDoc[],
): Promise<void> {
  const duplicates = all.filter((link) => link._id !== canonical._id);
  for (const duplicate of duplicates) {
    await ctx.db.delete(duplicate._id);
  }
}

async function reconcilePathClaim(
  ctx: MutationCtx,
  params: { folderPath: string; slug: string; ownerUserId?: string; linkId?: LinkDoc["_id"] },
): Promise<void> {
  const { folderPath, slug, ownerUserId, linkId } = params;
  const pathKey = getPathKey(folderPath, slug);
  const now = Date.now();
  const claims: LinkClaimDoc[] = await ctx.db
    .query("linkPathClaims")
    .withIndex("by_pathKey", (q) => q.eq("pathKey", pathKey))
    .collect();

  const winner = claims.sort((a, b) => {
    if (a._creationTime !== b._creationTime) {
      return a._creationTime - b._creationTime;
    }
    return String(a._id).localeCompare(String(b._id));
  })[0];

  const payload = {
    folderPath,
    slug,
    pathKey,
    ownerUserId,
    linkId,
    updatedAt: now,
  };

  if (!winner) {
    await ctx.db.insert("linkPathClaims", payload);
    return;
  }

  await ctx.db.patch(winner._id, payload);

  const staleClaims = claims.filter((claim) => claim._id !== winner._id);
  for (const stale of staleClaims) {
    await ctx.db.delete(stale._id);
  }
}

async function removePathClaimIfOwned(
  ctx: MutationCtx,
  folderPath: string,
  slug: string,
  linkId: LinkDoc["_id"],
): Promise<void> {
  const pathKey = getPathKey(folderPath, slug);
  const claims: LinkClaimDoc[] = await ctx.db
    .query("linkPathClaims")
    .withIndex("by_pathKey", (q) => q.eq("pathKey", pathKey))
    .collect();
  for (const claim of claims) {
    if (claim.linkId === linkId) {
      await ctx.db.delete(claim._id);
    }
  }
}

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

export const resolve = query({
  args: {
    folders: v.array(v.string()),
    slug: v.string(),
  },
  handler: async (ctx, args) => {
    const folders = normalizeFolders(args.folders);
    const slug = normalizeSegment(args.slug);
    const folderPath = folders.join("/");
    const firstFolder = folders[0];

    if (!folderPath || !folders.every((folder) => SEGMENT_PATTERN.test(folder))) {
      return null;
    }
    if (!firstFolder || !SEGMENT_PATTERN.test(slug) || RESERVED_FOLDERS.has(firstFolder)) {
      return null;
    }

    const { canonical: link } = await findCanonicalLinkByPath(ctx, folderPath, slug);

    if (!link || !link.enabled) {
      return null;
    }
    if (link.expiresAt && link.expiresAt <= Date.now()) {
      return null;
    }

    return {
      destinationUrl: link.destinationUrl,
      statusCode: link.statusCode,
    };
  },
});

export const list = query({
  args: {},
  handler: async (ctx) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }
    const admin = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();
    if (!admin) {
      throw new Error("Forbidden");
    }
    const links = await ctx.db.query("links").withIndex("by_updatedAt").order("desc").collect();

    return links.map((link) => ({
      id: link._id,
      folders: link.folders,
      folderPath: link.folderPath,
      slug: link.slug,
      destinationUrl: link.destinationUrl,
      enabled: link.enabled,
      statusCode: link.statusCode,
      expiresAt: link.expiresAt,
      updatedAt: link.updatedAt,
    }));
  },
});

export const listMine = query({
  args: {},
  handler: async (ctx) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }

    const links = await ctx.db
      .query("links")
      .withIndex("by_ownerUserId_updatedAt", (q) => q.eq("ownerUserId", userId))
      .order("desc")
      .collect();

    return links.map((link) => ({
      id: link._id,
      folders: link.folders,
      folderPath: link.folderPath,
      slug: link.slug,
      destinationUrl: link.destinationUrl,
      enabled: link.enabled,
      statusCode: link.statusCode,
      expiresAt: link.expiresAt,
      updatedAt: link.updatedAt,
    }));
  },
});

export const upsert = mutation({
  args: {
    folders: v.array(v.string()),
    slug: v.string(),
    destinationUrl: v.string(),
    enabled: v.optional(v.boolean()),
    statusCode: v.optional(v.union(v.literal(307), v.literal(308))),
    expiresAt: v.optional(v.number()),
  },
  handler: async (ctx, args) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }
    const admin = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();
    if (!admin) {
      throw new Error("Forbidden");
    }
    const now = Date.now();
    const folders = normalizeFolders(args.folders);
    const slug = normalizeSegment(args.slug);
    const folderPath = folders.join("/");
    const firstFolder = folders[0];

    if (!folderPath) {
      throw new Error("folders must contain at least one segment");
    }
    if (!firstFolder) {
      throw new Error("folders must contain at least one segment");
    }
    for (const folder of folders) {
      assertValidSegment("folder", folder);
    }
    assertValidSegment("slug", slug);
    if (RESERVED_FOLDERS.has(firstFolder)) {
      throw new Error("folder is reserved");
    }

    const destinationUrl = assertHttpUrl(args.destinationUrl);
    const statusCode = args.statusCode ?? 307;
    const enabled = args.enabled ?? true;

    const expiresAt = assertValidExpiresAt(args.expiresAt, now);
    const { canonical: existing, all: allExisting } = await findCanonicalLinkByPath(
      ctx,
      folderPath,
      slug,
    );

    const patchData = {
      folders,
      folderPath,
      destinationUrl,
      enabled,
      statusCode,
      expiresAt,
      updatedAt: now,
    };

    if (existing) {
      await cleanupDuplicateLinks(ctx, existing, allExisting);
      await ctx.db.patch(existing._id, patchData);
      await reconcilePathClaim(ctx, {
        folderPath,
        slug,
        ownerUserId: existing.ownerUserId,
        linkId: existing._id,
      });
      return existing._id;
    }

    const createdId = await ctx.db.insert("links", {
      ...patchData,
      ownerUserId: userId,
      slug,
      createdAt: now,
    });
    await reconcilePathClaim(ctx, {
      folderPath,
      slug,
      ownerUserId: userId,
      linkId: createdId,
    });
    return createdId;
  },
});

export const setEnabled = mutation({
  args: {
    id: v.id("links"),
    enabled: v.boolean(),
  },
  handler: async (ctx, args) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }
    const admin = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();
    if (!admin) {
      throw new Error("Forbidden");
    }
    const existing = await ctx.db.get(args.id);
    if (!existing) {
      throw new Error("link not found");
    }
    await ctx.db.patch(args.id, {
      enabled: args.enabled,
      updatedAt: Date.now(),
    });
    return args.id;
  },
});

export const assignUnownedToMe = mutation({
  args: {},
  handler: async (ctx) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }
    const admin = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();
    if (!admin) {
      throw new Error("Forbidden");
    }

    const now = Date.now();
    const unownedLinks = (await ctx.db.query("links").collect()).filter(
      (link) => !link.ownerUserId,
    );

    for (const link of unownedLinks) {
      await ctx.db.patch(link._id, {
        ownerUserId: userId,
        updatedAt: now,
      });
      await reconcilePathClaim(ctx, {
        folderPath: link.folderPath,
        slug: link.slug,
        ownerUserId: userId,
        linkId: link._id,
      });
    }

    return { assigned: unownedLinks.length };
  },
});

export const remove = mutation({
  args: {
    id: v.id("links"),
  },
  handler: async (ctx, args) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }
    const admin = await ctx.db
      .query("admins")
      .withIndex("by_userId", (q) => q.eq("userId", userId))
      .first();
    if (!admin) {
      throw new Error("Forbidden");
    }
    const existing = await ctx.db.get(args.id);
    if (!existing) {
      throw new Error("link not found");
    }
    await ctx.db.delete(args.id);
    await removePathClaimIfOwned(ctx, existing.folderPath, existing.slug, existing._id);
    return args.id;
  },
});

export const upsertMine = mutation({
  args: {
    folders: v.array(v.string()),
    slug: v.string(),
    destinationUrl: v.string(),
    enabled: v.optional(v.boolean()),
    statusCode: v.optional(v.union(v.literal(307), v.literal(308))),
    expiresAt: v.optional(v.number()),
  },
  handler: async (ctx, args) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }

    const now = Date.now();
    const folders = normalizeFolders(args.folders);
    const slug = normalizeSegment(args.slug);
    const folderPath = folders.join("/");
    const firstFolder = folders[0];

    if (!folderPath) {
      throw new Error("folders must contain at least one segment");
    }
    if (!firstFolder) {
      throw new Error("folders must contain at least one segment");
    }
    for (const folder of folders) {
      assertValidSegment("folder", folder);
    }
    assertValidSegment("slug", slug);
    if (RESERVED_FOLDERS.has(firstFolder)) {
      throw new Error("folder is reserved");
    }

    const destinationUrl = assertHttpUrl(args.destinationUrl);
    const statusCode = args.statusCode ?? 307;
    const enabled = args.enabled ?? true;

    const expiresAt = assertValidExpiresAt(args.expiresAt, now);
    const { canonical: existing, all: allExisting } = await findCanonicalLinkByPath(
      ctx,
      folderPath,
      slug,
    );

    if (existing && existing.ownerUserId !== userId) {
      throw new Error("link path already claimed");
    }

    const patchData = {
      ownerUserId: userId,
      folders,
      folderPath,
      destinationUrl,
      enabled,
      statusCode,
      expiresAt,
      updatedAt: now,
    };

    if (existing) {
      await cleanupDuplicateLinks(ctx, existing, allExisting);
      await ctx.db.patch(existing._id, patchData);
      await reconcilePathClaim(ctx, {
        folderPath,
        slug,
        ownerUserId: userId,
        linkId: existing._id,
      });
      return existing._id;
    }

    const createdId = await ctx.db.insert("links", {
      ...patchData,
      slug,
      createdAt: now,
    });
    await reconcilePathClaim(ctx, {
      folderPath,
      slug,
      ownerUserId: userId,
      linkId: createdId,
    });
    return createdId;
  },
});

export const setEnabledMine = mutation({
  args: {
    id: v.id("links"),
    enabled: v.boolean(),
  },
  handler: async (ctx, args) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }
    const existing = await ctx.db.get(args.id);
    if (!existing) {
      throw new Error("link not found");
    }
    if (existing.ownerUserId !== userId) {
      throw new Error("Forbidden");
    }
    await ctx.db.patch(args.id, {
      enabled: args.enabled,
      updatedAt: Date.now(),
    });
    return args.id;
  },
});

export const removeMine = mutation({
  args: {
    id: v.id("links"),
  },
  handler: async (ctx, args) => {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }
    const existing = await ctx.db.get(args.id);
    if (!existing) {
      throw new Error("link not found");
    }
    if (existing.ownerUserId !== userId) {
      throw new Error("Forbidden");
    }
    await ctx.db.delete(args.id);
    await removePathClaimIfOwned(ctx, existing.folderPath, existing.slug, existing._id);
    return args.id;
  },
});

function parseShortPath(pathname: string): { folders: string[]; slug: string } | null {
  const rawSegments = pathname.split("/").filter(Boolean);
  if (rawSegments.length < 2) {
    return null;
  }

  const segments: string[] = [];
  for (const raw of rawSegments) {
    try {
      const decoded = decodeURIComponent(raw).toLowerCase().trim();
      if (!decoded) {
        return null;
      }
      segments.push(decoded);
    } catch {
      return null;
    }
  }

  const slug = segments[segments.length - 1] ?? "";
  const folders = segments.slice(0, -1);

  if (
    folders.length === 0 ||
    RESERVED_FOLDERS.has(folders[0] ?? "") ||
    !folders.every((segment) => SEGMENT_PATTERN.test(segment)) ||
    !SEGMENT_PATTERN.test(slug)
  ) {
    return null;
  }

  return { folders, slug };
}

export const resolveHttp = httpAction(async (ctx, request) => {
  if (request.method !== "GET") {
    return new Response("Method Not Allowed", {
      status: 405,
      headers: { allow: "GET" },
    });
  }

  const requestUrl = new URL(request.url);
  const pathValue = requestUrl.searchParams.get("path") ?? "";
  const path = pathValue.startsWith("/") ? pathValue : `/${pathValue}`;
  const parsed = parseShortPath(path);
  if (!parsed) {
    return new Response("Not Found", {
      status: 404,
      headers: { "cache-control": "no-store" },
    });
  }

  const result = await ctx.runQuery(api.links.resolve, parsed);
  if (!result) {
    return new Response("Not Found", {
      status: 404,
      headers: { "cache-control": "no-store" },
    });
  }

  return new Response(null, {
    status: result.statusCode,
    headers: {
      location: result.destinationUrl,
      "cache-control": "no-store",
    },
  });
});
