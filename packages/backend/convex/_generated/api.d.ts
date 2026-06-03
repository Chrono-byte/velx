/* eslint-disable */
/**
 * Generated `api` utility.
 *
 * THIS CODE IS AUTOMATICALLY GENERATED.
 *
 * To regenerate, run `npx convex dev`.
 * @module
 */

import type * as admins from "../admins.js";
import type * as auth from "../auth.js";
import type * as authHelpers from "../authHelpers.js";
import type * as healthCheck from "../healthCheck.js";
import type * as http from "../http.js";
import type * as imageUploadTokens from "../imageUploadTokens.js";
import type * as imageUploads from "../imageUploads.js";
import type * as images from "../images.js";
import type * as links from "../links.js";
import type * as privateData from "../privateData.js";
import type * as seeds from "../seeds.js";
import type * as signupCodes from "../signupCodes.js";
import type * as uploadAuthToken from "../uploadAuthToken.js";
import type * as userProfiles from "../userProfiles.js";

import type {
  ApiFromModules,
  FilterApi,
  FunctionReference,
} from "convex/server";

declare const fullApi: ApiFromModules<{
  admins: typeof admins;
  auth: typeof auth;
  authHelpers: typeof authHelpers;
  healthCheck: typeof healthCheck;
  http: typeof http;
  imageUploadTokens: typeof imageUploadTokens;
  imageUploads: typeof imageUploads;
  images: typeof images;
  links: typeof links;
  privateData: typeof privateData;
  seeds: typeof seeds;
  signupCodes: typeof signupCodes;
  uploadAuthToken: typeof uploadAuthToken;
  userProfiles: typeof userProfiles;
}>;

/**
 * A utility for referencing Convex functions in your app's public API.
 *
 * Usage:
 * ```js
 * const myFunctionReference = api.myModule.myFunction;
 * ```
 */
export declare const api: FilterApi<
  typeof fullApi,
  FunctionReference<any, "public">
>;

/**
 * A utility for referencing Convex functions in your app's internal API.
 *
 * Usage:
 * ```js
 * const myFunctionReference = internal.myModule.myFunction;
 * ```
 */
export declare const internal: FilterApi<
  typeof fullApi,
  FunctionReference<any, "internal">
>;

export declare const components: {
  betterAuth: import("@convex-dev/better-auth/_generated/component.js").ComponentApi<"betterAuth">;
};
