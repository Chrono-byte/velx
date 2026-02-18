# velx.us Convex backend

This backend stores short links and runs Better Auth.

## Link functions

- `links:resolve` resolves folder/slug to a destination URL.
- `GET /resolve/link?path=/folder/slug` performs an HTTP redirect using the link's stored `statusCode`.
- `links:list` returns all links for the admin UI.
- `links:upsert` creates or updates a short link.
- `links:setEnabled` toggles a link on/off.
- `links:remove` deletes a link.
- `seeds:seedBap` inserts a sample `go/bap` link.

Link paths are normalized to lowercase and claimed in `linkPathClaims` to keep
one canonical owner per `folderPath/slug` and clean up stale duplicates.

`expiresAt` must be a future Unix timestamp in milliseconds.

## Better Auth

The auth routes are registered in `http.ts` via `authComponent.registerRoutes`.
Make sure these environment variables are set in your Convex deployment:

- `SITE_URL` (e.g. `http://localhost:3001`)
- `TRUSTED_ORIGINS` (optional CSV, supports wildcard hosts like `*.velx.us`)
- `BETTER_AUTH_SECRET` (a 32-byte base64 string)

## Image hosting

Custom uploader endpoints:

- `POST /upload/image` accepts either multipart form data (`file` or `image`) or
  a raw `image/*` request body.
- `GET /upload/image?id=<storageId>` serves the stored image bytes.

Uploads require authentication and accept `Authorization: Bearer <upload-jwt>`.
Upload JWTs can be minted with `imageUploadTokens:roll`.
Each user has exactly one active upload JWT; rolling a new token deletes prior records.
Responses return a URL under `SITE_URL` (for example `https://velx.us/upload/image?...`).

Upload response is JSON:

```json
{
  "success": true,
  "url": "https://<your-convex-domain>/upload/image?id=<storageId>",
  "storageId": "<storageId>"
}
```

Optional environment variables:

- `UPLOAD_TOKEN_SALT`: required for minting/verifying upload JWTs.
- `IMAGE_MAX_BYTES`: max upload size in bytes (defaults to `10485760`, i.e. 10MB)

ShareX custom uploader example:

```json
{
  "Name": "velx.us images",
  "RequestURL": "https://velx.us/upload/image",
  "Body": "MultipartFormData",
  "FileFormName": "file",
  "ResponseType": "JSON",
  "URL": "$json:url$",
  "Headers": {
    "Authorization": "Bearer <upload-jwt-from-dashboard>"
  }
}
```

## Convex CLI

Use the Convex CLI to push your functions to a deployment. See everything the
Convex CLI can do by running `npx convex -h` in the repo root.
