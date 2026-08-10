import type { Id } from "./_generated/dataModel";
import { httpAction, type ActionCtx } from "./_generated/server";
import { authComponent } from "./auth";
import { verifyUploadAuthToken } from "./uploadAuthToken";
import { api, internal } from "./_generated/api";

const DEFAULT_MAX_IMAGE_BYTES = 10 * 1024 * 1024;

function readBearerToken(request: Request): string | null {
  const authHeader = request.headers.get("authorization");
  if (!authHeader) {
    return null;
  }

  const [scheme, value] = authHeader.split(/\s+/, 2);
  if (scheme?.toLowerCase() !== "bearer" || !value?.trim()) {
    return null;
  }

  return value.trim();
}

type BetterAuthSessionLike = {
  sub?: string;
  jti?: string;
};

async function authenticateUploadRequest(ctx: ActionCtx, request: Request) {
  const bearerToken = readBearerToken(request);
  if (!bearerToken) {
    const authUser = await authComponent.safeGetAuthUser(ctx);
    if (authUser) {
      return authUser;
    }
    return null;
  }

  const salt = process.env.UPLOAD_TOKEN_SALT?.trim();
  if (!salt) {
    return null;
  }

  const payload = (await verifyUploadAuthToken(bearerToken, salt)) as BetterAuthSessionLike | null;
  if (!payload?.sub || !payload.jti) {
    return null;
  }

  const isActive = await ctx.runQuery(api.imageUploadTokens.isActive, {
    userId: payload.sub,
    tokenId: payload.jti,
  });
  if (!isActive) {
    return null;
  }

  return await authComponent.getAnyUserById(ctx, payload.sub);
}

function unauthorizedResponse(): Response {
  return new Response(JSON.stringify({ error: "Unauthorized" }), {
    status: 401,
    headers: {
      "content-type": "application/json",
      "cache-control": "no-store",
    },
  });
}

function jsonResponse(status: number, payload: unknown): Response {
  return new Response(JSON.stringify(payload), {
    status,
    headers: {
      "content-type": "application/json",
      "cache-control": "no-store",
    },
  });
}

async function readImageFromRequest(request: Request): Promise<Blob | null> {
  const contentType = request.headers.get("content-type") ?? "";
  if (contentType.startsWith("multipart/form-data")) {
    const formData = await request.formData();

    for (const candidate of ["file", "image"]) {
      const value = formData.get(candidate);
      if (value instanceof File) {
        return value;
      }
    }

    let firstFile: File | null = null;
    formData.forEach((value) => {
      if (!firstFile && value instanceof File) {
        firstFile = value;
      }
    });
    if (firstFile) {
      return firstFile;
    }
    return null;
  }

  if (contentType.startsWith("image/")) {
    return await request.blob();
  }

  return null;
}

export const uploadImageRoute = httpAction(async (ctx, request) => {
  if (request.method !== "POST") {
    return new Response("Method Not Allowed", {
      status: 405,
      headers: { allow: "POST" },
    });
  }

  const authUser = await authenticateUploadRequest(ctx, request);
  if (!authUser) {
    return unauthorizedResponse();
  }

  const image = await readImageFromRequest(request);
  if (!image) {
    return jsonResponse(400, {
      error: "Expected multipart file upload or raw image body",
    });
  }

  if (image.size <= 0) {
    return jsonResponse(400, { error: "Uploaded image is empty" });
  }

  if (!image.type.startsWith("image/")) {
    return jsonResponse(400, { error: "Only image uploads are supported" });
  }

  const maxImageBytes = Number.parseInt(process.env.IMAGE_MAX_BYTES ?? "", 10);
  const maxBytes =
    Number.isFinite(maxImageBytes) && maxImageBytes > 0 ? maxImageBytes : DEFAULT_MAX_IMAGE_BYTES;
  if (image.size > maxBytes) {
    return jsonResponse(413, {
      error: `Image exceeds max size of ${maxBytes} bytes`,
    });
  }

  const storageId = await ctx.storage.store(image);
  await ctx.runMutation(internal.imageUploads.recordUpload, {
    userId: authUser._id,
    storageId,
  });
  const publicBaseUrl = process.env.SITE_URL?.trim();
  const baseOrigin = publicBaseUrl ? new URL(publicBaseUrl).origin : new URL(request.url).origin;
  const imageUrl = `${baseOrigin}/upload/image?id=${storageId}`;

  return jsonResponse(200, {
    success: true,
    url: imageUrl,
    storageId,
  });
});

export const getImageRoute = httpAction(async (ctx, request) => {
  if (request.method !== "GET") {
    return new Response("Method Not Allowed", {
      status: 405,
      headers: { allow: "GET" },
    });
  }

  const storageId = new URL(request.url).searchParams.get("id");
  if (!storageId) {
    return jsonResponse(400, { error: "Missing id query parameter" });
  }

  let blob: Blob | null;
  try {
    blob = await ctx.storage.get(storageId as Id<"_storage">);
  } catch {
    return new Response("Not Found", {
      status: 404,
      headers: { "cache-control": "no-store" },
    });
  }

  if (!blob) {
    return new Response("Not Found", { status: 404 });
  }

  return new Response(blob, {
    status: 200,
    headers: {
      "content-type": blob.type || "application/octet-stream",
      "cache-control": "public, max-age=31536000, immutable",
    },
  });
});
