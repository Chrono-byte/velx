const sourceUrl = "https://forgejo.disilla.org/chrono/velx-us";

export const site = {
  name: "Velx",
  title: "Velx — The screen drawing app",
  description:
    "Draw, highlight, and explain over your apps with Velx, the screen drawing app for Linux and Windows.",
  url: "https://velx.us",
  imagePath: "/social-card.png",
  imageAlt: "Velx screen drawing app: draw on your screen with pens, highlighters, and shapes.",
  sourceUrl,
  guideUrl: `${sourceUrl}/src/branch/main/apps/desktop/docs/guide.md`,
};

export const siteMetadata = [
  { name: "description", content: site.description },
  { name: "theme-color", content: "#0b0d0d" },
  { property: "og:type", content: "website" },
  { property: "og:site_name", content: site.name },
  { property: "og:title", content: site.title },
  { property: "og:description", content: site.description },
  { property: "og:url", content: site.url },
  { property: "og:image", content: `${site.url}${site.imagePath}` },
  { property: "og:image:type", content: "image/png" },
  { property: "og:image:width", content: "1200" },
  { property: "og:image:height", content: "630" },
  { property: "og:image:alt", content: site.imageAlt },
  { name: "twitter:card", content: "summary_large_image" },
  { name: "twitter:title", content: site.title },
  { name: "twitter:description", content: site.description },
  { name: "twitter:image", content: `${site.url}${site.imagePath}` },
  { name: "twitter:image:alt", content: site.imageAlt },
];
