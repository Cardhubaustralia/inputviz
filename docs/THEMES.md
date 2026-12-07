# Themes

> The theme engine lands in **Milestone 3**. This page will document the full
> schema then. Planned shape, for orientation:

Themes are JSON files in `assets/themes/` (built in) or
`%APPDATA%\inputviz\themes\` (yours). A JSON Schema file
(`assets/themes/theme.schema.json`) will let editors validate and autocomplete
them.

A theme defines:

- **colors**: background, key face/border/text, pressed face/text/glow,
  modifier highlight, mouse body/accent, default sector gradient
- **fonts**: family, size ratio, weight; bundled fonts only (OFL or similar)
- **key shape**: corner radius, border width, gap, shadow/glow, optional
  `pixel` rendering (crisp edges)
- **animation**: press depth, release fade (ms)
- **css** (optional): extra CSS, sanitized and scoped to the overlay

Import rules: schema version checked, colors validated, size-limited, and
**no remote URLs or scripts**.

Built-in themes: `the-finals`, `retro-nes`, `minimal-dark`, `neon-cyberpunk`,
`light-clean`.
