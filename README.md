# velx.us

Folder-based short links with a TanStack Router frontend, Convex backend, and Better Auth.

## Features

- **TypeScript** - For type safety and improved developer experience
- **TanStack Router** - File-based routing with full type safety
- **TailwindCSS** - Utility-first CSS for rapid UI development
- **shadcn/ui** - Reusable UI components
- **Convex** - Reactive backend-as-a-service platform
- **Authentication** - Better Auth
- **Oxlint** - Oxlint + Oxfmt (linting & formatting)
- **Turborepo** - Optimized monorepo build system

## Getting Started

Use Bun 1.3.14 (the version pinned in `package.json`). Install the workspace dependencies:

```bash
bun install
```

For CI and deployments, use `bun install --frozen-lockfile`.

## Convex Setup

This project uses Convex as a backend. You'll need to set up Convex before running the app:

```bash
bun run dev:setup
```

Follow the prompts to create a new Convex project and connect it to your application.

Copy environment variables from `packages/backend/.env.local` to `apps/web/.env`.
Then ensure these values are set:

- `VITE_CONVEX_URL`
- `VITE_CONVEX_SITE_URL`
- `SITE_URL`
- `BETTER_AUTH_SECRET`

Then, run the development server:

```bash
bun run dev
```

Open [http://localhost:3001](http://localhost:3001) in your browser to see the web application.
Your app will connect to the Convex cloud backend automatically.

## Git Hooks and Formatting

- Format and lint fix: `bun run check`

## Project Structure

```
velx-us/
├── apps/
│   ├── web/         # Frontend application (React + TanStack Router)
│   ├── desktop/     # Rust desktop screen drawing app
├── packages/
│   ├── backend/     # Convex backend functions and schema
```

## Link Management

- Visit `/admin` to manage links (requires Better Auth login).
- Add or update links by folder path and slug.

## Available Scripts

- `bun run dev`: Start all applications in development mode
- `bun run build`: Build all applications
- `bun run dev:web`: Start only the web application
- `bun run dev:setup`: Setup and configure your Convex project
- `bun run check-types`: Check TypeScript types across all apps
- `bun run check`: Run Oxlint and Oxfmt

## Desktop app

The Rust desktop app is included in `apps/desktop`. See the
[desktop README](apps/desktop/README.md) for platform prerequisites and setup.

- `bun run dev:desktop`: Run the desktop app
- `bun run build:desktop`: Build its release binary
- `bun run check:desktop`: Run Rust formatting and Clippy checks
- `bun run test:desktop`: Run Cargo tests
- `bun run build:web`: Build only the web app (also used by Vercel)

The general `dev`, `build`, and `check-types` tasks include the desktop workspace.
Use the web-specific commands on machines without Rust and its native dependencies.
