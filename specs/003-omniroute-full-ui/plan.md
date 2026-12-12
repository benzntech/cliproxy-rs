# Implementation Plan: Full OmniRoute Settings, Target Weights, Playground & Health Filters

**Branch**: `003-omniroute-full-ui` | **Date**: 2026-12-09 | **Spec**: [spec.md](./spec.md)

## Summary

Extend `ui/src/core.ts`, `ui/src/pages/Routing.svelte`, and `ui/src/pages/Plugins.svelte` to support the full `omniroute-router` config schema, target weights, provider/model `<datalist>` suggestions, an inline **Test combo** playground, one-click combo copy, and health table search/status filters.

## Project Structure

```text
ui/src/
├── core.ts               # Update ComboTarget/ComboEntry with weight; add OmniRouteSettings parse/serialize + filterHealthRows + targetSuggestions
├── core.test.ts          # Unit tests for weight, OmniRouteSettings, filterHealthRows, targetSuggestions
└── pages/
    ├── Routing.svelte    # Full OmniRoute settings, target weight, datalist suggestions, Test combo playground, copy chip, health filters
    └── Plugins.svelte    # Sync health-first, weight, and OmniRouteSettings in omniroute-router Configure form
```
