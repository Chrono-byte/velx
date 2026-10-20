import tailwindcss from "@tailwindcss/vite";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import react from "@vitejs/plugin-react";
import path from "node:path";
import { defineConfig, loadEnv } from "vite";

import { site, siteMetadata } from "./src/lib/site";

export default defineConfig(({ mode }) => {
  const env = loadEnv(mode, process.cwd(), "");
  const convexSiteUrl = env.VITE_CONVEX_SITE_URL || "https://shiny-grasshopper-762.convex.site";

  return {
    plugins: [
      tailwindcss(),
      tanstackRouter({}),
      react(),
      {
        name: "site-metadata",
        transformIndexHtml(html) {
          return {
            html,
            tags: [
              { tag: "title", children: site.title, injectTo: "head" },
              ...siteMetadata.map((attrs) => ({ tag: "meta", attrs, injectTo: "head" as const })),
              { tag: "link", attrs: { rel: "canonical", href: site.url }, injectTo: "head" },
              {
                tag: "link",
                attrs: { rel: "icon", href: "/favicon.svg", type: "image/svg+xml" },
                injectTo: "head",
              },
            ],
          };
        },
      },
    ],
    resolve: {
      alias: {
        "@": path.resolve(__dirname, "./src"),
      },
    },
    server: {
      port: 3001,
      proxy: {
        "/upload/image": {
          target: convexSiteUrl,
          changeOrigin: true,
        },
      },
    },
  };
});
