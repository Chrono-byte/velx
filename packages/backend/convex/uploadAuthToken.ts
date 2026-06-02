const JWT_ALG = "HS256";

type UploadTokenPayload = {
  sub: string;
  jti: string;
  iat: number;
  exp: number;
  typ: "upload";
};

function toBase64Url(bytes: Uint8Array): string {
  let binary = "";
  for (const byte of bytes) {
    binary += String.fromCharCode(byte);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/g, "");
}

function fromBase64Url(value: string): Uint8Array {
  const padded = value
    .replace(/-/g, "+")
    .replace(/_/g, "/")
    .padEnd(Math.ceil(value.length / 4) * 4, "=");
  const binary = atob(padded);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}

function encodeJson(value: unknown): string {
  return toBase64Url(new TextEncoder().encode(JSON.stringify(value)));
}

function decodeJson<T>(value: string): T {
  return JSON.parse(new TextDecoder().decode(fromBase64Url(value))) as T;
}

async function signHmacSha256(input: string, secret: string): Promise<string> {
  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const signature = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(input));
  return toBase64Url(new Uint8Array(signature));
}

function randomTokenId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  return toBase64Url(bytes);
}

function getNextUsGovernmentFiscalQuarterEnd(date: Date): Date {
  const month = date.getUTCMonth() + 1;
  const year = date.getUTCFullYear();

  // US federal fiscal year: Q1 Oct-Dec, Q2 Jan-Mar, Q3 Apr-Jun, Q4 Jul-Sep
  if (month >= 10 && month <= 12) {
    return new Date(Date.UTC(year + 1, 2, 31, 23, 59, 59, 999));
  }
  if (month >= 1 && month <= 3) {
    return new Date(Date.UTC(year, 5, 30, 23, 59, 59, 999));
  }
  if (month >= 4 && month <= 6) {
    return new Date(Date.UTC(year, 8, 30, 23, 59, 59, 999));
  }
  return new Date(Date.UTC(year, 11, 31, 23, 59, 59, 999));
}

export async function createUploadAuthToken(userId: string, secret: string) {
  const nowDate = new Date();
  const now = Math.floor(nowDate.getTime() / 1000);
  const expirationDate = getNextUsGovernmentFiscalQuarterEnd(nowDate);
  const tokenId = randomTokenId();
  const payload: UploadTokenPayload = {
    sub: userId,
    jti: tokenId,
    iat: now,
    exp: Math.floor(expirationDate.getTime() / 1000),
    typ: "upload",
  };
  const encodedHeader = encodeJson({ alg: JWT_ALG, typ: "JWT" });
  const encodedPayload = encodeJson(payload);
  const signedContent = `${encodedHeader}.${encodedPayload}`;
  const signature = await signHmacSha256(signedContent, secret);
  return {
    token: `${signedContent}.${signature}`,
    tokenId,
    expiresAt: payload.exp * 1000,
  };
}

export async function verifyUploadAuthToken(
  token: string,
  secret: string,
): Promise<UploadTokenPayload | null> {
  const parts = token.split(".");
  if (parts.length !== 3) {
    return null;
  }
  const [encodedHeader, encodedPayload, signature] = parts as [string, string, string];

  let header: { alg?: string; typ?: string };
  let payload: UploadTokenPayload;
  try {
    header = decodeJson(encodedHeader);
    payload = decodeJson<UploadTokenPayload>(encodedPayload);
  } catch {
    return null;
  }

  if (header.alg !== JWT_ALG || header.typ !== "JWT") {
    return null;
  }
  if (payload.typ !== "upload" || !payload.sub || !payload.exp || !payload.iat) {
    return null;
  }

  const expectedSignature = await signHmacSha256(`${encodedHeader}.${encodedPayload}`, secret);
  if (signature !== expectedSignature) {
    return null;
  }

  const now = Math.floor(Date.now() / 1000);
  if (payload.exp <= now) {
    return null;
  }

  return payload;
}
