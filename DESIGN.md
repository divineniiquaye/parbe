# Design

This is the design reference for the Parbe interface: the public site, the workspace (admin app), the sign-in
flows and every shared component. Read it before any visual change, and before adding a screen or a control.

The tokens in `frontend/packages/brand/src` are the source of truth for values. This document explains what the
values are for and how to use them. If a token and this document disagree, change both in the same pull request.

## 1. Principles

1. **Clear before clever.** A workspace is used for hours by people who want to find a number, a person or a
   setting quickly. Prefer plain layout, strong type hierarchy and labelled controls to decoration.
2. **Calm surfaces, sharp type.** Warm, low-saturation surfaces sit under espresso text. Large display type is
   for headings, not for data.
3. **Flat by rule.** There are no shadows and no gradients. Depth comes from surface colour, borders and spacing.
4. **Accessible by default.** Contrast, focus, target size and status are part of each component, not a later
   pass. A control that fails these checks does not ship.
5. **One system.** Use the shared components and tokens. A new colour, size or radius is a new token, added
   deliberately.

## 2. Colour

Colours are CSS variables in `packages/brand/src/tokens.css` (Tailwind names: `bg-paper`, `text-ink`, and so on).
`packages/brand/src/palette.ts` holds the same values for TypeScript code that cannot read CSS variables.

### Palette and roles

| Token | Hex | Role |
| --- | --- | --- |
| `terracotta` | `#bc805a` | Brand accent: primary buttons, brand blocks, bar-chart series, the mark. |
| `sandy` | `#d4a47d` | Lighter accent: tags, selection fill, the mark on ink. |
| `sand` | `#c5ae8d` | Warm beige surfaces: image placeholders, feature bands, muted series. |
| `canvas` | `#e5d8bf` | Page background. Cards sit on it. |
| `taupe` | `#887b6c` | Icons and control borders on paper. Non-text UI that must be seen. |
| `mortar` | `#a99c8b` | Hairlines, table row dividers, popup borders. Secondary text on ink only. |
| `ink` | `#2a1d15` | Headings, primary text, inverted sections, the workspace sidebar. |
| `umber` | `#3d2b20` | Hover on ink surfaces and dark buttons. |
| `slate` | `#4e3f33` | Body text on light surfaces. |
| `paper` | `#fbf7f0` | Card, dialog and sheet surface. Warm white, never `#fff`. |
| `mist` | `#f1e9db` | Inputs, selects, table headers, hover and highlight fill. |
| `clay` | `#7e4a2c` | Links, focus ring, primary button hover. |
| `danger` | `#9b1c1c` | Destructive text and borders. A fill is used only for small pills. |

### Contrast

These ratios were measured from the token values. The components are built to meet them.

| Foreground on background | Ratio | Use |
| --- | --- | --- |
| `ink` on `paper` | 15.3 | Primary text on cards. |
| `slate` on `paper` | 9.4 | Body text on cards. |
| `slate` on `canvas` | 7.2 | Body text on the page background. |
| `clay` on `paper` | 6.8 | Links and the focus ring on light surfaces. |
| `danger` on `paper` | 7.6 | Error text. |
| `ink` on `terracotta` | 5.0 | Primary button label. |
| `ink` on `sandy` | 7.3 | Tag labels. |
| `sandy` on `ink` | 7.3 | Focus ring on ink surfaces. |
| `mortar` on `ink` | 6.1 | Secondary text on ink surfaces. |
| `taupe` on `paper` | 3.9 | Icons and control borders (non-text, needs 3:1). |
| `paper` on `terracotta` | 3.1 | **Not for text.** Use `ink` text on terracotta. |
| `mortar` on `paper` | 2.5 | **Not for text.** Hairlines and dividers only. |

Text needs 4.5:1 at body size and 3:1 at large sizes. Non-text UI, such as borders that carry meaning and icons,
needs 3:1.

### Rules

- Never use `#fff`, `#000` or a colour that is not a token in app code.
- Status is never shown by colour alone. Status pills carry a text label.
- Do not place text on `terracotta` in `paper`. Use `ink`.
- Use `ink` surfaces sparingly: one or two per screen, such as a sidebar or a call to action. Mark them with
  `data-tone="ink"` (the `Card` component does this for `tone="ink"`), so focus rings switch to `sandy`.

## 3. Typography

| Family | Token | Used for |
| --- | --- | --- |
| Anton | `font-display` | Large headings, through `DisplayHeading` (uppercase by design). |
| Inter | `font-sans` | Body text, labels and controls. |
| JetBrains Mono | `font-mono` | Small uppercase labels, codes and table column headers, through `MonoLabel`. |

