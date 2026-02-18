import { httpRouter } from "convex/server";

import { authComponent, createAuth } from "./auth";
import { getImageRoute, uploadImageRoute } from "./images";
import { resolveHttp } from "./links";

const http = httpRouter();

authComponent.registerRoutes(http, createAuth, { cors: true });
http.route({
  path: "/upload/image",
  method: "POST",
  handler: uploadImageRoute,
});
http.route({
  path: "/upload/image",
  method: "GET",
  handler: getImageRoute,
});
http.route({
  path: "/resolve/link",
  method: "GET",
  handler: resolveHttp,
});

export default http;
