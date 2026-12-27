#!/usr/bin/env bun

declare const IMOY_BUNDLED: boolean

if (typeof IMOY_BUNDLED === "undefined") await import("../../product/preload")
await import("./main")