Fonts load through `packages/brand/src/fonts.ts` with `display: swap`.

### Scale

| Name | Size | Line height | Tracking | Typical use |
| --- | --- | --- | --- | --- |
| `caption` | 12 px | 1.6 | -0.03em | Helper text, mono labels. |
| `body-sm` | 14 px | 1.3 | -0.011em | Dense tables, menus, secondary copy. |
| `body` | 16 px | 1.25 | normal | Default text, form input, buttons. |
| `subheading` | 18 px | 1.33 | normal | Card titles. |
| `subheading-lg` | 20 px | 1.2 | normal | Section titles inside a page. |
| `heading-sm` | 28 px | 1.3 | -0.03em | Page titles in the workspace. |
| `heading` | 40 px | 1.1 | -0.02em | Public-site section headings. |
| `heading-lg` | 48 px | 0.9 | -0.03em | Public-site page titles. |
| `display` | 80 px | 0.9 | -0.03em | Hero headings. |
| `display-xl` | 130 px | 0.9 | -0.03em | Hero headings on wide screens only. |

### Rules

- Body text is at least 16 px on the public site. Workspace tables may use 14 px for dense data.
- Do not set a font size outside the scale. Use a token class.
- Headings use `text-ink`. Secondary copy uses `text-slate`.
- Keep lines under about 75 characters for reading text.
- Use sentence case in headings, labels and buttons. All caps is for `MonoLabel` and `DisplayHeading` only.

## 4. Layout and spacing

- **Containers.** The public site is at most 1200 px wide (`container-page`). The workspace content is at most
  1680 px (`container-admin`). Single workspace forms are at most 960 px (`container-form`).
- **Section spacing** is 80 px (`spacing-section`). **Card padding** is 24 px (`spacing-card`).
- **Breakpoints** use the Tailwind defaults, plus `3xl` at 1920 px.
- **Tables.** From `xl` up, a table scrolls horizontally inside its own wrapper. Below `xl`, each row stacks
  into a card. The page itself never scrolls sideways.
- **Grids** collapse to one column below the `md` breakpoint.
- **Gaps.** Use 8, 12, 16, 24 and 32 px steps between related items. Use section spacing only between sections.

### Required checks

Every layout change is checked at two widths: **360 px** (a small phone) and **1440 px** (a desktop). At
neither width may the page scroll horizontally, and text may not overlap or clip.

## 5. Shape, surfaces and depth

| Token | Value | Used for |
| --- | --- | --- |
| `radius-btn` | 8 px | Filled buttons. |
| `radius-btn-sm` | 4 px | Ghost and link buttons, inputs, selects, menu items. |
| `radius-card-sm` | 24 px | Dense cards, table wrappers, popovers and menus. |
| `radius-card` | 32 px | Standard cards and dialogs. |
| `radius-card-lg` | 64 px | Large feature cards. |
| `radius-pill` | 48 px | Navigation pill and pill tabs. |
| `radius-tag` | 64 px | Tags and status pills. |

- No `box-shadow` anywhere. Separate surfaces with colour (`paper` on `canvas`), a `mortar` hairline, or space.
- Borders are 1.5 px for controls (buttons, inputs, checkboxes) and 1 px for dividers and popups.
- Cards sit on `canvas` and are `paper`. Inputs and selects are `mist` with a `taupe` border.

## 6. Motion

- Easing is `ease-out-quart` (`cubic-bezier(0.25, 1, 0.5, 1)`).
- Durations: 150 ms for hover, focus and colour changes; 240 ms for larger movement such as dialogs.
- Motion conveys state. Do not animate for decoration.
- Respect `prefers-reduced-motion`. The components use Tailwind's `motion-reduce:` variant to drop transitions and
  press effects. New animation must do the same.

## 7. Components

Use these from `frontend/packages/ui` before writing a new control. Import them from the package index.

