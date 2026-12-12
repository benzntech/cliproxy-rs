# Tasks: OmniRoute-Style Combos, Routing & Multi-Provider Dashboard UI

**Input**: `specs/002-omniroute-dashboard-ui/plan.md`, `specs/002-omniroute-dashboard-ui/spec.md`

- [x] T001 Expand `PROVIDER_PRESETS` (add Groq, Together, Mistral, Nvidia NIM, Ollama) and add `moveItem` + `parseOmniRouteHTML` pure helpers in `ui/src/core.ts`
- [x] T002 [P] Add unit tests for `parseOmniRouteHTML`, `moveItem`, and expanded `PROVIDER_PRESETS` in `ui/src/core.test.ts`
- [x] T003 [US1] [US2] Create `ui/src/pages/Routing.svelte` with OmniRoute-style KPI cards, Reset Cooldowns action, visual Combos builder (create/edit/delete/reorder targets), and Models & Credentials health tables
- [x] T004 [US1] Register `routing` route in `ui/src/store.svelte.ts` and `ui/src/App.svelte`, and point `Providers.svelte` "Routing" link to `#routing`
- [x] T005 [US3] Enhance `ui/src/pages/Providers.svelte` to allow adding an API key (with weight) and adding/removing models on existing provider groups in place
- [x] T006 Run `npm test`, `npm run check`, `npm run build` (updating `ui/scripts/size.mjs` budget if needed), and `cargo check -p cpa-server`
