# AGENTS.md

Operational guide for coding agents working in this repository.

## Repository Snapshot

- Monorepo managed with `pnpm` workspaces and Turborepo.
- Frontend app: `apps/web` (Vite + React + TanStack Router).
- Backend: `packages/backend` (Convex functions + Better Auth).
- Shared env package: `packages/env`.
- Shared TS config package: `packages/config`.
- Language: TypeScript with strict settings.

## Toolchain and Runtime

- Package manager: `pnpm` (`packageManager` is pinned in root `package.json`).
- Task runner: `turbo`.
- Linting: `oxlint`.
- Formatting: `oxfmt`.
- Type checking: `tsc` (workspace-level via Turbo, web-level via direct script).
- Backend runtime/dev: Convex (`convex dev`).
- Frontend runtime/dev: Vite (`vite dev`).

## Install

- From repo root: `pnpm install`.

## Core Commands (Root)

- `pnpm run dev` - start workspace dev tasks through Turbo.
- `pnpm run build` - build all packages/apps with Turbo.
- `pnpm run check-types` - run type checks across workspaces.
- `pnpm run check` - run `oxlint` and then format via `oxfmt --write`.
- `pnpm run dev:web` - run only web app dev task.
- `pnpm run dev:server` - run only backend Convex dev task.
- `pnpm run dev:setup` - interactive Convex setup (`--configure --until-success`).

## Package-Level Commands

### `apps/web`

- `pnpm --filter web dev` - run Vite dev server.
- `pnpm --filter web build` - run web production build.
- `pnpm --filter web serve` - preview built web app.
- `pnpm --filter web check-types` - run `tsc --noEmit` for web only.

### `packages/backend`

- `pnpm --filter @velx-us/backend dev` - run Convex dev.
- `pnpm --filter @velx-us/backend dev:setup` - configure Convex project.

## Lint / Format Expectations

- Always run from root before finishing: `pnpm run check`.
- `pnpm run check` currently auto-writes formatting changes.
- If formatting changed files, include those changes in the same PR/commit.
- There is no custom oxlint rule override yet; default rule set applies.

## Tests and Single-Test Execution

- There is currently no test runner configured and no `test` script in workspace packages.
- No `*.test.*` or `*.spec.*` files are present at time of writing.
- Because of that, a “single test” command does not currently exist.
- If you add tests, prefer package-scoped scripts and document them in this file.
- Suggested future convention:
  - Add `test` and `test:watch` scripts per package.
  - Add a single-test pattern script (framework dependent), e.g. path/name filter args.

## TypeScript and Type Safety Rules

- Respect strict mode across the repo (`strict: true`).
- Keep `noUncheckedIndexedAccess` implications in mind when indexing arrays/records.
- Avoid `any`; use explicit interfaces/types and narrow unknown values.
- Use `type` imports where appropriate (existing code uses `import type`).
- Preserve ESM and `verbatimModuleSyntax`; avoid CommonJS patterns.
- Keep module boundaries clear between app and package exports.

## Import Conventions

- Follow existing grouping pattern:
  - Third-party imports first.
  - Then internal alias imports (e.g. `@/...`, `@velx-us/...`).
  - Then relative imports.
- Keep one blank line between logical groups.
- Prefer named imports unless module default export is already established.
- In React files, avoid unused React namespace imports (React 19 + JSX transform).

## Naming Conventions

- Components: `PascalCase` function names.
- Utility/helper functions: `camelCase`.
- Constants: `UPPER_SNAKE_CASE` for shared immutable constants.
- File naming in web components/routes follows existing patterns:
  - UI/component files often use kebab-case filenames.
  - TanStack route files follow router naming conventions (e.g. `__root.tsx`, `$.tsx`).
- Convex exports should use descriptive action names (`query`, `mutation`, `httpAction`).

## React / Frontend Patterns

- Use functional components and hooks.
- Keep route-level logic in route files, reusable UI in `components`.
- Reuse local UI primitives under `apps/web/src/components/ui`.
- Use `@/` alias for app-local imports when possible.
- Keep forms consistent with existing TanStack Form usage.
- Surface user-facing errors via toasts/messages rather than silent failures.

## Backend / Convex Patterns

- Validate and normalize input before persistence.
- Enforce auth at handler boundaries; existing pattern throws `Unauthorized`/`Forbidden`.
- Keep schema/index changes in sync with query patterns.
- Prefer small helper functions for repeated normalization/authorization logic.
- Return stable payload shapes from queries/mutations.

## Error Handling Guidelines

- Fail fast for invalid input and unauthorized access.
- Throw explicit `Error` messages that are actionable and consistent.
- In UI async handlers, wrap mutations in `try/catch` and show user feedback.
- Do not swallow errors silently.
- For recoverable frontend flows, provide fallback UI states.

## Formatting and Style

- Use project formatter/linter output as source of truth (`oxfmt`, `oxlint`).
- Keep semicolon usage consistent with existing files (currently semicolon-terminated).
- Prefer early returns for guard clauses.
- Avoid excessive inline comments; code should be self-explanatory.
- Keep functions focused and avoid deep nesting.

## Environment and Secrets

- Required setup is documented in `README.md`.
- Do not hardcode secrets or tokens.
- Use env variables for configuration (`SITE_URL`, `BETTER_AUTH_SECRET`, etc.).
- Treat `.env*` values as sensitive; never print or commit secrets.

## Generated Files

- Treat Convex generated files under `packages/backend/convex/_generated` as generated artifacts.
- Do not hand-edit generated code unless there is a clear documented reason.

## Agent Workflow Checklist

- Read relevant package `package.json` before running commands.
- Prefer narrow, package-filtered commands while iterating.
- After code changes, run at minimum:
  - `pnpm run check`
  - `pnpm run check-types`
- If changes are web-only, also run package-scoped checks/build as needed.
- If changes affect Convex schema/functions, validate via backend dev flow.
- Update docs (including this file) when command/style conventions change.
