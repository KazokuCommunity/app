---
name: "ZokuLauncher — Nocturne Pyre"
description: "Dark-mode desktop Minecraft launcher design system with blood-orange and ember-amber accents on deep obsidian-plum surfaces."
---

## Overview

ZokuLauncher is a custom desktop Minecraft launcher built for a dedicated survival and modded community. The visual direction pairs deep obsidian-plum dark surfaces with a high-energy red-orange to amber-orange accent spectrum ("Nocturne Pyre"). The interface feels tactile, fast, and focused: atmospheric server artwork sits at the top, live server telemetry is scannable at a glance, and a prominent pill-shaped Play dock anchors the bottom edge.

## Colors

The palette anchors on deep neutral dark surfaces (`surface` and `surface-container` tiers) to prevent halation while making red-orange (`brand-red`, `brand-orange`) and warm amber (`secondary`) actions pop. Semantic green (`success`) is reserved strictly for live server online indicators.

```yaml
colors:
  brand-red: "#FF3D00"
  brand-orange: "#FF7A00"
  brand-amber: "#FFA726"
  success: "#22C55E"
  primary: "#FF8F73"
  on-primary: "#5E1000"
  primary-container: "#FF7856"
  on-primary-container: "#490B00"
  secondary: "#F7A01E"
  on-secondary: "#4A2C00"
  secondary-container: "#865300"
  on-secondary-container: "#FFF6F0"
  error: "#FF6E84"
  on-error: "#490013"
  error-container: "#A70138"
  on-error-container: "#FFB2B9"
  background: "#110D10"
  on-background: "#FEF4F8"
  surface: "#110D10"
  surface-dim: "#110D10"
  surface-bright: "#312A2F"
  surface-container-lowest: "#000000"
  surface-container-low: "#161215"
  surface-container: "#1D181C"
  surface-container-high: "#231E22"
  surface-container-highest: "#2A2428"
  on-surface: "#FEF4F8"
  surface-variant: "#2A2428"
  on-surface-variant: "#B1A9AD"
  outline: "#7B7377"
  outline-variant: "#4C464A"
  inverse-surface: "#FFF7F9"
  inverse-on-surface: "#595357"
```

## Typography

**Hubot Sans** delivers bold, condensed geometric authority for season titles, server names, and primary launch actions. **Cabin** handles all UI navigation, descriptions, and patch notes with clean humanist legibility. **Source Code Pro** formats server IPs, ping latency, player counts, RAM allocation, and modpack versions with tabular precision.

```yaml
typography:
  display-lg:
    fontFamily: "Hubot Sans"
    fontSize: 40px
    fontWeight: 800
    lineHeight: 44px
    letterSpacing: -0.5px
  display-lg-mobile:
    fontFamily: "Hubot Sans"
    fontSize: 28px
    fontWeight: 800
    lineHeight: 34px
    letterSpacing: -0.25px
  headline-lg:
    fontFamily: "Hubot Sans"
    fontSize: 24px
    fontWeight: 700
    lineHeight: 30px
    letterSpacing: -0.2px
  headline-md:
    fontFamily: "Hubot Sans"
    fontSize: 18px
    fontWeight: 700
    lineHeight: 24px
    letterSpacing: 0px
  title-md:
    fontFamily: "Cabin"
    fontSize: 15px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0px
  body-md:
    fontFamily: "Cabin"
    fontSize: 14px
    fontWeight: 400
    lineHeight: 21px
    letterSpacing: 0px
  body-sm:
    fontFamily: "Cabin"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 18px
    letterSpacing: 0.1px
  label-lg:
    fontFamily: "Hubot Sans"
    fontSize: 15px
    fontWeight: 700
    lineHeight: 20px
    letterSpacing: 0.4px
  label-sm:
    fontFamily: "Cabin"
    fontSize: 12px
    fontWeight: 600
    lineHeight: 14px
    letterSpacing: 0.4px
  mono-md:
    fontFamily: "Source Code Pro"
    fontSize: 13px
    fontWeight: 500
    lineHeight: 18px
    letterSpacing: 0px
  mono-sm:
    fontFamily: "Source Code Pro"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0px
```

## Layout & Spacing

The desktop shell uses a fixed 220px left navigation rail paired with a fluid main content viewport and a sticky bottom launch dock. All spacing follows a strict 4px/8px grid.

```yaml
spacing:
  gutter-xs: 4px
  gutter-sm: 8px
  gutter-md: 16px
  gutter-lg: 24px
  gutter-xl: 32px
  section: 40px
  page-margin: 24px
```

## Elevation & Depth

Hierarchy relies on tonal surface stepping (`surface` → `surface-container-low` → `surface-container` → `surface-container-high`) paired with subtle `1px` `outline-variant` borders. Hero banners use a dark bottom-up scrim so white and warm-light typography stays crisp over detailed Minecraft voxel artwork.

## Shapes

Cards and hero containers use generous `12px`–`16px` rounded corners (`md`, `lg`), while primary Play CTAs, server status pills, and version badges use full pill rounding (`full`) for immediate visual contrast against rectangular content cards.

```yaml
rounded:
  sm: 6px
  DEFAULT: 10px
  md: 12px
  lg: 16px
  xl: 24px
  full: 9999px
```

## Motion & Micro-interaction

Interactions feel snappy and mechanical. Hover states on server cards and sidebar items resolve in `120ms`, while primary Play button feedback and modal/drawer transitions settle in `220ms` with smooth deceleration.

```yaml
motion:
  state-change:
    duration: 120ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 220ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 150ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
```

## Voice & Content Strategy

Copy is written in natural, energetic Indonesian mixed with standard Minecraft community terms (`Modpack`, `Patch Notes`, `Ping`, `Fabric`, `Play`). Headings use sentence case or crisp title case; action buttons use direct verbs (`Mainkan Sekarang`, `Salin IP`, `Lihat Detail`). Metrics like player counts (`428/1.000`), ping (`24ms`), and RAM (`6 GB`) always use monospace tabular formatting.

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Avatar** → `@components/avatar.html` — `avatar-image`, `avatar-editable`
- **Badge** → `@components/badge.html` — `badge-numeric`, `badge-dot`
- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Card** → `@components/card.html` — `card-elevated`, `card-action`, `card-interactive`, `card-interactive-2`
