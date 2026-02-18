import { v } from "convex/values";

import { authComponent } from "./auth";
import { mutation, query } from "./_generated/server";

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

const ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const RESERVATION_WINDOW_MS = 5 * 60 * 1000;

function normalizeCode(value: string): string {
  return value.trim().toUpperCase();
}

function newReservationToken(): string {
  let token = "";
  for (let index = 0; index < 24; index += 1) {
    const next = Math.floor(Math.random() * ALPHABET.length);
    token += ALPHABET[next];
  }
  return token;
}

function isExpired(
  entry: { expiresAt?: number; usedAt?: number; reservedAt?: number },
  now: number,
) {
  if (entry.usedAt) {
    return true;
  }
  if (entry.expiresAt && entry.expiresAt <= now) {
    return true;
  }
  return false;
}

function hasActiveReservation(entry: { reservedAt?: number }, now: number) {
  return Boolean(entry.reservedAt && entry.reservedAt > now - RESERVATION_WINDOW_MS);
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

async function requireAdminUserId(ctx: any) {
  const authUser = await authComponent.safeGetAuthUser(ctx);
  const userId = getAuthUserId(authUser);
  if (!userId) {
    throw new Error("Unauthorized");
  }

  const admin = await ctx.db
    .query("admins")
    .withIndex("by_userId", (q: any) => q.eq("userId", userId))
    .first();
  if (!admin) {
    throw new Error("Forbidden");
  }

  return userId;
}

async function createUniqueCode(ctx: any): Promise<string> {
  for (let attempt = 0; attempt < 12; attempt += 1) {
    let code = "";
    for (let index = 0; index < 8; index += 1) {
      const next = Math.floor(Math.random() * ALPHABET.length);
      code += ALPHABET[next];
    }
    const existing = await ctx.db
      .query("signupCodes")
      .withIndex("by_code", (q: any) => q.eq("code", code))
      .first();
    if (!existing) {
      return code;
    }
  }

  throw new Error("Unable to generate unique code");
}

export const check = query({
  args: {
    code: v.string(),
  },
  handler: async (ctx, args) => {
    const code = normalizeCode(args.code);
    if (!code) {
      return { valid: false, reason: "missing" as const };
    }

    const entry = await ctx.db
      .query("signupCodes")
      .withIndex("by_code", (q) => q.eq("code", code))
      .first();

    if (!entry) {
      return { valid: false, reason: "invalid" as const };
    }
    if (entry.usedAt) {
      return { valid: false, reason: "used" as const };
    }
    if (entry.expiresAt && entry.expiresAt <= Date.now()) {
      return { valid: false, reason: "expired" as const };
    }
    if (hasActiveReservation(entry, Date.now())) {
      return { valid: false, reason: "reserved" as const };
    }

    return { valid: true, reason: "ok" as const };
  },
});

export const reserve = mutation({
  args: {
    code: v.string(),
  },
  handler: async (ctx, args) => {
    const now = Date.now();
    const code = normalizeCode(args.code);
    if (!code) {
      throw new Error("Signup code required");
    }

    const entry = await ctx.db
      .query("signupCodes")
      .withIndex("by_code", (q) => q.eq("code", code))
      .first();

    if (!entry) {
      throw new Error("Invalid signup code");
    }
    if (isExpired(entry, now)) {
      throw new Error("Signup code expired or already used");
    }
    if (hasActiveReservation(entry, now)) {
      throw new Error("Signup code is currently being used");
    }

    const reservationToken = newReservationToken();
    await ctx.db.patch(entry._id, {
      reservedAt: now,
      reservationToken,
    });

    return { reservationToken };
  },
});

export const release = mutation({
  args: {
    reservationToken: v.string(),
  },
  handler: async (ctx, args) => {
    const token = args.reservationToken.trim();
    if (!token) {
      return { ok: true };
    }

    const entry = await ctx.db
      .query("signupCodes")
      .withIndex("by_reservationToken", (q) => q.eq("reservationToken", token))
      .first();

    if (!entry || entry.usedAt) {
      return { ok: true };
    }

    await ctx.db.patch(entry._id, {
      reservedAt: undefined,
      reservationToken: undefined,
    });

    return { ok: true };
  },
});

export const finalize = mutation({
  args: {
    reservationToken: v.string(),
  },
  handler: async (ctx, args) => {
    const token = args.reservationToken.trim();
    if (!token) {
      throw new Error("Missing reservation token");
    }

    const entry = await ctx.db
      .query("signupCodes")
      .withIndex("by_reservationToken", (q) => q.eq("reservationToken", token))
      .first();

    if (!entry) {
      throw new Error("Invalid or expired reservation");
    }
    const now = Date.now();
    if (isExpired(entry, now)) {
      throw new Error("Signup code expired");
    }
    if (!hasActiveReservation(entry, now)) {
      throw new Error("Signup code reservation expired");
    }

    const authUser = await authComponent.safeGetAuthUser(ctx);
    const userId = getAuthUserId(authUser);
    if (!userId) {
      throw new Error("Unauthorized");
    }

    await ctx.db.patch(entry._id, {
      usedAt: now,
      expiresAt: now,
      usedByUserId: userId,
      reservedAt: undefined,
      reservationToken: undefined,
    });

    return { ok: true };
  },
});

export const roll = mutation({
  args: {
    expiresInDays: v.optional(v.number()),
  },
  handler: async (ctx, args) => {
    const userId = await requireAdminUserId(ctx);
    const code = await createUniqueCode(ctx);
    const now = Date.now();
    const expiresInDays = args.expiresInDays ?? 30;
    const expiresAt = expiresInDays > 0 ? now + expiresInDays * 24 * 60 * 60 * 1000 : undefined;

    await ctx.db.insert("signupCodes", {
      code,
      createdByUserId: userId,
      createdAt: now,
      expiresAt,
    });

    return {
      code,
      expiresAt,
    };
  },
});
