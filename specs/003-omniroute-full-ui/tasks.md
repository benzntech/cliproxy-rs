# Tasks: Full OmniRoute Settings, Target Weights, Playground & Health Filters

- [x] T001 Update `ComboTarget` (`weight`), add `OmniRouteSettings` (`parseOmniRouteSettings`, `serializeOmniRouteSettings`), `targetSuggestions`, and `filterHealth` helpers in `ui/src/core.ts`
- [x] T002 [P] Add unit tests for weighted combo targets, `OmniRouteSettings`, `targetSuggestions`, and `filterHealth` in `ui/src/core.test.ts`
- [x] T003 [US1] [US2] [US3] Update `ui/src/pages/Routing.svelte` with `health-first` + target `weight`, full `omniroute-router` settings, `<datalist>` provider/model suggestions, Test combo playground, combo copy button, and health search/status filters
- [x] T004 [US1] Update `ui/src/pages/Plugins.svelte` `omniroute-router` form to include `health-first`, target `weight`, and `OmniRouteSettings`
- [x] T005 Run `npm test`, `npm run check`, `npm run build` (adjusting `ui/scripts/size.mjs` budget if needed), and `cargo check -p cpa-server`