| Need | Component | Notes |
| --- | --- | --- |
| Action | `Button`, `ButtonLink` | Variants `primary`, `dark`, `ghost`, `link`, `inverse`, `danger`. One primary action per view. |
| Container | `Card` | `tone`: `paper` (default), `ink`, `mist`, `sand`. `size`: `sm`, `md`, `lg`. |
| Container | `Table` | Keeps a `mist` header. Stacks into cards below `xl`. |
| Heading | `DisplayHeading`, `SectionHeading`, `MonoLabel` | Use the scale, not custom sizes. |
| Form | `Field`, `FieldLabel`, `FieldDescription`, `FieldError`, `Input`, `Textarea`, `Select`, `Combobox`, `Checkbox`, `Switch` | Every control has a label. Inputs are 44 px high. Errors sit beside the field in `FieldError`. |
| Code entry | `OtpInput` | Six single-character boxes that accept paste and one-time-code autofill. |
| Overlay | `Dialog`, `Sheet`, `Popover`, `Menu` | Popups stack on `POPUP_LAYER` from `layers.ts`. |
| Navigation | `Tabs` | Pill tabs, 44 px high. |
| Disclosure | `Accordion` | Expandable sections; 44 px rows. |
| Feedback | `toastManager`, `ToastProvider`, `useToast` | For results of an action that is not visible on screen. Errors also stay on the form. |
| Status | `StatusPill`, `Tag` | `StatusPill` takes a text label. Its domains (`member.role`, `invitation.status`) are defined in `status-pill.tsx`. `Tag` is ink on sandy. |
| Data | `StatTile`, `MeterBar`, `BarChart` | Show the number and its label together. Bar-chart tones are `ink` and `terracotta`. |
| Empty | `EmptyState` | Say what is missing and what to do next. |
| Brand | `Logo`, `Mark` | From `@parbe/brand`. Do not recolour or stretch the mark. |

### Component rules

- **Buttons.** One primary action per view. Destructive actions use `danger`, and ask for confirmation in a
  `Dialog`. Disabled buttons still show their label.
- **Forms.** Validate on submit and on blur. Keep the user's input after an error. On long forms, show the first
  error at the top and move focus to it.
- **Tables.** Left-align text, right-align numbers, and keep one header row. A sortable header is a button.
- **Overlays.** Use the shared overlay components; do not build a custom popup. Each overlay closes with Escape and
  returns focus to the control that opened it. Check this when you add one.
- **Empty states.** Use one sentence for the state and one action for the next step.
- **Loading.** Show structure first (a skeleton or the old content dimmed), never a blank page.

## 8. Accessibility

These are non-negotiable for every component and screen.

- **Contrast.** Meet the ratios in section 2.
- **Focus.** Every interactive element has a visible focus ring: `clay` on light surfaces, `sandy` on ink
  surfaces (`data-tone="ink"`). The ring is never removed without a replacement.
- **Targets.** Interactive targets are at least 44 px square on touch layouts. Controls use `min-h-11` or `h-11`.
- **Names.** Every control, icon button and image has an accessible name. Decorative icons are hidden from
  assistive technology.
- **Keyboard.** Every action works with a keyboard, in a logical order. Overlays follow the rule in section 7.
- **Status.** Never by colour alone. Pills and icons carry text.
- **Language.** Errors say what happened and how to fix it. Avoid jargon and internal ids.
- **Motion.** Honour reduced motion (section 6).
- **Zoom.** Layouts stay usable at 200% text size.

## 9. Voice and copy

- Plain English, short sentences, second person for instructions.
- Sentence case for headings, labels and buttons. Use a verb for buttons ("Save changes", "Invite member").
- Name the object, not the system: "Invite member", not "Create invitation record".
- Errors name the field and the fix: "Enter an email address like name@example.com."
- Do not use exclamation marks in product copy.

## 10. Changing the look

- A restyle changes tokens in `tokens.css`, not components. Components read tokens, so one change reaches every
  screen.
- A new colour, size or radius is added as a token first, with a comment that states its role, and then used.
- Re-measure contrast for any colour change. Update the table in section 2 with the new ratios.
- Keep the flat rule: no shadows, no gradients.
- If the palette changes, update `palette.ts` in the same change, since it must match `tokens.css`.

## 11. Checklist for a UI change

- [ ] Uses tokens and components from `packages/brand` and `packages/ui`; no hard-coded colours or sizes.
- [ ] Text meets the contrast ratios in section 2, and `paper` text is not used on `terracotta`.
- [ ] Every control has a label and a visible focus ring; targets are 44 px on touch layouts.
- [ ] Status is shown with text, not colour alone.
- [ ] Loading, empty, error and forbidden states exist where data is shown.
- [ ] Checked at 360 px and 1440 px with no horizontal page scroll; the two widths are noted in the pull request.
- [ ] Reduced motion is respected; no shadows or gradients were added.
- [ ] Copy follows section 9.
- [ ] `mise run check:frontend` and `mise run test:frontend` pass.
