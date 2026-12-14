# Design Tokens and Brand Contract — Ebaar Homes

**Source of truth for layout language:** `docs/design/DESIGN.md` (brutalist editorial: flat surfaces, no shadows, oversized uppercase display type, generous radii, mono labels). Its **colours are retired**: this file replaces the monochrome + mint/yellow palette with the Ebaar Homes earthy palette (§3). Where DESIGN.md and this file disagree, this file wins. `packages/brand` and `packages/ui` implement exactly this. Rewritten for the Ebaar pivot (L10, task EB-01); earlier SuperHost brand rules are void. §8 adds the guest-engagement patterns (lane L11) and wins over §6–§7 where they differ.

---

## 1. Brand

| | |
|---|---|
| Legal name | **Ebaar Homes Limited** (footer, terms, emails' sign-off) |
| Display name | **Ebaar Homes** in prose; `EBAAR` in the wordmark with `HOMES` as the descriptor |
| Tagline | **Apartments that feel like home.** |
| Descriptor | Short-let homes, booked direct |
| Voice | Warm, plain, specific. Short sentences. Facts over adjectives ("Two bedrooms. Garden. Ten minutes to Oxford Street."). Talks to guests as a host who knows the house. No exclamation marks, no emoji, no "luxury/unforgettable/seamless/curated". Never promises what the product does not do (no instant booking, no online payment, no "best price" claims). |
| Channel names | Airbnb, Booking.com etc. appear only as plain text in the admin, never on the website and never as logos. |

### 1.1 Mark — "the arch"

A flat doorway on a 24×24 grid, reusing the old dome-topped block geometry: body `x 3–21, y 9–21` + half-disc roof (centre 12,9, r 9) = an arched doorway; an **ink door** cut in at `x 9.5–14.5, y 13–21` with a half-disc top (centre 12,13, r 2.5). Reads as a doorway / a home / an "e" counter at small sizes.

- `MarkSolid` — terracotta body, ink door (default; on canvas, paper, sand).
- `MarkInverse` — sandy body, ink door (on ink).
- `MarkMono` — `currentColor` body, door knocked out (favicons ≤ 32px, single-colour print).

Clear space = 25% of mark height. Minimum 16px. Favicon / app icon / OG: `MarkSolid` centred on canvas.

### 1.2 Wordmark and lockup

`EBAAR` in Anton, uppercase, tracking −0.01em, line-height 0.9, ink (sandy on ink). Lockup: mark left, 0.35× cap-height gap, wordmark, then a 1px mortar rule and `HOMES` in JetBrains Mono 12px uppercase slate (mortar-on-ink → greige `text-mortar` on ink). `<Logo variant="lockup|wordmark|mark" tone="dark|light" />` in `@superhost/brand`, inline SVG with `role="img" aria-label="Ebaar Homes"`. No gradients, no shadows. If the owner supplies a logo file later, it replaces the mark only through `packages/brand`.

Package scopes stay `@superhost/*` and crates stay `superhost*` (internal names, never shown to users; `development-plan.md` §13.1). Every **user-facing** string says Ebaar Homes.

---

## 2. Fonts (`next/font/google`, self-hosted at build) — unchanged

| Role | Family | Weights | CSS var | Notes |
|---|---|---|---|---|
| Display | **Anton** | 400 | `--font-display` | Only ≥ 40px (admin) / ≥ 48px (web). Always uppercase. |
| Body/UI | **Inter** (variable) | 400, 450, 500, 600 | `--font-sans` | |
| Mono | **JetBrains Mono** | 400, 500 | `--font-mono` | Labels, tags, refs (`EB-7K3Q9P`), prices and dates in tables. |

---

## 3. Colour tokens — `packages/brand/src/tokens.css`

Owner palette (six colours) plus five derived tokens the palette needs to be usable (an ink, a body-text brown, a card white, a recessed linen, a dark terracotta for text and focus) and danger. **Removed:** `mint`, `voltage`, `smoke`, `graphite`, `ash` — EB-01 deletes them and replaces every use (§3.3). App code still uses only token utilities, never hex.

```css
@theme {
  /* Owner palette */
  --color-terracotta: #BC805A; /* dominant brand: primary buttons, brand blocks, tentative bars, mark */
  --color-sandy:      #D4A47D; /* lighter accent: tags, positive status, range fill, mark on ink */
  --color-sand:       #C5AE8D; /* warm beige "textured" surfaces: photo placeholders, feature bands, checked-out bars */
  --color-canvas:     #E5D8BF; /* cream/ivory: page background (recessed under cards) */
  --color-taupe:      #887B6C; /* darker accent: icons, control borders on paper, dividers that must be seen */
  --color-mortar:     #A99C8B; /* warm grey: hairlines, table dividers, block hatching; secondary text on ink only */

  /* Derived (Ebaar pivot) */
  --color-ink:        #2A1D15; /* espresso: headings, primary text, inverted sections, admin sidebar */
  --color-umber:      #3D2B20; /* hover on ink surfaces/buttons */
  --color-slate:      #4E3F33; /* walnut: body text on light surfaces (name kept for utility continuity) */
  --color-paper:      #FBF7F0; /* card surface (warm white, never pure #fff) */
  --color-mist:       #F1E9DB; /* linen: inputs, table header, weekend columns, nav pill track */
  --color-clay:       #7E4A2C; /* dark terracotta: links, focus ring, attention pills, primary hover */
  --color-danger:     #9B1C1C; /* destructive text/borders; fill only as small pills */
}
```

`packages/brand/src/palette.ts` mirrors these hex values for `next/og` (keep in sync). `::selection { background: var(--color-sandy); color: var(--color-ink); }`. Focus: `:focus-visible { outline: 2px solid var(--color-clay); outline-offset: 2px; }`; on ink surfaces `outline-color: var(--color-sandy)`. Body: `background: var(--color-canvas); color: var(--color-ink)`.

Rest of `@theme` (fonts, type scale, radii, motion) is unchanged from the previous contract. Layout tokens change (§7.1):

```css
  --container-page: 1200px;   /* website */
  --container-admin: 1680px;  /* admin content max */
  --container-form: 960px;    /* admin single forms */
  --breakpoint-3xl: 1920px;
```

### 3.1 Contrast (WCAG 2.2, computed with the relative-luminance formula; AA = 4.5 body text, 3.0 large text ≥ 24px / 19px bold and non-text UI)

| Foreground / background | Hex | Ratio | Verdict | Use |
|---|---|---:|---|---|
| ink / paper | #2A1D15 / #FBF7F0 | 15.30 | AAA | text on cards |
| ink / mist | #2A1D15 / #F1E9DB | 13.56 | AAA | input text, table header |
| ink / canvas | #2A1D15 / #E5D8BF | 11.60 | AAA | headings, text on page |
| slate / paper | #4E3F33 / #FBF7F0 | 9.44 | AAA | **body text on cards** |
| slate / mist | #4E3F33 / #F1E9DB | 8.36 | AAA | descriptions in inputs/headers, block labels |
| slate / canvas | #4E3F33 / #E5D8BF | 7.16 | AAA | **body text on page** |
| ink / sand | #2A1D15 / #C5AE8D | 7.64 | AAA | text on sand bands, checked-out bars |
| ink / sandy | #2A1D15 / #D4A47D | 7.32 | AAA | tag / positive pill text, range fill |
| ink / terracotta | #2A1D15 / #BC805A | 4.96 | AA | **primary button text**, tentative bar labels, terracotta pills |
| paper / ink | #FBF7F0 / #2A1D15 | 15.30 | AAA | text on ink sections, confirmed bars |
| paper / umber | #FBF7F0 / #3D2B20 | 12.57 | AAA | hover on ink |
| canvas / ink | #E5D8BF / #2A1D15 | 11.60 | AAA | secondary heading on ink |
| sandy / ink | #D4A47D / #2A1D15 | 7.32 | AAA | active nav item text, accents on ink |
| mortar / ink | #A99C8B / #2A1D15 | 6.08 | AA | **secondary text on ink** (replaces smoke) |
| paper / clay | #FBF7F0 / #7E4A2C | 6.77 | AA | attention pill, primary hover |
| clay / paper | #7E4A2C / #FBF7F0 | 6.77 | AA | links on cards |
| clay / mist | #7E4A2C / #F1E9DB | 6.00 | AA | links in panels |
| clay / canvas | #7E4A2C / #E5D8BF | 5.13 | AA | links on page |
| danger / paper | #9B1C1C / #FBF7F0 | 7.63 | AAA | errors, destructive buttons |
| danger / mist | #9B1C1C / #F1E9DB | 6.76 | AA | field errors |
| danger / canvas | #9B1C1C / #E5D8BF | 5.79 | AA | errors on page |
| paper / danger | #FBF7F0 / #9B1C1C | 7.63 | AAA | urgent pill |
| terracotta / ink | #BC805A / #2A1D15 | 4.96 | AA | terracotta text on ink (headlines, labels) |
| taupe / paper | #887B6C / #FBF7F0 | 3.86 | non-text only | icons, input borders on paper (≥ 3.0) |
| clay ring / canvas, paper | — | 5.13 / 6.77 | non-text ✓ | focus ring |
| sandy ring / ink | — | 7.32 | non-text ✓ | focus ring on ink |
| **paper / terracotta** | #FBF7F0 / #BC805A | **3.09** | **fails text** | never white text on terracotta (large display ≥ 48px only) |
| **terracotta / paper** | #BC805A / #FBF7F0 | **3.09** | **fails text** | never terracotta body text on light; display ≥ 48px or decoration only |
| **terracotta / canvas** | #BC805A / #E5D8BF | **2.34** | **fails** | decoration only |
| **taupe / canvas** | #887B6C / #E5D8BF | **2.92** | **fails** | never text; borders on canvas use ink |
| **taupe / ink** | #887B6C / #2A1D15 | **3.97** | **fails text** | never text on ink |
| **mortar / paper, canvas** | #A99C8B | **2.52 / 1.91** | **fails** | hairlines and hatching only (decorative) |
| slate / terracotta | #4E3F33 / #BC805A | 3.06 | fails text | do not use |

Rules: body copy is `text-slate` on light surfaces, `text-paper`/`text-mortar` on ink. No text in taupe, mortar (except on ink) or terracotta (except ≥ 48px display or on ink). A control's boundary must reach 3:1 against its surface: inputs on paper/mist use a 1.5px `taupe` border; forms never sit directly on canvas (they sit on a paper card).

### 3.2 Surfaces

| Surface | Token | Where |
|---|---|---|
| Page | canvas | every page background |
| Card | paper | panels, cards, popovers, dialogs |
| Recessed | mist | inputs, table header row, nav pill track, weekend columns, hover rows |
| Textured | sand | website feature bands, photo placeholder (with the mark in ink at 20% opacity via `text-ink/20`), checked-out bars |
| Inverted | ink | admin sidebar, website footer, final CTA band, confirmed bars |
| Brand block | terracotta | website hero accent block and "Book now" buttons; never body text |

### 3.3 Replacement map (EB-01 applies it everywhere)

`mint` → `sandy` · `voltage` (attention) → `clay` with `text-paper` · `voltage` (today dot) → `clay` · `smoke` on ink → `mortar` · `smoke` decorative on light → `mortar` · `ash` → `mortar` (hairlines) or `taupe` (control borders) · `graphite` → `umber` · `#fff`/`white` → `paper`. L4/reviewers grep for the removed names (`mint|voltage|smoke|graphite|\bash\b`) and for `shadow-`.

---

## 4. Accessibility (non-negotiable)

As before, plus §3.1: visible focus (clay ring), ≥ 44×44px hit areas, labels on every input, `aria-live="polite"` for action results, status never colour-only (pills carry text, calendar bars carry labels or patterns), `prefers-reduced-motion` respected, display type is real text. New: the date pickers and calendar are fully keyboard-operable (§5.2), announce the selected range, and mark unavailable dates with `aria-disabled` + a strike-through (not colour only).

---

## 5. Shared components — `@superhost/ui`

Everything from the previous contract stays (Button, Card, Tag, StatusPill, MonoLabel, DisplayHeading, SectionHeading, Field, Input, Textarea, Checkbox, Switch, Dialog, Sheet, Tabs, Table, EmptyState, Toast, Popover, Menu, Accordion), restyled by the token change:

| Component | Change |
|---|---|
| `Button` | `primary`: `bg-terracotta text-ink`, hover `bg-clay text-paper`. `dark` (new): `bg-ink text-paper`, hover `bg-umber`. `ghost`: transparent, 1.5px `border-ink` (on canvas) / `border-taupe` (on paper), ink text. `inverse`: `bg-sandy text-ink` on ink sections. `danger`: paper bg, danger text and 1.5px border. `link`: `text-clay` underline on hover. |
| `Tag` | `bg-sandy text-ink rounded-tag px-3 py-1 font-mono text-caption uppercase` |
| `Toast` | ink bg, paper text; success dot sandy, error dot `bg-danger` with a paper ring |
| `Input`/`Textarea` | `bg-mist`, 1.5px `border-taupe` (was borderless), 44px, focus ring clay; error = danger border + message |
| `Card tone` | `paper` / `ink` / `mist` / `sand` (new) |

### 5.1 Select family (Base UI 1.9 — no new library)

| Export | Built on | Spec |
|---|---|---|
| `Select`, `SelectTrigger`, `SelectValue`, `SelectContent`, `SelectItem`, `SelectGroup`, `SelectGroupLabel`, `SelectSeparator` | `@base-ui/react/select` | Trigger: 44px (`size="md"`) / 36px with 44px hit (`size="sm"`, toolbars), `bg-mist`, 1.5px taupe border, ink text, chevron taupe; placeholder slate. Popup: paper, `rounded-card-sm`, 1px mortar border, `max-h-[min(24rem,var(--available-height))]`, items 44px, highlighted `bg-mist`, selected = check icon + `font-medium`. `multiple` prop → trigger shows "3 selected" or comma list ≤ 2; items show a checkbox. Works inside RHF via `Controller`; renders a hidden input with `name`. |
| `Combobox` (searchable) | `@base-ui/react/combobox` | Same trigger look with a text input; filter as you type; used when > 12 options (timezones, properties > 12, guests' countries). Empty result row "No matches". |

Rule from EB-04 on: no native `<select>` and no `<input type="date">` in admin or web forms; use these components.

### 5.2 Calendar and date pickers — `react-day-picker 10.0.2`

Base UI 1.9 has no calendar or date picker. Decision: wrap **`react-day-picker@10.0.2`** (published 2026-09-30, MIT, ~small; deps `date-fns ^4.1.0` + `@date-fns/tz ^1.4.1`, resolved transitively, not imported by app code) inside `@superhost/ui`, styled with tokens through its `classNames` prop, opened in the existing Base UI `Popover`. It supplies the accessible grid (`role="grid"`, arrow/PageUp/PageDown/Home/End keys, `aria-selected`, localized labels), which we would otherwise hand-build and get wrong. It is a dependency of `packages/ui` only, pinned in the pnpm catalog; apps import only `@superhost/ui`.

Dates cross the component boundary as ISO strings `"YYYY-MM-DD"` (calendar days, no time zone), matching the API. The wrapper converts to/from local `Date` at noon to avoid DST shifts.

| Export | Props | Spec |
|---|---|---|
| `Calendar` | `mode: "single"\|"range"`, `value`, `onChange`, `numberOfMonths` (1 \| 2), `min`, `max`, `isDateDisabled(iso) => boolean`, `weekStartsOn` (default 1 = Monday), `footer?` | Day cells 44×44, Inter 14 ink, `rounded-btn-sm`. Today: 2px clay underline + `aria-current="date"`. Selected single / range start / end: `bg-ink text-paper`, fully rounded. In-range: `bg-sandy text-ink` square band **plus a 1px ink top and bottom rule** (sandy on paper is only 2.09:1, so the rule carries the state at 15.3:1; WCAG 1.4.11), and `aria-selected="true"` on every in-range day. Hover: `bg-mist`. Disabled/unavailable: `text-slate line-through opacity-60`, `aria-disabled`, not focusable as an endpoint. Outside days hidden. Caption: Inter 16/500 ink "December 2026"; prev/next icon buttons 44px ghost. |
| `DatePicker` | `value: string\|null`, `onChange`, `name`, `label`, `min`, `max`, `isDateDisabled`, `placeholder` | Trigger looks like `Input` with a calendar icon; shows `Fri 12 Dec 2026` (`Intl.DateTimeFormat("en-GB", …)`); popover = `Calendar mode="single"` 1 month; Enter/Space opens, Esc closes and returns focus; hidden `<input name>` carries ISO. |
| `DateRangePicker` | `value: {from,to}\|null`, `onChange`, `names: {from,to}` (default `checkIn`, `checkOut`), `labels` (default "Check-in", "Check-out"), `min`, `max`, `isDateDisabled`, `minNights`, `maxNights`, `numberOfMonths` (auto: 2 at ≥ 768px, 1 below), `presets?` (admin: "Next 7 days", "Next 30 days", "This month") | Trigger: one 44px field split in two halves with a `→` divider, each half labelled; placeholder "Add date". Popup: paper `rounded-card`, p-4, two months side by side (one on mobile, full-width bottom `Sheet` under 768px). Footer bar: mono "3 NIGHTS" (or the rule problem: "MINIMUM 2 NIGHTS"), ghost "Clear", primary "Apply" (disabled until valid). Range rules: `to > from`; nights within `[minNights, maxNights]`; **a range may not contain a disabled night**, but the check-out day may be the first disabled day (half-open stays) — after picking `from`, every day beyond the next disabled night is disabled. Live region announces "Check-in Fri 12 Dec, check-out Mon 15 Dec, 3 nights". Hidden inputs carry both ISO values. |

### 5.3 StatusPill styles and mapping (replaces the old §7.1)

Styles: **sandy** = `bg-sandy text-ink` · **terracotta** = `bg-terracotta text-ink` · **clay** = `bg-clay text-paper` (attention) · **ink** = `bg-ink text-paper` · **muted** = `bg-mist text-slate` + 1px mortar ring · **outline** = transparent, 1.5px ink ring, ink text · **danger** = `bg-danger text-paper`.

| Domain | Value → style |
|---|---|
| listing.status | active → sandy · paused → muted · draft → outline |
| reservation.status | tentative → terracotta (`REQUEST` when source website, else `TENTATIVE`) · confirmed → sandy · checked_in → ink · checked_out → muted · cancelled → muted, struck through · *(view)* expired → muted `EXPIRED` |
| calendar.source | manual → none · ical → outline `ICAL` · website → outline `WEB` |
| cleaning.status | scheduled → outline · in_progress → ink · done → sandy · issue → clay |
| ticket.status | open → outline · in_progress → ink · waiting → clay · resolved → sandy |
| ticket.priority | low → muted · medium → outline · high → ink · urgent → danger with leading ● |
| member.role | owner → ink · admin → terracotta · manager → outline · cleaner → sandy · maintenance → muted |
| ical sync | ok → sandy · error → clay |
| provider (integrations) | active → sandy `LIVE` · not_configured / disabled → muted `LOG MODE` · error → danger |
| notification status | queued → outline · sent → sandy · failed → danger · logged / skipped → muted |
| member.role *(L11)* | support → sandy `SUPPORT` (text differs from cleaner, so the shared style is fine) |
| guest restriction *(L11)* | suspended → clay `SUSPENDED` · banned → danger `BANNED` · none → no pill |
| guest likelihood *(L11)* | high → sandy `HIGH` · medium → outline `MEDIUM` · low → muted `LOW`; always followed by the mono label `ESTIMATE` |
| review.status *(L11)* | published → sandy `PUBLISHED` · hidden → muted `HIDDEN` |
| property badge *(L11, web and admin)* | guest_choice → ink `GUEST CHOICE` · second_favourite → terracotta `2ND GUEST FAVOURITE` · third_favourite → sandy `3RD GUEST FAVOURITE` |
| chat conversation *(L11)* | waiting → clay `WAITING` + mono wait (`1H 12M`) · open → outline `OPEN` · closed → muted `CLOSED` |
| payment attempt *(L11)* | initialized → outline `STARTED` · paid → sandy `PAID` · failed → danger `FAILED` · abandoned → muted `ABANDONED` |
| refund.status *(L11)* | pending → outline `REFUND PENDING` · processed → sandy `REFUNDED` · failed → danger `REFUND FAILED` |
| guest booking (web) | tentative → terracotta `REQUESTED` · confirmed → sandy `CONFIRMED` · checked_in → ink `STAYING` · checked_out → muted `COMPLETED` · cancelled → muted `CANCELLED` · expired → muted `EXPIRED` |

---

## 6. Website patterns (`apps/web`) — guest booking site

- **Nav (superseded by §8.1 from GE-01):** full-width 96px bar on canvas (mobile 72px) with the page gutters (16px mobile, 24px tablet). Logo lockup left. Centre paper pill `rounded-pill px-6 h-14`: Apartments (`/homes`), Spaces (`/spaces`), How it works (`/#how`), FAQ (`/#faq`), Contact (`/contact`), Inter 16/500 slate, active ink. Right: signed out → ghost "Sign in" (`/sign-in`); signed in → Menu (name initial chip) with "My bookings", "Account", "Sign out"; always primary **"Book now"** (`/homes`, or the current property's booking panel on a property page). Mobile: pill collapses into a Popover menu; "Book now" stays visible.
- **Section rhythm:** 80px gaps; canvas / paper card / sand band / full-bleed ink block. Max width 1200, 16px gutter mobile, 24px tablet.
- **Imagery:** **only Ebaar's own property photos** (uploads marked public in admin), via `next/image` (`remotePatterns`: `*.public.blob.vercel-storage.com`), `sizes` set, `rounded-card` crops, no filters, no overlays except a solid ink caption chip. No stock photos, no illustrations of people. Missing photo → sand panel with the mark at `text-ink/20` and mono label `PHOTOS SOON`.
- **Property card:** paper `Card`, photo 4:3 top (`rounded-card-sm`), mono `OSU · ACCRA`, Inter 450 20px uppercase title, slate line "2 bedrooms · 1 bath · up to 4 guests" (a space reads "Bookable space · up to 10 guests"), price row mono `GHS 950` + slate "/ night" (or "/ day" for a space), ghost "View apartment" / "View space" (whole card is the link; one focus stop).
- **Property page (`/homes/[slug]`):** gallery (first photo large, up to 4 thumbnails; "All photos" opens a Dialog carousel with arrow keys), title in Anton `display` (clamp 44–80px), facts row (mono chips), description (slate, max 68ch), amenities grid (Lucide icons taupe, labels ink), house rules, check-in/out times, location text (neighbourhood + city only). **Booking panel** (right column ≥ 1024px, sticky `top-28`; bottom sheet bar on mobile): price mono "GHS 950 / night", `DateRangePicker` for an apartment or `DatePicker` for a space (unavailable days disabled from the public availability API, `minNights`/`maxNights` applied), **arrival/departure time `Select`s** for an apartment or **start/end time `Select`s** for a space within the property's access hours, guests `Select` (1..maxGuests), quote lines (`3 nights × GHS 950.00` / `1 day × …`, total), note "No payment now. We confirm within 24 hours, then you pay securely online.", primary "Request to book". A space can be booked for one day; the end time must follow the start time.
- **Booking flow:** `/homes/[slug]/book?checkIn&checkOut&guests` (sign-in required; returns here after auth): summary card, guest name, phone (prefilled if verified), notes, **Experiences** section, checkbox "I agree to the house rules", primary "Send request". **Experiences:** the page reads the public list (§31.1) and shows the active ones whose currency matches the stay as a list of checkboxes (title, one slate line, price `GHS 250.00` or mono `PRICE ON REQUEST`, an optional per-item note Input 0..500 under a ticked item), max eight. The panel subtotal adds the fixed prices and says `Prices marked on request are confirmed after we accept your request.` A stay with no experiences hides the section. Success → `/bookings/[ref]` with terracotta `REQUESTED` pill and the hold deadline in local time.
- **My bookings (`/bookings`):** tabs Upcoming / Past (Base UI Tabs), list of booking cards (photo thumb, title, dates mono, status pill, ref mono). Detail `/bookings/[ref]`: status timeline (Requested → Confirmed → Stay), dates, guests, total, payment note, **Experiences** list (title, price or mono `PRICE ON REQUEST`, status), address after confirmation, "Cancel request" (ghost danger, only when tentative, confirm Dialog). While a dynamic item is pending, a mist banner says `We are confirming the price of your experiences. We will let you know before you pay.` and the Pay button is disabled with that reason.
- **Auth pages** (`/sign-in`, `/sign-up`, `/verify`, `/forgot-password`): centred paper card max-w 440 on canvas; Tabs "Password" / "Email code" / "Phone code" (tabs hidden when the capability is off). Ghana by default, guests from anywhere: the phone field is a country-code `Combobox` (default `+233`) + number, stored E.164; the "Phone code" option is enabled only for `+233` numbers, otherwise it shows "SMS codes are for Ghana numbers. Use email or a password." and offers the email code; OTP entry = 6 separate 44px digit boxes with paste support, `autocomplete="one-time-code"`, `inputmode="numeric"`, resend link with a visible 30 s countdown.
- **Footer:** ink band; light lockup, the one-line promise and a Book a stay or space action; three link columns — Explore (Apartments, Spaces, How it works, FAQ), Your stay (My bookings, Account, Sign in), Company (Contact us, Refund policy, Privacy, Terms); `© 2026 Ebaar Homes Limited` and `Apartments and spaces in Accra · Ghana` in the bottom bar. No staff link and no direct email: the staff portal is on the website Account page for signed-in staff, and Contact us opens `/contact`. Links are 44px high; two columns at 360, three from 640, brand plus three columns from 1024.
- **Motion:** as before (fade/slide 12px on mount, reveal once on scroll, nothing loops, reduced motion = no transform).

### 6.1 Homepage outline (`/`)

1. **Nav.**
2. **Hero** — mono `01 / EBAAR HOMES`; headline display-xl, 3–4 lines: **"APARTMENTS THAT FEEL LIKE HOME."**; sub (20px slate): "Private, design-led apartments in Accra — beautifully furnished, effortlessly convenient and cared for by the people who host you."; **search bar** card (paper, radius 32): `DateRangePicker` + guests `Select` + primary **"Book now"** → `/homes?checkIn&checkOut&guests`. Right: the first published property's cover photo in a top-arc card (`rounded-t-card-lg`), with an ink caption chip (title + "from GHS 950 / night"); placeholder sand panel when none.
3. **Apartments** (`#homes`) — mono `02 / OUR APARTMENTS`, section heading "Apartments in Accra.", grid of up to 6 property cards (1 col mobile, 2 tablet, 3 desktop) from `/v1/public/properties?kind=apartment`; "See all apartments" ghost. Empty state: "Our apartments are being photographed. Check back soon, or contact us." + contact link.
   When the storefront has published spaces, a **Spaces** section follows (`#spaces`, mono `03 / OUR SPACES`, up to 3 cards, "See all spaces" → `/spaces`); it is omitted while none are published. `/spaces` repeats the list and filters with `kind=space` and speaks in days rather than nights.
4. **The Ebaar difference** — sand band, three numbered cards (paper): `01 YOUR OWN SPACE` "A private, fully furnished apartment with a living room, a real kitchen and room to settle in." · `02 A REAL CALENDAR` "The dates you see are the dates we have. No double bookings, no surprises." · `03 THE DIRECT LINE` "Book with the people who host you. One team to call before, during and after your stay."
5. **How it works** (`#how`) — canvas, three steps with huge Anton numerals: "1 CHOOSE YOUR APARTMENT" · "2 SEND YOUR REQUEST" · "3 CONFIRM AND PAY SECURELY" (by email or SMS; card or mobile money on the booking page).
6. **FAQ** (`#faq`) — Accordion, 6–8 guest questions: How do I pay? (once confirmed, pay by card or mobile money through Paystack) · Is this a hotel? (no: a private apartment with the care of a hosted stay) · Can I sign in with my phone? (yes, a code by SMS for Ghana numbers, or by email) · What are check-in and check-out times? · Can I cancel or get a refund? (before check-in full; after check-in the refund policy applies) · Is the price per night final? · Do you allow parties / pets? (per apartment house rules) · How do I reach you during the stay?
7. **Contact** (`#contact`) — paper card: email and phone from env (`NEXT_PUBLIC_CONTACT_EMAIL`, `NEXT_PUBLIC_CONTACT_PHONE`), hours line, and a link to the full contact page.
8. **Final CTA** — ink full-bleed block, display headline in terracotta-on-ink (4.96): **"YOUR APARTMENT IS WAITING."** + inverse "Book now".
9. **Footer.**

Removed from the old homepage: pricing section, product showcase, SaaS features, "Start free", proof strip about channels/roles, Airbnb disclaimer.

Metadata: title "Ebaar Homes — Luxury Serviced Apartments & Spaces in Accra", description = hero sub, OG image via `next/og` (canvas bg, Anton headline ink, terracotta block, mark). Property pages: title "<Title> — Ebaar Homes", description = summary, OG = cover photo when present. `/bookings*`, `/sign-*`, `/verify`, `/homes/*/book` are `noindex`. Lighthouse targets unchanged (Performance ≥ 90, Accessibility ≥ 95).

---

## 7. Admin portal patterns (`apps/admin`)

Same tokens, denser. Admin uses a sidebar.

### 7.1 Fluid layout (EB-04)

- **Shell:** canvas background. Sidebar 248px (collapsible to 72px rail; mobile → top bar + Sheet): ink card, radius 24, inset 12px; lockup light; nav items Inter 15/500 `text-paper/80`; **active item** = `bg-sandy text-ink` pill; user menu at bottom. The org switcher is removed (single org); the org name shows as a mono label under the lockup.
- **Content area:** `main` = `w-full max-w-admin mx-auto px-4 md:px-6 xl:px-8 3xl:px-10 py-6 xl:py-8` (`max-w-admin` = 1680px). Content fills the space between the sidebar and the viewport edge up to 1680px; above that it stays centred with equal side space. No page-level `max-w-[1280px]` anywhere.
- **Page types:** *List/board/calendar pages* use the full content width. *Single-entity forms* (create/edit) use the full content width (UX-02; the 960px `--container-form` token is no longer applied to them), left-aligned with the page header, two columns when the form's own container is ≥ 768px. *Detail pages* use a main column + 360px aside at ≥ 1280px (`grid-cols-[minmax(0,1fr)_360px]`), stacking below.
- **Dashboard grid:** stat tiles `grid-cols-1 sm:grid-cols-2 xl:grid-cols-4 3xl:grid-cols-6`; panels (check-ins, check-outs, pending requests, cleanings, tickets) `grid-cols-1 xl:grid-cols-2 3xl:grid-cols-3`, `gap-4 xl:gap-6`. Panels stretch to the row height (`h-full`).
- **Page header:** mono breadcrumb, Anton 48px title (40px mobile), primary action right; on ≥ 1280px filters sit in the same row as the title.
- **Tables:** the paper card is `w-full`; the table is `w-full` (`table-auto`, never a fixed pixel width) inside an `overflow-x-auto` wrapper that belongs to the card (the page never scrolls sideways). Columns declare `min-w-*` only for dates/money/status; the name column flexes. Header `bg-mist`, mono 12px uppercase slate; rows 52px, Inter 14 ink, 1px mortar dividers; numbers/dates/refs mono; hover `bg-mist`; first-cell link makes the row clickable. Below 1280px rows become paper cards with 20px padding; each cell is a two-column mono-label / value row, and the activity card leads with the template and status. Filters bar above the table uses `Select` (size sm) and `DateRangePicker`.
- 360px and 1440px still must not scroll horizontally; additionally checked at **1920px and 2560px**: no content column narrower than 60% of the viewport minus the sidebar.

### 7.2 Calendar (EB-12) — full redesign

Route `/calendar`, full content width. Two views, toggled by Tabs in the toolbar and kept in the URL (`?view=timeline|month&from=&to=&property=`).

**Toolbar** (paper card, sticky under the page header): view Tabs · `DateRangePicker` for the visible window (timeline; presets "2 weeks", "Month", "Next 30 days"; max 93 days) or month stepper (month view) · "Today" ghost · property `Select multiple` (timeline) / single `Select` (month) · source filter `Select multiple` (Manual, iCal, Website) · legend button (Popover) · primary "New reservation" and ghost "Block dates".

**Timeline view (default ≥ 1024px):** a booking chart. Left sticky column 220px: property name (Inter 14/500 ink), mono beds/guests, `WEB` outline pill if published. Header: one column per day, min 44px (wider when the window is short: `minmax(44px,1fr)`), mono weekday + date, month label row above; weekend columns `bg-mist`; today column has a 2px clay left rule and a clay dot in the header. Rows 56px, 1px mortar dividers. Horizontal scroll lives inside the card with the property column sticky; vertical scroll only for > 12 properties (header sticky).

**Bars** (start at the check-in column's midpoint and end at the check-out column's midpoint, so turnovers share a day visibly; `rounded-btn-sm`, 32px tall, label truncates with full text in `title`/`aria-label`):

| Entry | Fill / label | Extra |
|---|---|---|
| confirmed / checked_in reservation | `bg-ink text-paper` | guest name + mono nights |
| tentative website request | `bg-terracotta text-ink`, 1.5px dashed ink border | mono `REQUEST` + countdown "12h left"; quick actions in the sheet |
| tentative manual | `bg-paper text-ink` 1.5px dashed ink border | `TENTATIVE` |
| checked_out | `bg-sand text-ink` | |
| block | `bg-mist` with 45° mortar hatching (`repeating-linear-gradient(45deg, var(--color-mortar) 0 1px, transparent 1px 6px)`, the one allowed gradient), label in a paper chip `text-slate` | `BLOCKED` + reason |
| iCal / website source | mono `ICAL` / `WEB` tag inside the bar | |

**Interaction:** click a bar → right `Sheet` (480px) with the reservation summary, status pill, guest contact, dates, total, and actions by status (website `tentative`: **Confirm** primary, **Decline** ghost-danger with a required reason field; others: Check in / Check out / Cancel / Open reservation). Click-drag (or Shift+click two days) across empty cells in a row → selection band `bg-sandy/60` → Sheet "New reservation / Block dates" with `DateRangePicker` prefilled and the property fixed. Overlap refusal shows inline in the sheet with the conflicting entry named. Keyboard: the grid is `role="grid"`; arrows move between day cells, Enter on an empty cell starts/ends a selection, Enter on a bar opens it, Esc cancels selection; every bar is reachable by Tab in date order.

**Month view (default < 1024px, optional above):** the existing month grid restyled: 7 columns, cells min 96px tall at ≥ 1024px (44px min on mobile), date number mono top-left, today clay ring, weekend `bg-mist`, the same bar palette spanning across cells, "+2 more" overflow opening a day popover. Below 768px the month view becomes an **agenda list** (one card per day that has entries), with the same pills.

**Legend** Popover lists every bar style with its text label (status is never colour-only).

### 7.3 Other admin screens touched by L10

- **Reservations:** new filter `Requests` (tab with count badge), columns Ref (mono), Source pill, Hold (countdown). Detail page shows Confirm/Decline for website requests and the guest's verified contacts.
- **Property → Website tab:** slug field with live URL preview, Published `Switch` (disabled with reasons from `problems`), title, summary (counter /280), description (counter /5000), neighbourhood, min/max nights; photo manager: public toggle per image + drag (and Up/Down buttons for keyboard) to order; preview link opens `${NEXT_PUBLIC_WEB_URL}/homes/<slug>`.
- **Property form:** choosing **Space or venue** reveals a **Space type** select (Pool, Event space, Garden, Rooftop, Terrace, Courtyard, Meeting room, Studio, Kitchen, Other space), keeps capacity/access hours/amenities/rules/photos and hides apartment layout, parking and Wi-Fi/door-code sections. Choosing an apartment hides the space type and restores the layout and access details. The type and capacity are shown on public space cards and pages.
- **Integrations (`/settings/integrations`, owners edit, admins and managers read):** three provider cards (Plunk, AppStract SMS, Paystack) each with status pill (`LIVE` / `LOG MODE` / error), config fields, secret field (`type=password`, placeholder "•••• 9f2c" when set, "Replace" button), Enabled switch, "Send test" (Dialog asking for an address/number), last test result. **Paystack** also has a **Test mode / Live mode** tab pair for its two secret keys and a tag showing the saved mode; test mode is visibly marked as no real money. Below: **Activity** table from the notification log (time, channel, template, masked recipient, status, error).
- **Dashboard:** new "Pending requests" panel (terracotta pills, hold countdowns, link to the request) placed first when non-empty.
- **Sign-up (staff):** the invitation email links to admin `/sign-up?email=` (prefilled, read-only); it creates the same account a guest would, then onboarding accepts the invitation. One login covers the website and the admin (shared `.ebaarhomes.com` cookie). **No staff access** page for signed-in non-members: "Staff accounts are by invitation. Ask an owner to invite you.", link to the website, Sign out.

---

## 8. Guest engagement patterns (lane L11, `development-plan.md` §14)

Same tokens, components and rules as §1–§7. No new colours, no shadows, no new libraries (charts are hand-written SVG in `@superhost/ui`, §8.9). Every page renders at 360, 768, 1024, 1280 and 1440 px without horizontal scroll. **Copy below is final draft copy**: coders use it verbatim and invent nothing else (no dates, counts, testimonials, prices, partner or client names, response-time promises, awards). The owner edits copy later in the code.

### 8.1 Website header and menu (replaces the §6 "Nav" item)

- Bar unchanged (72px mobile, 96px from `lg`; logo left; right: Sign in or the account menu, then primary **Book now**, always visible).
- **Centre pill from `xl` (1280px)** (was `lg`): `Apartments` (`/homes`) · `Spaces` (`/spaces`) · `Experiences` (`/experiences`) · `About` (`/about`) · **`More`** trigger (Base UI `Menu` from `@superhost/ui`; chevron icon; `aria-haspopup="menu"`) with items `How it works` (`/#how`), `FAQ` (`/#faq`), `Contact` (`/contact`). Pill items keep Inter 16/500 slate, active ink, `gap-6`; the pill fits 1280px with the right-hand actions (checked by the 1280px screenshot).
- **Below `xl`** the pill collapses into the existing Popover menu button (was below `lg`), now grouped with mono group labels: `STAY` — Apartments, Spaces · `EBAAR HOMES` — About Ebaar Homes, Experiences and services · `HELP` — How it works, FAQ, Contact. Items 44px. Account links stay at the bottom when signed in.
- Active state: a path link is current on its page and below (`aria-current="page"`); `More` is marked current when its child page is current.
- **Footer** (§6): Explore column = Apartments, Spaces, Experiences and services, How it works, FAQ; Company column = About Ebaar Homes, Contact us, Refund policy, Privacy, Terms. Your stay unchanged.
- `sitemap.ts` adds `/about` and `/experiences` (monthly, 0.6). Each page has `alternates.canonical`, OpenGraph `title`/`description` as below, the shared OG image. `/corporate` is retired (§8.4): no page, menu, footer or sitemap entry.

### 8.2 `/about` — About Ebaar Homes

Metadata: title `About Ebaar Homes — Ebaar Homes`; description `Ebaar Homes Limited runs short-let apartments and bookable spaces in Accra, booked direct with the team that looks after them.`

1. Hero (canvas): mono `01 / ABOUT EBAAR HOMES`; display (clamp 44–80px) **`HOMES WE RUN OURSELVES.`**; sub (20px slate): `Ebaar Homes Limited runs short-let apartments and bookable spaces in Accra. Every home on this website is run by our own team, so the people you book with are the people who look after your stay.`
2. **What we do** — sand band, mono `02 / WHAT WE DO`, three paper cards: `01 APARTMENTS` `Furnished apartments for short and longer stays, each with its own photos, house rules and live calendar.` · `02 SPACES` `Spaces you can book for a day or an event, shown with their capacity and access hours.` · `03 ONE TEAM` `One team answers your request, confirms your dates and is there to help during your stay.`
3. **How we work** — canvas, mono `03 / HOW WE WORK`, section heading `Plain and direct.`, list (slate, 18px, each item with a taupe Lucide `Check` icon, `aria-hidden`): `The dates you see are the dates we have. Our calendar is the one we use to run the homes.` · `You send a request first. We reply within 24 hours, then you pay securely online.` · `You can reach us through the contact page or the chat on this site.`
4. **Final CTA** — ink block, display terracotta-on-ink **`FIND YOUR STAY.`**, inverse `See apartments` (`/homes`) and a sandy underlined text link `Talk to us` (`/contact`; sandy on ink 7.32).

### 8.3 `/experiences` — Guest experiences and services

Metadata: title `Guest experiences and services — Ebaar Homes`; description `Services and experiences we can arrange for your stay in Accra, on request and subject to availability.`

1. Hero: mono `01 / EXPERIENCES AND SERVICES`; display **`MORE THAN A PLACE TO STAY.`**; sub: `We can arrange services and experiences for your stay. Every service is on request and subject to availability. Tell us what you need, and we confirm what is possible and its price before anything is booked.`
2. **Signature experiences carousel** — a sand band, mono `02 / SIGNATURE EXPERIENCES` as its heading, intro `A few of the services we arrange, on request and subject to availability.` The section is server-rendered from `GET /v1/public/experiences` (revalidate 60): up to twelve active experiences in `position, title` order, each with an optional photograph (`imageUrl`; a site-relative path or https) and a brand panel (`sand`, mono `PHOTOS SOON`, mark) when none. A scroll-snap track of cards, one per view at 360, two from 768, three from 1280; each card: 3:2 image, mono `ON REQUEST` tag over the photo, Inter 450 20px uppercase title, the summary line, a mono price line (`From GHS 250.00` for `fixed`, `PRICE ON REQUEST` for `dynamic`) and a ghost button **`Ask about this`** → `/contact?subject=Guest%20experiences%20and%20services`. Arrow buttons are 44px with `Previous experience` / `Next experience` labels and a `01 / 06` counter; the track scrolls natively, has a visible focus ring, and never autoplays; reduced motion turns smooth scrolling off. No experiences → `EmptyState` `EXPERIENCES SOON` with the contact action. Generated brand photographs are placeholders until the owner supplies real ones (AGENTS.md §7).

Catalogue (the ten rows are seeded by migration 0020 and remain the contact prefill's slugs; the page itself renders from the API, so adding an experience is an admin change, not a page change):

| slug | Lucide icon | Title | Line |
|---|---|---|---|
| `airport-transfer` | `Plane` | Airport pickup and drop-off | A driver to meet you on arrival or take you to your flight. |
| `transport` | `Car` | Private transportation and car rentals | A car with a driver for the day, or a car to drive yourself during your stay. |
| `private-chef` | `ChefHat` | Private chef and catering | A chef to cook in your apartment, or catering for a gathering in one of our spaces. |
| `groceries` | `ShoppingBasket` | Grocery shopping and pre-arrival stocking | Your kitchen stocked before you arrive, from a list you send us. |
| `wellness` | `Flower2` | Spa and wellness | Massage and wellness treatments, arranged at your apartment or nearby. |
| `housekeeping` | `Shirt` | Additional housekeeping and laundry | Extra cleaning during your stay, and laundry. |
| `tours` | `Map` | Guided tours and cultural experiences | Guided visits in and around Accra. |
| `romantic` | `Heart` | Romantic getaway packages | Flowers, a set table or a private dinner, arranged for your stay. |
| `celebrations` | `Cake` | Birthday and anniversary packages | Decorations, a cake or a meal to mark the day. |
| `bridal` | `Sparkles` | Bridal and groom preparation packages | A calm place to get ready, with the services you ask for on the day. |

3. **Plan your stay** — mono `03 / PLAN YOUR STAY`; display **`TELL US THE PLAN.`**; body `Tell us the dates, the people and what you have in mind. We check what is possible and come back with the price before anything is booked.`; primary **`Send an enquiry`** → `/contact?subject=Guest%20experiences%20and%20services`. Beside it, an ink card (paper text) with mono `HOW IT WORKS` and the three steps, each with a terracotta display number (`clamp(48px,6vw,72px)`, `aria-hidden`): `1 Tell us the service, your dates and how many people.` · `2 We check availability and tell you the price.` · `3 You decide. Nothing is booked or charged until you say yes.` The page ends here; no separate closing CTA block (the plan's action is the same enquiry).

### 8.4 `/corporate` — Corporate and extended stays

**Retired (owner, 2026-12-01).** The page, its header pill item, the grouped-menu item, the footer link, the sitemap entry and the corporate catalogue row are removed. `/corporate` returns `404`; nothing links to it. Corporate and longer stays are handled through the contact form's `Corporate or extended stay` subject.

Metadata: title `Corporate and extended stays — Ebaar Homes`; description `Furnished apartments in Accra for business trips, project teams, relocations and longer visits.`

1. Hero: mono `01 / CORPORATE AND EXTENDED STAYS`; display **`STAYS FOR WORK AND LONGER VISITS.`**; sub: `Furnished apartments for business trips, project teams, relocations and anyone staying a few weeks or more. You get a whole apartment with a kitchen and living space, and one team to deal with.`
2. **Who it is for** — sand band, mono `02 / WHO IT IS FOR`, four paper cards (icon taupe): `Briefcase` `Business travellers and visiting executives.` · `Users` `Project and consulting teams.` · `Home` `Relocations, while you look for a long-term home.` · `CalendarRange` `Families and guests on extended visits.`
3. **What we can arrange** — canvas, mono `03 / WHAT WE CAN ARRANGE`, list with `Check` icons: `Several apartments for one team, when the dates allow.` · `Stays longer than our online booking allows: tell us your dates and we will check.` · `Services from our experiences page, such as airport pickup and extra housekeeping.` · `A single contact for your booking.`
4. **How to enquire** — three steps (huge Anton numerals as §6.1 How it works): `1 TELL US YOUR DATES` `The number of guests, the area you prefer and anything you need.` · `2 WE SEND OPTIONS` `The apartments we can offer and a quote.` · `3 CONFIRM` `We confirm the booking and how to pay.`
5. Final CTA (ink): display **`PLANNING A LONGER STAY?`**, inverse `Send an enquiry` → `/contact?subject=Corporate%20or%20extended%20stay`.

### 8.5 Contact form prefill

- `SUBJECTS` gains `Guest experiences and services` and `Corporate or extended stay` (before `Something else`).
- `?service=<slug>` (one of the §8.3 slugs; anything else ignored) prefills the message with `I would like to ask about: <Title>.` + blank line + `Dates:` + newline + `Number of guests:`; the subject must also be `Guest experiences and services` (forced when `service` is valid). The visitor edits freely.

### 8.6 Chat widget (`apps/web`, `features/chat`)

- **Launcher:** fixed bottom-right, `right-4 bottom-4` (on a property page below `lg`, above the mobile booking bar: `bottom-24`). Ink 56px circle with Lucide `MessageCircle` (paper), `aria-label="Chat with Ebaar Homes"`, `aria-expanded`, `aria-controls`; from `md` it becomes an ink pill `CHAT` (mono 14, paper) with the icon. A clay dot with a visually hidden "New reply" marks an unread staff reply. Not rendered on `/sign-*`, `/verify`, `/forgot-password`, `/reviews/*`.
- **Panel:** paper card, 1.5px ink border, `rounded-card`, 380×min(600px, 100dvh − 32px) from `sm`; below `sm` a full-height bottom `Sheet`. Non-modal on desktop (page stays usable), modal Sheet on mobile; on open focus moves to the composer (or the first chip), `Esc` closes and returns focus to the launcher. The `eb_chat` cookie and the first API call happen **only when the panel opens**.
- **Header:** ink band, mono `EBAAR HOMES` (sandy), Inter 16/500 paper `Ask us anything`, slate-on-ink is forbidden so the sub line is mortar-on-ink: `A person from our team replies here.`; close icon button 44px (sandy focus ring).
- **Connection line** under the header (mono caption, slate on mist): `LIVE` (socket open) · `CONNECTING…` · `UPDATES EVERY FEW SECONDS` (polling). Never colour only.
- **Messages:** list with `role="log"` and `aria-live="polite"`; visitor bubbles right `bg-ink text-paper`; staff left `bg-mist text-ink` with mono label `{FIRST NAME} · EBAAR HOMES`; bot left `bg-sand text-ink` with mono label `AUTOMATIC REPLY`; system lines centred slate 14px. Time mono 12 slate under each group. Bubbles `rounded-card-sm`, max 85% width, text wraps (`break-words`).
- **Quick questions:** while the conversation is empty, ghost buttons (`size="sm"`, 44px hit) under the greeting, wrapping; plus a dark button **`Talk to a person`** (hidden once a contact is stored). After the first message the chips fold into one ghost toggle **`More questions ({count})`** below the last message; it expands in place and folds again after a choice.
- **Automatic replies fold:** a quick question and its answer are one item. The newest automatic item is open; older ones, the greeting (once anything was sent) and the acknowledgement (once something newer exists) fold to a button `AUTOMATIC REPLY · {question}` / `AUTOMATIC REPLY · Welcome` / `AUTOMATIC REPLY · Message received` (mono caption, slate, Lucide `ChevronDown`, `aria-expanded`, 44px). Staff, visitor and system lines never fold.
- **Scrolling:** the log follows new content only while the reader is within 80px of the bottom; otherwise a **`NEW MESSAGE`** pill (ink, paper mono caption, Lucide `ArrowDown`, 44px) appears above the composer and jumps to the first unseen message. Own sends always scroll; a new automatic answer is scrolled to its start. Reduced motion: no smooth scrolling.
- **Mobile keyboard:** below `sm` the Sheet follows `window.visualViewport` (height and offset), so the header, connection line and composer stay visible with the keyboard open; the log is the only scroll container; opening the panel on a touch device focuses the first chip (or the panel title), not the composer; the composer pads `env(safe-area-inset-bottom)`; the error line takes no space when empty.
- **Nobody online** (anonymous visitor, no contact stored, `staffOnline` false, first free-text send): the message stays in the composer and the contact form opens with the lead-in `No one from our team is online right now. Leave your name and an email or phone number so we can reply to you there.`, primary `Send`, ghost `Send without details`.
- **`/?chat=open`** opens the panel on load and removes the parameter from the address bar.
- **Talk to a person** (anonymous): inline paper form in the log: Name, Email, Phone (phone optional when email given, and the reverse; helper `Give at least one so we can reply if you leave.`), primary `Send`. Signed-in visitors see no form; their name is used.
- **Composer:** `Textarea` 1..2000 (counter after 1 800), Enter sends, Shift+Enter new line, primary icon button `Send` (aria-label), disabled while empty or sending; errors (`429`, network) shown in an `aria-live` line above the composer: `You are sending messages quickly. Try again in a minute.` / `Could not send. Check your connection and try again.`
- Restricted guests see the normal widget (no indication).

### 8.7 Review form (`/reviews/[token]`, `apps/web`) and ratings on the website

- Page `noindex`, centred paper card max-w 640 on canvas, no header CTA changes. States: **open** — mono `YOUR STAY`, title `HOW WAS {PROPERTY TITLE}?` (Inter 450 24px uppercase, not display), the stay dates mono, the cover photo (or sand placeholder) 16:9; **used/reviewed** — `Thank you. We already have your review for this stay.`; **expired** — `This review link has expired. If you would still like to tell us about your stay, use the contact page.` + link; **unknown** — the site 404.
- Form: **Overall** rating as a `radiogroup` of five 44px buttons labelled `1`–`5` with a Lucide `Star` (filled ink when selected, outline taupe otherwise) and visible text `Poor` (1) … `Excellent` (5) under the group for the chosen value; arrow keys move within the group. Five category groups with the same control, compact (labels `Cleanliness`, `Accuracy of the listing`, `Communication`, `Location`, `Value`). `Comment` Textarea (0..2000, optional, helper `What should other guests know?`). `Name to show` Input (default the first name, 1..40, helper `Shown with your review, with the month of your stay.`). Primary `Send review`. Success: `Thank you. Your review is published.` + link to the property page.
- **Ratings on cards and pages:** a property card with a rating shows, under the facts line, `★ 4.7 · 12 reviews` (Lucide `Star` filled ink 16px `aria-hidden`; text ink, mono numbers) and, when present, the badge pill (§5.3) above the title. No rating → nothing (never "No reviews yet" on cards).
- **Property page:** under the facts row the same rating line and badge; a **Reviews** section after house rules: mono `GUEST REVIEWS`, average in Anton display (`4.7`) with `out of 5 · 12 reviews`, five category bars (label + mono value + a 6px ink bar on a mist track, width = value/5) and the 6 newest reviews (display name Inter 500, mono `NOV 2026`, overall as `★ 5`, comment slate, max 68ch), `Show more reviews` ghost loading 10 more via a server action. No reviews: the section shows `No reviews yet.` only on the property page.
- `/homes` and `/spaces` gain sort `Recommended` (default) using `sort=recommended`.

### 8.8 Admin screens

All use §7.1 layout, tables and page headers. Sidebar order (`features/shell/nav.ts`, L14): Dashboard, Calendar, Reservations, **Guests**, **Messages**, **Reviews**, Cleaning, Maintenance & bills, Properties, Listings, **Experiences**, **Analytics**, Team, Audit, Settings, Integrations. `Chat` is removed; `Messages` takes its place and carries the waiting pill. Role visibility per `data-model.md` §10.8. **Messages** shows a clay count pill with the waiting count (`aria-label="3 waiting"`), refreshed by the summary poll (15 s) or the socket.

- **Guests (`/guests`)**: filters `q` (Input with search icon), status `Select` (All, Active, Restricted), sort `Select` (Last seen, Bookings, Spend). Columns: Guest (name + mono `REGISTERED`/`CONTACT` tag), Contact (email/phone, verified tick icon with text `Verified` visually hidden), Bookings, Stays, Spend (mono, per currency stacked), Last seen (mono date), Likelihood (pill + `ESTIMATE`), Restriction (pill or blank). Detail `/guests/[id]`: header with name, pills and actions (`Suspend` ghost, `Ban` ghost-danger, or `Lift restriction` when active); main column: stat tiles (Bookings, Completed stays, Nights, Paid, Upcoming, Average rating given), reservations table, chats list; aside: **Likelihood to book again** card — big mono score `80 / 100`, level pill, `ESTIMATE` label, reasons list (`+25 Has stayed with us before.`), note `A simple estimate from this guest's history. Use it as a hint, not a decision.`; restriction history card. **Suspend** dialog: `DatePicker` "Suspended until" (min tomorrow, max +730 days), reason Textarea (3..500, required), text `The guest cannot send new booking requests until this date. Existing bookings are not cancelled. The guest is not told the reason.` **Ban** dialog: reason, text `The guest cannot send new booking requests or pay for existing bookings. Existing bookings are not cancelled; review them below.` After create, the dialog lists `affectedBookings` with links. **Lift** dialog: reason.
- **Reservation pages**: a matching restriction shows a clay/danger pill next to the guest name and a mist banner `This guest is suspended/banned from new bookings. Review this booking.` (staff only).
- **Messages inbox (`/messages`, L14 MS-02)**: tabs `Chats (n waiting)` (default) and `Contact form` (the former Messages page, unchanged, with its filters), state in `?tab=`. **Chats:** from 1024px two panes (list 340px + thread); below 1024px the list, then the thread at `/messages/chat/[id]`. The list keeps `Waiting (n)` / `Open` / `Closed` and its rows: contact name (or `Visitor`), preview (slate, one line), mono last time, `WAITING` pill with wait time, restriction pill. The thread header has the name, contacts, guest link for O/A/M, first page, status pill and `Close` / `Reopen`. Messages are styled as §8.6 mirrored (staff right, `bg-ink text-paper`). The message log is the only scroll container. It follows the newest message only within 80px of the bottom; otherwise a `NEW MESSAGE` pill jumps to the first unseen message. Bot replies fold as in §8.6, with the website's headers (`AUTOMATIC REPLY · {question}` and the Welcome and Message received labels of §8.6), `aria-expanded`, so the website and the admin read the same. Enter sends and Shift+Enter adds a line, except while an IME is composing. The composer is pinned to the bottom with safe-area padding and follows `visualViewport` below `md`. An unread divider `NEW` marks the first unseen message, and the document title shows `(n)` while `n` chats wait. The composer has a **Canned replies** `Combobox` that inserts text, and `Send`. Connection line as §8.6. **Settings** at `/messages/settings` (tabs `Bot answers`, `Canned replies`): sortable list (Up/Down buttons), edit Dialog (question/answer or title/body with counters), active `Switch` for bot answers, delete with confirm. `/chat`, `/chat/[id]` and `/chat/settings` are permanent redirects here, with the query string kept.
- **Reviews (`/reviews`)**: top row of property tiles from `/v1/reviews/summary` (name, `★ 4.7 · 12`, badge pill), then the table: Date, Property, Guest (full name, staff only) / shown as (display name), Overall (`★ 5`), Comment (two lines), Status pill, actions `Hide` (reason Dialog) / `Unhide`. Filters property, status, rating. **Reservation detail** gains a **Review** card: review summary if any; request history (kind, by, email/SMS status pills, date); `Request a review` button (Dialog with Email/SMS checkboxes disabled when no contact, text `We send one link by the channels you choose. The guest does not need to sign in.`), disabled with the reason when not eligible.
- **Payments card on reservation detail** (O, A, M, S; read-only): attempts table (reference mono, mode, status pill, amount, date), refunds list (amount, status pill, date seen, processed date), totals `Paid` / `Refunded`; slate note `Refunds are made in the Paystack dashboard and appear here when Paystack reports them.` No refund button or dialog anywhere in the admin.
- **Experiences (`/experiences`)**: page header with `New experience`; table Title, Price (mono amount, or `PRICE ON REQUEST`), Currency, Status (Active/Inactive pill), Position, Updated. The editor (Dialog on desktop, Sheet on mobile) has Title Input (3..120), Summary Textarea (3..300), Pricing `Select` Fixed/Dynamic, Price Input (shown only for Fixed, money minor units), Currency `Select` (default the org currency), Image URL Input (optional, helper `A site path such as /experiences/airport.webp or an https URL`), Position Input, Active `Switch`. Saving uses a server action returning `{ ok, data | error }`; no delete action — deactivate instead. Owner, admin and manager only; support is `403` (hidden from the sidebar for support). The reservation page gains an **Experiences** card: each add-on with its note and price, `Quote` (money Input) and `Decline` for a pending dynamic item, disabled with the reason after payment starts; quoting refreshes the total.
- **Analytics (`/analytics`)**: page header with `DateRangePicker` (presets `Last 7 days`, `Last 30 days`, `Last 90 days`, `This year`; max 400 days) and Tabs `Traffic`, `Homes`, `Finance`, `Bookings`. A slate note under the header: `Visitors are counted once per day per browser without cookies. Figures are estimates.` **Traffic**: stat tiles Visitors, Page views, Pages per visitor; `BarChart` daily visitors (ink) with page views as a second series (terracotta); tables Top pages, Referrers (`Direct or unknown` for null), Countries (`Intl.DisplayNames` English names, `Unknown` for null), Devices. **Homes**: table Name, Kind, Views, Visitors, Booking starts, Requests, Confirmed, Paid, Conversion %, sorted by views, with a `MeterBar` per row for views. **Finance** (`?tab=payments` opens it, L14): the report described in the Finance bullet below. **Bookings**: funnel as stacked `MeterBar`s (Property views → Booking starts → Requests → Confirmed → Paid → Completed) with counts and step percentages; tiles Occupancy %, Revenue per currency, Reviews (count, average), Chat (conversations, median first reply, escalations); requests by source table. Every chart has the table equivalent (§8.9).
- **Analytics layout (AN-01, L14).** Tiles in a grid: 2 columns from 360px, 3 from 768px (`md`), 6 from 1280px (`xl`). The tab bar scrolls inside its own container and never widens the page. Below 768px each wide table (Top pages, Referrers, Countries, Homes, the Finance breakdowns) becomes a stack of cards, one per row, with each column as a labelled line. Every chart sits in a titled card with its legend and table equivalent. Only the tokens of §3 are used. The page never scrolls horizontally at 360, 768 or 1440px.
- **Finance (`/analytics`, tab `Finance`; FN-02, L14).** Replaces `Payments`; `?tab=payments` opens it. Per currency, in this order, with these labels and sub lines. The card header reads `Amounts are shown per currency. Currencies are never added together.` `Collected`: `Paid by guests in this period.` · `Refunds`: `Processed by Paystack in this period.` · `Net revenue`: `Collected minus refunds.` · `Running costs`: `Running costs are the bills and repairs recorded under Maintenance & bills.` · `Net after costs`: `Net revenue minus running costs.` · `Losses`: `Refunds processed in this period.` · `Cancelled after payment`: `Stays cancelled after payment: what was paid, and how much was kept. Already counted in Collected.` · `Missed`: `Payments that failed or were abandoned and never completed.` · `Outstanding`: `Confirmed stays still waiting for payment, as of today.` · `Average booking`: `Collected divided by successful payments.` · `Success rate`: `Successful payments out of all finished attempts.` Then `Money in and money out`: a `BarChart` with `Money in` (ink, collected per day) and `Money out` (terracotta, refunds plus running costs per day), every day of the range, with its table equivalent. Then `By property` (Property, Collected, Refunds, Running costs, Net after costs) and `By cost category` (Category, Group, Amount), each per currency; cards below `md`. Empty: `No payments or costs in this period.` Forbidden (support, cleaner, maintenance): `Finance is for owners, admins and managers.` A `400` from the API shows its sentence, `Choose a period of up to 400 days.`

### 8.9 Charts (`@superhost/ui`: `stat-tile.tsx`, `bar-chart.tsx`, `meter-bar.tsx`)

- **`StatTile`**: paper card, mono 12 uppercase slate label, value Inter 600 32px ink (mono for money), optional delta-free sub line slate 14. No sparkline.
- **`BarChart`** props: `data: { label: string; values: number[] }[]`, `series: { name: string; tone: "ink" | "terracotta" }[]` (max 2), `valueFormat`, `title`, `description`. Hand-written SVG, `viewBox` responsive width (`w-full`), height 240 (180 below 640px). Bars: series 1 `fill-ink`, series 2 `fill-terracotta` (non-text on paper 3.09 ≥ 3:1), grouped, 2px gap, `rounded-sm` tops not required. Gridlines 4 horizontal `stroke-mortar` 1px (decorative), y labels mono 12 slate left, x labels mono 12 slate every Nth so labels never overlap (max 8 labels at 360px, 16 at 1440px). Legend above: square swatch + series name text (never colour only). `role="img"` with `aria-label` = `title` + a one-sentence summary (`Visitors per day, 1 to 30 Nov, highest 84 on 14 Nov.`); each bar has a `<title>` with label and value. Directly below, an `Accordion` item `Show as table` rendering the same data in `Table` (header mist, mono numbers). Empty data → `EmptyState` `No data for these dates.`
- **`MeterBar`**: label (ink 14), value (mono), a 8px bar `bg-ink` on a `bg-mist` track with a 1px mortar ring, width = value / max; `role="meter"` with `aria-valuenow/min/max` and `aria-label`.
- No animation beyond a 200ms opacity fade (none with reduced motion). No hover-only information.
- **AN-01 and FN-02 additions.** `StatTile` keeps its optional `sub` line (slate 14) and gains `size="sm"` (value Inter 600 24px) for the 6-column grid; existing callers keep the current look. `BarChart` keeps at most two series; the Finance chart uses `Money in` (ink) and `Money out` (terracotta), as above.

---

## 9. Notifications, integrations and phone input (lane L13, `development-plan.md` §16)

Same tokens, components and rules as §1–§8: no new colours, no shadows, no gradients, no channel or vendor logos (provider names are text), Lucide icons only, every page at 360, 768, 1024, 1280 and 1440 px without horizontal scroll, 44px targets, labels on every control, status never colour-only. Copy in this section is final; coders use it verbatim.

### 9.1 StatusPill additions (adds to §5.3)

| Domain | Value → style |
|---|---|
| notification status | queued → outline `QUEUED` · sent → sandy `SENT` · **delivered → ink `DELIVERED`** · **undelivered → clay `UNDELIVERED`** · failed → danger `FAILED` · **expired → muted `NO REPORT`** · **bounced → danger `BOUNCED`** · **suppressed → muted `OPTED OUT`** · logged → muted `LOGGED` · skipped → muted `SKIPPED` |
| delivered via | `RCS` / `SMS` / `EMAIL` / `PUSH`: `Tag`-style mono caption on `bg-mist text-slate` (not a pill), shown after the status pill |
| route effective | provider name → sandy (`PLUNK`, `APPSTRACT`, `ONESIGNAL`) · log → muted `LOG MODE` · off → outline `OFF` |
| provider (integrations) | unchanged: active → sandy `LIVE` · not_configured / disabled → muted `LOG MODE` · error → danger |

### 9.2 Integrations (`/settings/integrations`) — redesign

Owners edit; admins and managers read (every control disabled, with the slate note `Only an owner can change integrations.` under the header); support, cleaners and maintenance never see the entry (unchanged).

- **Page header:** title `Integrations`; subline (slate) `Email, text messages, push notifications and payments.`; right side a `Send test` button (ghost, owners only) that opens the test Dialog.
- **Tabs** (Base UI Tabs from `@superhost/ui`, state in `?tab=`, default `overview`): `Overview` · `Providers` · `Routing` · `Delivery log`. Below 768px the tab list scrolls inside its own row (the page never scrolls horizontally).
- **Overview:** four `StatTile`s (1 column < 640, 2 < 1280, 4 from 1280), period the last 7 days from `/v1/notifications/stats`: `Messages sent`, `Delivered` (percent, one decimal, of messages with a final status), `Not delivered` (count), `SMS cost` (mono, per currency stacked; `GHS 0.00` when none). Then a **Channel health** card: one row per route in the `api.md` §32.1 order with the route label (`Email`, `Sign-in codes by email`, `SMS in Ghana`, `Sign-in codes by SMS in Ghana`, `SMS and RCS to other countries`, `Sign-in codes to other countries`, `Browser push`), the effective pill (§9.1) and the problems as slate sentences (below). Then a **Webhooks** card: AppStract and OneSignal rows with `Last event` (mono relative time, or `No events yet`) and a link `Set up` to the provider card.
- **Problem sentences** (fixed): `plunk_not_live` "Plunk is not live." · `appstract_not_live` "AppStract is not live." · `onesignal_not_live` "OneSignal is not live." · `onesignal_email_sender_missing` "Add a OneSignal sender email." · `onesignal_sms_sender_missing` "Add a OneSignal SMS sender." · `onesignal_ghana_unsupported` "OneSignal does not list Ghana for SMS. Messages may fail." · `international_off` "Text messages to other countries are off." · `otp_via_onesignal_off` "Sign-in codes do not use OneSignal." · `push_off` "Browser push is off." · `admin_app_missing` "Staff push needs the admin OneSignal app."
- **Providers:** cards in a grid (1 column < 1024, 2 columns from 1024), order Plunk, AppStract SMS, OneSignal, Paystack. Card header: provider name (Inter 600 20 ink), a one-line role in slate (`Email` · `SMS in Ghana` · `Email, SMS and RCS, browser push` · `Payments`), the status pill, the mono `Last tested 2 Dec 10:41` line. Body: the existing config fields, write-only secret fields (`type=password`, placeholder `•••• 9f2c` when set, `Replace` button), `Enabled` Switch, `Save` (primary) and `Test` (ghost). AppStract adds a **Delivery webhook** section: read-only URL field with a `Copy` button, the `Signing secret` write-only field, help text `Create a webhook in AppStract for message.sent, message.delivered, message.failed, balance.low and sender_id.updated, then paste its signing secret here.` OneSignal's body uses inner Tabs `Account` (App ID, App API key), `Email` (from address, from name, reply-to), `SMS` (sender, sender for codes, help `RCS is used automatically when your OneSignal sender has an approved RCS resource. Otherwise OneSignal sends SMS.`), `Push` (Admin App ID, Admin App API key, help `Browser push needs one OneSignal app per site: ebaarhomes.com and app.ebaarhomes.com.`), `Event stream` (read-only URL with `Copy`; the exact JSON body of `providers.md` §11.6 in a mono `pre` block with `Copy`; the event list as text; `Stream token` write-only field with a `Generate` button that fills it with 32 random bytes base64url from `crypto.getRandomValues` and shows `Copy this token into OneSignal before you save. It is not shown again.`).
- **Routing:** a table (the "channel routing matrix"): columns `Messages`, `Provider`, `If it fails`, `Now`, `Notes`. Rows = the seven routes. `Provider` is a `Select` (`size="sm"`) only where it is switchable: Email (`Plunk` / `OneSignal`), SMS in Ghana (`AppStract` / `OneSignal`); elsewhere text (`Same as email` with the email provider, or `Plunk` when codes do not use OneSignal; `AppStract`; `OneSignal`). `If it fails` = the fallback provider name or `Nothing else`. `Now` = effective pill. `Notes` = problem sentences. Below 1024px each row becomes a stacked card with the same labels. Under the table, a **Switches** card with `Switch` rows (label ink 16/500, help slate 14):
  - `Try the other provider when one refuses` — `Only when the first provider clearly refused the message. Never after a timeout, and never for someone who replied STOP.`
  - `Text messages to other countries` — `Sent through OneSignal. RCS first when your sender supports it, then SMS.`; when on, reveals `Daily limit` (Input number 0–2000, mono) with help `Messages to numbers outside Ghana stop for the day at this number.` and `Countries` — a multi-select `Combobox` of calling codes showing `+44 United Kingdom` (names from `Intl.DisplayNames`; a code shared by several countries lists them, `+1 United States, Canada, Puerto Rico`), with `Reset to OneSignal's list`.
  - `Send sign-in codes through OneSignal` — `Off: codes use Plunk and AppStract only.`
  - `Sign-in codes to other countries` — `Lets people outside Ghana sign in with a text message. Fraudsters target this to run up SMS costs; keep it off unless you need it.` Disabled until the two switches above are on (text says which).
  - `Browser push` — `Lets guests and staff turn on notifications in their browser.`
  Sticky save bar (as other admin forms): `Save routing` (primary) and `Discard`. Then a **Check a route** card: one field that accepts an email or a phone number (`PhoneInput` when the text starts with `+` or a digit, else `Input type=email` — implemented as a `Tabs` pair `Phone` / `Email`), `Purpose` select (`Message` / `Sign-in code`), button `Check`; the answer lists the attempts (`1. OneSignal (sender MG…)`) or the blocked reason sentence: `international_off` "Text messages to other countries are off." · `country_not_allowed` "This country is not in your list." · `daily_cap` "Today's limit for other countries is reached." · `provider_off` "No provider for this route is live." · `otp_international_off` "Sign-in codes to other countries are off." · `invalid_recipient` "This is not a valid email or phone number." and the API's `note`.
- **Delivery log:** filters row (`Select` channel, status, provider; `Combobox` event; `DateRangePicker` with presets `Today`, `Last 7 days`, `Last 30 days`), then the table: `Time` (mono), `Message` (event or template name in mono caption + recipient masked), `Channel`, `Provider`, `Status` (pill + via tag), `Attempts` (mono `1` / `2`). Row click (or `Details` button for keyboard) opens a `Sheet` (right, 480px; full screen below 640): header with status pill and masked recipient; one block per attempt `Attempt 1 · AppStract` with a definition list (`Message id` mono, `Sent to network`, `Delivered`, `Segments`, `Encoding`, `Cost`, `Refunded` `Yes`/`No`, `Error` mono code + text) and a vertical timeline of events (dot `bg-ink` applied / `bg-mortar` not applied with the visually hidden text `Not applied`, status pill, source mono `WEBHOOK`, time). Empty state `No messages yet.` Paged with `Load more`.
- **Test Dialog:** `Provider` select (only live or configured providers), `Channel` select (OneSignal only: Email, SMS, Push), recipient field (`Input type=email`, or `PhoneInput` with `defaultCountry="GH"`; none for Push: `We send it to your own browsers that have notifications on.`), `Send test`; result line with the status pill and a `View in log` link to the log Sheet.

### 9.3 Notification bell (web header and admin top bar)

- Lucide `Bell` icon button, 44×44, `aria-label="Notifications"`, in the web header between the account menu and `Book now` (signed-in users only), and in the admin top bar left of the user menu. Unread count: a clay pill (`bg-clay text-paper`, mono 12, min-width 20px, `9+` above 9) on the icon's top-right, `aria-label="3 unread notifications"`; no pill at 0.
- Opens a `Popover` 380px wide from 768px; a bottom `Sheet` below 768px. Header `Notifications` (Inter 600 16) and a `Mark all as read` link button (disabled at 0). List of the newest 10: each row a link to `linkPath` (44px+), title ink 14/600, body slate 14 clamped to two lines, mono 12 relative time (`5 min ago`, `Yesterday`, then `2 Dec`); unread rows have an 8px `bg-clay` dot with visually hidden `Unread`. Opening a row marks it read (server action) then navigates. Empty: `No notifications yet.` Footer link `All notifications` → web `/account/notifications`, admin `/notifications`.
- Refresh: a server action on open, on route change, and every 60 s while `document.visibilityState === "visible"`; no socket (AGENTS §2.8). Count changes are announced in an `aria-live="polite"` region only when the count increases.

### 9.4 `PhoneInput` (`@superhost/ui`, `phone-input.tsx`)

- **Props:** `name` (hidden input carries E.164 or `""`), `label`, `defaultValue` (E.164), `defaultCountry` (default `"GH"`), `onChange?(value: { e164: string | null; country: CountryCode; valid: boolean })`, `required`, `disabled`, `allowedPrefixes?: string[]` (when set, other countries are hidden and a typed or pasted number outside them shows `countryRuleMessage`), `countryRuleMessage?`, `error?` (server message), `describedBy?`, `id?`.
- **Layout:** one 44px row inside `Field`: a country trigger (the §5.1 `Combobox` look, 116px wide at ≥ 360px, shows mono `GH +233`, full name in the list) joined to a `type="tel"` `inputMode="tel"` `autoComplete="tel-national"` input (`bg-mist`, 1.5px taupe border, shared border radius on the outer corners only). Below 360px the trigger shrinks to `+233`.
- **Country list:** `getCountries()` from `libphonenumber-js/min`, names from `new Intl.DisplayNames(["en"], { type: "region" })`, Ghana first, then alphabetical; search matches name, ISO code or `+code`. No flags.
- **Typing:** `new AsYouType(country).input(digits)` formats the national number live (`024 123 4567`); the caret stays at the end; Backspace over a formatting space deletes the digit before it.
- **Paste / autofill:** text starting with `+` or `00` (converted to `+`) is parsed with `parsePhoneNumberFromString(text)`; when it yields a country, the selector switches to it and the field shows `formatNational()`. Other text is parsed with the selected country. Spaces, dots, dashes and brackets are ignored.
- **Output:** `parsePhoneNumberFromString(text, country)?.number` (E.164) into the hidden input when `isValid()`, else `""`.
- **Validation messages** (on blur and on submit; never while typing): empty + required → `Enter a phone number.` · `validatePhoneNumberLength` `NOT_A_NUMBER` → `Use digits only, for example 024 123 4567.` · `TOO_SHORT` → `This number is too short for {Country}.` · `TOO_LONG` → `This number is too long for {Country}.` · `INVALID_COUNTRY` → `Choose the country for this number.` · `!isValid()` → `This is not a valid {Country} number.` · `allowedPrefixes` miss → `countryRuleMessage`. Errors use `FieldError` with `aria-describedby`; the input gets `aria-invalid`.
- **Display elsewhere:** stored numbers are shown with `formatPhone(e164)` from `@superhost/validation` (= `formatInternational()`, e.g. `+233 24 123 4567`), replacing `formatGhanaPhone`.
- **Where (NT-05, NT-06):** web sign-in phone tab (`allowedPrefixes` = capabilities `smsCodeCountries`, `countryRuleMessage` = `SMS codes work for Ghana mobile numbers. Use email instead.` when that list is `["+233"]`, else `SMS codes are not available for this country. Use email instead.`), web sign-up phone, web account phone (UX-04 flow), booking `contactPhone`, contact form phone; admin sign-in phone (same rule), team invite by phone (`allowedPrefixes = ["+233"]`, message `Use a Ghana mobile number, such as 024 123 4567 or +233 24 123 4567.`, unchanged rule), settings contact details phone (the verification SMS follows `smsCodeCountries`), reservation form guest phone (any valid number).

### 9.5 Website: `/account/notifications`

Account layout as `/account`; a tab or link `Notifications` next to the existing account sections. Sections:
1. **Notifications** list (paged, `Load more`), same rows as the bell, `Mark all as read`.
2. **Browser notifications** card: `Switch` `Notifications in this browser`; help `Get booking updates in this browser. Ebaar Homes uses OneSignal to deliver them.` States (slate text instead of the switch where noted): no support → `This browser cannot show notifications.`; permission denied → `Notifications are blocked for this site. Allow them in your browser settings, then try again.`; iPhone/iPad not installed (`navigator.standalone !== true` on iOS) → `On iPhone and iPad, add Ebaar Homes to your Home Screen first, then turn this on here.`; `capabilities.push = null` → the card is hidden. While the SDK loads the switch is disabled with `Loading…`.
3. **What we send you** table: rows = topics (`Bookings`, `Payments`, `Reviews`, `Chat`), columns `Email`, `Text message`, `Browser`; a `Checkbox` per available pair (absent pairs show `–`), locked pairs checked and disabled with the visually hidden and visible caption `Always on`. A note under it: `Sign-in codes and booking emails are always sent. Text messages go only to a verified phone number.` Saving is per change (server action, toast `Saved.`). Below 640px the table becomes one card per topic with three labelled checkboxes.

### 9.6 Admin: `/notifications`

Page header `Notifications`; Tabs `Inbox` · `Settings`. Inbox = the list of §9.5 item 1. Settings = **Browser notifications** (as §9.5 item 2 with `Get alerts for new requests, chats and payments in this browser.`; hidden when `/v1/notifications/push` says `available: false`, with the slate note `Browser push is not set up. An owner can set it up in Integrations.` for owners) and **What we send you** (topics for the member's role, `api.md` §32.1; cleaners and maintenance see `There are no notifications for your role yet.`). Not in the sidebar; reached from the bell and from the user menu item `Notifications`.

### 9.7 Privacy page addition (moved to §10.5, PR-11)

The privacy page paragraph "Messages we send" (section 8.1 of the page) moved to §10.5 with the other PR-11 wording, verbatim. It is not repeated here.

---

## 10. Maintenance & bills (lane L14, `development-plan.md` §17)

Same tokens, components and rules as §1–§9. Expense rules and authorization: `data-model.md` §13. API: `api.md` §33–§34.

### 10.1 Page and tabs

- Header `Maintenance & bills`. Tabs `Tickets` (default, the ticket table as before) and `Bills & repairs`, state in `?tab=` (`tickets` or `bills`). The sidebar label is `Maintenance & bills` (§8.8).
- Owner, admin and manager see both tabs. Cleaner, maintenance and support never see `Bills & repairs`; `?tab=bills` shows them the forbidden state, `Bills and repairs are for owners, admins and managers.` Maintenance keeps `Tickets`.

### 10.2 Bills & repairs

- Filters in one wrapping row, each labelled: `Property` (Select, All properties), `Group` (Select: All, Bills, Repairs, Supplies, Other), `Category` (Select grouped by group), `DateRangePicker` (presets `Last 7 days`, `Last 30 days`, `Last 90 days`, `This year`; max 400 days).
- Totals strip: one line per currency, showing the currency code, the total spent and the four group amounts. Amounts are never added across currencies.
- Table: `Date paid` (mono), `Property`, `Category` (name, group in a slate caption), `Payee` (name, with `Vendor` or `Person` in a slate caption), `Period` (mono, bills only, for example `1 Nov to 30 Nov`), `Amount` (mono, right-aligned, currency code before the amount), `Ticket` (a link when linked), and the row actions `Edit` and, for owner and admin only, `Delete`. Below `md` each row becomes a card with the same labels.
- `Add expense` (primary) sits above the table. Loading shows skeleton rows. Empty: `No bills or repairs in this period.` with the `Add expense` button. Error: `Bills and repairs could not load. Try again.`

### 10.3 Expense form

- A Dialog from `md` (768px), a Sheet below. Title `Add expense` or `Edit expense`. RHF + Zod (`expenses.ts` in `@superhost/validation`), saved by a server action that returns `{ ok, data | error }`.
- Fields in this order: `Property` (Select, required); `Category` (Select with the four groups `Bills`, `Repairs`, `Supplies`, `Other`); `Billing period` (`DateRangePicker`, shown and required only for bills, helper `Use the first and last day this bill covers.`); `Date paid` (one-day date picker); `Amount` (money Input in major units, stored in minor units) and `Currency` (Select, default the org currency); `Payee` (name Input, 1 to 120 characters, beside a two-option segmented control `Vendor` / `Person`); `Linked ticket` (optional Select of open tickets for the property); `Description` (Textarea, optional, 2000 characters); `Invoice or receipt number` (Input, optional, 80 characters).
- Buttons `Save` (primary) and `Cancel`. Server errors read: `billing_period_required` → `Add the billing period this bill covers.`; `ticket_property_mismatch` → `That ticket belongs to another property.`; a period over 366 days → `A billing period can be at most 366 days.`; a zero amount → `Enter an amount above zero.`

### 10.4 Record a repair as an expense; delete

- The ticket page has `Record as expense` for owner, admin and manager. It opens the form with `Property` and `Linked ticket` filled in and the amount left empty, because a ticket's `costMinor` is never an expense.
- `Delete` opens a confirm Dialog, `Delete this expense?`, with `Delete` (danger) and `Cancel`. Only owner and admin see it; the server also refuses managers with `403`.

### 10.5 Privacy page

Wording written by PR-10 and PR-11 and approved by the orchestrator on those PRs. PR-10 adds the wording below to `apps/web` `/privacy`. The owner's sentences stay; the only changes to them are the owner decisions of 2026-12-02 recorded in `requests-L12.md`. Each sub-section is a new `h3` inside section 3, before `4.`; the list items join the section 10 list; the last sentences join section 13.

Sign-in sessions (`h3`, section 3):

- **3.11 Sign-in Sessions.** "Each time you sign in, we keep the IP address the sign-in came from and the device it was made on, shown as a browser and system such as “Chrome on Windows” or “Safari on iPhone”. You can see these for your own sessions in your account; staff see the same list for their own sessions in the admin settings. No one else can see them, and there is no team-wide view of sign-in addresses. You can sign out one session, or every session at once. Sign-in records are not written to our logs. We delete a session 30 days after it expires. Deletion runs when someone signs in, not on a timer, so an old session can stay a little longer. This is separate from website visit counting and chat, which never store your IP address (sections 3.7 and 3.8)."
- **3.12 Trusted Browsers and Sign-in Codes.** "If you turn on “Ask for a code on new devices” in your account, a password sign-in from a browser you have not trusted asks for a six-digit code. We send the code to your verified email address. If your email address is not usable, we send it by text message to your verified Ghana mobile number. If neither is usable, the sign-in stops and no code is sent. The code expires after five minutes and stops working after three wrong entries. A browser you confirm stays trusted for 30 days, and the code is not asked for again from that browser during that time." Second paragraph: "For each trusted browser we keep a record: a short label such as “Chrome on Windows”, the time you confirmed it, the time it was last used and the time its trust ends. The record holds no IP address. The browser holds its trust in a sign-in cookie that carries a random token, and we keep only a hash of that token. Signing out of all sessions also removes your trusted browsers. An expired trusted browser is removed from the record the next time you confirm a browser."
- **3.13 Supplier and Expense Records.** "When we pay a supplier for a bill or a repair at one of our properties, a member of staff records the payment on the maintenance and bills page. Each record holds the property; the category and its group (bill, repair, supply or other); the date paid; the amount and currency; the payee’s name and whether the payee is a vendor or a person; for a bill, the billing period it covers; an optional description; an optional invoice or receipt number; the maintenance ticket it relates to, if there is one; and the member of staff who entered it. We do not store receipt or invoice files, only the number that is typed in. A payee who is a person, such as an individual tradesperson, is named in the record, so the record can hold personal information. We keep these records as financial records for a target of six years after the date paid. A record is removed only when a member of staff deletes it. No automatic deletion has been set up yet."

Section 10 list, three items added after "Restriction records":

- "Sign-in session records: 30 days after each session expires, removed during sign-ins rather than on a timer."
- "Trusted browser records: trust lasts 30 days, and an expired record is removed the next time you confirm a browser."
- "Supplier and expense records: a target of six years after the date paid, removed only when a member of staff deletes them."

Section 13, sentence added after "…without the essential ones.":

- "A sign-in from a browser you have not trusted sets a short-lived cookie for the code step, for up to 15 minutes. A browser you confirm keeps a sign-in cookie for 30 days (section 3.12)."

Facts behind the wording (checked against the code and contracts): `data-model.md` §9.1 (sessions, 30-day purge on sign-in, no IP or user agent in logs), `development-plan.md` §17.1 item 5 (own sessions only, no team-wide IP view, 30-day trusted browser), SEC-02's `device-trust.ts` (5-minute code, 3 wrong entries, email first then a verified Ghana mobile, trust cookie 30 days, challenge cookie 15 minutes, sign out of all sessions clears trust), `data-model.md` §13.1 rule 11 (no files) and §13.5 (6-year target, no purge job).

**PR-11: messages, SMS, OneSignal, push and in-app** (privacy page). Wording written by PR-11 and approved by the orchestrator on that PR. It moves the paragraph of §9.7 here, verbatim, under the heading `8.1 Messages we send` (`h3`, inside section 8). The other sentences are new and sit where listed.

Verbatim, first paragraph under `8.1 Messages we send`:

"We send booking messages by email, text message and, if you turn them on, browser notifications. Depending on our settings, these go through Plunk (email), AppStract (text messages in Ghana) or OneSignal, Inc. (email, text and RCS messages outside Ghana, and browser notifications). The provider receives your email address or phone number, the message itself and, for browser notifications, an identifier for your browser. We do not give them your name as a separate field, your bookings or your payment details. Text and RCS messages tell us whether they were delivered; we keep that status with the message record. You can choose which messages you get in your account under Notifications, turn browser notifications off at any time, and reply STOP to a text from OneSignal to stop texts from that sender."

New paragraphs under `8.1`, after the verbatim one:

- "Payments are taken by Paystack, a payment processor. It is not one of the messaging providers named above."
- "In-app notifications appear in your account and in the notification bell on the site. They are stored in our own database and are not sent to any provider."

New paragraph under section 9, after the owner's sentence:

- "Messages sent through OneSignal, Inc. (United States) are an international transfer. When OneSignal sends an email, a text message or a browser notification for us, your email address or phone number, the message text and, for browser notifications, an identifier for your browser go to OneSignal, Inc. Which provider sends a message depends on our settings (section 8.1)."

Section 10 list, four items added after "Supplier and expense records":

- "In-app notifications: removed 90 days after they are read, or 365 days after they are created, whichever comes first."
- "Browser push subscriptions: removed 30 days after you turn them off, or after OneSignal reports that the browser is no longer subscribed."
- "Delivery reports from AppStract and OneSignal: removed 30 days after they are received."
- "Message delivery records: no automatic deletion has been set up yet."

New paragraph under section 14, after the owner's paragraph:

- "Booking emails and text messages about a stay you have booked are service messages, not marketing. You cannot turn off booking emails. You can choose whether to get booking text messages in your account under Notifications."

Facts behind the PR-11 wording (checked against the contracts and the code on main): processors and what each carries, `providers.md` §2 (Plunk, email), §4 (AppStract, text messages in Ghana), §7 (Paystack, payments) and §11 (OneSignal, email, text and RCS outside Ghana, browser push); OneSignal, Inc. (United States), `development-plan.md` §16.10 Q6; a Ghana text goes to AppStract unless the owner switches it, and a text outside Ghana goes to OneSignal only when international SMS is on (`providers.md` §13.2); the in-app rows and their purge, `data-model.md` §12.4 (`notifications.purge`: read more than 90 days ago or created more than 365 days ago), and the in-app feed is a Postgres table (`development-plan.md` §16.2 N11); push is off until the user turns it on, `providers.md` §11.5; a push subscription is revoked when it is turned off or OneSignal reports it unsubscribed, and the purge removes it 30 days later (`data-model.md` §12.4); AppStract and OneSignal provider events are purged after 30 days (`data-model.md` §12.4); delivery records keep no message body and no unmasked recipient (`data-model.md` §12.1 rule 3), and no job removes `notification_log` or the attempt tables, so no period is stated (`data-model.md` §12.4); booking emails are locked on (`development-plan.md` §16.2 N12, `design-tokens.md` §9.5); text messages go only to a verified phone number (`design-tokens.md` §9.5). "Standard SMS rates" and the STOP and push-off sentences are owner or card wording, not contract facts; the owner approves them on the PR.

### 10.6 Terms page

Wording written by PR-10 and PR-11 and approved by the orchestrator on those PRs. PR-10 adds one paragraph to section 21 (`apps/web` `/terms`), after the owner's sentence, which is unchanged. Terms carry no supplier wording: guests are not party to supplier records, which are described on the privacy page only.

- "Signing in. Each sign-in session records the IP address and the device for your own account, and only you can see them. If you turn on “Ask for a code on new devices” in your account, a password sign-in from a browser you have not trusted asks for a six-digit code, sent to your verified email address or, if that is not usable, by text message to a verified Ghana mobile number. You can sign out any session, or every session, from your account. Sections 3.11 and 3.12 of the Privacy and Data Protection Policy describe these records."
- "Messages. We send booking messages by email and by text message. Text messages go only to a verified phone number and may be charged at your mobile operator’s standard SMS rates. Browser notifications are sent only if you turn them on in your account, and you can turn them off at any time. Section 8.1 of the Privacy and Data Protection Policy describes these messages and the providers that send them."
