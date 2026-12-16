# R&A Software Studio · Design tokens and screen geometry

Version 1.0.0-alpha.3 · R-A-Software-Studio-main (3).zip · Studio, tray, notifications and Windows setup

This is a source-based reconstruction guide for GPUI. Start with the window and screen maps, then find the component in [Screen trees](#screen-trees-and-motion-parameters). Each node has a source line and authored classes. Resolve these against the [Studio rules](#studio-ui-declaration-index), [installer rules](#installer-declaration-index) and [property index](#token-lookup-by-property). The trees preserve local exceptions and state-dependent motion. Behavior and storage are in [LOGIC_SPEC.md](LOGIC_SPEC.md).

The five external reference images were unavailable. Dimensions and colors come from the submitted files and Tailwind 3.4.19 output, without a live pixel comparison. Hardware scaling, font availability, platform chrome, native dialogs, video content and browser text metrics can affect results. Use the authored units and conditions as the baseline.

## Rendering contract

- Treat one CSS pixel as one logical pixel at 100% zoom. Use border-box sizing. The default root is assumed to be 16 px. Unitless line heights multiply the computed font size. Numbers in Motion transitions are seconds, CSS time units are explicit. Preserve subpixel dimensions until rasterization.
- Studio uses Heebo, Inter, system-ui, -apple-system, sans-serif. Installer sans uses Inter, system-ui, -apple-system, BlinkMacSystemFont, sans-serif. Both define JetBrains Mono, Fira Code, Consolas, monospace. Check each HTML entry at the end for font requests. Font family names express preference, not proof of the installed face. Preserve tabular numbers and code direction. Typical weights are regular 400, medium 500, semibold 600 and bold 700.
- Direction defaults to Hebrew RTL. English is LTR. Mirror logical start/end, padding, inline borders and flex order with the active direction. Keep physical left/right, the auth grid, notification corner diagrams, code, paths and isolated identifiers as marked. Inherit text color unless explicitly changed. Keep Lucide icons at the listed box size with currentColor and their original stroke geometry. Retain the supplied PNG for actual logo elements.
- Use the dark palette initially. The sequence is dark → light → system → dark. Follow OS appearance changes in system mode. Tray state can override persisted theme and language. Installer follows its own system hook. Explicit hex fills stay fixed even when other surfaces switch.
- Accent identifies selection or the primary action. Fixed semantic studio colors are emerald #10B981, amber #F59E0B and crimson #EF4444. Separate notification accents are cyan #38BDF8, electric #3B82F6, emerald #10B981 and amber #F59E0B. Preserve overlay-specific badge alpha and border formulas. Keep muted metadata, restrained hairlines and the supplied grid where declared. Avoid extra badges, decorative gradients or shadows.
- Normal spacing scale uses 4 px per unit, including half steps. A 3.5 inset is 14 px. Resolve arbitrary brackets literally. Standard radii are sm 2, default 4, md 6, lg 8, xl 12, 2xl 16 and full 9999 px. Use the index for exceptions. Preserve sibling margins separately from flex gaps. Logical properties track text direction. Responsive prefixes apply at viewport width, including sm 640, md 768 and lg 1024. Hidden branches retain their source data.
- Resolve declarations in stylesheet order and by specificity. The unlayered glass rules can override earlier utility borders, backgrounds and shadows. The compound light selector is stronger still. Composite translucent fills over the actual backing layer before foreground content. Opacity on a group affects all descendants. Do not assign visual effects to unresolved classes. In particular Studio has no generated bg-studio-accent/12 or backdrop-blur-xs rule. The studio-grid-bg recipe belongs to the installer stylesheet. Live Sync inherits the shell ambient background.
- Preserve hover, pressed, focus, disabled, group hover, truncation, overflow, drag and selectable text behavior. Motion layout IDs identify shared moving elements. Use the exact initial, animate, exit, hover, tap, spring, repeat and delay properties in the trees. Unspecified physics depend on the bundled Motion version. Keep presence mode and initial=false semantics. Avoid inventing an entrance for an already mounted view.

## Window map

|Surface|Bounds and placement|Composition|
|---|---|---|
|Studio|1380 × 860, minimum 1040 × 660, backing #0D0F12|Frameless. Header regions drag, interactive islands opt out. Close hides.|
|Tray|328 × 432, transparent #00000000|Use nearest display to tray origin. Round the horizontally centered x. If icon y is in top half of work area, open 8 px beneath icon, otherwise 8 px above. Clamp both axes 10 px inside work area. Tray image resized to 18 × 18.|
|Desktop alert|412 × 280, transparent|Primary work area, 16 px inside the chosen physical corner. Move the whole window for each new payload. Show without activating.|
|Custom setup|760 × 480, transparent|8 px outside inset on all sides, leaving 744 × 464 before borders. Fixed-size frameless wizard.|
|Native surfaces|Platform controlled|Folder, image, profile open/save, shell reveal, OS prompts and builder NSIS follow native rendering. Use installerSidebar.bmp, installerHeader.bmp and icon assets as referenced by packaging. No custom GPUI content geometry is defined for these dialogs.|

## Studio screen map

1. **Startup and identity.** While loading, fill the viewport with canvas. AuthGate fixes the outer grid LTR, one column below md and two equal columns above. A 44 px drag strip floats at the top, with three 28 px controls. Left section uses 28 px padding, 40 from sm, a brand row, centered form up to 380 px wide, then footer. Registration adds username. Returning mode shows identity. Password visibility, keep-signed-in, inline failures and busy state occupy the form. Language choices open upward in a 176 px panel. Right artwork is hidden below md. Its #090B0E base, layered inline gradients and centered 112 px logo in a 28 px radius frame remain fixed. Apply localized direction within the two sections.
2. **Shell and search.** Fill the window with ambient canvas, then a 48 px drag header above a single remaining-height row. Header has brand, inline search and status/window controls. Search springs from 276 to 420 px, stiffness 420 damping 32. Drop results at top 40 px spanning the search box. Keyboard selection and empty results share this list. CommandSearchModal is an alternate component with no shell call site. Its backdrop, 12vh offset and 576 px cap are preserved separately.
3. **Sidebar and content.** Sidebar opens at 232 px and collapses to 68 via spring 420/34. Its 36 px rows retain icons, hiding labels when collapsed. Active highlight uses spring 460/34. Primary destinations precede secondary actions and account controls. Remaining content is 1148 × 812 at default size expanded, 1212 × 812 collapsed. Eight views stay mounted as absolute full-size siblings. Selected is z10, interactive, opacity 1, y 0. Others are z0, aria-hidden, pointer-disabled, opacity 0, y 6. Transition 160 ms cubic-bezier(0.22,1,0.36,1).
4. **Workspace.** Flexible board with header and optional inline create/edit form. Empty state centers a 56 px icon and explanatory copy. Populated board has three equal columns, 16 px outer padding and gaps, independent card lists and drop highlights. Todo, in progress and done use muted, accent and emerald dots. Code and note cards have distinct bodies. Optional 300 px chat sibling consumes board width, with scrolling history and composer.
5. **Live Sync.** Scroll page with 24 px padding and 20 px vertical intervals. Wrapping folder and action row includes 40 px icon, path, choose and snapshot buttons. Preserve the watch and feed empty states. Activity list caps at 440 px, divided rows show direction, origin, path and time.
6. **Voice and screen.** Full-height column with stage above a scrolling region padded 24 px and 96 px at bottom. Header, network warning, participant and camera tiles, peer discovery and empty/connected variants follow the tree. Keep the control strip centered 16 px above the bottom. Video stage grows from zero to 280 or 480 px, 36 px toolbar above contained video on #060709. Remote screen takes precedence over local preview. Keep camera mirroring and object fit as declared.
7. **Code Vault.** Padded scroll page with heading, composer toggle, inline title/kind/language and code fields, filter controls and results. Cards use one column then two at lg with 14 px gap. Preformatted content scrolls with a 176 px height cap. Keep empty, copied and delete controls.
8. **Timeline.** Heading, optional snapshot note and create action, filter, empty state or history rows. Metadata and editable note are distinct from the Explorer action. Preserve local dates, size formatting, maximum 448 px note width and truncation.
9. **Developer utilities.** Three tool tabs. JSON editor with format/minify, error and copy states. Secret controls and output in a panel up to 672 px. Encoding uses paired fields at lg and includes Unix time conversion. Preserve LTR output inside RTL chrome.
10. **Settings.** Two-pane flex layout. Start rail with 20 px outside padding and 224 px glass navigation. Scrolling body content caps at 672 px. General includes language, theme, call bar and tour controls. Notifications include corner previews in an LTR two-column grid, sound choices, four accent swatches and test. Security contains profile artwork, 72 px avatar, image actions, identity, password, import/export and destructive confirmation states. Network exposes self status and discovery information. Performance exposes 5, 10 and 20 second polling and resource mode. About shows product identity and version. Follow the branch guards in SettingsView for precise placement.
11. **Diagnostics.** Padded scrolling panel. Health cards flow one, two and four across at base, sm and lg with 14 px gaps. Separate service information, refresh, cache feedback, log actions and monospaced log area capped at 380 px.

## Floating layers and setup

|Component|Geometry and state|
|---|---|
|ScreenPickerModal|z50 full black at 70%, 16 px inset. Centered #0B111A panel up to 672 px wide and 80vh high. Header and scroll grid, one then two columns from sm, 12 px gap. Loading, empty and selectable thumbnails.|
|ActiveCallFloatingBar|Outside communications during local voice if enabled. z40, 328 px wide, bottom and logical end 20 px. Drag without momentum, elastic 0.04. Enter from y16 and scale .96 in 180 ms. Maintain timer and controls.|
|OnboardingTour|z40 pointer-transparent viewport. Measure target after 120 ms and on resize. Expand its rectangle 4 px each side. Ring spring 360/32, blue to green on success. Interactive card centered at bottom 20 px, width min(420 px, viewport minus 32 px), padding 16, spring 420/30. Celebrate for 1050 ms.|
|PeerPopoutToast|z40, bottom 16 px, 320 px wide, 14 px padding. Identity and close above connect actions. Direction determines side.|
|ToastContainer|Browser fallback z50, bottom 16 px, 300 px cards, gap 8. Container passes pointer input through except at individual cards.|
|DesktopNotificationOverlay|10 px container inset, 8 px gap, latest corner controls stacking. Up to three cards. Accent strip 4 px on logical start, 44 px badge. Enter from ±42 px with scale .94 over 260 ms. Linear duration strip tracks payload lifetime.|
|TrayPopover|8 px inset, 312 × 416 panel with 12 px corners. Brand and badge header, user/network and peer/folder state, paired controls, footer actions. Re-enter on shown timestamp. Snapshot feedback lasts 1200 ms.|
|InstallerApp|#0D0F12 shell, 16 px radius. Enter from .97 scale over 240 ms. #14171C header 48 px high, logo, four progress markers and window controls. Current marker 20 × 6, other dots 6 × 6. Step content replaces in place.|
|StepWelcome / StepOptions|Welcome centers 80 px logo, introductory text and Tailscale preflight block. Options contains destination and browse, shortcut/startup toggles, back and install. Preserve checking, missing, stopped and running variants.|
|StepInstalling / StepComplete|Centered 64 px animated logo and up to 448 px progress area, numeric percentage, 10 px rounded blue gradient track and log output. Completion swaps to 64 px success or error tile, path or error and branch-specific actions.|

## Visual checks

Compare both language directions at minimum and default window sizes, both rail widths, dark/light/system, long paths and multi-line text. Exercise each editor, empty and filled lists, hover and keyboard selection, tray at top and bottom, three overlapping alerts, all camera and share combinations, setup failure and completion. Check family fallback on Hebrew glyphs separately from Latin code. Preserve explicitly hard-coded dark surfaces in light mode.



## studio-ui color values and surface recipes

|Role|Light|Dark|
|---|---|---|
| `canvas` | `#F3F7FC · rgb(243 247 252)` | `#0D0F12 · rgb(13 15 18)` |
| `panel` | `#FFFFFF · rgb(255 255 255)` | `#14171C · rgb(20 23 28)` |
| `surface` | `#EDF2FA · rgb(237 242 250)` | `#1A1E25 · rgb(26 30 37)` |
| `elevated` | `#E0EAF7 · rgb(224 234 247)` | `#222730 · rgb(34 39 48)` |
| `border` | `#CDDAEB · rgb(205 218 235)` | `#2C333F · rgb(44 51 63)` |
| `border-strong` | `#AEC3DE · rgb(174 195 222)` | `#3E4858 · rgb(62 72 88)` |
| `text` | `#0B1628 · rgb(11 22 40)` | `#ECF0F6 · rgb(236 240 246)` |
| `muted` | `#455772 · rgb(69 87 114)` | `#96A2B2 · rgb(150 162 178)` |
| `subtle` | `#667995 · rgb(102 121 149)` | `#667282 · rgb(102 114 130)` |
| `accent` | `#0284C7 · rgb(2 132 199)` | `#5B9BD5 · rgb(91 155 213)` |
| `accent-hover` | `#0369A1 · rgb(3 105 161)` | `#7BB3E8 · rgb(123 179 232)` |
| `accent-ink` | `#FFFFFF · rgb(255 255 255)` | `#0D0F12 · rgb(13 15 18)` |
| `grid-dot` | `rgba(11, 22, 40, 0.05)` | `rgba(123, 179, 232, 0.045)` |


~~~~text
@layer base {
  * {
    box-sizing: border-box;
  }

  body {
    font-family: "Heebo", "Inter", system-ui, -apple-system, sans-serif;
  }

  ::-webkit-scrollbar {
    width: 6px;
    height: 6px;
  }

  ::-webkit-scrollbar-track {
    background: transparent;
  }

  ::-webkit-scrollbar-thumb {
    background: rgb(var(--studio-border-strong) / 0.7);
    border-radius: 999px;
  }
}

.drag-region {
  -webkit-app-region: drag;
}

.no-drag {
  -webkit-app-region: no-drag;
}

.studio-ambient-bg {
  background-image:
    radial-gradient(640px circle at 15% 0%, rgb(var(--studio-accent) / 0.065), transparent 60%),
    radial-gradient(520px circle at 88% 95%, rgb(var(--studio-accent) / 0.045), transparent 60%),
    radial-gradient(var(--studio-grid-dot) 1px, transparent 1px);
  background-size: 100% 100%, 100% 100%, 22px 22px;
}

.glass-panel {
  background: rgb(var(--studio-panel) / 0.78);
  backdrop-filter: blur(20px);
  -webkit-backdrop-filter: blur(20px);
  border: 1px solid rgba(255, 255, 255, 0.08);
  box-shadow: 0 12px 32px -12px rgba(0, 0, 0, 0.45);
}

:root:not(.dark) .glass-panel {
  background: rgba(255, 255, 255, 0.78);
  border: 1px solid rgba(15, 23, 42, 0.08);
  box-shadow: 0 10px 28px -12px rgba(15, 23, 42, 0.14);
}

.glass-card {
  background: rgba(255, 255, 255, 0.03);
  backdrop-filter: blur(16px);
  -webkit-backdrop-filter: blur(16px);
  border: 1px solid rgba(255, 255, 255, 0.08);
}

:root:not(.dark) .glass-card {
  background: rgba(255, 255, 255, 0.86);
  border: 1px solid rgba(15, 23, 42, 0.09);
}

.ltr-isolate {
  direction: ltr;
  unicode-bidi: isolate;
}
~~~~


### Resolved translucent theme paints

|Role and alpha|Light|Dark|
|---|---|---|
| `accent 0.045` | `rgba(2, 132, 199, 0.045)` | `rgba(91, 155, 213, 0.045)` |
| `accent 0.05` | `rgba(2, 132, 199, 0.05)` | `rgba(91, 155, 213, 0.05)` |
| `accent 0.065` | `rgba(2, 132, 199, 0.065)` | `rgba(91, 155, 213, 0.065)` |
| `accent 0.1` | `rgba(2, 132, 199, 0.1)` | `rgba(91, 155, 213, 0.1)` |
| `accent 0.15` | `rgba(2, 132, 199, 0.15)` | `rgba(91, 155, 213, 0.15)` |
| `accent 0.2` | `rgba(2, 132, 199, 0.2)` | `rgba(91, 155, 213, 0.2)` |
| `accent 0.25` | `rgba(2, 132, 199, 0.25)` | `rgba(91, 155, 213, 0.25)` |
| `accent 0.3` | `rgba(2, 132, 199, 0.3)` | `rgba(91, 155, 213, 0.3)` |
| `accent 0.35` | `rgba(2, 132, 199, 0.35)` | `rgba(91, 155, 213, 0.35)` |
| `accent 0.4` | `rgba(2, 132, 199, 0.4)` | `rgba(91, 155, 213, 0.4)` |
| `accent 0.5` | `rgba(2, 132, 199, 0.5)` | `rgba(91, 155, 213, 0.5)` |
| `accent 0.6` | `rgba(2, 132, 199, 0.6)` | `rgba(91, 155, 213, 0.6)` |
| `accent 0.7` | `rgba(2, 132, 199, 0.7)` | `rgba(91, 155, 213, 0.7)` |
| `border-strong 0.7` | `rgba(174, 195, 222, 0.7)` | `rgba(62, 72, 88, 0.7)` |
| `panel 0.78` | `rgba(255, 255, 255, 0.78)` | `rgba(20, 23, 28, 0.78)` |
| `surface 0.5` | `rgba(237, 242, 250, 0.5)` | `rgba(26, 30, 37, 0.5)` |
| `surface 0.6` | `rgba(237, 242, 250, 0.6)` | `rgba(26, 30, 37, 0.6)` |
| `surface 0.7` | `rgba(237, 242, 250, 0.7)` | `rgba(26, 30, 37, 0.7)` |
| `surface 0.9` | `rgba(237, 242, 250, 0.9)` | `rgba(26, 30, 37, 0.9)` |
| `surface 0.95` | `rgba(237, 242, 250, 0.95)` | `rgba(26, 30, 37, 0.95)` |
| `text 0.9` | `rgba(11, 22, 40, 0.9)` | `rgba(236, 240, 246, 0.9)` |

### studio-ui declaration index

Selectors are unescaped for lookup. Root-relative lengths use a 16 px root. Keep media conditions, pseudo states and rule order.


~~~~text
*, ::before, ::after { --tw-border-spacing-x: 0; --tw-border-spacing-y: 0; --tw-translate-x: 0; --tw-translate-y: 0; --tw-rotate: 0; --tw-skew-x: 0; --tw-skew-y: 0; --tw-scale-x: 1; --tw-scale-y: 1; --tw-pan-x: ; --tw-pan-y: ; --tw-pinch-zoom: ; --tw-scroll-snap-strictness: proximity; --tw-gradient-from-position: ; --tw-gradient-via-position: ; --tw-gradient-to-position: ; --tw-ordinal: ; --tw-slashed-zero: ; --tw-numeric-figure: ; --tw-numeric-spacing: ; --tw-numeric-fraction: ; --tw-ring-inset: ; --tw-ring-offset-width: 0px; --tw-ring-offset-color: #fff; --tw-ring-color: rgb(59 130 246 / 0.5); --tw-ring-offset-shadow: 0 0 #0000; --tw-ring-shadow: 0 0 #0000; --tw-shadow: 0 0 #0000; --tw-shadow-colored: 0 0 #0000; --tw-blur: ; --tw-brightness: ; --tw-contrast: ; --tw-grayscale: ; --tw-hue-rotate: ; --tw-invert: ; --tw-saturate: ; --tw-sepia: ; --tw-drop-shadow: ; --tw-backdrop-blur: ; --tw-backdrop-brightness: ; --tw-backdrop-contrast: ; --tw-backdrop-grayscale: ; --tw-backdrop-hue-rotate: ; --tw-backdrop-invert: ; --tw-backdrop-opacity: ; --tw-backdrop-saturate: ; --tw-backdrop-sepia: ; --tw-contain-size: ; --tw-contain-layout: ; --tw-contain-paint: ; --tw-contain-style: ; }
::backdrop { --tw-border-spacing-x: 0; --tw-border-spacing-y: 0; --tw-translate-x: 0; --tw-translate-y: 0; --tw-rotate: 0; --tw-skew-x: 0; --tw-skew-y: 0; --tw-scale-x: 1; --tw-scale-y: 1; --tw-pan-x: ; --tw-pan-y: ; --tw-pinch-zoom: ; --tw-scroll-snap-strictness: proximity; --tw-gradient-from-position: ; --tw-gradient-via-position: ; --tw-gradient-to-position: ; --tw-ordinal: ; --tw-slashed-zero: ; --tw-numeric-figure: ; --tw-numeric-spacing: ; --tw-numeric-fraction: ; --tw-ring-inset: ; --tw-ring-offset-width: 0px; --tw-ring-offset-color: #fff; --tw-ring-color: rgb(59 130 246 / 0.5); --tw-ring-offset-shadow: 0 0 #0000; --tw-ring-shadow: 0 0 #0000; --tw-shadow: 0 0 #0000; --tw-shadow-colored: 0 0 #0000; --tw-blur: ; --tw-brightness: ; --tw-contrast: ; --tw-grayscale: ; --tw-hue-rotate: ; --tw-invert: ; --tw-saturate: ; --tw-sepia: ; --tw-drop-shadow: ; --tw-backdrop-blur: ; --tw-backdrop-brightness: ; --tw-backdrop-contrast: ; --tw-backdrop-grayscale: ; --tw-backdrop-hue-rotate: ; --tw-backdrop-invert: ; --tw-backdrop-opacity: ; --tw-backdrop-saturate: ; --tw-backdrop-sepia: ; --tw-contain-size: ; --tw-contain-layout: ; --tw-contain-paint: ; --tw-contain-style: ; }
*, ::before, ::after { box-sizing: border-box; /* 1 */ border-width: 0; /* 2 */ border-style: solid; /* 2 */ border-color: #e5e7eb; /* 2 */ }
::before, ::after { --tw-content: ''; }
html, :host { line-height: 1.5; /* 1 */ -webkit-text-size-adjust: 100%; /* 2 */ -moz-tab-size: 4; /* 3 */ tab-size: 4; /* 3 */ font-family: Heebo, Inter, system-ui, -apple-system, sans-serif; /* 4 */ font-feature-settings: normal; /* 5 */ font-variation-settings: normal; /* 6 */ -webkit-tap-highlight-color: transparent; /* 7 */ }
body { margin: 0; /* 1 */ line-height: inherit; /* 2 */ }
hr { height: 0; /* 1 */ color: inherit; /* 2 */ border-top-width: 1px; /* 3 */ }
abbr:where([title]) { text-decoration: underline dotted; }
h1, h2, h3, h4, h5, h6 { font-size: inherit; font-weight: inherit; }
a { color: inherit; text-decoration: inherit; }
b, strong { font-weight: bolder; }
code, kbd, samp, pre { font-family: JetBrains Mono, Fira Code, Consolas, monospace; /* 1 */ font-feature-settings: normal; /* 2 */ font-variation-settings: normal; /* 3 */ font-size: 1em; /* 4 */ }
small { font-size: 80%; }
sub, sup { font-size: 75%; line-height: 0; position: relative; vertical-align: baseline; }
sub { bottom: -0.25em; }
sup { top: -0.5em; }
table { text-indent: 0; /* 1 */ border-color: inherit; /* 2 */ border-collapse: collapse; /* 3 */ }
button, input, optgroup, select, textarea { font-family: inherit; /* 1 */ font-feature-settings: inherit; /* 1 */ font-variation-settings: inherit; /* 1 */ font-size: 100%; /* 1 */ font-weight: inherit; /* 1 */ line-height: inherit; /* 1 */ letter-spacing: inherit; /* 1 */ color: inherit; /* 1 */ margin: 0; /* 2 */ padding: 0; /* 3 */ }
button, select { text-transform: none; }
button, input:where([type='button']), input:where([type='reset']), input:where([type='submit']) { -webkit-appearance: button; /* 1 */ background-color: transparent; /* 2 */ background-image: none; /* 2 */ }
:-moz-focusring { outline: auto; }
:-moz-ui-invalid { box-shadow: none; }
progress { vertical-align: baseline; }
::-webkit-inner-spin-button, ::-webkit-outer-spin-button { height: auto; }
[type='search'] { -webkit-appearance: textfield; /* 1 */ outline-offset: -2px; /* 2 */ }
::-webkit-search-decoration { -webkit-appearance: none; }
::-webkit-file-upload-button { -webkit-appearance: button; /* 1 */ font: inherit; /* 2 */ }
summary { display: list-item; }
blockquote, dl, dd, h1, h2, h3, h4, h5, h6, hr, figure, p, pre { margin: 0; }
fieldset { margin: 0; padding: 0; }
legend { padding: 0; }
ol, ul, menu { list-style: none; margin: 0; padding: 0; }
dialog { padding: 0; }
textarea { resize: vertical; }
input::placeholder, textarea::placeholder { opacity: 1; /* 1 */ color: #9ca3af; /* 2 */ }
button, [role="button"] { cursor: pointer; }
:disabled { cursor: default; }
img, svg, video, canvas, audio, iframe, embed, object { display: block; /* 1 */ vertical-align: middle; /* 2 */ }
img, video { max-width: 100%; height: auto; }
[hidden]:where(:not([hidden="until-found"])) { display: none; }
* { box-sizing: border-box; }
body { font-family: "Heebo", "Inter", system-ui, -apple-system, sans-serif; }
::-webkit-scrollbar { width: 6px; height: 6px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb { background: rgb(var(--studio-border-strong) / 0.7); border-radius: 999px; }
.container { width: 100%; }
@media (min-width: 640px) { .container { max-width: 640px; } }
@media (min-width: 768px) { .container { max-width: 768px; } }
@media (min-width: 1024px) { .container { max-width: 1024px; } }
@media (min-width: 1280px) { .container { max-width: 1280px; } }
@media (min-width: 1536px) { .container { max-width: 1536px; } }
.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; border-width: 0; }
.pointer-events-none { pointer-events: none; }
.pointer-events-auto { pointer-events: auto; }
.\!visible { visibility: visible !important; }
.visible { visibility: visible; }
.fixed { position: fixed; }
.absolute { position: absolute; }
.relative { position: relative; }
.inset-0 { inset: 0px; }
.inset-x-0 { left: 0px; right: 0px; }
.inset-y-0 { top: 0px; bottom: 0px; }
.bottom-2 { bottom: 8px; }
.bottom-4 { bottom: 16px; }
.bottom-5 { bottom: 20px; }
.bottom-full { bottom: 100%; }
.end-0 { inset-inline-end: 0px; }
.end-2.5 { inset-inline-end: 10px; }
.end-5 { inset-inline-end: 20px; }
.left-0 { left: 0px; }
.left-1/2 { left: 50%; }
.left-2 { left: 8px; }
.left-4 { left: 16px; }
.right-2 { right: 8px; }
.right-4 { right: 16px; }
.start-0 { inset-inline-start: 0px; }
.start-3 { inset-inline-start: 12px; }
.top-0 { top: 0px; }
.top-1/2 { top: 50%; }
.top-10 { top: 40px; }
.top-2 { top: 8px; }
.top-2.5 { top: 10px; }
.z-0 { z-index: 0; }
.z-10 { z-index: 10; }
.z-20 { z-index: 20; }
.z-30 { z-index: 30; }
.z-40 { z-index: 40; }
.z-50 { z-index: 50; }
.z-[9999] { z-index: 9999; }
.col-span-2 { grid-column: span 2 / span 2; }
.-m-1 { margin: -4px; }
.mx-0.5 { margin-left: 2px; margin-right: 2px; }
.mx-auto { margin-left: auto; margin-right: auto; }
.-mt-9 { margin-top: -36px; }
.mb-0.5 { margin-bottom: 2px; }
.mb-1.5 { margin-bottom: 6px; }
.mb-2 { margin-bottom: 8px; }
.mb-4 { margin-bottom: 16px; }
.ml-4 { margin-left: 16px; }
.mt-0.5 { margin-top: 2px; }
.mt-1 { margin-top: 4px; }
.mt-1.5 { margin-top: 6px; }
.mt-2 { margin-top: 8px; }
.mt-3 { margin-top: 12px; }
.mt-5 { margin-top: 20px; }
.mt-auto { margin-top: auto; }
.box-border { box-sizing: border-box; }
.block { display: block; }
.flex { display: flex; }
.inline-flex { display: inline-flex; }
.grid { display: grid; }
.hidden { display: none; }
.aspect-video { aspect-ratio: 16 / 9; }
.h-1.5 { height: 6px; }
.h-10 { height: 40px; }
.h-11 { height: 44px; }
.h-12 { height: 48px; }
.h-14 { height: 56px; }
.h-16 { height: 64px; }
.h-2 { height: 8px; }
.h-2.5 { height: 10px; }
.h-20 { height: 80px; }
.h-24 { height: 96px; }
.h-28 { height: 112px; }
.h-3 { height: 12px; }
.h-3.5 { height: 14px; }
.h-4 { height: 16px; }
.h-5 { height: 20px; }
.h-6 { height: 24px; }
.h-7 { height: 28px; }
.h-8 { height: 32px; }
.h-9 { height: 36px; }
.h-[2px] { height: 2px; }
.h-[72px] { height: 72px; }
.h-fit { height: fit-content; }
.h-full { height: 100%; }
.h-screen { height: 100vh; }
.max-h-44 { max-height: 176px; }
.max-h-[300px] { max-height: 300px; }
.max-h-[340px] { max-height: 340px; }
.max-h-[380px] { max-height: 380px; }
.max-h-[440px] { max-height: 440px; }
.max-h-[80vh] { max-height: 80vh; }
.min-h-0 { min-height: 0px; }
.w-1 { width: 4px; }
.w-1.5 { width: 6px; }
.w-10 { width: 40px; }
.w-11 { width: 44px; }
.w-12 { width: 48px; }
.w-14 { width: 56px; }
.w-16 { width: 64px; }
.w-2 { width: 8px; }
.w-24 { width: 96px; }
.w-28 { width: 112px; }
.w-3 { width: 12px; }
.w-3.5 { width: 14px; }
.w-4 { width: 16px; }
.w-44 { width: 176px; }
.w-5 { width: 20px; }
.w-6 { width: 24px; }
.w-7 { width: 28px; }
.w-8 { width: 32px; }
.w-9 { width: 36px; }
.w-[224px] { width: 224px; }
.w-[300px] { width: 300px; }
.w-[320px] { width: 320px; }
.w-[328px] { width: 328px; }
.w-[420px] { width: 420px; }
.w-[72px] { width: 72px; }
.w-fit { width: fit-content; }
.w-full { width: 100%; }
.w-px { width: 1px; }
.w-screen { width: 100vw; }
.min-w-0 { min-width: 0px; }
.max-w-2xl { max-width: 672px; }
.max-w-[380px] { max-width: 380px; }
.max-w-[calc(100vw-32px)] { max-width: calc(100vw - 32px); }
.max-w-full { max-width: 100%; }
.max-w-md { max-width: 448px; }
.max-w-sm { max-width: 384px; }
.max-w-xl { max-width: 576px; }
.max-w-xs { max-width: 320px; }
.flex-1 { flex: 1 1 0%; }
.shrink-0 { flex-shrink: 0; }
.-translate-x-1/2 { --tw-translate-x: -50%; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
.-translate-y-1/2 { --tw-translate-y: -50%; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
.translate-x-0 { --tw-translate-x: 0px; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
.translate-x-5 { --tw-translate-x: 20px; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
.rotate-180 { --tw-rotate: 180deg; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
.-scale-x-100 { --tw-scale-x: -1; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
.transform { transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
@keyframes pulse { 50% { opacity: .5; } }
.animate-pulse { animation: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
.animate-spin { animation: spin 1s linear infinite; }
.cursor-grab { cursor: grab; }
.cursor-pointer { cursor: pointer; }
.cursor-text { cursor: text; }
.select-none { user-select: none; }
.resize-none { resize: none; }
.resize-y { resize: vertical; }
.resize { resize: both; }
.list-decimal { list-style-type: decimal; }
.grid-cols-1 { grid-template-columns: repeat(1, minmax(0, 1fr)); }
.grid-cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); }
.grid-cols-3 { grid-template-columns: repeat(3, minmax(0, 1fr)); }
.flex-col { flex-direction: column; }
.flex-wrap { flex-wrap: wrap; }
.items-start { align-items: flex-start; }
.items-center { align-items: center; }
.items-stretch { align-items: stretch; }
.justify-start { justify-content: flex-start; }
.justify-end { justify-content: flex-end; }
.justify-center { justify-content: center; }
.justify-between { justify-content: space-between; }
.gap-1 { gap: 4px; }
.gap-1.5 { gap: 6px; }
.gap-2 { gap: 8px; }
.gap-2.5 { gap: 10px; }
.gap-3 { gap: 12px; }
.gap-3.5 { gap: 14px; }
.gap-4 { gap: 16px; }
.space-y-0.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(2px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(2px * var(--tw-space-y-reverse)); }
.space-y-1 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(4px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(4px * var(--tw-space-y-reverse)); }
.space-y-1.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(6px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(6px * var(--tw-space-y-reverse)); }
.space-y-2 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(8px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(8px * var(--tw-space-y-reverse)); }
.space-y-2.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(10px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(10px * var(--tw-space-y-reverse)); }
.space-y-3 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(12px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(12px * var(--tw-space-y-reverse)); }
.space-y-3.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(14px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(14px * var(--tw-space-y-reverse)); }
.space-y-4 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(16px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(16px * var(--tw-space-y-reverse)); }
.space-y-5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(20px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(20px * var(--tw-space-y-reverse)); }
.space-y-6 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(24px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(24px * var(--tw-space-y-reverse)); }
.divide-y > :not([hidden]) ~ :not([hidden]) { --tw-divide-y-reverse: 0; border-top-width: calc(1px * calc(1 - var(--tw-divide-y-reverse))); border-bottom-width: calc(1px * var(--tw-divide-y-reverse)); }
.divide-studio-border > :not([hidden]) ~ :not([hidden]) { --tw-divide-opacity: 1; border-color: rgb(var(--studio-border) / var(--tw-divide-opacity, 1)); }
.overflow-hidden { overflow: hidden; }
.overflow-x-auto { overflow-x: auto; }
.overflow-y-auto { overflow-y: auto; }
.truncate { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.whitespace-nowrap { white-space: nowrap; }
.whitespace-pre-wrap { white-space: pre-wrap; }
.break-all { word-break: break-all; }
.rounded { border-radius: 4px; }
.rounded-2xl { border-radius: 16px; }
.rounded-[28px] { border-radius: 28px; }
.rounded-[2px] { border-radius: 2px; }
.rounded-full { border-radius: 9999px; }
.rounded-lg { border-radius: 8px; }
.rounded-md { border-radius: 6px; }
.rounded-sm { border-radius: 2px; }
.rounded-xl { border-radius: 12px; }
.border { border-width: 1px; }
.border-2 { border-width: 2px; }
.border-x-0 { border-left-width: 0px; border-right-width: 0px; }
.border-y-0 { border-top-width: 0px; border-bottom-width: 0px; }
.border-b { border-bottom-width: 1px; }
.border-e-0 { border-inline-end-width: 0px; }
.border-r { border-right-width: 1px; }
.border-s-0 { border-inline-start-width: 0px; }
.border-t { border-top-width: 1px; }
.border-t-0 { border-top-width: 0px; }
.border-dashed { border-style: dashed; }
.border-[#5B9BD5] { --tw-border-opacity: 1; border-color: rgb(91 155 213 / var(--tw-border-opacity, 1)); }
.border-[#5B9BD5]/30 { border-color: rgb(91 155 213 / 0.3); }
.border-[#5B9BD5]/35 { border-color: rgb(91 155 213 / 0.35); }
.border-rose-500/35 { border-color: rgb(244 63 94 / 0.35); }
.border-studio-accent { --tw-border-opacity: 1; border-color: rgb(var(--studio-accent) / var(--tw-border-opacity, 1)); }
.border-studio-accent/25 { border-color: rgb(var(--studio-accent) / 0.25); }
.border-studio-accent/30 { border-color: rgb(var(--studio-accent) / 0.3); }
.border-studio-accent/35 { border-color: rgb(var(--studio-accent) / 0.35); }
.border-studio-accent/40 { border-color: rgb(var(--studio-accent) / 0.4); }
.border-studio-accent/50 { border-color: rgb(var(--studio-accent) / 0.5); }
.border-studio-accent/60 { border-color: rgb(var(--studio-accent) / 0.6); }
.border-studio-amber/35 { border-color: rgb(245 158 11 / 0.35); }
.border-studio-amber/40 { border-color: rgb(245 158 11 / 0.4); }
.border-studio-border { --tw-border-opacity: 1; border-color: rgb(var(--studio-border) / var(--tw-border-opacity, 1)); }
.border-studio-borderStrong { --tw-border-opacity: 1; border-color: rgb(var(--studio-border-strong) / var(--tw-border-opacity, 1)); }
.border-studio-canvas { --tw-border-opacity: 1; border-color: rgb(var(--studio-canvas) / var(--tw-border-opacity, 1)); }
.border-studio-crimson { --tw-border-opacity: 1; border-color: rgb(239 68 68 / var(--tw-border-opacity, 1)); }
.border-studio-crimson/30 { border-color: rgb(239 68 68 / 0.3); }
.border-studio-crimson/35 { border-color: rgb(239 68 68 / 0.35); }
.border-studio-crimson/40 { border-color: rgb(239 68 68 / 0.4); }
.border-studio-crimson/50 { border-color: rgb(239 68 68 / 0.5); }
.border-studio-emerald { --tw-border-opacity: 1; border-color: rgb(16 185 129 / var(--tw-border-opacity, 1)); }
.border-studio-emerald/30 { border-color: rgb(16 185 129 / 0.3); }
.border-studio-emerald/35 { border-color: rgb(16 185 129 / 0.35); }
.border-studio-emerald/40 { border-color: rgb(16 185 129 / 0.4); }
.border-studio-emerald/50 { border-color: rgb(16 185 129 / 0.5); }
.border-studio-emerald/70 { border-color: rgb(16 185 129 / 0.7); }
.border-transparent { border-color: transparent; }
.border-white/10 { border-color: rgb(255 255 255 / 0.1); }
.border-white/15 { border-color: rgb(255 255 255 / 0.15); }
.border-white/25 { border-color: rgb(255 255 255 / 0.25); }
.border-white/40 { border-color: rgb(255 255 255 / 0.4); }
.border-white/[0.05] { border-color: rgb(255 255 255 / 0.05); }
.border-white/[0.06] { border-color: rgb(255 255 255 / 0.06); }
.border-white/[0.07] { border-color: rgb(255 255 255 / 0.07); }
.border-white/[0.08] { border-color: rgb(255 255 255 / 0.08); }
.border-white/[0.09] { border-color: rgb(255 255 255 / 0.09); }
.border-white/[0.12] { border-color: rgb(255 255 255 / 0.12); }
.border-white/[0.1] { border-color: rgb(255 255 255 / 0.1); }
.bg-[#060709] { --tw-bg-opacity: 1; background-color: rgb(6 7 9 / var(--tw-bg-opacity, 1)); }
.bg-[#07080A] { --tw-bg-opacity: 1; background-color: rgb(7 8 10 / var(--tw-bg-opacity, 1)); }
.bg-[#090B0E] { --tw-bg-opacity: 1; background-color: rgb(9 11 14 / var(--tw-bg-opacity, 1)); }
.bg-[#0B111A] { --tw-bg-opacity: 1; background-color: rgb(11 17 26 / var(--tw-bg-opacity, 1)); }
.bg-[#0B111A]/95 { background-color: rgb(11 17 26 / 0.95); }
.bg-[#0D0F12] { --tw-bg-opacity: 1; background-color: rgb(13 15 18 / var(--tw-bg-opacity, 1)); }
.bg-[#0D0F12]/60 { background-color: rgb(13 15 18 / 0.6); }
.bg-[#14171C] { --tw-bg-opacity: 1; background-color: rgb(20 23 28 / var(--tw-bg-opacity, 1)); }
.bg-[#14171C]/70 { background-color: rgb(20 23 28 / 0.7); }
.bg-[#14171C]/80 { background-color: rgb(20 23 28 / 0.8); }
.bg-[#14171C]/90 { background-color: rgb(20 23 28 / 0.9); }
.bg-[#14171C]/95 { background-color: rgb(20 23 28 / 0.95); }
.bg-[#5B9BD5] { --tw-bg-opacity: 1; background-color: rgb(91 155 213 / var(--tw-bg-opacity, 1)); }
.bg-[#5B9BD5]/15 { background-color: rgb(91 155 213 / 0.15); }
.bg-black { --tw-bg-opacity: 1; background-color: rgb(0 0 0 / var(--tw-bg-opacity, 1)); }
.bg-black/25 { background-color: rgb(0 0 0 / 0.25); }
.bg-black/30 { background-color: rgb(0 0 0 / 0.3); }
.bg-black/35 { background-color: rgb(0 0 0 / 0.35); }
.bg-black/55 { background-color: rgb(0 0 0 / 0.55); }
.bg-black/70 { background-color: rgb(0 0 0 / 0.7); }
.bg-rose-500/10 { background-color: rgb(244 63 94 / 0.1); }
.bg-studio-accent { --tw-bg-opacity: 1; background-color: rgb(var(--studio-accent) / var(--tw-bg-opacity, 1)); }
.bg-studio-accent/10 { background-color: rgb(var(--studio-accent) / 0.1); }
.bg-studio-accent/15 { background-color: rgb(var(--studio-accent) / 0.15); }
.bg-studio-accent/20 { background-color: rgb(var(--studio-accent) / 0.2); }
.bg-studio-accent/5 { background-color: rgb(var(--studio-accent) / 0.05); }
.bg-studio-amber { --tw-bg-opacity: 1; background-color: rgb(245 158 11 / var(--tw-bg-opacity, 1)); }
.bg-studio-amber/10 { background-color: rgb(245 158 11 / 0.1); }
.bg-studio-amber/15 { background-color: rgb(245 158 11 / 0.15); }
.bg-studio-amber/20 { background-color: rgb(245 158 11 / 0.2); }
.bg-studio-borderStrong { --tw-bg-opacity: 1; background-color: rgb(var(--studio-border-strong) / var(--tw-bg-opacity, 1)); }
.bg-studio-canvas { --tw-bg-opacity: 1; background-color: rgb(var(--studio-canvas) / var(--tw-bg-opacity, 1)); }
.bg-studio-crimson { --tw-bg-opacity: 1; background-color: rgb(239 68 68 / var(--tw-bg-opacity, 1)); }
.bg-studio-crimson/10 { background-color: rgb(239 68 68 / 0.1); }
.bg-studio-crimson/15 { background-color: rgb(239 68 68 / 0.15); }
.bg-studio-crimson/20 { background-color: rgb(239 68 68 / 0.2); }
.bg-studio-crimson/[0.06] { background-color: rgb(239 68 68 / 0.06); }
.bg-studio-emerald { --tw-bg-opacity: 1; background-color: rgb(16 185 129 / var(--tw-bg-opacity, 1)); }
.bg-studio-emerald/10 { background-color: rgb(16 185 129 / 0.1); }
.bg-studio-emerald/15 { background-color: rgb(16 185 129 / 0.15); }
.bg-studio-emerald/20 { background-color: rgb(16 185 129 / 0.2); }
.bg-studio-muted { --tw-bg-opacity: 1; background-color: rgb(var(--studio-muted) / var(--tw-bg-opacity, 1)); }
.bg-studio-panel { --tw-bg-opacity: 1; background-color: rgb(var(--studio-panel) / var(--tw-bg-opacity, 1)); }
.bg-studio-subtle { --tw-bg-opacity: 1; background-color: rgb(var(--studio-subtle) / var(--tw-bg-opacity, 1)); }
.bg-studio-surface { --tw-bg-opacity: 1; background-color: rgb(var(--studio-surface) / var(--tw-bg-opacity, 1)); }
.bg-studio-surface/70 { background-color: rgb(var(--studio-surface) / 0.7); }
.bg-studio-surface/90 { background-color: rgb(var(--studio-surface) / 0.9); }
.bg-studio-surface/95 { background-color: rgb(var(--studio-surface) / 0.95); }
.bg-transparent { background-color: transparent; }
.bg-white { --tw-bg-opacity: 1; background-color: rgb(255 255 255 / var(--tw-bg-opacity, 1)); }
.bg-white/10 { background-color: rgb(255 255 255 / 0.1); }
.bg-white/15 { background-color: rgb(255 255 255 / 0.15); }
.bg-white/20 { background-color: rgb(255 255 255 / 0.2); }
.bg-white/[0.015] { background-color: rgb(255 255 255 / 0.015); }
.bg-white/[0.02] { background-color: rgb(255 255 255 / 0.02); }
.bg-white/[0.03] { background-color: rgb(255 255 255 / 0.03); }
.bg-white/[0.04] { background-color: rgb(255 255 255 / 0.04); }
.bg-white/[0.05] { background-color: rgb(255 255 255 / 0.05); }
.bg-white/[0.06] { background-color: rgb(255 255 255 / 0.06); }
.bg-white/[0.08] { background-color: rgb(255 255 255 / 0.08); }
.bg-gradient-to-r { background-image: linear-gradient(to right, var(--tw-gradient-stops)); }
.from-[#0B1F3A] { --tw-gradient-from: #0B1F3A var(--tw-gradient-from-position); --tw-gradient-to: rgb(11 31 58 / 0) var(--tw-gradient-to-position); --tw-gradient-stops: var(--tw-gradient-from), var(--tw-gradient-to); }
.via-[#102A4C] { --tw-gradient-to: rgb(16 42 76 / 0) var(--tw-gradient-to-position); --tw-gradient-stops: var(--tw-gradient-from), #102A4C var(--tw-gradient-via-position), var(--tw-gradient-to); }
.to-[#081529] { --tw-gradient-to: #081529 var(--tw-gradient-to-position); }
.stroke-[3] { stroke-width: 3; }
.object-contain { object-fit: contain; }
.object-cover { object-fit: cover; }
.p-0.5 { padding: 2px; }
.p-1 { padding: 4px; }
.p-1.5 { padding: 6px; }
.p-12 { padding: 48px; }
.p-2 { padding: 8px; }
.p-2.5 { padding: 10px; }
.p-3 { padding: 12px; }
.p-3.5 { padding: 14px; }
.p-4 { padding: 16px; }
.p-5 { padding: 20px; }
.p-6 { padding: 24px; }
.p-7 { padding: 28px; }
.p-8 { padding: 32px; }
.px-0 { padding-left: 0px; padding-right: 0px; }
.px-1 { padding-left: 4px; padding-right: 4px; }
.px-1.5 { padding-left: 6px; padding-right: 6px; }
.px-2 { padding-left: 8px; padding-right: 8px; }
.px-2.5 { padding-left: 10px; padding-right: 10px; }
.px-3 { padding-left: 12px; padding-right: 12px; }
.px-3.5 { padding-left: 14px; padding-right: 14px; }
.px-4 { padding-left: 16px; padding-right: 16px; }
.px-5 { padding-left: 20px; padding-right: 20px; }
.py-0.5 { padding-top: 2px; padding-bottom: 2px; }
.py-1 { padding-top: 4px; padding-bottom: 4px; }
.py-1.5 { padding-top: 6px; padding-bottom: 6px; }
.py-10 { padding-top: 40px; padding-bottom: 40px; }
.py-12 { padding-top: 48px; padding-bottom: 48px; }
.py-16 { padding-top: 64px; padding-bottom: 64px; }
.py-2 { padding-top: 8px; padding-bottom: 8px; }
.py-2.5 { padding-top: 10px; padding-bottom: 10px; }
.py-3 { padding-top: 12px; padding-bottom: 12px; }
.py-3.5 { padding-top: 14px; padding-bottom: 14px; }
.py-6 { padding-top: 24px; padding-bottom: 24px; }
.py-8 { padding-top: 32px; padding-bottom: 32px; }
.pb-1 { padding-bottom: 4px; }
.pb-2.5 { padding-bottom: 10px; }
.pb-24 { padding-bottom: 96px; }
.pb-5 { padding-bottom: 20px; }
.pe-0 { padding-inline-end: 0px; }
.pe-11 { padding-inline-end: 44px; }
.pe-3 { padding-inline-end: 12px; }
.ps-3.5 { padding-inline-start: 14px; }
.ps-4 { padding-inline-start: 16px; }
.ps-8 { padding-inline-start: 32px; }
.pt-0.5 { padding-top: 2px; }
.pt-1 { padding-top: 4px; }
.pt-2.5 { padding-top: 10px; }
.pt-3 { padding-top: 12px; }
.pt-4 { padding-top: 16px; }
.pt-[12vh] { padding-top: 12vh; }
.text-left { text-align: left; }
.text-center { text-align: center; }
.text-start { text-align: start; }
.font-mono { font-family: JetBrains Mono, Fira Code, Consolas, monospace; }
.font-sans { font-family: Heebo, Inter, system-ui, -apple-system, sans-serif; }
.text-[10.5px] { font-size: 10.5px; }
.text-[10px] { font-size: 10px; }
.text-[11.5px] { font-size: 11.5px; }
.text-[11px] { font-size: 11px; }
.text-[12.5px] { font-size: 12.5px; }
.text-[12px] { font-size: 12px; }
.text-[13.5px] { font-size: 13.5px; }
.text-[13px] { font-size: 13px; }
.text-[14.5px] { font-size: 14.5px; }
.text-[14px] { font-size: 14px; }
.text-[15px] { font-size: 15px; }
.text-[16px] { font-size: 16px; }
.text-[18px] { font-size: 18px; }
.text-[20px] { font-size: 20px; }
.text-[22px] { font-size: 22px; }
.text-[24px] { font-size: 24px; }
.text-[9.5px] { font-size: 9.5px; }
.text-[9px] { font-size: 9px; }
.font-bold { font-weight: 700; }
.font-medium { font-weight: 500; }
.font-semibold { font-weight: 600; }
.uppercase { text-transform: uppercase; }
.tabular-nums { --tw-numeric-spacing: tabular-nums; font-variant-numeric: var(--tw-ordinal) var(--tw-slashed-zero) var(--tw-numeric-figure) var(--tw-numeric-spacing) var(--tw-numeric-fraction); }
.leading-none { line-height: 1; }
.leading-relaxed { line-height: 1.625; }
.leading-snug { line-height: 1.375; }
.leading-tight { line-height: 1.25; }
.tracking-normal { letter-spacing: 0em; }
.tracking-tight { letter-spacing: -0.025em; }
.tracking-wider { letter-spacing: 0.05em; }
.tracking-widest { letter-spacing: 0.1em; }
.text-[#0D0F12] { --tw-text-opacity: 1; color: rgb(13 15 18 / var(--tw-text-opacity, 1)); }
.text-[#5B9BD5] { --tw-text-opacity: 1; color: rgb(91 155 213 / var(--tw-text-opacity, 1)); }
.text-[#667282] { --tw-text-opacity: 1; color: rgb(102 114 130 / var(--tw-text-opacity, 1)); }
.text-[#7BB3E8] { --tw-text-opacity: 1; color: rgb(123 179 232 / var(--tw-text-opacity, 1)); }
.text-[#96A2B2] { --tw-text-opacity: 1; color: rgb(150 162 178 / var(--tw-text-opacity, 1)); }
.text-[#ECF0F6] { --tw-text-opacity: 1; color: rgb(236 240 246 / var(--tw-text-opacity, 1)); }
.text-rose-400 { --tw-text-opacity: 1; color: rgb(251 113 133 / var(--tw-text-opacity, 1)); }
.text-slate-200 { --tw-text-opacity: 1; color: rgb(226 232 240 / var(--tw-text-opacity, 1)); }
.text-slate-300 { --tw-text-opacity: 1; color: rgb(203 213 225 / var(--tw-text-opacity, 1)); }
.text-slate-400 { --tw-text-opacity: 1; color: rgb(148 163 184 / var(--tw-text-opacity, 1)); }
.text-slate-500 { --tw-text-opacity: 1; color: rgb(100 116 139 / var(--tw-text-opacity, 1)); }
.text-studio-accent { --tw-text-opacity: 1; color: rgb(var(--studio-accent) / var(--tw-text-opacity, 1)); }
.text-studio-accent/70 { color: rgb(var(--studio-accent) / 0.7); }
.text-studio-accentInk { --tw-text-opacity: 1; color: rgb(var(--studio-accent-ink) / var(--tw-text-opacity, 1)); }
.text-studio-amber { --tw-text-opacity: 1; color: rgb(245 158 11 / var(--tw-text-opacity, 1)); }
.text-studio-crimson { --tw-text-opacity: 1; color: rgb(239 68 68 / var(--tw-text-opacity, 1)); }
.text-studio-emerald { --tw-text-opacity: 1; color: rgb(16 185 129 / var(--tw-text-opacity, 1)); }
.text-studio-muted { --tw-text-opacity: 1; color: rgb(var(--studio-muted) / var(--tw-text-opacity, 1)); }
.text-studio-subtle { --tw-text-opacity: 1; color: rgb(var(--studio-subtle) / var(--tw-text-opacity, 1)); }
.text-studio-text { --tw-text-opacity: 1; color: rgb(var(--studio-text) / var(--tw-text-opacity, 1)); }
.text-studio-text/90 { color: rgb(var(--studio-text) / 0.9); }
.text-white { --tw-text-opacity: 1; color: rgb(255 255 255 / var(--tw-text-opacity, 1)); }
.antialiased { -webkit-font-smoothing: antialiased; -moz-osx-font-smoothing: grayscale; }
.accent-sky-400 { accent-color: #38bdf8; }
.opacity-100 { opacity: 1; }
.opacity-75 { opacity: 0.75; }
.opacity-90 { opacity: 0.9; }
.shadow-2xl { --tw-shadow: 0 25px 50px -12px rgb(0 0 0 / 0.25); --tw-shadow-colored: 0 25px 50px -12px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-[0_0_28px_rgba(56\2c 189\2c 248\2c 0.22)] { --tw-shadow: 0 0 28px rgba(56,189,248,0.22); --tw-shadow-colored: 0 0 28px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-[0_24px_64px_-16px_rgba(0\2c 0\2c 0\2c 0.85)] { --tw-shadow: 0 24px 64px -16px rgba(0,0,0,0.85); --tw-shadow-colored: 0 24px 64px -16px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-lg { --tw-shadow: 0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1); --tw-shadow-colored: 0 10px 15px -3px var(--tw-shadow-color), 0 4px 6px -4px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-sm { --tw-shadow: 0 1px 2px 0 rgb(0 0 0 / 0.05); --tw-shadow-colored: 0 1px 2px 0 var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-xl { --tw-shadow: 0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1); --tw-shadow-colored: 0 20px 25px -5px var(--tw-shadow-color), 0 8px 10px -6px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.outline-none { outline: 2px solid transparent; outline-offset: 2px; }
.ring-2 { --tw-ring-offset-shadow: var(--tw-ring-inset) 0 0 0 var(--tw-ring-offset-width) var(--tw-ring-offset-color); --tw-ring-shadow: var(--tw-ring-inset) 0 0 0 calc(2px + var(--tw-ring-offset-width)) var(--tw-ring-color); box-shadow: var(--tw-ring-offset-shadow), var(--tw-ring-shadow), var(--tw-shadow, 0 0 #0000); }
.ring-studio-emerald/35 { --tw-ring-color: rgb(16 185 129 / 0.35); }
.ring-studio-emerald/45 { --tw-ring-color: rgb(16 185 129 / 0.45); }
.filter { filter: var(--tw-blur) var(--tw-brightness) var(--tw-contrast) var(--tw-grayscale) var(--tw-hue-rotate) var(--tw-invert) var(--tw-saturate) var(--tw-sepia) var(--tw-drop-shadow); }
.backdrop-blur-md { --tw-backdrop-blur: blur(12px); -webkit-backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); }
.backdrop-blur-xl { --tw-backdrop-blur: blur(24px); -webkit-backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); }
.transition { transition-property: color, background-color, border-color, text-decoration-color, fill, stroke, opacity, box-shadow, transform, filter, backdrop-filter; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-all { transition-property: all; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-colors { transition-property: color, background-color, border-color, text-decoration-color, fill, stroke; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-opacity { transition-property: opacity; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-transform { transition-property: transform; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.duration-150 { transition-duration: 150ms; }
:root { /* Light Glass Studio Mode */ --studio-canvas: 243 247 252; --studio-panel: 255 255 255; --studio-surface: 237 242 250; --studio-elevated: 224 234 247; --studio-border: 205 218 235; --studio-border-strong: 174 195 222; --studio-text: 11 22 40; --studio-muted: 69 87 114; --studio-subtle: 102 121 149; --studio-accent: 2 132 199; --studio-accent-hover: 3 105 161; --studio-accent-ink: 255 255 255; --studio-grid-dot: rgba(11, 22, 40, 0.05); }
.dark { /* Default Dark Theme — R&A Studio Charcoal (#0D0F12 / #14171C) & Restrained Soft Blue (#5B9BD5 / #7BB3E8) */ --studio-canvas: 13 15 18; --studio-panel: 20 23 28; --studio-surface: 26 30 37; --studio-elevated: 34 39 48; --studio-border: 44 51 63; --studio-border-strong: 62 72 88; --studio-text: 236 240 246; --studio-muted: 150 162 178; --studio-subtle: 102 114 130; --studio-accent: 91 155 213; --studio-accent-hover: 123 179 232; --studio-accent-ink: 13 15 18; --studio-grid-dot: rgba(123, 179, 232, 0.045); }
.drag-region { -webkit-app-region: drag; }
.no-drag { -webkit-app-region: no-drag; }
.studio-ambient-bg { background-image: radial-gradient(640px circle at 15% 0%, rgb(var(--studio-accent) / 0.065), transparent 60%), radial-gradient(520px circle at 88% 95%, rgb(var(--studio-accent) / 0.045), transparent 60%), radial-gradient(var(--studio-grid-dot) 1px, transparent 1px); background-size: 100% 100%, 100% 100%, 22px 22px; }
.glass-panel { background: rgb(var(--studio-panel) / 0.78); backdrop-filter: blur(20px); -webkit-backdrop-filter: blur(20px); border: 1px solid rgba(255, 255, 255, 0.08); box-shadow: 0 12px 32px -12px rgba(0, 0, 0, 0.45); }
:root:not(.dark) .glass-panel { background: rgba(255, 255, 255, 0.78); border: 1px solid rgba(15, 23, 42, 0.08); box-shadow: 0 10px 28px -12px rgba(15, 23, 42, 0.14); }
.glass-card { background: rgba(255, 255, 255, 0.03); backdrop-filter: blur(16px); -webkit-backdrop-filter: blur(16px); border: 1px solid rgba(255, 255, 255, 0.08); }
:root:not(.dark) .glass-card { background: rgba(255, 255, 255, 0.86); border: 1px solid rgba(15, 23, 42, 0.09); }
.ltr-isolate { direction: ltr; unicode-bidi: isolate; }
.selection:bg-studio-accent/30 *::selection { background-color: rgb(var(--studio-accent) / 0.3); }
.selection:bg-studio-accent/30::selection { background-color: rgb(var(--studio-accent) / 0.3); }
.placeholder:text-[#667282]::placeholder { --tw-text-opacity: 1; color: rgb(102 114 130 / var(--tw-text-opacity, 1)); }
.placeholder:text-studio-subtle::placeholder { --tw-text-opacity: 1; color: rgb(var(--studio-subtle) / var(--tw-text-opacity, 1)); }
.focus-within:opacity-100:focus-within { opacity: 1; }
.hover:border-[#5B9BD5]/45:hover { border-color: rgb(91 155 213 / 0.45); }
.hover:border-studio-accent:hover { --tw-border-opacity: 1; border-color: rgb(var(--studio-accent) / var(--tw-border-opacity, 1)); }
.hover:border-studio-accent/40:hover { border-color: rgb(var(--studio-accent) / 0.4); }
.hover:border-studio-accent/50:hover { border-color: rgb(var(--studio-accent) / 0.5); }
.hover:border-studio-borderStrong:hover { --tw-border-opacity: 1; border-color: rgb(var(--studio-border-strong) / var(--tw-border-opacity, 1)); }
.hover:border-studio-crimson/40:hover { border-color: rgb(239 68 68 / 0.4); }
.hover:border-studio-crimson/50:hover { border-color: rgb(239 68 68 / 0.5); }
.hover:border-white/20:hover { border-color: rgb(255 255 255 / 0.2); }
.hover:border-white/[0.16]:hover { border-color: rgb(255 255 255 / 0.16); }
.hover:bg-[#1A1E25]:hover { --tw-bg-opacity: 1; background-color: rgb(26 30 37 / var(--tw-bg-opacity, 1)); }
.hover:bg-[#7BB3E8]:hover { --tw-bg-opacity: 1; background-color: rgb(123 179 232 / var(--tw-bg-opacity, 1)); }
.hover:bg-black/75:hover { background-color: rgb(0 0 0 / 0.75); }
.hover:bg-rose-500/20:hover { background-color: rgb(244 63 94 / 0.2); }
.hover:bg-rose-600:hover { --tw-bg-opacity: 1; background-color: rgb(225 29 72 / var(--tw-bg-opacity, 1)); }
.hover:bg-studio-accent/10:hover { background-color: rgb(var(--studio-accent) / 0.1); }
.hover:bg-studio-accent/15:hover { background-color: rgb(var(--studio-accent) / 0.15); }
.hover:bg-studio-accent/20:hover { background-color: rgb(var(--studio-accent) / 0.2); }
.hover:bg-studio-accent/25:hover { background-color: rgb(var(--studio-accent) / 0.25); }
.hover:bg-studio-accentHover:hover { --tw-bg-opacity: 1; background-color: rgb(var(--studio-accent-hover) / var(--tw-bg-opacity, 1)); }
.hover:bg-studio-amber/30:hover { background-color: rgb(245 158 11 / 0.3); }
.hover:bg-studio-crimson/15:hover { background-color: rgb(239 68 68 / 0.15); }
.hover:bg-studio-crimson/20:hover { background-color: rgb(239 68 68 / 0.2); }
.hover:bg-studio-crimson/30:hover { background-color: rgb(239 68 68 / 0.3); }
.hover:bg-studio-crimson/35:hover { background-color: rgb(239 68 68 / 0.35); }
.hover:bg-studio-crimson/80:hover { background-color: rgb(239 68 68 / 0.8); }
.hover:bg-studio-elevated:hover { --tw-bg-opacity: 1; background-color: rgb(var(--studio-elevated) / var(--tw-bg-opacity, 1)); }
.hover:bg-studio-emerald/30:hover { background-color: rgb(16 185 129 / 0.3); }
.hover:bg-studio-surface/50:hover { background-color: rgb(var(--studio-surface) / 0.5); }
.hover:bg-studio-surface/60:hover { background-color: rgb(var(--studio-surface) / 0.6); }
.hover:bg-white/10:hover { background-color: rgb(255 255 255 / 0.1); }
.hover:bg-white/[0.04]:hover { background-color: rgb(255 255 255 / 0.04); }
.hover:bg-white/[0.06]:hover { background-color: rgb(255 255 255 / 0.06); }
.hover:bg-white/[0.08]:hover { background-color: rgb(255 255 255 / 0.08); }
.hover:bg-white/[0.1]:hover { background-color: rgb(255 255 255 / 0.1); }
.hover:text-[#ECF0F6]:hover { --tw-text-opacity: 1; color: rgb(236 240 246 / var(--tw-text-opacity, 1)); }
.hover:text-rose-400:hover { --tw-text-opacity: 1; color: rgb(251 113 133 / var(--tw-text-opacity, 1)); }
.hover:text-studio-accent:hover { --tw-text-opacity: 1; color: rgb(var(--studio-accent) / var(--tw-text-opacity, 1)); }
.hover:text-studio-crimson:hover { --tw-text-opacity: 1; color: rgb(239 68 68 / var(--tw-text-opacity, 1)); }
.hover:text-studio-text:hover { --tw-text-opacity: 1; color: rgb(var(--studio-text) / var(--tw-text-opacity, 1)); }
.hover:text-white:hover { --tw-text-opacity: 1; color: rgb(255 255 255 / var(--tw-text-opacity, 1)); }
.focus:border-[#5B9BD5]:focus { --tw-border-opacity: 1; border-color: rgb(91 155 213 / var(--tw-border-opacity, 1)); }
.focus:border-studio-accent:focus { --tw-border-opacity: 1; border-color: rgb(var(--studio-accent) / var(--tw-border-opacity, 1)); }
.focus:border-studio-crimson:focus { --tw-border-opacity: 1; border-color: rgb(239 68 68 / var(--tw-border-opacity, 1)); }
.active:cursor-grabbing:active { cursor: grabbing; }
.disabled:cursor-not-allowed:disabled { cursor: not-allowed; }
.disabled:opacity-35:disabled { opacity: 0.35; }
.disabled:opacity-40:disabled { opacity: 0.4; }
.disabled:opacity-50:disabled { opacity: 0.5; }
.group:hover .group-hover:scale-[1.02] { --tw-scale-x: 1.02; --tw-scale-y: 1.02; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
@media (min-width: 640px) { .sm:col-span-2 { grid-column: span 2 / span 2; } .sm:inline { display: inline; } .sm:w-64 { width: 256px; } .sm:grid-cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); } .sm:grid-cols-3 { grid-template-columns: repeat(3, minmax(0, 1fr)); } .sm:grid-cols-4 { grid-template-columns: repeat(4, minmax(0, 1fr)); } .sm:flex-row { flex-direction: row; } .sm:items-center { align-items: center; } .sm:p-10 { padding: 40px; } .sm:opacity-0 { opacity: 0; } .group:hover .sm:group-hover:opacity-100 { opacity: 1; } }
@media (min-width: 768px) { .md:flex { display: flex; } .md:grid-cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); } .md:flex-row { flex-direction: row; } .md:items-center { align-items: center; } }
@media (min-width: 1024px) { .lg:grid-cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); } .lg:grid-cols-4 { grid-template-columns: repeat(4, minmax(0, 1fr)); } }
.rtl:-translate-x-5:where([dir="rtl"], [dir="rtl"] *) { --tw-translate-x: -20px; transform: translate(var(--tw-translate-x), var(--tw-translate-y)) rotate(var(--tw-rotate)) skewX(var(--tw-skew-x)) skewY(var(--tw-skew-y)) scaleX(var(--tw-scale-x)) scaleY(var(--tw-scale-y)); }
~~~~


## installer color values and surface recipes

|Role|Light|Dark|
|---|---|---|
| `canvas` | `#F5F8FC · rgb(245 248 252)` | `#090B0F · rgb(9 11 15)` |
| `panel` | `#FFFFFF · rgb(255 255 255)` | `#0E1218 · rgb(14 18 24)` |
| `surface` | `#EEF3F9 · rgb(238 243 249)` | `#141922 · rgb(20 25 34)` |
| `elevated` | `#E2EAF4 · rgb(226 234 244)` | `#1B222E · rgb(27 34 46)` |
| `border` | `#D6E0EC · rgb(214 224 236)` | `#222A38 · rgb(34 42 56)` |
| `border-strong` | `#B8C8DC · rgb(184 200 220)` | `#334055 · rgb(51 64 85)` |
| `text` | `#0F172A · rgb(15 23 42)` | `#F1F5F9 · rgb(241 245 249)` |
| `muted` | `#475569 · rgb(71 85 105)` | `#94A3B8 · rgb(148 163 184)` |
| `subtle` | `#64748B · rgb(100 116 139)` | `#64748B · rgb(100 116 139)` |
| `accent` | `#0284C7 · rgb(2 132 199)` | `#38BDF8 · rgb(56 189 248)` |
| `accent-hover` | `#0369A1 · rgb(3 105 161)` | `#7DD3FC · rgb(125 211 252)` |
| `accent-ink` | `#FFFFFF · rgb(255 255 255)` | `#080C12 · rgb(8 12 18)` |
| `grid-dot` | `rgba(15, 23, 42, 0.06)` | `rgba(56, 189, 248, 0.065)` |


~~~~text
@layer base {
  * {
    box-sizing: border-box;
  }

  ::-webkit-scrollbar {
    width: 6px;
    height: 6px;
  }

  ::-webkit-scrollbar-track {
    background: transparent;
  }

  ::-webkit-scrollbar-thumb {
    background: rgb(var(--studio-border-strong));
    border-radius: 3px;
  }
}

.drag-region {
  -webkit-app-region: drag;
}

.no-drag {
  -webkit-app-region: no-drag;
}

.studio-grid-bg {
  background-image: radial-gradient(var(--studio-grid-dot) 1px, transparent 1px);
  background-size: 20px 20px;
}
~~~~


### Resolved translucent theme paints

|Role and alpha|Light|Dark|
|---|---|---|

### installer declaration index

Use shared rules from the Studio index for identical declarations. Entries here are additions or replacements. Selectors are unescaped for lookup. Root-relative lengths use a 16 px root. Keep media conditions, pseudo states and rule order.


~~~~text
html, :host { line-height: 1.5; /* 1 */ -webkit-text-size-adjust: 100%; /* 2 */ -moz-tab-size: 4; /* 3 */ tab-size: 4; /* 3 */ font-family: Inter, system-ui, -apple-system, BlinkMacSystemFont, sans-serif; /* 4 */ font-feature-settings: normal; /* 5 */ font-variation-settings: normal; /* 6 */ -webkit-tap-highlight-color: transparent; /* 7 */ }
::-webkit-scrollbar-thumb { background: rgb(var(--studio-border-strong)); border-radius: 3px; }
.mr-auto { margin-right: auto; }
.w-20 { width: 80px; }
.items-end { align-items: flex-end; }
.gap-5 { gap: 20px; }
.border-[#5B9BD5]/45 { border-color: rgb(91 155 213 / 0.45); }
.border-amber-400/35 { border-color: rgb(251 191 36 / 0.35); }
.border-emerald-400/35 { border-color: rgb(52 211 153 / 0.35); }
.border-rose-400/35 { border-color: rgb(251 113 133 / 0.35); }
.border-t-transparent { border-top-color: transparent; }
.bg-[#080A0D] { --tw-bg-opacity: 1; background-color: rgb(8 10 13 / var(--tw-bg-opacity, 1)); }
.bg-[#1A1E25] { --tw-bg-opacity: 1; background-color: rgb(26 30 37 / var(--tw-bg-opacity, 1)); }
.bg-[#5B9BD5]/[0.09] { background-color: rgb(91 155 213 / 0.09); }
.bg-amber-400/15 { background-color: rgb(251 191 36 / 0.15); }
.bg-emerald-400 { --tw-bg-opacity: 1; background-color: rgb(52 211 153 / var(--tw-bg-opacity, 1)); }
.bg-emerald-500/15 { background-color: rgb(16 185 129 / 0.15); }
.bg-rose-500/15 { background-color: rgb(244 63 94 / 0.15); }
.from-[#5B9BD5] { --tw-gradient-from: #5B9BD5 var(--tw-gradient-from-position); --tw-gradient-to: rgb(91 155 213 / 0) var(--tw-gradient-to-position); --tw-gradient-stops: var(--tw-gradient-from), var(--tw-gradient-to); }
.to-[#7BB3E8] { --tw-gradient-to: #7BB3E8 var(--tw-gradient-to-position); }
.fill-current { fill: currentColor; }
.px-6 { padding-left: 24px; padding-right: 24px; }
.text-[15.5px] { font-size: 15.5px; }
.text-[21px] { font-size: 21px; }
.text-amber-300 { --tw-text-opacity: 1; color: rgb(252 211 77 / var(--tw-text-opacity, 1)); }
.text-amber-400 { --tw-text-opacity: 1; color: rgb(251 191 36 / var(--tw-text-opacity, 1)); }
.text-emerald-400 { --tw-text-opacity: 1; color: rgb(52 211 153 / var(--tw-text-opacity, 1)); }
:root { /* Light Studio Mode: Crisp Architectural White + Sky Blue */ --studio-canvas: 245 248 252; --studio-panel: 255 255 255; --studio-surface: 238 243 249; --studio-elevated: 226 234 244; --studio-border: 214 224 236; --studio-border-strong: 184 200 220; --studio-text: 15 23 42; --studio-muted: 71 85 105; --studio-subtle: 100 116 139; --studio-accent: 2 132 199; /* Sky 600 — WCAG high-contrast on light */ --studio-accent-hover: 3 105 161; --studio-accent-ink: 255 255 255; --studio-grid-dot: rgba(15, 23, 42, 0.06); }
.dark { /* Dark Studio Mode: Matte Obsidian Black + Light Sky Blue */ --studio-canvas: 9 11 15; --studio-panel: 14 18 24; --studio-surface: 20 25 34; --studio-elevated: 27 34 46; --studio-border: 34 42 56; --studio-border-strong: 51 64 85; --studio-text: 241 245 249; --studio-muted: 148 163 184; --studio-subtle: 100 116 139; --studio-accent: 56 189 248; /* Sky 400 — Crisp Light Blue on black */ --studio-accent-hover: 125 211 252; --studio-accent-ink: 8 12 18; --studio-grid-dot: rgba(56, 189, 248, 0.065); }
.studio-grid-bg { background-image: radial-gradient(var(--studio-grid-dot) 1px, transparent 1px); background-size: 20px 20px; }
.hover:bg-[#222730]:hover { --tw-bg-opacity: 1; background-color: rgb(34 39 48 / var(--tw-bg-opacity, 1)); }
.hover:bg-amber-400/25:hover { background-color: rgb(251 191 36 / 0.25); }
.disabled:opacity-30:disabled { opacity: 0.3; }
~~~~


## Token lookup by property

### Type and weight


~~~~text
.font-mono { font-family: JetBrains Mono, Fira Code, Consolas, monospace; }
.font-sans { font-family: Heebo, Inter, system-ui, -apple-system, sans-serif; }
.text-[10.5px] { font-size: 10.5px; }
.text-[10px] { font-size: 10px; }
.text-[11.5px] { font-size: 11.5px; }
.text-[11px] { font-size: 11px; }
.text-[12.5px] { font-size: 12.5px; }
.text-[12px] { font-size: 12px; }
.text-[13.5px] { font-size: 13.5px; }
.text-[13px] { font-size: 13px; }
.text-[14.5px] { font-size: 14.5px; }
.text-[14px] { font-size: 14px; }
.text-[15px] { font-size: 15px; }
.text-[16px] { font-size: 16px; }
.text-[18px] { font-size: 18px; }
.text-[20px] { font-size: 20px; }
.text-[22px] { font-size: 22px; }
.text-[24px] { font-size: 24px; }
.text-[9.5px] { font-size: 9.5px; }
.text-[9px] { font-size: 9px; }
.font-bold { font-weight: 700; }
.font-medium { font-weight: 500; }
.font-semibold { font-weight: 600; }
.leading-none { line-height: 1; }
.leading-relaxed { line-height: 1.625; }
.leading-snug { line-height: 1.375; }
.leading-tight { line-height: 1.25; }
.tracking-normal { letter-spacing: 0em; }
.tracking-tight { letter-spacing: -0.025em; }
.tracking-wider { letter-spacing: 0.05em; }
.tracking-widest { letter-spacing: 0.1em; }
.text-[15.5px] { font-size: 15.5px; }
.text-[21px] { font-size: 21px; }
~~~~


### Padding, margin and sibling spacing


~~~~text
.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; margin: -1px; overflow: hidden; clip: rect(0, 0, 0, 0); white-space: nowrap; border-width: 0; }
.-m-1 { margin: -4px; }
.mx-0.5 { margin-left: 2px; margin-right: 2px; }
.mx-auto { margin-left: auto; margin-right: auto; }
.-mt-9 { margin-top: -36px; }
.mb-0.5 { margin-bottom: 2px; }
.mb-1.5 { margin-bottom: 6px; }
.mb-2 { margin-bottom: 8px; }
.mb-4 { margin-bottom: 16px; }
.ml-4 { margin-left: 16px; }
.mt-0.5 { margin-top: 2px; }
.mt-1 { margin-top: 4px; }
.mt-1.5 { margin-top: 6px; }
.mt-2 { margin-top: 8px; }
.mt-3 { margin-top: 12px; }
.mt-5 { margin-top: 20px; }
.mt-auto { margin-top: auto; }
.space-y-0.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(2px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(2px * var(--tw-space-y-reverse)); }
.space-y-1 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(4px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(4px * var(--tw-space-y-reverse)); }
.space-y-1.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(6px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(6px * var(--tw-space-y-reverse)); }
.space-y-2 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(8px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(8px * var(--tw-space-y-reverse)); }
.space-y-2.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(10px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(10px * var(--tw-space-y-reverse)); }
.space-y-3 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(12px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(12px * var(--tw-space-y-reverse)); }
.space-y-3.5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(14px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(14px * var(--tw-space-y-reverse)); }
.space-y-4 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(16px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(16px * var(--tw-space-y-reverse)); }
.space-y-5 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(20px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(20px * var(--tw-space-y-reverse)); }
.space-y-6 > :not([hidden]) ~ :not([hidden]) { --tw-space-y-reverse: 0; margin-top: calc(24px * calc(1 - var(--tw-space-y-reverse))); margin-bottom: calc(24px * var(--tw-space-y-reverse)); }
.p-0.5 { padding: 2px; }
.p-1 { padding: 4px; }
.p-1.5 { padding: 6px; }
.p-12 { padding: 48px; }
.p-2 { padding: 8px; }
.p-2.5 { padding: 10px; }
.p-3 { padding: 12px; }
.p-3.5 { padding: 14px; }
.p-4 { padding: 16px; }
.p-5 { padding: 20px; }
.p-6 { padding: 24px; }
.p-7 { padding: 28px; }
.p-8 { padding: 32px; }
.px-0 { padding-left: 0px; padding-right: 0px; }
.px-1 { padding-left: 4px; padding-right: 4px; }
.px-1.5 { padding-left: 6px; padding-right: 6px; }
.px-2 { padding-left: 8px; padding-right: 8px; }
.px-2.5 { padding-left: 10px; padding-right: 10px; }
.px-3 { padding-left: 12px; padding-right: 12px; }
.px-3.5 { padding-left: 14px; padding-right: 14px; }
.px-4 { padding-left: 16px; padding-right: 16px; }
.px-5 { padding-left: 20px; padding-right: 20px; }
.py-0.5 { padding-top: 2px; padding-bottom: 2px; }
.py-1 { padding-top: 4px; padding-bottom: 4px; }
.py-1.5 { padding-top: 6px; padding-bottom: 6px; }
.py-10 { padding-top: 40px; padding-bottom: 40px; }
.py-12 { padding-top: 48px; padding-bottom: 48px; }
.py-16 { padding-top: 64px; padding-bottom: 64px; }
.py-2 { padding-top: 8px; padding-bottom: 8px; }
.py-2.5 { padding-top: 10px; padding-bottom: 10px; }
.py-3 { padding-top: 12px; padding-bottom: 12px; }
.py-3.5 { padding-top: 14px; padding-bottom: 14px; }
.py-6 { padding-top: 24px; padding-bottom: 24px; }
.py-8 { padding-top: 32px; padding-bottom: 32px; }
.pb-1 { padding-bottom: 4px; }
.pb-2.5 { padding-bottom: 10px; }
.pb-24 { padding-bottom: 96px; }
.pb-5 { padding-bottom: 20px; }
.pe-0 { padding-inline-end: 0px; }
.pe-11 { padding-inline-end: 44px; }
.pe-3 { padding-inline-end: 12px; }
.ps-3.5 { padding-inline-start: 14px; }
.ps-4 { padding-inline-start: 16px; }
.ps-8 { padding-inline-start: 32px; }
.pt-0.5 { padding-top: 2px; }
.pt-1 { padding-top: 4px; }
.pt-2.5 { padding-top: 10px; }
.pt-3 { padding-top: 12px; }
.pt-4 { padding-top: 16px; }
.pt-[12vh] { padding-top: 12vh; }
.mr-auto { margin-right: auto; }
.px-6 { padding-left: 24px; padding-right: 24px; }
~~~~


### Corner profiles


~~~~text
.rounded { border-radius: 4px; }
.rounded-2xl { border-radius: 16px; }
.rounded-[28px] { border-radius: 28px; }
.rounded-[2px] { border-radius: 2px; }
.rounded-full { border-radius: 9999px; }
.rounded-lg { border-radius: 8px; }
.rounded-md { border-radius: 6px; }
.rounded-sm { border-radius: 2px; }
.rounded-xl { border-radius: 12px; }
~~~~


### Shadows, filters and transitions


~~~~text
.animate-pulse { animation: pulse 2s cubic-bezier(0.4, 0, 0.6, 1) infinite; }
.animate-spin { animation: spin 1s linear infinite; }
.shadow-2xl { --tw-shadow: 0 25px 50px -12px rgb(0 0 0 / 0.25); --tw-shadow-colored: 0 25px 50px -12px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-[0_0_28px_rgba(56\2c 189\2c 248\2c 0.22)] { --tw-shadow: 0 0 28px rgba(56,189,248,0.22); --tw-shadow-colored: 0 0 28px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-[0_24px_64px_-16px_rgba(0\2c 0\2c 0\2c 0.85)] { --tw-shadow: 0 24px 64px -16px rgba(0,0,0,0.85); --tw-shadow-colored: 0 24px 64px -16px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-lg { --tw-shadow: 0 10px 15px -3px rgb(0 0 0 / 0.1), 0 4px 6px -4px rgb(0 0 0 / 0.1); --tw-shadow-colored: 0 10px 15px -3px var(--tw-shadow-color), 0 4px 6px -4px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-sm { --tw-shadow: 0 1px 2px 0 rgb(0 0 0 / 0.05); --tw-shadow-colored: 0 1px 2px 0 var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.shadow-xl { --tw-shadow: 0 20px 25px -5px rgb(0 0 0 / 0.1), 0 8px 10px -6px rgb(0 0 0 / 0.1); --tw-shadow-colored: 0 20px 25px -5px var(--tw-shadow-color), 0 8px 10px -6px var(--tw-shadow-color); box-shadow: var(--tw-ring-offset-shadow, 0 0 #0000), var(--tw-ring-shadow, 0 0 #0000), var(--tw-shadow); }
.backdrop-blur-md { --tw-backdrop-blur: blur(12px); -webkit-backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); }
.backdrop-blur-xl { --tw-backdrop-blur: blur(24px); -webkit-backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); backdrop-filter: var(--tw-backdrop-blur) var(--tw-backdrop-brightness) var(--tw-backdrop-contrast) var(--tw-backdrop-grayscale) var(--tw-backdrop-hue-rotate) var(--tw-backdrop-invert) var(--tw-backdrop-opacity) var(--tw-backdrop-saturate) var(--tw-backdrop-sepia); }
.transition { transition-property: color, background-color, border-color, text-decoration-color, fill, stroke, opacity, box-shadow, transform, filter, backdrop-filter; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-all { transition-property: all; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-colors { transition-property: color, background-color, border-color, text-decoration-color, fill, stroke; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-opacity { transition-property: opacity; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.transition-transform { transition-property: transform; transition-timing-function: cubic-bezier(0.4, 0, 0.2, 1); transition-duration: 150ms; }
.duration-150 { transition-duration: 150ms; }
~~~~


### Gradient stops and images


~~~~text
.bg-gradient-to-r { background-image: linear-gradient(to right, var(--tw-gradient-stops)); }
.from-[#0B1F3A] { --tw-gradient-from: #0B1F3A var(--tw-gradient-from-position); --tw-gradient-to: rgb(11 31 58 / 0) var(--tw-gradient-to-position); --tw-gradient-stops: var(--tw-gradient-from), var(--tw-gradient-to); }
.via-[#102A4C] { --tw-gradient-to: rgb(16 42 76 / 0) var(--tw-gradient-to-position); --tw-gradient-stops: var(--tw-gradient-from), #102A4C var(--tw-gradient-via-position), var(--tw-gradient-to); }
.to-[#081529] { --tw-gradient-to: #081529 var(--tw-gradient-to-position); }
.from-[#5B9BD5] { --tw-gradient-from: #5B9BD5 var(--tw-gradient-from-position); --tw-gradient-to: rgb(91 155 213 / 0) var(--tw-gradient-to-position); --tw-gradient-stops: var(--tw-gradient-from), var(--tw-gradient-to); }
.to-[#7BB3E8] { --tw-gradient-to: #7BB3E8 var(--tw-gradient-to-position); }
~~~~


### studio-ui literal colors



~~~~text
#0038B8  #060709  #07080A  #081529  #090B0E  #0B111A  #0B1F3A  #0D0F12  #102A4C  #10B981  #14171C  #1A1E25  #38BDF8  #3B82F6  #3C3B6E  #5B9BD5  #667282  #7BB3E8  #96A2B2  #B22234  #ECF0F6  #F59E0B  #FFFFFF  rgba(0,0,0,0.85)  rgba(123, 179, 232, 0.08)  rgba(123, 179, 232, 0.14)  rgba(123, 179, 232, 0.16)  rgba(123, 179, 232, 0.35)  rgba(16, 185, 129, 0.14)  rgba(16, 185, 129, 0.35)  rgba(16, 185, 129, 0.9)  rgba(245, 158, 11, 0.14)  rgba(245, 158, 11, 0.35)  rgba(255, 255, 255, 0.06)  rgba(255, 255, 255, 0.11)  rgba(56, 189, 248, 0.85)  rgba(56,189,248,0.22)  rgba(9, 11, 14, 0.92)  rgba(91, 155, 213, 0.14)  rgba(91, 155, 213, 0.35)
~~~~


Unresolved utility candidates in JSX. Check the corresponding declaration index before applying a style.

~~~~text
backdrop-blur-xs  bg-studio-accent/12
~~~~


### installer literal colors



~~~~text
#080A0D  #0D0F12  #14171C  #1A1E25  #222730  #5B9BD5  #667282  #7BB3E8  #96A2B2  #ECF0F6
~~~~


Unresolved utility candidates in JSX. Check the corresponding declaration index before applying a style.

~~~~text

~~~~


## Supplementary dynamic bindings

studio-ui/src/components/AuthGate.tsx

~~~~text
34 FlagIL: React.FC = () => ( <svg viewBox="0 0 24 16" className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true" > <rect width="24" height="16" fill="#FFFFFF" /> <rect y="2" width="24" height="2" fill="#0038B8" /> <rect y="12" width="24" height="2" fill="#0038B8" /> <polygon points="12,5.3 14.3,9.5 9.7,9.5" fill="none" stroke="#0038B8" strokeWidth="0.9" /> <polygon points="12,10.7 14.3,6.5 9.7,6.5" fill="none" stroke="#0038B8" strokeWidth="0.9" /> </svg> )
48 FlagUS: React.FC = () => ( <svg viewBox="0 0 24 16" className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true" > <rect width="24" height="16" fill="#B22234" /> <rect y="2" width="24" height="1.5" fill="#FFFFFF" /> <rect y="5" width="24" height="1.5" fill="#FFFFFF" /> <rect y="8" width="24" height="1.5" fill="#FFFFFF" /> <rect y="11" width="24" height="1.5" fill="#FFFFFF" /> <rect y="14" width="24" height="1.5" fill="#FFFFFF" /> <rect width="10" height="8.5" fill="#3C3B6E" /> </svg> )
~~~~


studio-ui/src/components/CommandSearchModal.tsx

~~~~text
64 items: SearchResultItem[] = [ // Quick Actions { id: "act-snapshot", label: t("saveSnapshot"), sublabel: t("navSync"), group: "ACTIONS", icon: <Archive className="w-4 h-4 text-studio-accent" />, onSelect: () => { onCreateSnapshot(); onNavigate("sync"); }, }, { id: "act-mic", label: `${t("trayMuteMic")} / ${t("trayUnmuteMic")}`, sublabel: t("navComms"), group: "ACTIONS", icon: <Mic className="w-4 h-4 text-studio-accent" />, onSelect: () => onToggleMic(), }, { id: "act-lang", label: `${t("languageLabel")} (HE / EN)`, sublabel: t("settingsGeneral"), group: "ACTIONS", icon: <Languages className="w-4 h-4 text-studio-accent" />, onSelect: () => onToggleLanguage(), }, { id: "act-theme", label: t("themeLabel"), sublabel: t("settingsGeneral"), group: "ACTIONS", icon: <SunMoon className="w-4 h-4 text-studio-accent" />, onSelect: () => onCycleTheme(), }, { id: "act-lock", label: t("signOutAndLock"), sublabel: t("settingsSecurity"), group: "ACTIONS", icon: <Lock className="w-4 h-4 text-studio-crimson" />, onSelect: () => onLockStudio(), }, // Settings Categories { id: "set-general", label: t("settingsGeneral"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-4 h-4 text-studio-muted" />, onSelect: () => onNavigate("settings", "general"), }, { id: "set-security", label: t("settingsSecurity"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-4 h-4 text-studio-muted" />, onSelect: () => onNavigate("settings", "security"), }, { id: "set-network", label: t("settingsNetwork"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-4 h-4 text-studio-muted" />, onSelect: () => onNavigate("settings", "network"), }, { id: "set-perf", label: t("settingsPerformance"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-4 h-4 text-studio-muted" />, onSelect: () => onNavigate("settings", "performance"), }, ]
~~~~


studio-ui/src/components/NavSidebar.tsx

~~~~text
43 studioItems: Array<{ id: NavCategory; label: string; icon: React.ReactNode; tour?: string }> = [ { id: "workspace", label: t("navWorkspace"), icon: <LayoutGrid className="w-4 h-4" /> }, { id: "sync", label: t("navSync"), icon: <FolderGit2 className="w-4 h-4" /> }, { id: "comms", label: t("navComms"), icon: <Headphones className="w-4 h-4" />, tour: "nav-comms" }, { id: "vault", label: t("navVault"), icon: <Code2 className="w-4 h-4" /> }, { id: "timeline", label: t("navTimeline"), icon: <History className="w-4 h-4" /> }, { id: "devtools", label: t("navDevTools"), icon: <Wrench className="w-4 h-4" /> }, ]
52 renderButton = (item: { id: NavCategory; label: string; icon: React.ReactNode; tour?: string }) => { const active = activeNav === item.id; return ( <button key={item.id} type="button" data-tour={item.tour} title={collapsed ? item.label : undefined} onClick={() => onSelectNav(item.id)} className={`relative w-full h-9 rounded-lg flex items-center transition-colors ${ collapsed ? "justify-center px-0" : "gap-2.5 px-3" } text-[13px] font-medium ${ active ? "text-studio-accent" : "text-studio-muted hover:text-studio-text" }`} > {active && ( <motion.div layoutId="active-nav-pill" transition={{ type: "spring", stiffness: 460, damping: 34 }} className="absolute inset-0 rounded-lg bg-studio-accent/12 border border-studio-accent/40 shadow-sm" /> )} <span className="relative z-10 shrink-0">{item.icon}</span> {!collapsed && <span className="relative z-10 truncate">{item.label}</span>} </button> ); }
~~~~


studio-ui/src/components/PeerPopoutToast.tsx

~~~~text
13 PeerPopoutToast: React.FC<PeerPopoutToastProps> = React.memo( ({ peer, onConnect, onDismiss }) => { const { dir, t } = useI18n(); return ( <AnimatePresence> {peer && ( <motion.div initial={{ opacity: 0, y: 18, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 12, scale: 0.96 }} transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }} className={`fixed bottom-4 z-40 w-[320px] rounded-xl bg-studio-panel border border-studio-accent/60 shadow-2xl p-3.5 space-y-3 ${ dir === "rtl" ? "left-4" : "right-4" }`} > <div className="flex items-start justify-between gap-2"> <div className="flex items-center gap-2.5 min-w-0"> <div className="w-9 h-9 rounded-lg bg-studio-accent/15 border border-studio-accent/40 flex items-center justify-center shrink-0"> <Radio className="w-4 h-4 text-studio-accent" /> </div> <div className="min-w-0"> <div className="font-mono text-[10px] uppercase tracking-wider text-studio-accent"> {t("peerOnlineTitle")} </div> <div className="text-[13px] font-semibold text-studio-text truncate"> {peer.displayName || peer.hostName} </div> <div className="font-mono text-[10px] text-studio-muted"> {peer.os} · {t("tailscaleOnline")} </div> </div> </div> <button type="button" onClick={onDismiss} aria-label={t("peerOnlineDismiss")} className="p-1 rounded hover:bg-studio-elevated text-studio-muted hover:text-studio-text" > <X className="w-3.5 h-3.5" /> </button> </div> <div className="flex items-center gap-2"> <button type="button" onClick={() => onConnect(peer)} className="flex-1 h-8 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] flex items-center justify-center gap-1.5 transition-colors" > <UserCheck className="w-3.5 h-3.5" /> <span>{t("peerOnlineConnect")}</span> </button> <button type="button" onClick={onDismiss} className="h-8 px-3 rounded-lg bg-studio-surface border border-studio-border text-[11.5px] text-studio-muted hover:text-studio-text transition-colors" > {t("peerOnlineDismiss")} </button> </div> </motion.div> )} </AnimatePresence> ); } )
~~~~


studio-ui/src/components/ScreenPickerModal.tsx

~~~~text
20 ScreenPickerModal: React.FC<ScreenPickerModalProps> = ({ open, sources, loading, onSelect, onClose, }) => { const { t } = useI18n(); return ( <AnimatePresence> {open && ( <motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.14 }} onClick={onClose} className="fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4" > <motion.div initial={{ opacity: 0, scale: 0.96, y: 8 }} animate={{ opacity: 1, scale: 1, y: 0 }} exit={{ opacity: 0, scale: 0.96, y: 8 }} transition={{ duration: 0.16 }} onClick={(e) => e.stopPropagation()} className="w-full max-w-2xl rounded-2xl bg-[#0B111A] border border-white/15 shadow-2xl overflow-hidden flex flex-col max-h-[80vh]" > <div className="px-5 py-3.5 border-b border-white/10 flex items-center justify-between"> <div className="flex items-center gap-2"> <Monitor className="w-4 h-4 text-studio-accent" /> <h3 className="text-[14.5px] font-semibold text-white"> {t("selectScreenTitle")} </h3> </div> <button type="button" onClick={onClose} className="p-1 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white transition-colors" > <X className="w-4 h-4" /> </button> </div> <div className="p-4 overflow-y-auto grid grid-cols-1 sm:grid-cols-2 gap-3"> {loading ? ( <div className="col-span-2 py-12 text-center text-[12.5px] text-slate-400"> {t("loadingScreens")} </div> ) : sources.length === 0 ? ( <div className="col-span-2 py-12 text-center text-[12.5px] text-slate-400"> {t("noScreensFound")} </div> ) : ( sources.map((src) => ( <button key={src.id} type="button" onClick={() => onSelect(src.id)} className="group rounded-xl bg-white/[0.03] hover:bg-studio-accent/10 border border-white/10 hover:border-studio-accent/50 p-2 text-start transition-all" > <div className="aspect-video w-full rounded-lg overflow-hidden bg-black border border-white/10"> <img src={src.thumbnailDataUrl} alt={src.name} className="w-full h-full object-cover group-hover:scale-[1.02] transition-transform" /> </div> <div className="mt-2 px-1 text-[12px] font-medium text-slate-200 truncate"> {src.name} </div> </button> )) )} </div> </motion.div> </motion.div> )} </AnimatePresence> ); }
~~~~


studio-ui/src/components/ScreenShareStage.tsx

~~~~text
12 ScreenShareStage: React.FC<ScreenShareStageProps> = ({ stream, peerLabel, isLocalPreview, onClose, }) => { const videoRef = useRef<HTMLVideoElement | null>(null); const [expanded, setExpanded] = useState(false); useEffect(() => { const video = videoRef.current; if (!video) return; video.srcObject = stream; if (stream) { // Local previews must never feed audio back into the call. video.muted = isLocalPreview; void video.play().catch(() => { // Playback can be deferred by Chromium until the next user gesture. }); } return () => { if (video.srcObject === stream) { video.pause(); video.srcObject = null; } }; }, [stream, isLocalPreview]); useEffect(() => { setExpanded(false); }, [stream]); return ( <AnimatePresence> {stream && ( <motion.div initial={{ opacity: 0, y: -12, height: 0 }} animate={{ opacity: 1, y: 0, height: expanded ? 480 : 280 }} exit={{ opacity: 0, y: -12, height: 0 }} transition={{ type: "spring", stiffness: 320, damping: 30 }} className="shrink-0 border-b border-studio-border bg-[#07080A] flex flex-col overflow-hidden" > <div className="h-9 px-3 border-b border-studio-border bg-studio-panel flex items-center justify-between"> <div className="flex items-center gap-2 font-mono text-[11px]"> <span className="w-2 h-2 rounded-full bg-studio-accent animate-pulse" /> <Monitor className="w-3.5 h-3.5 text-studio-muted" /> <span className="text-studio-text font-medium"> {isLocalPreview ? "YOUR SCREEN · PREVIEW" : `LIVE SCREEN · ${peerLabel}`} </span> <span className="text-studio-subtle">WEBRTC P2P</span> </div> <div className="flex items-center gap-1"> <button type="button" onClick={() => setExpanded((prev) => !prev)} aria-label="Toggle Stage Size" className="h-6 w-6 rounded hover:bg-studio-elevated text-studio-muted hover:text-studio-text flex items-center justify-center" > {expanded ? <Minimize2 className="w-3.5 h-3.5" /> : <Maximize2 className="w-3.5 h-3.5" />} </button> <button type="button" onClick={onClose} aria-label="Close Screen Stage" className="h-6 w-6 rounded hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson flex items-center justify-center" > <X className="w-3.5 h-3.5" /> </button> </div> </div> <div className="flex-1 min-h-0 flex items-center justify-center p-2 bg-[#060709]"> <video ref={videoRef} autoPlay playsInline muted={isLocalPreview} className="w-full h-full object-contain rounded border border-studio-border" /> </div> </motion.div> )} </AnimatePresence> ); }
~~~~


studio-ui/src/components/ToastContainer.tsx

~~~~text
18 ToastContainer: React.FC<ToastContainerProps> = React.memo(({ toasts, onDismiss }) => { const { dir } = useI18n(); return ( <div className={`fixed bottom-4 z-50 flex flex-col gap-2 pointer-events-none ${ dir === "rtl" ? "left-4" : "right-4" }`} > <AnimatePresence> {toasts.map((toast) => ( <motion.div key={toast.id} layout initial={{ opacity: 0, y: 14, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 8, scale: 0.96 }} transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }} className="pointer-events-auto w-[300px] rounded-xl glass-panel border border-studio-borderStrong p-3 shadow-2xl flex items-start justify-between gap-2.5" > <div className="flex items-start gap-2.5 min-w-0"> {toast.variant === "success" ? ( <CheckCircle2 className="w-4 h-4 text-studio-emerald shrink-0 mt-0.5" /> ) : toast.variant === "error" ? ( <AlertCircle className="w-4 h-4 text-studio-crimson shrink-0 mt-0.5" /> ) : ( <Info className="w-4 h-4 text-studio-accent shrink-0 mt-0.5" /> )} <div className="min-w-0"> <div className="text-[12.5px] font-medium text-studio-text leading-snug"> {toast.title} </div> {toast.detail && ( <div className="text-[11px] text-studio-muted truncate mt-0.5 ltr-isolate"> {toast.detail} </div> )} </div> </div> <button type="button" onClick={() => onDismiss(toast.id)} className="p-0.5 rounded hover:bg-white/10 text-studio-subtle hover:text-studio-text shrink-0" > <X className="w-3.5 h-3.5" /> </button> </motion.div> ))} </AnimatePresence> </div> ); })
~~~~


studio-ui/src/components/TopBar.tsx

~~~~text
93 items: SearchResultItem[] = [ { id: "act-snapshot", label: t("saveSnapshot"), sublabel: t("navSync"), group: "ACTION", icon: <Archive className="w-3.5 h-3.5 text-studio-accent" />, onSelect: () => { onCreateSnapshot(); onNavigate("sync"); }, }, { id: "act-mic", label: `${t("trayMuteMic")} / ${t("trayUnmuteMic")}`, sublabel: t("navComms"), group: "ACTION", icon: <Mic className="w-3.5 h-3.5 text-studio-accent" />, onSelect: onToggleMic, }, { id: "act-lang", label: `${t("languageLabel")} (HE / EN)`, sublabel: t("settingsGeneral"), group: "ACTION", icon: <Languages className="w-3.5 h-3.5 text-studio-accent" />, onSelect: onToggleLanguage, }, { id: "act-theme", label: t("themeLabel"), sublabel: t("settingsGeneral"), group: "ACTION", icon: <SunMoon className="w-3.5 h-3.5 text-studio-accent" />, onSelect: onCycleTheme, }, { id: "act-lock", label: t("signOutAndLock"), sublabel: t("settingsSecurity"), group: "ACTION", icon: <Lock className="w-3.5 h-3.5 text-studio-crimson" />, onSelect: onLockStudio, }, { id: "set-general", label: t("settingsGeneral"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />, onSelect: () => onNavigate("settings", "general"), }, { id: "set-security", label: t("settingsSecurity"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />, onSelect: () => onNavigate("settings", "security"), }, { id: "set-network", label: t("settingsNetwork"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />, onSelect: () => onNavigate("settings", "network"), }, { id: "set-perf", label: t("settingsPerformance"), sublabel: t("settingsTitle"), group: "SETTINGS", icon: <Settings className="w-3.5 h-3.5 text-studio-muted" />, onSelect: () => onNavigate("settings", "performance"), }, ]
~~~~


studio-ui/src/components/views/SettingsView.tsx

~~~~text
75 FlagIL: React.FC = () => ( <svg viewBox="0 0 24 16" className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true"> <rect width="24" height="16" fill="#FFFFFF" /> <rect y="2" width="24" height="2" fill="#0038B8" /> <rect y="12" width="24" height="2" fill="#0038B8" /> <polygon points="12,5.3 14.3,9.5 9.7,9.5" fill="none" stroke="#0038B8" strokeWidth="0.9" /> <polygon points="12,10.7 14.3,6.5 9.7,6.5" fill="none" stroke="#0038B8" strokeWidth="0.9" /> </svg> )
85 FlagUS: React.FC = () => ( <svg viewBox="0 0 24 16" className="w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true"> <rect width="24" height="16" fill="#B22234" /> <rect y="2" width="24" height="1.5" fill="#FFFFFF" /> <rect y="5" width="24" height="1.5" fill="#FFFFFF" /> <rect y="8" width="24" height="1.5" fill="#FFFFFF" /> <rect y="11" width="24" height="1.5" fill="#FFFFFF" /> <rect y="14" width="24" height="1.5" fill="#FFFFFF" /> <rect width="10" height="8.5" fill="#3C3B6E" /> </svg> )
187 tabs: Array<{ id: SettingsCategory; label: string; icon: React.ReactNode }> = [ { id: "general", label: t("settingsGeneral"), icon: <Globe className="w-4 h-4" /> }, { id: "notifications", label: t("settingsNotifications"), icon: <Bell className="w-4 h-4" /> }, { id: "security", label: t("settingsSecurity"), icon: <ShieldCheck className="w-4 h-4" /> }, { id: "network", label: t("settingsNetwork"), icon: <Radio className="w-4 h-4" /> }, { id: "performance", label: t("settingsPerformance"), icon: <Cpu className="w-4 h-4" /> }, { id: "about", label: t("settingsAbout"), icon: <Info className="w-4 h-4" /> }, ]
617 active = notifSettings.accentColor === opt.id
~~~~


installer/src/components/StepInstalling.tsx

~~~~text
12 StepInstalling: React.FC<StepInstallingProps> = ({ percent, stage, logs }) => { const [showDetails, setShowDetails] = useState(false); return ( <motion.div initial={{ opacity: 0, x: 18 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -18 }} transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }} className="h-full flex flex-col justify-center items-center gap-5" > <motion.div animate={{ scale: [1, 1.03, 1] }} transition={{ duration: 2.2, repeat: Infinity, ease: "easeInOut" }} className="p-1 rounded-2xl border border-[#5B9BD5]/35 bg-[#14171C]" > <img src={raLogo} alt="R&A Software Studio" className="w-16 h-16 rounded-xl object-cover" /> </motion.div> <div className="w-full max-w-md space-y-3"> <div className="flex items-end justify-between gap-2"> <div className="min-w-0"> <div className="text-[11px] font-medium text-[#7BB3E8]">Installing R&amp;A Software Studio</div> <h2 className="text-[15.5px] font-semibold text-[#ECF0F6] truncate mt-0.5">{stage}</h2> </div> <span className="font-mono text-[18px] font-bold text-[#ECF0F6] tabular-nums shrink-0"> {percent}% </span> </div> <div className="h-2.5 w-full rounded-full bg-[#14171C] border border-white/10 overflow-hidden"> <motion.div className="h-full rounded-full bg-gradient-to-r from-[#5B9BD5] to-[#7BB3E8]" initial={{ width: 0 }} animate={{ width: `${percent}%` }} transition={{ ease: [0.22, 1, 0.36, 1], duration: 0.28 }} /> </div> <div className="flex justify-center pt-1"> <button type="button" onClick={() => setShowDetails((prev) => !prev)} className="text-[11.5px] text-[#96A2B2] hover:text-[#ECF0F6] flex items-center gap-1 transition-colors" > <span>{showDetails ? "Hide Details" : "Show Details"}</span> {showDetails ? <ChevronUp className="w-3.5 h-3.5" /> : <ChevronDown className="w-3.5 h-3.5" />} </button> </div> <AnimatePresence> {showDetails && ( <motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: 112 }} exit={{ opacity: 0, height: 0 }} transition={{ duration: 0.2 }} className="rounded-xl bg-[#080A0D] border border-white/10 p-3 overflow-y-auto font-mono text-[10.5px] text-[#96A2B2] space-y-1" > {logs.slice(-24).map((line, idx) => ( <div key={`${idx}-${line.slice(0, 8)}`} className="truncate"> {line} </div> ))} </motion.div> )} </AnimatePresence> </div> </motion.div> ); }
~~~~


## Screen trees and motion parameters

| Area | Jump to a source entry |
|---|---|
| studio-ui | [main](#entry-1) · [notification-main](#entry-2) · [trayMain](#entry-3) · [ActiveCallFloatingBar](#entry-4) · [App](#entry-5) · [AuthGate](#entry-6) · [CallCameraVideo](#entry-7) · [CommandSearchModal](#entry-8) · [DesktopNotificationOverlay](#entry-9) · [NavSidebar](#entry-10) · [OnboardingTour](#entry-11) · [PeerPopoutToast](#entry-12) · [ScreenPickerModal](#entry-13) · [ScreenShareStage](#entry-14) · [ToastContainer](#entry-15) · [TopBar](#entry-16) · [TrayPopover](#entry-17) · [useI18n](#entry-18) · [CodeVaultView](#entry-19) · [DevUtilitiesView](#entry-20) · [DiagnosticsView](#entry-21) · [LiveSyncView](#entry-22) · [SettingsView](#entry-23) · [SnapshotsTimelineView](#entry-24) · [VoiceScreenView](#entry-25) · [WorkspaceView](#entry-26) |
| installer | [main](#entry-27) · [InstallerApp](#entry-28) · [StepComplete](#entry-29) · [StepInstalling](#entry-30) · [StepOptions](#entry-31) · [StepWelcome](#entry-32) |

Read each row as source line, nesting, conditional or repeat context, element, utilities and properties, then direct caption. Resolve named slots by component name. Sibling return branches are alternatives. Expressions retain state variables and translation keys. Repetition preserves source order.

<a id="entry-1"></a>

### main · studio-ui

studio-ui/src/main.tsx


~~~~text
   7 React.StrictMode
   8   App
~~~~


<a id="entry-2"></a>

### notification-main · studio-ui

studio-ui/src/notification-main.tsx


~~~~text
   7 React.StrictMode
   8   DesktopNotificationOverlay
~~~~


<a id="entry-3"></a>

### trayMain · studio-ui

studio-ui/src/trayMain.tsx


~~~~text
   7 React.StrictMode
   8   TrayPopover
~~~~


<a id="entry-4"></a>

### ActiveCallFloatingBar · studio-ui

studio-ui/src/components/ActiveCallFloatingBar.tsx


~~~~text
  66 AnimatePresence
  68 [visible] motion.div drag dragMomentum={false} dragElastic={0.04} initial={{ opacity: 0, y: 16, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 12, scale: 0.96 }} transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }} "fixed bottom-5 end-5 z-40 w-[328px] rounded-2xl bg-[#0B111A]/95 border border-white/15 shadow-2xl overflow-hidden select-none" → {/* Draggable Header */} {/* Participants & Quick Controls */}
  79   [visible] div "px-3.5 py-2 border-b border-white/10 bg-white/[0.03] flex items-center justify-between gap-2 cursor-grab active:cursor-grabbing"
  80     [visible] div "flex items-center gap-2 min-w-0"
  81       [visible] span "w-2 h-2 rounded-full bg-studio-emerald shrink-0"
  82       [visible] span "text-[12px] font-semibold text-white truncate" → {t("activeCallFloatingTitle")}
  87     [visible] div "flex items-center gap-2 shrink-0"
  88       [visible] span "font-mono text-[11px] text-studio-emerald tabular-nums ltr-isolate" → {formatDuration(callStartedAt, now)}
  91       [visible] GripHorizontal "w-3.5 h-3.5 text-slate-500"
  96   [visible] div "p-3 flex items-center justify-between gap-3" → {/* Compact Participant Avatars */} {/* Compact Action Controls */}
  98     [visible] div "flex items-center gap-2 min-w-0"
  99       [visible] div "relative shrink-0"
 101 [avatarDataUrl] img src={avatarDataUrl} alt={username} {`w-9 h-9 rounded-xl object-cover border transition-all ${ localSpeaking ? "border-studio-emerald ring-2 ring-studio-emerald/45" : "border-white/15" }`}
 111 [!avatarDataUrl] div dir="auto" {`w-9 h-9 rounded-xl bg-studio-surface text-studio-accent font-sans text-[12px] font-bold leading-none flex items-center justify-center border transition-all ${ localSpeaking ? "border-studio-emerald ring-2 ring-studio-emerald/45" : "border-white/15" }`} → {username.trim().slice(0, 2).toUpperCase()}
 125 [connectedPeer] div dir="auto" title={peerName} "w-9 h-9 rounded-xl bg-studio-accent/15 border border-studio-accent/35 text-studio-accent font-sans text-[12px] font-bold leading-none flex items-center justify-center shrink-0" → {peerName.trim().slice(0, 2).toUpperCase()}
 134       [visible] div "min-w-0"
 135         [visible] div "text-[12px] font-medium text-white truncate" → {peerName || username}
 138         [visible] div "text-[10.5px] text-slate-400 truncate"
 149     [visible] div "flex items-center gap-1.5 shrink-0"
 150       [visible] button type="button" title={micMuted ? t("unmuteMicAction") : t("muteMicAction")} {`w-8 h-8 rounded-lg border flex items-center justify-center transition-colors ${ micMuted ? "bg-studio-crimson/20 border-studio-crimson/50 text-studio-crimson" : "bg-white/[0.05] border-white/10 text-slate-200 hover:bg-white/10" }`}
 160 [micMuted] MicOff "w-3.5 h-3.5"
 160 [!micMuted] Mic "w-3.5 h-3.5"
 163       [visible] button type="button" title={deafened ? t("undeafenAction") : t("deafenAction")} {`w-8 h-8 rounded-lg border flex items-center justify-center transition-colors ${ deafened ? "bg-studio-crimson/20 border-studio-crimson/50 text-studio-crimson" : "bg-white/[0.05] border-white/10 text-slate-200 hover:bg-white/10" }`}
 174 [deafened] HeadphoneOff "w-3.5 h-3.5"
 176 [!deafened] Headphones "w-3.5 h-3.5"
 180       [visible] button type="button" title={t("returnToCall")} "w-8 h-8 rounded-lg bg-white/[0.05] border border-white/10 text-studio-accent hover:bg-studio-accent/15 flex items-center justify-center transition-colors"
 186         [visible] Maximize2 "w-3.5 h-3.5"
 189       [visible] button type="button" title={t("endVoiceCall")} "w-8 h-8 rounded-lg bg-studio-crimson/20 hover:bg-studio-crimson/35 border border-studio-crimson/50 text-studio-crimson flex items-center justify-center transition-colors"
 195         [visible] PhoneOff "w-3.5 h-3.5"
~~~~


<a id="entry-5"></a>

### App · studio-ui

studio-ui/src/components/App.tsx
Bindings

~~~~text
36 DEFAULT_NOTIF_SETTINGS: NotificationSettings = { position: "bottom-right", soundPreset: "cyber-chime", accentColor: "cyan", }
293 viewClass = (nav: NavCategory) => `absolute inset-0 w-full h-full ${activeNav === nav ? "z-10 pointer-events-auto" : "z-0 pointer-events-none"}`
~~~~



~~~~text
 276 div "w-screen h-screen bg-studio-canvas"
 281 AuthGate status={auth.status}
 297 div "w-screen h-screen bg-studio-canvas studio-ambient-bg text-studio-text flex flex-col overflow-hidden" → {/* Real-Only Tailscale Peer Action Banner */} {/* Fallback toast container only when running outside Electron */} {/* Draggable Floating Active Call Bar (Visible only outside Voice & Screen) */} {/* Action-Driven Interactive Onboarding */}
 298   TopBar engineOnline={studio.engineOnline} tailscaleConnected={studio.tailscaleConnected} cards={studio.cards} activities={studio.activities} → {/* Real-Only Tailscale Peer Action Banner */} {/* Fallback toast container only when running outside Electron */} {/* Draggable Floating Active Call Bar (Visible only outside Voice & Screen) */} {/* Action-Driven Interactive Onboarding */}
 312   div "flex-1 min-h-0 flex overflow-hidden" → {/* Persistent Mounted Views */}
 313     NavSidebar activeNav={activeNav} collapsed={sidebarCollapsed} username={username} avatarDataUrl={identity.avatarDataUrl} connectedPeer={studio.connectedPeer} → {/* Persistent Mounted Views */}
 325     main "flex-1 min-w-0 overflow-hidden relative"
 326       motion.div initial={false} animate={{ opacity: activeNav === "workspace" ? 1 : 0, y: activeNav === "workspace" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "workspace"} {viewClass("workspace")}
 333         WorkspaceView cards={studio.cards} messages={studio.chatMessages} username={username}
 344       motion.div initial={false} animate={{ opacity: activeNav === "sync" ? 1 : 0, y: activeNav === "sync" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "sync"} {viewClass("sync")}
 351         LiveSyncView watchedFolder={studio.watchedFolder} lastSnapshot={studio.lastSnapshot} activities={studio.activities}
 360       motion.div initial={false} animate={{ opacity: activeNav === "comms" ? 1 : 0, y: activeNav === "comms" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "comms"} {viewClass("comms")}
 367         VoiceScreenView active={activeNav === "comms"} camera={studio.rtc.camera} cameraAvailable={studio.rtc.cameraAvailable} username={username} avatarDataUrl={identity.avatarDataUrl} tailscaleConnected={studio.tailscaleConnected} peers={studio.peers} connectedPeer={studio.connectedPeer} peerStatus={studio.peerStatus} voiceActive={studio.rtc.voiceActive} callStartedAt={studio.rtc.callStartedAt} localSpeaking={studio.rtc.localSpeaking} micMuted={studio.rtc.micMuted} deafened={studio.rtc.deafened} isSharingScreen={studio.rtc.isSharingScreen} activeScreenStream={activeScreenStream} isLocalScreenPreview={isLocalScreenPreview}
 404       motion.div initial={false} animate={{ opacity: activeNav === "vault" ? 1 : 0, y: activeNav === "vault" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "vault"} {viewClass("vault")}
 411         CodeVaultView snippets={studio.vaultSnippets} username={username}
 419       motion.div initial={false} animate={{ opacity: activeNav === "timeline" ? 1 : 0, y: activeNav === "timeline" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "timeline"} {viewClass("timeline")}
 426         SnapshotsTimelineView watchedFolder={studio.watchedFolder} snapshots={studio.snapshotHistory}
 434       motion.div initial={false} animate={{ opacity: activeNav === "devtools" ? 1 : 0, y: activeNav === "devtools" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "devtools"} {viewClass("devtools")}
 441         DevUtilitiesView
 444       motion.div initial={false} animate={{ opacity: activeNav === "settings" ? 1 : 0, y: activeNav === "settings" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "settings"} {viewClass("settings")}
 451         SettingsView activeTab={settingsTab} themeMode={themeMode} notifSettings={notifSettings} identity={identity} selfIp={studio.selfPeer?.tailscaleIp} tailscaleConnected={studio.tailscaleConnected} pollIntervalMs={studio.pollIntervalMs} lowResourceMode={studio.lowResourceMode} showFloatingCallBar={showFloatingCallBar}
 480       motion.div initial={false} animate={{ opacity: activeNav === "diagnostics" ? 1 : 0, y: activeNav === "diagnostics" ? 0 : 6 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} aria-hidden={activeNav !== "diagnostics"} {viewClass("diagnostics")}
 487         DiagnosticsView active={activeNav === "diagnostics"} engineOnline={studio.engineOnline} tailscaleConnected={studio.tailscaleConnected} voiceActive={studio.rtc.voiceActive} selfIp={studio.selfPeer?.tailscaleIp} watchedFolder={studio.watchedFolder} logs={diagnosticLogs}
 505   PeerPopoutToast peer={studio.popoutPeer} → {/* Real-Only Tailscale Peer Action Banner */} {/* Fallback toast container only when running outside Electron */} {/* Draggable Floating Active Call Bar (Visible only outside Voice & Screen) */} {/* Action-Driven Interactive Onboarding */}
 517 [!window.studioBridge] ToastContainer toasts={browserFallbackToasts}
 524   ActiveCallFloatingBar visible={showFloatingCallBar && studio.rtc.voiceActive && activeNav !== "comms"} callStartedAt={studio.rtc.callStartedAt} username={username} avatarDataUrl={identity.avatarDataUrl} connectedPeer={studio.connectedPeer} localSpeaking={studio.rtc.localSpeaking} micMuted={studio.rtc.micMuted} deafened={studio.rtc.deafened} → {/* Real-Only Tailscale Peer Action Banner */} {/* Fallback toast container only when running outside Electron */} {/* Draggable Floating Active Call Bar (Visible only outside Voice & Screen) */} {/* Action-Driven Interactive Onboarding */}
 540   OnboardingTour open={tourOpen} progress={tourProgress} → {/* Real-Only Tailscale Peer Action Banner */} {/* Fallback toast container only when running outside Electron */} {/* Draggable Floating Active Call Bar (Visible only outside Voice & Screen) */} {/* Action-Driven Interactive Onboarding */}
 552 I18nProvider
 553   StudioShell
~~~~


<a id="entry-6"></a>

### AuthGate · studio-ui

studio-ui/src/components/AuthGate.tsx


~~~~text
  35 svg viewBox="0 0 24 16" "w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true"
  40   rect width="24" height="16" fill="#FFFFFF"
  41   rect y="2" width="24" height="2" fill="#0038B8"
  42   rect y="12" width="24" height="2" fill="#0038B8"
  43   polygon points="12,5.3 14.3,9.5 9.7,9.5" fill="none" stroke="#0038B8" strokeWidth="0.9"
  44   polygon points="12,10.7 14.3,6.5 9.7,6.5" fill="none" stroke="#0038B8" strokeWidth="0.9"
  49 svg viewBox="0 0 24 16" "w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true"
  54   rect width="24" height="16" fill="#B22234"
  55   rect y="2" width="24" height="1.5" fill="#FFFFFF"
  56   rect y="5" width="24" height="1.5" fill="#FFFFFF"
  57   rect y="8" width="24" height="1.5" fill="#FFFFFF"
  58   rect y="11" width="24" height="1.5" fill="#FFFFFF"
  59   rect y="14" width="24" height="1.5" fill="#FFFFFF"
  60   rect width="10" height="8.5" fill="#3C3B6E"
  65 FlagIL
  66 FlagUS
 140 div dir="ltr" "relative w-screen h-screen bg-[#0D0F12] text-studio-text grid grid-cols-1 md:grid-cols-2 overflow-hidden select-none" → {/* Invisible Full-Width Window Drag Bar + Frameless Window Controls */}
 145   div "drag-region absolute inset-x-0 top-0 h-11 z-30 flex items-center justify-end px-3 pointer-events-auto"
 147 [window.studioBridge] div "no-drag flex items-center gap-1 rounded-lg bg-[#0D0F12]/60 backdrop-blur-md border border-white/[0.06] p-0.5"
 148   [window.studioBridge] button type="button" aria-label="Minimize" "w-7 h-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-white flex items-center justify-center transition-colors"
 154     [window.studioBridge] Minus "w-3.5 h-3.5"
 156   [window.studioBridge] button type="button" aria-label="Maximize" "w-7 h-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-white flex items-center justify-center transition-colors"
 162     [window.studioBridge] Square "w-3 h-3"
 164   [window.studioBridge] button type="button" aria-label="Close" "w-7 h-7 rounded-md hover:bg-rose-500/20 text-studio-muted hover:text-rose-400 flex items-center justify-center transition-colors"
 170     [window.studioBridge] X "w-3.5 h-3.5"
 179   section "relative h-full bg-[#0D0F12] flex flex-col justify-between p-7 sm:p-10 border-r border-white/[0.07]" → {/* Top Brand Header */} {/* Center Local Auth Form */} {/* Bottom-Left Glass Language Select Menu (Opens Upward) */}
 181     div "relative z-40 flex items-center gap-3 pt-1"
 182       img src={raLogo} alt="R&A Software Studio" "w-9 h-9 rounded-xl object-contain shrink-0"
 187       div "flex items-center gap-2.5"
 188         span "text-[14px] font-semibold tracking-tight text-[#ECF0F6]" → R&amp;A Software Studio
 191         span "font-mono text-[9.5px] font-semibold tracking-widest uppercase px-2 py-0.5 rounded-md bg-[#5B9BD5]/12 border border-[#5B9BD5]/30 text-[#7BB3E8]" → 1.0.0-alpha.3
 198     div "flex-1 flex items-center justify-center py-6"
 199       motion.form dir={isRtl ? "rtl" : "ltr"} initial={{ opacity: 0, y: 10 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.22, ease: [0.22, 1, 0.36, 1] }} "w-full max-w-[380px] space-y-5"
 207         div "space-y-1.5"
 208           h1 "text-[24px] font-bold text-[#ECF0F6] tracking-tight leading-tight" → {isReturning ? t("authWelcomeBack") : t("authCreateTitle")}
 211           p "text-[13px] text-[#96A2B2] leading-relaxed" → {isReturning ? t("authWelcomeSub") : t("authCreateSub")}
 216         div "space-y-4" → {/* Password Field with Show/Hide Toggle */} {/* Keep Signed In Checkbox */}
 218 [isReturning] div "p-3.5 rounded-xl bg-[#14171C] border border-white/[0.08] flex items-center gap-3"
 219   [isReturning] div "w-10 h-10 rounded-xl bg-[#5B9BD5]/15 border border-[#5B9BD5]/35 text-[#7BB3E8] font-sans text-[13px] font-bold flex items-center justify-center shrink-0" → {(status.savedUsername || "RA").trim().slice(0, 2).toUpperCase()}
 222   [isReturning] div "min-w-0"
 223     [isReturning] div "text-[14px] font-semibold text-[#ECF0F6] truncate" → {status.savedUsername}
 226     [isReturning] div "text-[11px] text-[#96A2B2] flex items-center gap-1.5 mt-0.5"
 227       [isReturning] ShieldCheck "w-3.5 h-3.5 text-[#5B9BD5] shrink-0"
 228       [isReturning] span "truncate" → {t("signedInAs")}
 233 [!isReturning] div "space-y-1.5"
 234   [!isReturning] label "block text-[12px] font-medium text-[#ECF0F6]" → {t("usernameLabel")}
 237   [!isReturning] input type="text" autoFocus maxLength={24} value={username} placeholder={t("usernamePlaceholder")} "w-full h-11 px-3.5 rounded-xl bg-[#14171C] border border-white/[0.1] text-[13.5px] text-[#ECF0F6] placeholder:text-[#667282] outline-none focus:border-[#5B9BD5] transition-colors"
 250           div "space-y-1.5"
 251             label htmlFor="studio-password" "block text-[12px] font-medium text-[#ECF0F6]" → {t("passwordLabel")}
 254             div "relative"
 255               input type={showPassword ? "text" : "password"} autoFocus={isReturning} value={password} id="studio-password" autoComplete={isReturning ? "current-password" : "new-password"} placeholder={isReturning ? t("passwordLabel") : t("passwordTooShort")} "w-full h-11 ps-3.5 pe-11 rounded-xl bg-[#14171C] border border-white/[0.1] text-[13.5px] text-[#ECF0F6] placeholder:text-[#667282] outline-none focus:border-[#5B9BD5] transition-colors"
 265               button type="button" aria-label={showPassword ? t("hidePasswordLabel") : t("showPasswordLabel")} "absolute inset-y-0 end-0 w-10 flex items-center justify-center text-[#667282] hover:text-[#ECF0F6] transition-colors"
 271 [showPassword] EyeOff "w-4 h-4"
 271 [!showPassword] Eye "w-4 h-4"
 277           button type="button" "w-full p-3 rounded-xl bg-[#14171C]/80 border border-white/[0.08] hover:border-white/[0.16] flex items-center gap-3 text-start transition-colors"
 282             div {`w-4 h-4 rounded border flex items-center justify-center shrink-0 transition-colors ${ keepSignedIn ? "bg-[#5B9BD5] border-[#5B9BD5] text-[#0D0F12]" : "bg-[#0D0F12] border-white/25" }`}
 289 [keepSignedIn] Check "w-3 h-3 stroke-[3]"
 291             div "min-w-0"
 292               div "text-[12.5px] font-medium text-[#ECF0F6]" → {t("keepSignedIn")}
 293               div "text-[11px] text-[#667282] truncate mt-0.5" → {t("keepSignedInHint")}
 300 [error] div "p-3 rounded-xl bg-rose-500/10 border border-rose-500/35 text-[12px] text-rose-400" → {error}
 305           div "space-y-2.5 pt-1"
 306             button type="submit" disabled={submitting} "w-full h-11 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13.5px] flex items-center justify-center gap-2 transition-colors disabled:opacity-50"
 311               Lock "w-4 h-4"
 312               span  → {isReturning ? t("unlockStudio") : t("createAndEnter")}
 315             button type="button" "w-full h-10 rounded-xl bg-[#14171C] hover:bg-[#1A1E25] border border-white/[0.09] text-[12.5px] font-medium text-[#96A2B2] hover:text-[#ECF0F6] flex items-center justify-center gap-2 transition-colors"
 320               Upload "w-3.5 h-3.5"
 321               span  → {t("importExisting")}
 329     div "relative w-fit z-40"
 330       AnimatePresence
 332 [langMenuOpen] motion.div initial={{ opacity: 0, y: 6, scale: 0.97 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 6, scale: 0.97 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} "absolute bottom-full left-0 mb-2 w-44 rounded-xl bg-[#14171C]/95 backdrop-blur-xl border border-white/[0.12] p-1.5 shadow-2xl space-y-1"
 342 [LANGUAGE_OPTIONS.map] button key={opt.value} type="button" {`w-full px-3 py-2 rounded-lg flex items-center justify-between text-[12.5px] transition-colors ${ active ? "bg-[#5B9BD5]/15 text-[#7BB3E8] font-semibold" : "text-[#ECF0F6] hover:bg-white/[0.06]" }`}
 355   [LANGUAGE_OPTIONS.map] span "flex items-center gap-2.5" → {opt.flag}
 357     [LANGUAGE_OPTIONS.map] span  → {opt.label}
 359 [active] Check "w-3.5 h-3.5 text-[#7BB3E8]"
 367       button type="button" "h-9 px-3.5 rounded-xl bg-[#14171C]/90 hover:bg-[#1A1E25] border border-white/[0.1] hover:border-[#5B9BD5]/45 flex items-center gap-2.5 text-[12.5px] font-medium text-[#ECF0F6] transition-colors shadow-lg" → {selectedLang.flag}
 373         span  → {selectedLang.label}
 374         ChevronUp {`w-3.5 h-3.5 text-[#96A2B2] transition-transform duration-150 ${ langMenuOpen ? "rotate-180" : "" }`} → {selectedLang.flag}
 386   section "hidden md:flex relative h-full bg-[#090B0E] flex-col items-center justify-center p-12 overflow-hidden" → {/* Precision Dot-Matrix Texture */} {/* Restrained Architectural Soft-Blue Depth Wash */} {/* Subtle Edge Vignette */} {/* Center Brand Showcase Pedestal */}
 388     div aria-hidden="true" "absolute inset-0 opacity-75" style={{ backgroundImage: "radial-gradient(rgba(123, 179, 232, 0.16) 1px, transparent 1px), radial-gradient(rgba(255, 255, 255, 0.06) 1px, transparent 1px)", backgroundSize: "18px 18px, 36px 36px", backgroundPosition: "0 0, 9px 9px", }} → {/* Precision Dot-Matrix Texture */} {/* Restrained Architectural Soft-Blue Depth Wash */} {/* Subtle Edge Vignette */} {/* Center Brand Showcase Pedestal */}
 400     div aria-hidden="true" "absolute inset-0" style={{ background: "radial-gradient(520px circle at 50% 45%, rgba(91, 155, 213, 0.14), transparent 68%), radial-gradient(380px circle at 80% 85%, rgba(123, 179, 232, 0.08), transparent 70%)", }} → {/* Precision Dot-Matrix Texture */} {/* Restrained Architectural Soft-Blue Depth Wash */} {/* Subtle Edge Vignette */} {/* Center Brand Showcase Pedestal */}
 410     div aria-hidden="true" "absolute inset-0 pointer-events-none" style={{ boxShadow: "inset 0 0 120px rgba(9, 11, 14, 0.92)", }} → {/* Precision Dot-Matrix Texture */} {/* Restrained Architectural Soft-Blue Depth Wash */} {/* Subtle Edge Vignette */} {/* Center Brand Showcase Pedestal */}
 419     motion.div dir={isRtl ? "rtl" : "ltr"} initial={{ opacity: 0, scale: 0.95 }} animate={{ opacity: 1, scale: 1 }} transition={{ duration: 0.3, ease: [0.22, 1, 0.36, 1] }} "relative z-10 flex flex-col items-center text-center max-w-sm space-y-6"
 426       div "p-4 rounded-[28px] bg-[#14171C]/70 backdrop-blur-xl border border-white/[0.1] shadow-[0_24px_64px_-16px_rgba(0,0,0,0.85)]"
 427         img src={raLogo} alt="R&A Software Studio" "w-28 h-28 rounded-2xl object-contain"
 434       div "space-y-2.5"
 435         h2 "text-[22px] font-bold tracking-tight text-[#ECF0F6]" → R&amp;A Software Studio
 438         p "text-[13.5px] text-[#96A2B2] leading-relaxed" → {t("authShowcaseTagline")}
 443       div "px-3.5 py-1.5 rounded-full bg-[#14171C]/80 border border-white/[0.08] text-[11px] font-medium text-[#7BB3E8]" → {t("authShowcaseFoot")}
~~~~


<a id="entry-7"></a>

### CallCameraVideo · studio-ui

studio-ui/src/components/CallCameraVideo.tsx


~~~~text
  34 figure "min-w-0 overflow-hidden rounded-xl border border-white/10 bg-black"
  35   video autoPlay muted playsInline aria-label={label} {`aspect-video w-full object-contain ${local ? "-scale-x-100" : ""}`}
  43   figcaption "px-3 py-2 text-[12px] text-studio-muted" → {label}
~~~~


<a id="entry-8"></a>

### CommandSearchModal · studio-ui

studio-ui/src/components/CommandSearchModal.tsx


~~~~text
  71 Archive "w-4 h-4 text-studio-accent"
  82 Mic "w-4 h-4 text-studio-accent"
  90 Languages "w-4 h-4 text-studio-accent"
  98 SunMoon "w-4 h-4 text-studio-accent"
 106 Lock "w-4 h-4 text-studio-crimson"
 115 Settings "w-4 h-4 text-studio-muted"
 123 Settings "w-4 h-4 text-studio-muted"
 131 Settings "w-4 h-4 text-studio-muted"
 139 Settings "w-4 h-4 text-studio-muted"
 153 [card.kind === "code"] FileCode2 "w-4 h-4 text-studio-accent"
 155 [!card.kind === "code"] StickyNote "w-4 h-4 text-studio-muted"
 171 LayoutGrid "w-4 h-4 text-studio-emerald"
 228 AnimatePresence
 230 [open] motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.14 }} "fixed inset-0 z-50 bg-black/55 backdrop-blur-xs flex items-start justify-center pt-[12vh] px-4"
 238   [open] motion.div initial={{ opacity: 0, y: -10, scale: 0.98 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: -8, scale: 0.98 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} "w-full max-w-xl rounded-xl bg-studio-panel border border-studio-borderStrong shadow-2xl overflow-hidden"
 246     [open] div "h-12 px-3.5 border-b border-studio-border flex items-center gap-2.5"
 247       [open] Search "w-4 h-4 text-studio-accent shrink-0"
 248       [open] input type="text" autoFocus value={query} placeholder={t("searchPlaceholder")} "flex-1 bg-transparent text-[13px] text-studio-text placeholder:text-studio-subtle outline-none"
 256       [open] kbd "font-mono text-[10px] px-1.5 py-0.5 rounded bg-studio-surface border border-studio-border text-studio-subtle" → ESC
 261     [open] div "max-h-[340px] overflow-y-auto p-2 space-y-1"
 263 [filtered.length === 0] div "py-8 text-center text-[12px] font-mono text-studio-subtle" → {t("searchNoResults")}
 268 [!filtered.length === 0 & filtered.map] button key={item.id} type="button" {`w-full px-3 py-2.5 rounded-lg flex items-center justify-between gap-3 text-start transition-colors ${ idx === activeIndex ? "bg-studio-surface border border-studio-accent/50" : "border border-transparent hover:bg-studio-surface/60" }`}
 282   [!filtered.length === 0 & filtered.map] div "flex items-center gap-2.5 min-w-0"
 283     [!filtered.length === 0 & filtered.map] span "shrink-0" → {item.icon}
 284     [!filtered.length === 0 & filtered.map] div "min-w-0"
 285       [!filtered.length === 0 & filtered.map] div "text-[12.5px] font-medium text-studio-text truncate" → {item.label}
 288       [!filtered.length === 0 & filtered.map] div "font-mono text-[10px] text-studio-muted truncate" → {item.sublabel}
 293   [!filtered.length === 0 & filtered.map] span "font-mono text-[9.5px] px-1.5 py-0.5 rounded bg-studio-canvas border border-studio-border text-studio-subtle shrink-0" → {item.group}
~~~~


<a id="entry-9"></a>

### DesktopNotificationOverlay · studio-ui

studio-ui/src/components/DesktopNotificationOverlay.tsx
Bindings

~~~~text
8 ACCENT_MAP: Record<NotificationAccent, { bar: string; badgeBg: string; badgeBorder: string }> = { cyan: { bar: "#5B9BD5", badgeBg: "rgba(91, 155, 213, 0.14)", badgeBorder: "rgba(91, 155, 213, 0.35)", }, electric: { bar: "#7BB3E8", badgeBg: "rgba(123, 179, 232, 0.14)", badgeBorder: "rgba(123, 179, 232, 0.35)", }, emerald: { bar: "#10B981", badgeBg: "rgba(16, 185, 129, 0.14)", badgeBorder: "rgba(16, 185, 129, 0.35)", }, amber: { bar: "#F59E0B", badgeBg: "rgba(245, 158, 11, 0.14)", badgeBorder: "rgba(245, 158, 11, 0.35)", }, }
61 latestPos = items[items.length - 1]?.position ?? "bottom-right"
62 isTop = latestPos === "top-left" || latestPos === "top-right"
74 isLeft = item.position === "bottom-left" || item.position === "top-left"
~~~~



~~~~text
  65 div {`w-screen h-screen bg-transparent p-2.5 flex flex-col gap-2 overflow-hidden ${ isTop ? "justify-start" : "justify-end" }`}
  70   AnimatePresence mode="popLayout" initial={false}
  78 [items.map] motion.div key={item.id} layout dir={isRtl ? "rtl" : "ltr"} initial={{ opacity: 0, x: isLeft ? -42 : 42, scale: 0.94 }} animate={{ opacity: 1, x: 0, scale: 1 }} exit={{ opacity: 0, x: isLeft ? -36 : 36, scale: 0.94 }} transition={{ duration: 0.26, ease: [0.22, 1, 0.36, 1] }} style={{ backgroundColor: "#0D0F12", border: "1px solid rgba(255, 255, 255, 0.11)", willChange: "transform, opacity", }} "relative w-full rounded-xl overflow-hidden text-white" → {/* Solid Accent Edge */} {/* Smooth GPU Linear Countdown Bar */}
  94   [items.map] div style={{ backgroundColor: palette.bar }} "absolute inset-y-0 start-0 w-1" → {/* Solid Accent Edge */} {/* Smooth GPU Linear Countdown Bar */}
  99   [items.map] div "p-3.5 ps-4 flex items-start gap-3" → {/* Official R&A Software Studio Logo */}
 101     [items.map] motion.div initial={{ scale: 0.86, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ duration: 0.22, delay: 0.05 }} style={{ backgroundColor: palette.badgeBg, border: `1px solid ${palette.badgeBorder}`, }} "w-11 h-11 rounded-xl p-1 flex items-center justify-center shrink-0"
 111       [items.map] img src={raLogo} alt="R&A Studio" "w-full h-full rounded-lg object-cover"
 118     [items.map] div "min-w-0 flex-1 pt-0.5"
 119       [items.map] div "flex items-center justify-between gap-2"
 120         [items.map] span style={{ color: palette.bar }} "font-mono text-[10px] font-semibold tracking-wider uppercase ltr-isolate" → R&amp;A SOFTWARE STUDIO
 126         [items.map] button type="button" "p-1 -m-1 rounded-md hover:bg-white/10 text-slate-400 hover:text-white transition-colors" aria-label="Dismiss"
 132           [items.map] X "w-3.5 h-3.5"
 136       [items.map] p dir={isRtl ? "rtl" : "ltr"} "text-[13.5px] font-semibold text-white leading-snug mt-1 text-start" → {item.title}
 143 [item.detail] p dir={isRtl ? "rtl" : "ltr"} "text-[12px] text-slate-300 mt-0.5 leading-relaxed text-start" → {isRtl ? `${item.detail}‏` : item.detail}
 154   [items.map] motion.div initial={{ scaleX: 1 }} animate={{ scaleX: 0 }} transition={{ duration: durationSec, ease: "linear" }} style={{ backgroundColor: palette.bar, transformOrigin: isRtl ? "right" : "left" }} "h-[2px] w-full opacity-90" → {/* Solid Accent Edge */} {/* Smooth GPU Linear Countdown Bar */}
~~~~


<a id="entry-10"></a>

### NavSidebar · studio-ui

studio-ui/src/components/NavSidebar.tsx


~~~~text
  44 LayoutGrid "w-4 h-4"
  45 FolderGit2 "w-4 h-4"
  46 Headphones "w-4 h-4"
  47 Code2 "w-4 h-4"
  48 History "w-4 h-4"
  49 Wrench "w-4 h-4"
  55 button key={item.id} type="button" data-tour={item.tour} title={collapsed ? item.label : undefined} {`relative w-full h-9 rounded-lg flex items-center transition-colors ${ collapsed ? "justify-center px-0" : "gap-2.5 px-3" } text-[13px] font-medium ${ active ? "text-studio-accent" : "text-studio-muted hover:text-studio-text" }`}
  68 [active] motion.div layoutId="active-nav-pill" transition={{ type: "spring", stiffness: 460, damping: 34 }} "absolute inset-0 rounded-lg bg-studio-accent/12 border border-studio-accent/40 shadow-sm"
  74   span "relative z-10 shrink-0" → {item.icon}
  75 [!collapsed] span "relative z-10 truncate" → {item.label}
  81 motion.aside data-tour="sidebar" animate={{ width: collapsed ? 68 : 232 }} transition={{ type: "spring", stiffness: 420, damping: 34 }} "shrink-0 glass-panel border-y-0 border-s-0 flex flex-col p-2.5 select-none overflow-hidden" → {/* Collapse / Expand Button directly ABOVE the bottom divider */} {/* Clean Bottom Footer: Connection Status, User Profile Card & Version */}
  87   div "space-y-4"
  88     div "space-y-1" → {studioItems.map(renderButton)}
  90 [!collapsed] div "px-3 pb-1 font-mono text-[10px] tracking-widest uppercase text-studio-subtle" → {t("navSectionStudio")}
  97     div "space-y-1 pt-3 border-t border-white/10"
  99 [!collapsed] div "px-3 pb-1 font-mono text-[10px] tracking-widest uppercase text-studio-subtle" → {t("navSectionSystem")}
 106 Settings "w-4 h-4"
 111 Activity "w-4 h-4"
 117   div "mt-auto pb-2.5"
 118     motion.button type="button" whileTap={{ scale: 0.97 }} title={collapsed ? t("expandNav") : t("collapseNav")} {`w-full h-8 rounded-lg glass-card hover:border-studio-accent/40 text-studio-muted hover:text-studio-text flex items-center transition-colors ${ collapsed ? "justify-center px-0" : "justify-between px-2.5" }`}
 127 [!collapsed] span "text-[11.5px] font-medium truncate" → {t("collapseNav")}
 129 [collapsed] PanelLeftOpen "w-4 h-4 text-studio-accent shrink-0"
 131 [!collapsed] PanelLeftClose "w-4 h-4 shrink-0"
 137   div "space-y-2 pt-3 border-t border-white/10"
 139 [!collapsed] div "px-3 py-2 rounded-xl glass-card"
 140   [!collapsed] div "flex items-center gap-1.5 text-[10.5px] text-studio-subtle"
 141     [!collapsed] span {`w-1.5 h-1.5 rounded-full ${ connectedPeer ? "bg-studio-emerald" : "bg-studio-subtle" }`}
 146     [!collapsed] span  → {connectedPeer ? t("connectedTo") : t("noActivePeer")}
 149 [connectedPeer] div "text-[12.5px] font-medium text-studio-text truncate mt-0.5 ltr-isolate" → {connectedPeer.displayName || connectedPeer.hostName}
 156     div {`py-2 rounded-xl glass-card flex items-center ${ collapsed ? "justify-center px-0" : "justify-between px-2.5 gap-2" }`}
 161       div "flex items-center gap-2 min-w-0"
 163 [avatarDataUrl] img src={avatarDataUrl} alt={username} "w-7 h-7 rounded-lg object-cover border border-studio-accent/40 shrink-0"
 169 [!avatarDataUrl] div dir="auto" "w-8 h-8 rounded-lg bg-studio-accent/15 border border-studio-accent/35 text-studio-accent font-sans text-[11.5px] font-bold leading-none tracking-normal flex items-center justify-center shrink-0 select-none" → {username.trim().slice(0, 2).toUpperCase()}
 174 [!collapsed] span "text-[12.5px] font-medium text-studio-text truncate" → {username}
 178 [!collapsed] button type="button" title={t("lockStudio")} "p-1.5 rounded-lg hover:bg-studio-crimson/15 text-studio-muted hover:text-studio-crimson transition-colors"
 184   [!collapsed] Lock "w-3.5 h-3.5"
 189     div "pt-0.5 flex items-center justify-center"
 190       span "font-mono text-[9.5px] tracking-wider uppercase text-studio-subtle ltr-isolate" → {collapsed ? "v1.0" : STUDIO_VERSION}
~~~~


<a id="entry-11"></a>

### OnboardingTour · studio-ui

studio-ui/src/components/OnboardingTour.tsx


~~~~text
 121 AnimatePresence
 122   div "fixed inset-0 z-40 pointer-events-none" → {/* Non-blocking Glowing Highlight Ring around Target Element */} {/* Interactive Mission Dock (Non-blocking floating HUD card at bottom-center) */}
 125 [rect] motion.div animate={{ top: rect.top - 4, left: rect.left - 4, width: rect.width + 8, height: rect.height + 8, borderColor: celebrating ? "rgba(16, 185, 129, 0.9)" : "rgba(56, 189, 248, 0.85)", }} transition={{ type: "spring", stiffness: 360, damping: 32 }} "fixed rounded-2xl border-2 pointer-events-none shadow-[0_0_28px_rgba(56,189,248,0.22)]"
 141     motion.div key={stepIdx} initial={{ opacity: 0, y: 18, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 12, scale: 0.96 }} transition={{ type: "spring", stiffness: 420, damping: 30 }} "pointer-events-auto fixed bottom-5 left-1/2 -translate-x-1/2 w-[420px] max-w-[calc(100vw-32px)] rounded-2xl glass-panel border border-studio-accent/50 p-4 shadow-2xl space-y-3" → {/* Progress Dots */}
 149       div "flex items-center justify-between gap-2"
 150         div "flex items-center gap-2 text-studio-accent font-mono text-[10.5px]"
 151           Sparkles "w-3.5 h-3.5"
 152           span "ltr-isolate" → {t("tourMissionBadge")} {stepIdx + 1} / {MISSION_STEPS.length}
 156         button type="button" "text-[11px] text-studio-subtle hover:text-studio-text flex items-center gap-1 transition-colors"
 161           span  → {t("tourSkip")}
 162           X "w-3.5 h-3.5"
 166       AnimatePresence mode="wait"
 168 [celebrating] motion.div key="done" initial={{ opacity: 0, scale: 0.94 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0 }} "py-2 flex items-center gap-3 text-studio-emerald"
 175   [celebrating] CheckCircle2 "w-7 h-7 shrink-0"
 176   [celebrating] div
 177     [celebrating] div "text-[14px] font-bold" → {t("tourMissionCompleted")}
 178     [celebrating] div "text-[12px] text-studio-muted"
 186 [!celebrating] motion.div key="active" initial={{ opacity: 0 }} animate={{ opacity: 1 }} "space-y-2"
 187   [!celebrating] h3 "text-[14.5px] font-semibold text-studio-text" → {t(currentStep.titleKey)}
 190   [!celebrating] p "text-[12.5px] text-studio-muted leading-relaxed" → {t(currentStep.bodyKey)}
 193   [!celebrating] div "px-3 py-2 rounded-xl bg-studio-accent/10 border border-studio-accent/30 text-[11.5px] font-medium text-studio-accent" → {t(currentStep.actionHintKey)}
 201       div "pt-1 flex items-center justify-center gap-1.5"
 203 [MISSION_STEPS.map] span key={s.id} {`h-1.5 rounded-full transition-all ${ idx < stepIdx || (idx === stepIdx && celebrating) ? "w-6 bg-studio-emerald" : idx === stepIdx ? "w-6 bg-studio-accent" : "w-2 bg-white/15" }`}
~~~~


<a id="entry-12"></a>

### PeerPopoutToast · studio-ui

studio-ui/src/components/PeerPopoutToast.tsx


~~~~text
  18 AnimatePresence
  20 [peer] motion.div initial={{ opacity: 0, y: 18, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 12, scale: 0.96 }} transition={{ duration: 0.2, ease: [0.22, 1, 0.36, 1] }} {`fixed bottom-4 z-40 w-[320px] rounded-xl bg-studio-panel border border-studio-accent/60 shadow-2xl p-3.5 space-y-3 ${ dir === "rtl" ? "left-4" : "right-4" }`}
  29   [peer] div "flex items-start justify-between gap-2"
  30     [peer] div "flex items-center gap-2.5 min-w-0"
  31       [peer] div "w-9 h-9 rounded-lg bg-studio-accent/15 border border-studio-accent/40 flex items-center justify-center shrink-0"
  32         [peer] Radio "w-4 h-4 text-studio-accent"
  34       [peer] div "min-w-0"
  35         [peer] div "font-mono text-[10px] uppercase tracking-wider text-studio-accent" → {t("peerOnlineTitle")}
  38         [peer] div "text-[13px] font-semibold text-studio-text truncate" → {peer.displayName || peer.hostName}
  41         [peer] div "font-mono text-[10px] text-studio-muted" → {peer.os} · {t("tailscaleOnline")}
  47     [peer] button type="button" aria-label={t("peerOnlineDismiss")} "p-1 rounded hover:bg-studio-elevated text-studio-muted hover:text-studio-text"
  53       [peer] X "w-3.5 h-3.5"
  57   [peer] div "flex items-center gap-2"
  58     [peer] button type="button" "flex-1 h-8 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] flex items-center justify-center gap-1.5 transition-colors"
  63       [peer] UserCheck "w-3.5 h-3.5"
  64       [peer] span  → {t("peerOnlineConnect")}
  66     [peer] button type="button" "h-8 px-3 rounded-lg bg-studio-surface border border-studio-border text-[11.5px] text-studio-muted hover:text-studio-text transition-colors" → {t("peerOnlineDismiss")}
~~~~


<a id="entry-13"></a>

### ScreenPickerModal · studio-ui

studio-ui/src/components/ScreenPickerModal.tsx


~~~~text
  30 AnimatePresence
  32 [open] motion.div initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.14 }} "fixed inset-0 z-50 bg-black/70 flex items-center justify-center p-4"
  40   [open] motion.div initial={{ opacity: 0, scale: 0.96, y: 8 }} animate={{ opacity: 1, scale: 1, y: 0 }} exit={{ opacity: 0, scale: 0.96, y: 8 }} transition={{ duration: 0.16 }} "w-full max-w-2xl rounded-2xl bg-[#0B111A] border border-white/15 shadow-2xl overflow-hidden flex flex-col max-h-[80vh]"
  48     [open] div "px-5 py-3.5 border-b border-white/10 flex items-center justify-between"
  49       [open] div "flex items-center gap-2"
  50         [open] Monitor "w-4 h-4 text-studio-accent"
  51         [open] h3 "text-[14.5px] font-semibold text-white" → {t("selectScreenTitle")}
  55       [open] button type="button" "p-1 rounded-lg hover:bg-white/10 text-slate-400 hover:text-white transition-colors"
  60         [open] X "w-4 h-4"
  64     [open] div "p-4 overflow-y-auto grid grid-cols-1 sm:grid-cols-2 gap-3"
  66 [loading] div "col-span-2 py-12 text-center text-[12.5px] text-slate-400" → {t("loadingScreens")}
  70 [!loading & sources.length === 0] div "col-span-2 py-12 text-center text-[12.5px] text-slate-400" → {t("noScreensFound")}
  75 [!loading & !sources.length === 0 & sources.map] button key={src.id} type="button" "group rounded-xl bg-white/[0.03] hover:bg-studio-accent/10 border border-white/10 hover:border-studio-accent/50 p-2 text-start transition-all"
  81   [!loading & !sources.length === 0 & sources.map] div "aspect-video w-full rounded-lg overflow-hidden bg-black border border-white/10"
  82     [!loading & !sources.length === 0 & sources.map] img src={src.thumbnailDataUrl} alt={src.name} "w-full h-full object-cover group-hover:scale-[1.02] transition-transform"
  88   [!loading & !sources.length === 0 & sources.map] div "mt-2 px-1 text-[12px] font-medium text-slate-200 truncate" → {src.name}
~~~~


<a id="entry-14"></a>

### ScreenShareStage · studio-ui

studio-ui/src/components/ScreenShareStage.tsx


~~~~text
  47 AnimatePresence
  49 [stream] motion.div initial={{ opacity: 0, y: -12, height: 0 }} animate={{ opacity: 1, y: 0, height: expanded ? 480 : 280 }} exit={{ opacity: 0, y: -12, height: 0 }} transition={{ type: "spring", stiffness: 320, damping: 30 }} "shrink-0 border-b border-studio-border bg-[#07080A] flex flex-col overflow-hidden"
  56   [stream] div "h-9 px-3 border-b border-studio-border bg-studio-panel flex items-center justify-between"
  57     [stream] div "flex items-center gap-2 font-mono text-[11px]"
  58       [stream] span "w-2 h-2 rounded-full bg-studio-accent animate-pulse"
  59       [stream] Monitor "w-3.5 h-3.5 text-studio-muted"
  60       [stream] span "text-studio-text font-medium" → {isLocalPreview ? "YOUR SCREEN · PREVIEW" : `LIVE SCREEN · ${peerLabel}`}
  63       [stream] span "text-studio-subtle" → WEBRTC P2P
  66     [stream] div "flex items-center gap-1"
  67       [stream] button type="button" aria-label="Toggle Stage Size" "h-6 w-6 rounded hover:bg-studio-elevated text-studio-muted hover:text-studio-text flex items-center justify-center"
  73 [expanded] Minimize2 "w-3.5 h-3.5"
  73 [!expanded] Maximize2 "w-3.5 h-3.5"
  75       [stream] button type="button" aria-label="Close Screen Stage" "h-6 w-6 rounded hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson flex items-center justify-center"
  81         [stream] X "w-3.5 h-3.5"
  86   [stream] div "flex-1 min-h-0 flex items-center justify-center p-2 bg-[#060709]"
  87     [stream] video autoPlay playsInline muted={isLocalPreview} "w-full h-full object-contain rounded border border-studio-border"
~~~~


<a id="entry-15"></a>

### ToastContainer · studio-ui

studio-ui/src/components/ToastContainer.tsx


~~~~text
  22 div {`fixed bottom-4 z-50 flex flex-col gap-2 pointer-events-none ${ dir === "rtl" ? "left-4" : "right-4" }`}
  27   AnimatePresence
  29 [toasts.map] motion.div key={toast.id} layout initial={{ opacity: 0, y: 14, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 8, scale: 0.96 }} transition={{ duration: 0.18, ease: [0.22, 1, 0.36, 1] }} "pointer-events-auto w-[300px] rounded-xl glass-panel border border-studio-borderStrong p-3 shadow-2xl flex items-start justify-between gap-2.5"
  38   [toasts.map] div "flex items-start gap-2.5 min-w-0"
  40 [toast.variant === "success"] CheckCircle2 "w-4 h-4 text-studio-emerald shrink-0 mt-0.5"
  42 [!toast.variant === "success" & toast.variant === "error"] AlertCircle "w-4 h-4 text-studio-crimson shrink-0 mt-0.5"
  44 [!toast.variant === "success" & !toast.variant === "error"] Info "w-4 h-4 text-studio-accent shrink-0 mt-0.5"
  46     [toasts.map] div "min-w-0"
  47       [toasts.map] div "text-[12.5px] font-medium text-studio-text leading-snug" → {toast.title}
  51 [toast.detail] div "text-[11px] text-studio-muted truncate mt-0.5 ltr-isolate" → {toast.detail}
  57   [toasts.map] button type="button" "p-0.5 rounded hover:bg-white/10 text-studio-subtle hover:text-studio-text shrink-0"
  62     [toasts.map] X "w-3.5 h-3.5"
~~~~


<a id="entry-16"></a>

### TopBar · studio-ui

studio-ui/src/components/TopBar.tsx


~~~~text
  99 Archive "w-3.5 h-3.5 text-studio-accent"
 110 Mic "w-3.5 h-3.5 text-studio-accent"
 118 Languages "w-3.5 h-3.5 text-studio-accent"
 126 SunMoon "w-3.5 h-3.5 text-studio-accent"
 134 Lock "w-3.5 h-3.5 text-studio-crimson"
 142 Settings "w-3.5 h-3.5 text-studio-muted"
 150 Settings "w-3.5 h-3.5 text-studio-muted"
 158 Settings "w-3.5 h-3.5 text-studio-muted"
 166 Settings "w-3.5 h-3.5 text-studio-muted"
 179 [card.kind === "code"] FileCode2 "w-3.5 h-3.5 text-studio-accent"
 181 [!card.kind === "code"] StickyNote "w-3.5 h-3.5 text-studio-muted"
 196 LayoutGrid "w-3.5 h-3.5 text-studio-emerald"
 250 header "drag-region h-12 shrink-0 glass-panel border-x-0 border-t-0 flex items-center justify-between px-3.5 select-none gap-3 relative z-30" → {/* Brand */} {/* Balanced RTL/LTR Inline Expanding Search Bar */} {/* Right Status + Window Controls */}
 252   div "flex items-center gap-2.5 shrink-0"
 253     img src={raLogo} alt="R&A Studio" "w-6 h-6 rounded-md border border-white/15 object-cover"
 258     span "text-[13.5px] font-semibold tracking-tight text-studio-text ltr-isolate" → {t("appName")}
 261     span "font-mono text-[9.5px] tracking-wider uppercase px-1.5 py-0.5 rounded bg-white/[0.04] border border-white/10 text-studio-accent ltr-isolate" → {t("version")}
 267   div data-tour="topbar-search" "no-drag relative flex items-center justify-center min-w-0" → {/* Inline Live Dropdown Results */}
 272     motion.div animate={{ width: expanded ? 420 : 276 }} transition={{ type: "spring", stiffness: 420, damping: 32 }} {`h-8 max-w-full box-border overflow-hidden rounded-lg flex items-center px-2.5 gap-2 cursor-text transition-colors ${ expanded ? "bg-studio-surface/95 border border-studio-accent/60 shadow-lg" : "bg-white/[0.04] border border-white/10 hover:border-studio-accent/40" }`}
 288       Search "w-3.5 h-3.5 text-studio-accent shrink-0"
 291 [expanded] input type="text" value={query} placeholder={t("searchPlaceholder")} "flex-1 min-w-0 bg-transparent text-[12px] text-studio-text placeholder:text-studio-subtle outline-none"
 300 [expanded] button type="button" "shrink-0 p-0.5 rounded hover:bg-white/10 text-studio-subtle hover:text-studio-text"
 309   [expanded] X "w-3 h-3"
 313 [!expanded] div "flex-1 min-w-0 flex items-center justify-between gap-2 overflow-hidden text-[11.5px] text-studio-muted"
 314   [!expanded] span "flex-1 min-w-0 truncate text-start" → {t("searchPlaceholder")}
 317   [!expanded] kbd "shrink-0 whitespace-nowrap font-mono text-[9.5px] leading-none px-1.5 py-1 rounded bg-black/25 border border-white/10 text-studio-subtle ltr-isolate" → {t("searchHint")}
 325     AnimatePresence
 327 [expanded] motion.div initial={{ opacity: 0, y: 6, scale: 0.98 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: 4, scale: 0.98 }} transition={{ duration: 0.14 }} "absolute top-10 inset-x-0 rounded-xl glass-panel border border-studio-borderStrong overflow-hidden shadow-2xl z-50"
 334   [expanded] div "max-h-[300px] overflow-y-auto p-1.5 space-y-0.5"
 336 [filtered.length === 0] div "py-6 text-center text-[11.5px] text-studio-subtle" → {t("searchNoResults")}
 341 [!filtered.length === 0 & filtered.map] button key={item.id} type="button" {`w-full px-2.5 py-2 rounded-lg flex items-center justify-between gap-2 text-start transition-colors ${ idx === activeIndex ? "bg-studio-accent/15 border border-studio-accent/40" : "border border-transparent hover:bg-white/[0.04]" }`}
 356   [!filtered.length === 0 & filtered.map] div "flex items-center gap-2 min-w-0"
 357     [!filtered.length === 0 & filtered.map] span "shrink-0" → {item.icon}
 358     [!filtered.length === 0 & filtered.map] div "min-w-0"
 359       [!filtered.length === 0 & filtered.map] div "text-[12px] font-medium text-studio-text truncate" → {item.label}
 362       [!filtered.length === 0 & filtered.map] div "text-[10px] text-studio-muted truncate" → {item.sublabel}
 367   [!filtered.length === 0 & filtered.map] span "font-mono text-[9px] px-1.5 py-0.5 rounded bg-white/[0.05] text-studio-subtle shrink-0 ltr-isolate" → {item.group}
 380   div "no-drag flex items-center gap-2 shrink-0"
 381     div dir="ltr" "hidden md:flex items-center gap-2 text-[11.5px] font-medium text-studio-text px-2.5 py-1 rounded-lg bg-white/[0.04] border border-white/10"
 385       span {`w-2 h-2 rounded-full shrink-0 ${ tailscaleConnected && engineOnline ? "bg-studio-emerald" : "bg-studio-crimson" }`}
 390       span  → {tailscaleConnected ? t("statusOnline") : t("statusOffline")}
 395     div "w-px h-4 bg-white/10"
 397     button type="button" aria-label="Minimize" "h-7 w-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-studio-text flex items-center justify-center transition-colors"
 403       Minus "w-3.5 h-3.5"
 405     button type="button" aria-label="Maximize" "h-7 w-7 rounded-md hover:bg-white/10 text-studio-muted hover:text-studio-text flex items-center justify-center transition-colors"
 411       Square "w-3 h-3"
 413     button type="button" aria-label="Hide to Tray" "h-7 w-7 rounded-md hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson flex items-center justify-center transition-colors"
 419       X "w-3.5 h-3.5"
~~~~


<a id="entry-17"></a>

### TrayPopover · studio-ui

studio-ui/src/components/TrayPopover.tsx


~~~~text
  55 div "w-screen h-screen p-2 bg-transparent flex items-center justify-center"
  56   motion.div key={animKey} initial={{ opacity: 0, y: 8, scale: 0.96 }} animate={{ opacity: 1, y: 0, scale: 1 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} "w-full h-full rounded-xl bg-studio-canvas border border-studio-borderStrong shadow-2xl flex flex-col justify-between overflow-hidden"
  63     div "px-3.5 py-3 border-b border-studio-border bg-studio-panel flex items-center justify-between"
  64       div "flex items-center gap-2"
  65         img src={raLogo} alt="R&A Studio" "w-5 h-5 rounded border border-studio-borderStrong object-cover"
  70         span "text-[12px] font-semibold tracking-tight text-studio-text" → {tr.appName}
  74       span "font-mono text-[9.5px] uppercase px-1.5 py-0.5 rounded bg-studio-surface border border-studio-borderStrong text-studio-accent" → {STUDIO_VERSION}
  79     div "p-3.5 space-y-2.5 flex-1"
  80       div "p-2.5 rounded-lg bg-studio-surface border border-studio-border flex items-center justify-between"
  81         div "flex items-center gap-2 min-w-0"
  82           Radio {`w-4 h-4 shrink-0 ${ state.tailscaleConnected ? "text-studio-emerald" : "text-studio-crimson" }`}
  87           div "min-w-0"
  88             div "text-[12px] font-semibold text-studio-text truncate" → {state.displayName}
  91             div "font-mono text-[10px] text-studio-muted truncate" → {state.tailscaleConnected ? tr.tailscaleOnline : tr.tailscaleOffline}
  96         span {`w-2 h-2 rounded-full shrink-0 ${ state.tailscaleConnected ? "bg-studio-emerald" : "bg-studio-crimson" }`}
 103       div "p-2.5 rounded-lg bg-studio-surface/70 border border-studio-border"
 104         div "font-mono text-[9.5px] uppercase tracking-wider text-studio-subtle mb-0.5" → {tr.trayActivePeer}
 107         div "text-[12px] font-medium text-studio-text truncate" → {state.connectedPeerHost || tr.trayNoPeer}
 112       div "grid grid-cols-2 gap-2"
 113         button type="button" {`py-2.5 rounded-lg border flex flex-col items-center justify-center gap-1 transition-colors ${ state.micMuted ? "bg-studio-crimson/15 border-studio-crimson/50 text-studio-crimson" : "bg-studio-surface border-studio-border text-studio-text hover:border-studio-borderStrong" }`}
 122 [state.micMuted] MicOff "w-4 h-4"
 122 [!state.micMuted] Mic "w-4 h-4"
 123           span "text-[10.5px] font-medium" → {state.micMuted ? tr.trayUnmuteMic : tr.trayMuteMic}
 128         button type="button" {`py-2.5 rounded-lg border flex flex-col items-center justify-center gap-1 transition-colors ${ snapshotPulse ? "bg-studio-emerald/15 border-studio-emerald/50 text-studio-emerald" : "bg-studio-accent/15 border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25" }`}
 137           Archive "w-4 h-4"
 138           span "text-[10.5px] font-medium" → {snapshotPulse ? tr.trayQueued : tr.traySnapshot}
 145     div "p-2.5 border-t border-studio-border bg-studio-panel space-y-1.5"
 146       button type="button" "w-full h-8 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[11.5px] font-semibold flex items-center justify-center gap-1.5 transition-colors"
 151         ExternalLink "w-3.5 h-3.5"
 152         span  → {tr.trayOpenStudio}
 155       div "grid grid-cols-2 gap-1.5"
 156         button type="button" "h-8 rounded-lg bg-studio-surface border border-studio-border text-[11px] font-medium text-studio-muted hover:border-studio-accent/50 hover:text-studio-text flex items-center justify-center gap-1.5 transition-colors"
 161           RotateCcw "w-3.5 h-3.5"
 162           span  → {tr.trayRestart}
 165         button type="button" "h-8 rounded-lg bg-studio-surface border border-studio-border text-[11px] font-medium text-studio-muted hover:bg-studio-crimson/15 hover:border-studio-crimson/40 hover:text-studio-crimson flex items-center justify-center gap-1.5 transition-colors"
 170           Power "w-3.5 h-3.5"
 171           span  → {tr.trayQuit}
~~~~


<a id="entry-18"></a>

### useI18n · studio-ui

studio-ui/src/i18n/useI18n.tsx


~~~~text
  52 I18nContext.Provider value={value} → {children}
~~~~


<a id="entry-19"></a>

### CodeVaultView · studio-ui

studio-ui/src/components/views/CodeVaultView.tsx


~~~~text
  65 div "h-full overflow-y-auto p-6 space-y-5" → {/* Add New Snippet Form */} {/* Filter & Search Bar */} {/* Snippets Grid */}
  66   div "flex flex-wrap items-center justify-between gap-3"
  67     div
  68       h1 "text-[18px] font-semibold text-studio-text" → {t("vaultTitle")}
  69       p "text-[13px] text-studio-muted mt-0.5" → {t("vaultSubtitle")}
  72     button type="button" "h-9 px-3.5 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12.5px] font-semibold flex items-center gap-1.5 transition-colors"
  77       Plus "w-4 h-4"
  78       span  → {t("vaultNewItem")}
  82   div "rounded-xl border border-studio-accent/25 bg-studio-accent/5 px-4 py-3 text-[12px] leading-relaxed text-studio-muted" → {t("vaultGuideBody")}
  83     span "font-semibold text-studio-text" → {t("vaultGuideTitle")}
  84     ol "mt-2 ml-4 list-decimal space-y-1 text-[11.5px]"
  85       li  → Select to save a reusable command, code snippet, or template.
  85         strong  → New Item
  86       li  → Give it a clear title, choose its type and language, then paste the content and save.
  87       li  → Use the search box and type filters to find saved items; select to copy the full content.
  87         strong  → Copy
  88       li  → Use the delete action only when you no longer need an item.
  90     p "mt-2 text-[11px] text-studio-subtle" → Treat saved commands as executable code: review them before running, especially commands copied from teammates.
  95 [composerOpen] form "p-4 rounded-2xl glass-panel space-y-3"
  96   [composerOpen] div "grid grid-cols-1 sm:grid-cols-3 gap-2.5"
  97     [composerOpen] input type="text" value={title} placeholder={t("vaultTitlePlaceholder")} "sm:col-span-2 h-9 px-3 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
 104     [composerOpen] div "flex gap-2"
 105       [composerOpen] select value={kind} "flex-1 h-9 px-2.5 rounded-xl bg-studio-surface border border-white/15 text-[12px] text-studio-text outline-none"
 110         [composerOpen] option value="command" → {t("vaultKindCommand")}
 111         [composerOpen] option value="code" → {t("vaultKindCode")}
 112         [composerOpen] option value="template" → {t("vaultKindTemplate")}
 114       [composerOpen] select value={language} "w-24 h-9 px-2 rounded-xl bg-studio-surface border border-white/15 font-mono text-[11.5px] text-studio-text outline-none ltr-isolate"
 120 [LANGUAGES.map] option key={lang} value={lang} → {lang}
 128   [composerOpen] textarea dir="ltr" rows={4} value={content} placeholder={t("vaultBodyPlaceholder")} "w-full p-3 rounded-xl bg-black/30 border border-white/10 font-mono text-[12px] text-studio-text outline-none focus:border-studio-accent resize-y"
 137   [composerOpen] div "flex justify-end gap-2"
 138     [composerOpen] button type="button" "h-8 px-3 rounded-lg glass-card text-[12px] text-studio-muted hover:text-studio-text" → {t("cancel")}
 145     [composerOpen] button type="submit" "h-8 px-4 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold" → {t("vaultSaveItem")}
 156   div "flex flex-wrap items-center justify-between gap-3"
 157     div "flex items-center gap-1.5"
 159 [(["all", "command", "code", "template"] as const).map] button key={k} type="button" {`h-8 px-3 rounded-lg text-[12px] font-medium border transition-colors ${ filterKind === k ? "bg-studio-accent/15 border-studio-accent/50 text-studio-accent" : "glass-card text-studio-muted hover:text-studio-text" }`}
 180     div "relative w-full sm:w-64"
 181       Search "w-3.5 h-3.5 text-studio-subtle absolute top-1/2 -translate-y-1/2 start-3"
 182       input type="text" value={search} placeholder={t("vaultSearchPlaceholder")} "w-full h-8 ps-8 pe-3 rounded-lg glass-card text-[12px] text-studio-text outline-none focus:border-studio-accent"
 194 [filtered.length === 0] div "py-16 rounded-2xl glass-panel text-center space-y-2"
 195   [filtered.length === 0] Code2 "w-8 h-8 text-studio-accent/70 mx-auto"
 196   [filtered.length === 0] div "text-[14px] font-semibold text-studio-text" → {t("vaultEmptyTitle")}
 197   [filtered.length === 0] p "text-[12.5px] text-studio-muted max-w-md mx-auto" → {t("vaultEmptyDesc")}
 202 [!filtered.length === 0] div "grid grid-cols-1 lg:grid-cols-2 gap-3.5"
 204 [filtered.map] div key={item.id} "rounded-2xl glass-panel p-4 flex flex-col justify-between gap-3"
 208   [filtered.map] div "flex items-start justify-between gap-2"
 209     [filtered.map] div "flex items-center gap-2 min-w-0"
 211 [item.kind === "command"] Terminal "w-4 h-4 text-studio-accent shrink-0"
 213 [!item.kind === "command"] FileCode2 "w-4 h-4 text-studio-accent shrink-0"
 215       [filtered.map] div "min-w-0"
 216         [filtered.map] div "text-[13.5px] font-semibold text-studio-text truncate" → {item.title}
 219         [filtered.map] div "text-[11px] text-studio-subtle" → {item.author}
 223     [filtered.map] div "flex items-center gap-1.5 shrink-0"
 224       [filtered.map] span "font-mono text-[10px] uppercase px-1.5 py-0.5 rounded bg-white/[0.06] text-studio-accent ltr-isolate" → {item.language}
 227       [filtered.map] button type="button" "h-7 px-2.5 rounded-lg glass-card hover:border-studio-accent/50 text-[11px] font-medium text-studio-text flex items-center gap-1 transition-colors"
 234 [copiedId === item.id] Check "w-3 h-3 text-studio-emerald"
 235 [copiedId === item.id] span "text-studio-emerald" → {t("copiedLabel")}
 239 [!copiedId === item.id] Copy "w-3 h-3"
 240 [!copiedId === item.id] span  → {t("copyLabel")}
 244       [filtered.map] button type="button" "h-7 w-7 rounded-lg hover:bg-studio-crimson/15 text-studio-subtle hover:text-studio-crimson flex items-center justify-center transition-colors"
 249         [filtered.map] Trash2 "w-3.5 h-3.5"
 254   [filtered.map] pre dir="ltr" "p-3 rounded-xl bg-black/35 border border-white/[0.08] font-mono text-[11.5px] text-slate-200 overflow-x-auto max-h-44 whitespace-pre-wrap break-all" → {item.content}
~~~~


<a id="entry-20"></a>

### DevUtilitiesView · studio-ui

studio-ui/src/components/views/DevUtilitiesView.tsx


~~~~text
  97 div "h-full overflow-y-auto p-6 space-y-5" → {/* Tool Selector Tabs */} {/* Tool 1: JSON Formatter & Validator */} {/* Tool 2: Secure Password & Key Generator */} {/* Tool 3: Base64 & Unix Timestamp Converter */}
  98   div
  99     h1 "text-[18px] font-semibold text-studio-text" → {t("devToolsTitle")}
 100     p "text-[13px] text-studio-muted mt-0.5" → {t("devToolsSubtitle")}
 104   div "flex flex-wrap items-center gap-2"
 107 [( [ { id: "json", label: t("devTabJson"), icon: <Braces className="w-4 h-4" /> }, { id: "secrets", label: t("devTabSecrets"), icon: <KeyRound className="w-4 h-4" /> }, { id: "encoding", label: t("devTabEncoding"), icon: <Binary className="w-4 h-4" /> }, ] as const ).map] Braces "w-4 h-4"
 108 [( [ { id: "json", label: t("devTabJson"), icon: <Braces className="w-4 h-4" /> }, { id: "secrets", label: t("devTabSecrets"), icon: <KeyRound className="w-4 h-4" /> }, { id: "encoding", label: t("devTabEncoding"), icon: <Binary className="w-4 h-4" /> }, ] as const ).map] KeyRound "w-4 h-4"
 109 [( [ { id: "json", label: t("devTabJson"), icon: <Braces className="w-4 h-4" /> }, { id: "secrets", label: t("devTabSecrets"), icon: <KeyRound className="w-4 h-4" /> }, { id: "encoding", label: t("devTabEncoding"), icon: <Binary className="w-4 h-4" /> }, ] as const ).map] Binary "w-4 h-4"
 112 [( [ { id: "json", label: t("devTabJson"), icon: <Braces className="w-4 h-4" /> }, { id: "secrets", label: t("devTabSecrets"), icon: <KeyRound className="w-4 h-4" /> }, { id: "encoding", label: t("devTabEncoding"), icon: <Binary className="w-4 h-4" /> }, ] as const ).map] button key={item.id} type="button" {`h-9 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors ${ tab === item.id ? "bg-studio-accent/15 border-studio-accent text-studio-accent" : "glass-card text-studio-muted hover:text-studio-text" }`} → {item.icon}
 123   [( [ { id: "json", label: t("devTabJson"), icon: <Braces className="w-4 h-4" /> }, { id: "secrets", label: t("devTabSecrets"), icon: <KeyRound className="w-4 h-4" /> }, { id: "encoding", label: t("devTabEncoding"), icon: <Binary className="w-4 h-4" /> }, ] as const ).map] span  → {item.label}
 130 [tab === "json"] div "p-4 rounded-2xl glass-panel space-y-3"
 131   [tab === "json"] div "flex flex-wrap items-center justify-between gap-2"
 132     [tab === "json"] div "flex items-center gap-2"
 133       [tab === "json"] button type="button" "h-8 px-3 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold" → {t("devJsonFormat")}
 140       [tab === "json"] button type="button" "h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text" → {t("devJsonMinify")}
 148     [tab === "json"] button type="button" "h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text flex items-center gap-1.5"
 153 [copiedKey === "json"] Check "w-3.5 h-3.5 text-studio-emerald"
 153 [!copiedKey === "json"] Copy "w-3.5 h-3.5"
 154       [tab === "json"] span  → {copiedKey === "json" ? t("copiedLabel") : t("copyLabel")}
 158   [tab === "json"] textarea dir="ltr" rows={12} value={jsonInput} placeholder='{"studio": "R&A", "status": "ready"}' "w-full p-3.5 rounded-xl bg-black/35 border border-white/10 font-mono text-[12px] text-slate-200 outline-none focus:border-studio-accent"
 171 [jsonError] div "px-3 py-2 rounded-lg bg-studio-crimson/10 border border-studio-crimson/40 text-[12px] text-studio-crimson ltr-isolate" → {jsonError}
 180 [tab === "secrets"] div "p-5 rounded-2xl glass-panel space-y-4 max-w-2xl"
 181   [tab === "secrets"] div "flex flex-wrap items-center gap-2"
 182     [tab === "secrets"] button type="button" {`h-8 px-3 rounded-lg border text-[12px] font-medium ${ secretMode === "password" ? "bg-studio-accent/15 border-studio-accent text-studio-accent" : "glass-card text-studio-muted" }`} → {t("devSecretPassword")}
 196     [tab === "secrets"] button type="button" {`h-8 px-3 rounded-lg border text-[12px] font-medium ${ secretMode === "hex" ? "bg-studio-accent/15 border-studio-accent text-studio-accent" : "glass-card text-studio-muted" }`} → {t("devSecretKeyHex")}
 212   [tab === "secrets"] div "space-y-1.5"
 213     [tab === "secrets"] div "flex items-center justify-between text-[12px] text-studio-muted"
 214       [tab === "secrets"] span  → {t("devSecretLength")}
 215       [tab === "secrets"] span "font-mono text-studio-accent ltr-isolate" → {secretLength}
 217     [tab === "secrets"] input type="range" min={12} max={64} value={secretLength} "w-full accent-sky-400"
 231   [tab === "secrets"] div "p-3.5 rounded-xl bg-black/35 border border-white/10 flex items-center justify-between gap-3"
 232     [tab === "secrets"] code dir="ltr" "font-mono text-[13px] text-white break-all flex-1" → {generatedSecret}
 235     [tab === "secrets"] div "flex items-center gap-1.5 shrink-0"
 236       [tab === "secrets"] button type="button" "h-8 w-8 rounded-lg glass-card hover:border-studio-accent/50 text-studio-text flex items-center justify-center"
 241         [tab === "secrets"] RefreshCw "w-3.5 h-3.5"
 243       [tab === "secrets"] button type="button" "h-8 px-3 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold flex items-center gap-1.5"
 248 [copiedKey === "secret"] Check "w-3.5 h-3.5"
 248 [!copiedKey === "secret"] Copy "w-3.5 h-3.5"
 249         [tab === "secrets"] span  → {copiedKey === "secret" ? t("copiedLabel") : t("copyLabel")}
 258 [tab === "encoding"] div "grid grid-cols-1 lg:grid-cols-2 gap-4"
 259   [tab === "encoding"] div "p-4 rounded-2xl glass-panel space-y-3"
 260     [tab === "encoding"] div "text-[13.5px] font-semibold text-studio-text" → {t("devBase64Title")}
 261     [tab === "encoding"] textarea rows={3} value={b64Plain} placeholder={t("devPlainTextPlaceholder")} "w-full p-3 rounded-xl bg-black/30 border border-white/10 text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
 268     [tab === "encoding"] div "flex items-center gap-2"
 269       [tab === "encoding"] button type="button" "h-8 px-3 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold" → {t("devEncodeBtn")}
 276       [tab === "encoding"] button type="button" "h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text" → {t("devDecodeBtn")}
 284     [tab === "encoding"] textarea dir="ltr" rows={3} value={b64Encoded} placeholder="Base64..." "w-full p-3 rounded-xl bg-black/30 border border-white/10 font-mono text-[12px] text-slate-200 outline-none focus:border-studio-accent"
 292 [b64Error] div "text-[12px] text-studio-crimson" → {b64Error}
 295   [tab === "encoding"] div "p-4 rounded-2xl glass-panel space-y-3"
 296     [tab === "encoding"] div "flex items-center justify-between"
 297       [tab === "encoding"] div "text-[13.5px] font-semibold text-studio-text" → {t("devTimestampTitle")}
 298       [tab === "encoding"] button type="button" "h-7 px-2.5 rounded-lg glass-card text-[11.5px] text-studio-accent" → {t("devTimestampNow")}
 306     [tab === "encoding"] input dir="ltr" type="text" value={unixInput} "w-full h-10 px-3 rounded-xl bg-black/30 border border-white/10 font-mono text-[13px] text-white outline-none focus:border-studio-accent"
 314 [parsedDate] div "space-y-2 pt-1"
 315   [parsedDate] div "p-3 rounded-xl glass-card"
 316     [parsedDate] div "text-[11px] text-studio-subtle" → {t("devTimestampLocal")}
 317     [parsedDate] div "font-mono text-[12.5px] text-studio-text mt-0.5 ltr-isolate" → {parsedDate.local}
 321   [parsedDate] div "p-3 rounded-xl glass-card"
 322     [parsedDate] div "text-[11px] text-studio-subtle" → ISO 8601 (UTC)
 323     [parsedDate] div "font-mono text-[12.5px] text-studio-text mt-0.5 ltr-isolate" → {parsedDate.iso}
 329 [!parsedDate] div "text-[12px] text-studio-subtle" → {t("devTimestampInvalid")}
~~~~


<a id="entry-21"></a>

### DiagnosticsView · studio-ui

studio-ui/src/components/views/DiagnosticsView.tsx
Bindings

~~~~text
112 levelColor = (level: DiagnosticLogEntry["level"]) => { if (level === "success") return "text-studio-emerald"; if (level === "warn") return "text-studio-amber"; if (level === "error") return "text-studio-crimson"; return "text-studio-accent"; }
~~~~



~~~~text
 120 div "h-full overflow-y-auto p-6 space-y-5" → {/* Live Service Status Cards */} {/* Live Connection & Activity Log */}
 121   div "flex flex-wrap items-center justify-between gap-3"
 122     div
 123       h1 "text-[18px] font-semibold text-studio-text" → {t("diagTitle")}
 124       p "text-[13px] text-studio-muted mt-0.5" → {t("diagSubtitle")}
 127     div "flex items-center gap-2"
 128       button type="button" disabled={checking} "h-9 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 text-[12.5px] font-medium text-studio-text flex items-center gap-1.5 transition-colors disabled:opacity-50"
 134         RefreshCw {`w-3.5 h-3.5 ${checking ? "animate-spin" : ""}`}
 135         span  → {t("diagRefreshHealth")}
 138       button type="button" "h-9 px-3.5 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12.5px] font-semibold flex items-center gap-1.5 transition-colors"
 143         Trash2 "w-3.5 h-3.5"
 144         span  → {t("diagClearCacheBtn")}
 150 [cacheMsg] motion.div initial={{ opacity: 0, y: -4 }} animate={{ opacity: 1, y: 0 }} "px-4 py-2.5 rounded-xl bg-studio-emerald/10 border border-studio-emerald/35 text-[12.5px] text-studio-emerald flex items-center gap-2"
 155   [cacheMsg] CheckCircle2 "w-4 h-4 shrink-0"
 156   [cacheMsg] span  → {cacheMsg}
 161   div "grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3.5" → {/* Studio Engine */} {/* Go Core Sidecar */} {/* Tailscale Mesh */} {/* Voice Channel */}
 163     div "p-4 rounded-2xl glass-panel space-y-2"
 164       div "flex items-center justify-between"
 165         div "flex items-center gap-2 text-[12.5px] font-medium text-studio-muted"
 166           Server "w-4 h-4 text-studio-accent"
 167           span  → {t("diagEngineLabel")}
 169         span {`w-2 h-2 rounded-full ${ engineOnline ? "bg-studio-emerald" : "bg-studio-crimson" }`}
 175       div "text-[15px] font-semibold text-studio-text" → {engineOnline ? t("diagActive") : t("diagDisconnected")}
 178       div "font-mono text-[11px] text-studio-subtle ltr-isolate" → ws://127.0.0.1:8765
 184     div "p-4 rounded-2xl glass-panel space-y-2"
 185       div "flex items-center justify-between"
 186         div "flex items-center gap-2 text-[12.5px] font-medium text-studio-muted"
 187           Cpu "w-4 h-4 text-studio-accent"
 188           span  → {t("diagGoCoreLabel")}
 190         span {`w-2 h-2 rounded-full ${ goHealth ? "bg-studio-emerald" : "bg-studio-amber" }`}
 196       div "text-[15px] font-semibold text-studio-text" → {goHealth ? t("diagActive") : t("diagStandby")}
 199       div "font-mono text-[11px] text-studio-subtle ltr-isolate"
 209     div "p-4 rounded-2xl glass-panel space-y-2"
 210       div "flex items-center justify-between"
 211         div "flex items-center gap-2 text-[12.5px] font-medium text-studio-muted"
 212           Radio "w-4 h-4 text-studio-accent"
 213           span  → {t("diagTailscaleLabel")}
 215         span {`w-2 h-2 rounded-full ${ tailscaleConnected ? "bg-studio-emerald" : "bg-studio-subtle" }`}
 221       div "text-[15px] font-semibold text-studio-text" → {tailscaleConnected ? t("statusOnline") : t("statusOffline")}
 224       div "font-mono text-[11px] text-studio-subtle truncate ltr-isolate" → {selfIp || "—"}
 230     div "p-4 rounded-2xl glass-panel space-y-2"
 231       div "flex items-center justify-between"
 232         div "flex items-center gap-2 text-[12.5px] font-medium text-studio-muted"
 233           Headphones "w-4 h-4 text-studio-accent"
 234           span  → {t("diagVoiceLabel")}
 236         span {`w-2 h-2 rounded-full ${ voiceActive ? "bg-studio-emerald" : "bg-studio-subtle" }`}
 242       div "text-[15px] font-semibold text-studio-text" → {voiceActive ? t("callLiveStatus") : t("diagStandby")}
 245       div "font-mono text-[11px] text-studio-subtle truncate ltr-isolate" → {watchedFolder || "WebRTC P2P"}
 252   div "rounded-2xl glass-panel overflow-hidden"
 253     div "px-4 py-3 border-b border-white/10 flex items-center justify-between"
 254       div "flex items-center gap-2"
 255         Activity "w-4 h-4 text-studio-accent"
 256         span "text-[13.5px] font-semibold text-studio-text" → {t("diagLiveLogsTitle")}
 259         span "font-mono text-[10.5px] px-1.5 py-0.5 rounded bg-studio-accent/15 text-studio-accent tabular-nums" → {logs.length}
 265 [logs.length > 0] button type="button" "h-7 px-2.5 rounded-lg glass-card hover:border-studio-crimson/40 text-[11.5px] text-studio-muted hover:text-studio-crimson transition-colors" → {t("diagClearLogsBtn")}
 275     div "p-3 max-h-[380px] overflow-y-auto font-mono text-[11.5px] space-y-1.5"
 277 [logs.length === 0] div "py-10 text-center font-sans text-[12.5px] text-studio-muted" → {t("diagNoLogs")}
 282 [!logs.length === 0 & logs.map] div key={entry.id} "px-3 py-2 rounded-lg bg-white/[0.02] border border-white/[0.05] flex items-center justify-between gap-3"
 286   [!logs.length === 0 & logs.map] div "flex items-center gap-2.5 min-w-0"
 287     [!logs.length === 0 & logs.map] span "text-studio-subtle shrink-0 tabular-nums ltr-isolate"
 294     [!logs.length === 0 & logs.map] span {`px-1.5 py-0.5 rounded bg-white/[0.04] text-[10px] font-semibold shrink-0 ltr-isolate ${levelColor( entry.level )}`} → {entry.source}
 301     [!logs.length === 0 & logs.map] span "text-studio-text truncate font-sans text-[12.5px]" → {entry.message}
~~~~


<a id="entry-22"></a>

### LiveSyncView · studio-ui

studio-ui/src/components/views/LiveSyncView.tsx


~~~~text
  19 div "h-full overflow-y-auto p-6 space-y-5 studio-grid-bg" → {/* Repository Mount & Snapshot Bar */} {/* Live File Activity Feed */}
  20   div
  21     h1 "text-[18px] font-semibold text-studio-text" → {t("syncTitle")}
  22     p "text-[12.5px] text-studio-muted mt-0.5" → {t("syncSubtitle")}
  25   div "rounded-xl border border-studio-accent/25 bg-studio-accent/5 px-4 py-3 text-[12px] leading-relaxed text-studio-muted" → {t("syncGuideBody")}
  26     span "font-semibold text-studio-text" → {t("syncGuideTitle")}
  27     ol "mt-2 ml-4 list-decimal space-y-1 text-[11.5px]"
  28       li  → Choose and select the local project/repository folder you want to monitor.
  28         strong  → Mount Folder
  29       li  → Keep R&A Studio running while you edit files. New file activity appears in the live feed below.
  30       li  → Use to create a ZIP backup of the current watched folder.
  30         strong  → Save Snapshot
  31       li  → Check the activity path and origin host to identify which teammate/device made a change.
  33     p "mt-2 text-[11px] text-studio-subtle" → Live Sync monitors the folder on this computer; it does not replace Git commits or remote backups.
  37   div "p-4 rounded-xl bg-studio-panel border border-studio-border flex flex-wrap items-center justify-between gap-4"
  38     div "flex items-center gap-3 min-w-0"
  39       div "w-10 h-10 rounded-lg bg-studio-accent/15 border border-studio-accent/40 flex items-center justify-center shrink-0"
  40         FolderGit2 "w-5 h-5 text-studio-accent"
  42       div "min-w-0"
  43         div "font-mono text-[10px] uppercase tracking-wider text-studio-subtle" → {t("watchedDirectory")}
  46         div "font-mono text-[12.5px] text-studio-text truncate" → {watchedFolder || t("noFolderMounted")}
  52     div "flex items-center gap-2"
  53       button type="button" "h-9 px-3.5 rounded-lg bg-studio-surface border border-studio-borderStrong hover:border-studio-accent text-[12px] text-studio-text flex items-center gap-1.5 transition-colors"
  58         FolderOpen "w-4 h-4"
  59         span  → {t("mountFolder")}
  62       button type="button" "h-9 px-4 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] flex items-center gap-1.5 transition-colors"
  67         Archive "w-4 h-4"
  68         span  → {t("saveSnapshot")}
  74 [lastSnapshot] div {`px-3.5 py-2.5 rounded-lg border font-mono text-[11.5px] ${ lastSnapshot.success ? "bg-studio-emerald/10 border-studio-emerald/30 text-studio-emerald" : "bg-studio-crimson/10 border-studio-crimson/30 text-studio-crimson" }`} → {lastSnapshot.success ? `ZIP: ${lastSnapshot.fileName}` : lastSnapshot.error}
  86   div "rounded-xl bg-studio-panel border border-studio-border overflow-hidden"
  87     div "px-4 py-3 border-b border-studio-border font-mono text-[11px] uppercase tracking-wider text-studio-muted" → {t("liveFileStream")}
  90     div "divide-y divide-studio-border max-h-[440px] overflow-y-auto"
  92 [activities.length === 0] div "p-6 text-center font-mono text-[12px] text-studio-subtle" → {t("waitingForChanges")}
  97 [!activities.length === 0 & activities.map] div key={item.id} "px-4 py-2.5 flex items-center justify-between gap-3 text-[12px] hover:bg-studio-surface/50"
 101   [!activities.length === 0 & activities.map] div "flex items-center gap-2.5 min-w-0"
 102     [!activities.length === 0 & activities.map] span {`font-mono text-[10px] uppercase px-1.5 py-0.5 rounded border ${ item.action === "add" ? "text-studio-emerald bg-studio-emerald/10 border-studio-emerald/30" : item.action === "unlink" ? "text-studio-crimson bg-studio-crimson/10 border-studio-crimson/30" : "text-studio-accent bg-studio-accent/10 border-studio-accent/30" }`} → {item.action}
 113     [!activities.length === 0 & activities.map] span "font-mono text-studio-text truncate" → {item.relativePath}
 115   [!activities.length === 0 & activities.map] div "font-mono text-[10.5px] text-studio-subtle shrink-0" → {item.originHost} · {" "}
~~~~


<a id="entry-23"></a>

### SettingsView · studio-ui

studio-ui/src/components/views/SettingsView.tsx
Bindings

~~~~text
102 ACCENT_OPTIONS: Array<{ id: NotificationAccent; hex: string; labelKey: "accentCyan" | "accentElectric" | "accentEmerald" | "accentAmber" }> = [ { id: "cyan", hex: "#38BDF8", labelKey: "accentCyan" }, { id: "electric", hex: "#3B82F6", labelKey: "accentElectric" }, { id: "emerald", hex: "#10B981", labelKey: "accentEmerald" }, { id: "amber", hex: "#F59E0B", labelKey: "accentAmber" }, ]
157 openLangMenu = () => { if (triggerRef.current) { const r = triggerRef.current.getBoundingClientRect(); setMenuPos({ top: r.bottom + 8, left: r.left, width: r.width }); } setLangMenuOpen((prev) => !prev); }
322 positionOptions: Array<{ id: NotificationPosition; label: string; dotClass: string }> = [ { id: "top-left", label: t("posTopLeft"), dotClass: "top-2 left-2" }, { id: "top-right", label: t("posTopRight"), dotClass: "top-2 right-2" }, { id: "bottom-left", label: t("posBottomLeft"), dotClass: "bottom-2 left-2" }, { id: "bottom-right", label: t("posBottomRight"), dotClass: "bottom-2 right-2" }, ]
~~~~



~~~~text
  76 svg viewBox="0 0 24 16" "w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true"
  77   rect width="24" height="16" fill="#FFFFFF"
  78   rect y="2" width="24" height="2" fill="#0038B8"
  79   rect y="12" width="24" height="2" fill="#0038B8"
  80   polygon points="12,5.3 14.3,9.5 9.7,9.5" fill="none" stroke="#0038B8" strokeWidth="0.9"
  81   polygon points="12,10.7 14.3,6.5 9.7,6.5" fill="none" stroke="#0038B8" strokeWidth="0.9"
  86 svg viewBox="0 0 24 16" "w-5 h-3.5 rounded-[2px] border border-white/15 shrink-0" aria-hidden="true"
  87   rect width="24" height="16" fill="#B22234"
  88   rect y="2" width="24" height="1.5" fill="#FFFFFF"
  89   rect y="5" width="24" height="1.5" fill="#FFFFFF"
  90   rect y="8" width="24" height="1.5" fill="#FFFFFF"
  91   rect y="11" width="24" height="1.5" fill="#FFFFFF"
  92   rect y="14" width="24" height="1.5" fill="#FFFFFF"
  93   rect width="10" height="8.5" fill="#3C3B6E"
  98 FlagIL
  99 FlagUS
 188 Globe "w-4 h-4"
 189 Bell "w-4 h-4"
 190 ShieldCheck "w-4 h-4"
 191 Radio "w-4 h-4"
 192 Cpu "w-4 h-4"
 193 Info "w-4 h-4"
 330 div "h-full flex overflow-hidden" → {/* Floating Glass Settings Sub-Sidebar Card (fit-content height) */} {/* Settings Content */}
 332   div "p-5 pe-0 shrink-0 flex flex-col"
 333     nav "w-[224px] h-fit rounded-2xl glass-panel border border-white/10 p-3 space-y-1 shadow-xl"
 334       div "px-3 py-2 text-[13.5px] font-semibold text-studio-text" → {t("settingsTitle")}
 340 [tabs.map] button key={tab.id} type="button" {`relative w-full h-9 px-3 rounded-lg flex items-center gap-2 text-[12.5px] font-medium transition-colors ${ active ? "text-studio-accent" : "text-studio-muted hover:text-studio-text" }`}
 349 [active] motion.div layoutId="active-settings-pill" transition={{ type: "spring", stiffness: 460, damping: 34 }} "absolute inset-0 rounded-lg bg-studio-accent/12 border border-studio-accent/40"
 355   [tabs.map] span "relative z-10" → {tab.icon}
 356   [tabs.map] span "relative z-10 truncate" → {tab.label}
 364   div "flex-1 overflow-y-auto p-6"
 365     motion.div key={activeTab} initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.16, ease: [0.22, 1, 0.36, 1] }} "max-w-2xl space-y-5" → {/* GENERAL */} {/* DEDICATED DESKTOP OVERLAY NOTIFICATIONS TAB */} {/* FULL PROFILE & SECURITY MANAGEMENT */} {/* NETWORK */} {/* PERFORMANCE */} {/* ABOUT */}
 375 [activeTab === "general"] div "p-4 rounded-2xl glass-panel space-y-3"
 376   [activeTab === "general"] div
 377     [activeTab === "general"] h2 "text-[14.5px] font-semibold text-studio-text" → {t("languageLabel")}
 378     [activeTab === "general"] p "text-[12.5px] text-studio-muted mt-0.5" → {t("languageDesc")}
 381   [activeTab === "general"] button type="button" "w-full max-w-xs h-10 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 flex items-center justify-between text-[13px] font-medium text-studio-text transition-colors"
 387     [activeTab === "general"] span "flex items-center gap-2.5" → {selectedLang.flag}
 389       [activeTab === "general"] span  → {selectedLang.label}
 391     [activeTab === "general"] ChevronDown {`w-4 h-4 text-studio-muted transition-transform duration-150 ${ langMenuOpen ? "rotate-180" : "" }`}
 400 [typeof document !== "undefined"] AnimatePresence
 402 [langMenuOpen] motion.div initial={{ opacity: 0, y: -4, scale: 0.98 }} animate={{ opacity: 1, y: 0, scale: 1 }} exit={{ opacity: 0, y: -4, scale: 0.98 }} transition={{ duration: 0.14 }} style={{ position: "fixed", top: menuPos.top, left: menuPos.left, width: menuPos.width, }} "z-[9999] rounded-xl glass-panel border border-studio-borderStrong p-1.5 space-y-1 shadow-2xl"
 419 [LANGUAGE_OPTIONS.map] button key={opt.value} type="button" {`w-full px-3 py-2.5 rounded-lg flex items-center justify-between text-[13px] transition-colors ${ isSelected ? "bg-studio-accent/15 text-studio-accent font-semibold" : "text-studio-text hover:bg-white/[0.06]" }`}
 432   [LANGUAGE_OPTIONS.map] span "flex items-center gap-2.5" → {opt.flag}
 434     [LANGUAGE_OPTIONS.map] span  → {opt.label}
 436 [isSelected] Check "w-3.5 h-3.5 text-studio-accent"
 447 [activeTab === "general"] div "p-4 rounded-2xl glass-panel space-y-3"
 448   [activeTab === "general"] div
 449     [activeTab === "general"] h2 "text-[14.5px] font-semibold text-studio-text" → {t("themeLabel")}
 450     [activeTab === "general"] p "text-[12.5px] text-studio-muted mt-0.5" → {t("themeDesc")}
 452   [activeTab === "general"] div "grid grid-cols-3 gap-2 max-w-sm"
 454 [(["system", "dark", "light"] as ThemeMode[]).map] button key={mode} type="button" {`h-9 px-2.5 rounded-xl border text-[12.5px] font-medium transition-colors ${ themeMode === mode ? "bg-studio-accent/15 border-studio-accent text-studio-accent" : "glass-card text-studio-muted hover:text-studio-text" }`}
 475 [activeTab === "general"] div "p-4 rounded-2xl glass-panel flex items-center justify-between gap-4"
 476   [activeTab === "general"] div
 477     [activeTab === "general"] h2 "text-[14px] font-semibold text-studio-text" → {t("floatingCallBarLabel")}
 480     [activeTab === "general"] p "text-[12px] text-studio-muted mt-0.5" → {t("floatingCallBarDesc")}
 484   [activeTab === "general"] button type="button" role="switch" aria-checked={showFloatingCallBar} {`w-11 h-6 rounded-full p-0.5 transition-colors shrink-0 ${ showFloatingCallBar ? "bg-studio-accent" : "bg-white/15" }`}
 493     [activeTab === "general"] span {`block w-5 h-5 rounded-full bg-white shadow-sm transition-transform duration-150 ${ showFloatingCallBar ? "translate-x-5 rtl:-translate-x-5" : "translate-x-0" }`}
 501 [activeTab === "general"] div "p-4 rounded-2xl glass-panel flex items-center justify-between gap-4"
 502   [activeTab === "general"] div
 503     [activeTab === "general"] h2 "text-[14px] font-semibold text-studio-text" → {t("replayOnboarding")}
 504     [activeTab === "general"] p "text-[12px] text-studio-muted mt-0.5" → {t("replayOnboardingDesc")}
 506   [activeTab === "general"] button type="button" "h-9 px-3.5 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12px] font-semibold flex items-center gap-1.5 shrink-0 transition-colors"
 511     [activeTab === "general"] Sparkles "w-3.5 h-3.5"
 512     [activeTab === "general"] span  → {t("replayOnboarding")}
 522 [activeTab === "notifications"] div "p-4 rounded-2xl glass-panel space-y-3.5"
 523   [activeTab === "notifications"] div
 524     [activeTab === "notifications"] h2 "text-[14.5px] font-semibold text-studio-text" → {t("notifPositionLabel")}
 527     [activeTab === "notifications"] p "text-[12.5px] text-studio-muted mt-0.5" → {t("notifPositionDesc")}
 530   [activeTab === "notifications"] div "grid grid-cols-2 gap-2.5 max-w-md" dir="ltr"
 534 [positionOptions.map] button key={pos.id} type="button" {`relative h-20 rounded-xl border p-2.5 flex items-center justify-center transition-all ${ active ? "bg-studio-accent/12 border-studio-accent text-studio-accent shadow-sm" : "glass-card text-studio-muted hover:text-studio-text hover:border-white/20" }`}
 544   [positionOptions.map] span {`absolute w-7 h-2.5 rounded-sm ${pos.dotClass} ${ active ? "bg-studio-accent" : "bg-white/20" }`}
 549   [positionOptions.map] span "text-[12px] font-medium" → {pos.label}
 557 [activeTab === "notifications"] div "p-4 rounded-2xl glass-panel space-y-3"
 558   [activeTab === "notifications"] div
 559     [activeTab === "notifications"] h2 "text-[14.5px] font-semibold text-studio-text" → {t("notifSoundLabel")}
 562     [activeTab === "notifications"] p "text-[12.5px] text-studio-muted mt-0.5" → {t("notifSoundDesc")}
 565   [activeTab === "notifications"] div "grid grid-cols-1 sm:grid-cols-2 gap-2"
 569 [soundPresets.map] div key={preset.id} {`h-11 px-3 rounded-xl border flex items-center justify-between cursor-pointer transition-colors ${ active ? "bg-studio-accent/12 border-studio-accent text-studio-accent" : "glass-card text-studio-muted hover:text-studio-text" }`}
 578   [soundPresets.map] div "flex items-center gap-2 text-[12.5px] font-medium"
 580 [preset.muted] VolumeX "w-3.5 h-3.5"
 582 [!preset.muted] Volume2 "w-3.5 h-3.5"
 584     [soundPresets.map] span  → {preset.label}
 588 [!preset.muted] button type="button" title="Preview" "w-7 h-7 rounded-lg bg-white/[0.06] hover:bg-studio-accent/20 text-studio-text hover:text-studio-accent flex items-center justify-center transition-colors"
 597   [!preset.muted] Play "w-3 h-3"
 607 [activeTab === "notifications"] div "p-4 rounded-2xl glass-panel space-y-4"
 608   [activeTab === "notifications"] div
 609     [activeTab === "notifications"] h2 "text-[14.5px] font-semibold text-studio-text" → {t("notifAccentLabel")}
 612     [activeTab === "notifications"] p "text-[12.5px] text-studio-muted mt-0.5" → {t("notifAccentDesc")}
 615   [activeTab === "notifications"] div "grid grid-cols-2 sm:grid-cols-4 gap-2"
 619 [ACCENT_OPTIONS.map] button key={opt.id} type="button" {`h-10 px-3 rounded-xl border flex items-center gap-2 text-[12px] font-medium transition-all ${ active ? "bg-white/[0.08] border-white/40 text-studio-text" : "glass-card text-studio-muted hover:text-studio-text" }`}
 629   [ACCENT_OPTIONS.map] span style={{ backgroundColor: opt.hex }} "w-3 h-3 rounded-full shrink-0"
 633   [ACCENT_OPTIONS.map] span "truncate" → {t(opt.labelKey)}
 639   [activeTab === "notifications"] div "pt-3 border-t border-white/10 flex justify-end"
 640     [activeTab === "notifications"] button type="button" "h-10 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12.5px] font-semibold flex items-center gap-2 transition-colors"
 645       [activeTab === "notifications"] BellRing "w-4 h-4"
 646       [activeTab === "notifications"] span  → {t("sendTestNotification")}
 655 [activeTab === "security"] div "space-y-5" → {/* Visual Identity Banner + Avatar Card */} {/* Secure Password Change */} {/* Backup Export / Import & Lock */} {/* Danger Zone: Delete Profile */}
 657   [activeTab === "security"] div "rounded-2xl glass-panel overflow-hidden"
 658     [activeTab === "security"] div "relative h-28 bg-gradient-to-r from-[#0B1F3A] via-[#102A4C] to-[#081529]"
 660 [identity.bannerDataUrl] img src={identity.bannerDataUrl} alt="Profile Banner" "w-full h-full object-cover"
 666       [activeTab === "security"] div "absolute top-2.5 end-2.5 flex items-center gap-1.5"
 667         [activeTab === "security"] button type="button" "h-7 px-2.5 rounded-lg bg-black/55 hover:bg-black/75 border border-white/15 text-[11px] font-medium text-white flex items-center gap-1.5 backdrop-blur-md transition-colors"
 672           [activeTab === "security"] ImageIcon "w-3 h-3"
 673           [activeTab === "security"] span  → {t("changeBanner")}
 676 [identity.bannerDataUrl] button type="button" "h-7 px-2 rounded-lg bg-black/55 hover:bg-studio-crimson/80 border border-white/15 text-[11px] text-white backdrop-blur-md transition-colors" → {t("removeBanner")}
 687     [activeTab === "security"] div "px-5 pb-5" → {/* Change Username Form */}
 688       [activeTab === "security"] div "flex items-start justify-between gap-4 mb-4"
 689         [activeTab === "security"] div "flex items-start gap-3.5 min-w-0"
 690           [activeTab === "security"] div "relative -mt-9 shrink-0"
 692 [identity.avatarDataUrl] img src={identity.avatarDataUrl} alt={identity.username} "w-[72px] h-[72px] rounded-2xl object-cover border-2 border-studio-canvas shadow-xl"
 698 [!identity.avatarDataUrl] div dir="auto" "w-[72px] h-[72px] rounded-2xl bg-studio-surface border-2 border-studio-canvas text-studio-accent font-sans text-[22px] font-bold leading-none tracking-normal flex items-center justify-center px-1 shadow-xl select-none" → {identity.username.trim().slice(0, 2).toUpperCase()}
 706           [activeTab === "security"] div "pt-2.5 min-w-0"
 707             [activeTab === "security"] div "text-[16px] font-bold text-studio-text leading-snug truncate" → {identity.username}
 710             [activeTab === "security"] div "text-[11.5px] text-studio-muted mt-0.5" → {t("encryptionSpec")}
 716         [activeTab === "security"] div "flex items-center gap-1.5 pt-2.5 shrink-0"
 717           [activeTab === "security"] button type="button" "h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[11.5px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
 722             [activeTab === "security"] Camera "w-3.5 h-3.5 text-studio-accent"
 723             [activeTab === "security"] span  → {t("changeAvatar")}
 726 [identity.avatarDataUrl] button type="button" "h-8 px-2.5 rounded-lg glass-card hover:border-studio-crimson/50 text-[11.5px] text-studio-muted hover:text-studio-crimson transition-colors" → {t("removeAvatar")}
 738       [activeTab === "security"] form "flex items-center gap-2.5"
 739         [activeTab === "security"] input type="text" value={editName} placeholder={t("usernamePlaceholder")} "flex-1 h-9 px-3 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
 746         [activeTab === "security"] button type="submit" "h-9 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12px] font-semibold transition-colors" → {t("saveUsername")}
 755 [profileFeedback] div {`mt-3 px-3 py-2 rounded-lg text-[12px] border ${ profileFeedback.ok ? "bg-studio-emerald/10 border-studio-emerald/40 text-studio-emerald" : "bg-studio-crimson/10 border-studio-crimson/40 text-studio-crimson" }`} → {profileFeedback.text}
 769   [activeTab === "security"] form "p-4 rounded-2xl glass-panel space-y-3"
 770     [activeTab === "security"] div "flex items-center gap-2"
 771       [activeTab === "security"] KeyRound "w-4 h-4 text-studio-accent"
 772       [activeTab === "security"] div
 773         [activeTab === "security"] h3 "text-[14px] font-semibold text-studio-text" → {t("changePasswordTitle")}
 776         [activeTab === "security"] p "text-[12px] text-studio-muted" → {t("changePasswordDesc")}
 780     [activeTab === "security"] div "grid grid-cols-1 sm:grid-cols-3 gap-2.5"
 781       [activeTab === "security"] input type="password" value={currentPw} placeholder={t("currentPasswordLabel")} "h-9 px-3 rounded-xl glass-card text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
 788       [activeTab === "security"] input type="password" value={newPw} placeholder={t("newPasswordLabel")} "h-9 px-3 rounded-xl glass-card text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
 795       [activeTab === "security"] input type="password" value={confirmPw} placeholder={t("confirmPasswordLabel")} "h-9 px-3 rounded-xl glass-card text-[12.5px] text-studio-text outline-none focus:border-studio-accent"
 805 [pwFeedback] div {`px-3 py-2 rounded-lg text-[12px] border ${ pwFeedback.ok ? "bg-studio-emerald/10 border-studio-emerald/40 text-studio-emerald" : "bg-studio-crimson/10 border-studio-crimson/40 text-studio-crimson" }`} → {pwFeedback.text}
 816     [activeTab === "security"] div "flex justify-end"
 817       [activeTab === "security"] button type="submit" "h-9 px-4 rounded-xl bg-studio-accent/15 border border-studio-accent/40 text-studio-accent hover:bg-studio-accent/25 text-[12px] font-semibold transition-colors" → {t("updatePasswordBtn")}
 827   [activeTab === "security"] div "p-4 rounded-2xl glass-panel flex flex-wrap items-center justify-between gap-2.5"
 828     [activeTab === "security"] div "flex items-center gap-2"
 829       [activeTab === "security"] button type="button" "h-9 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 text-[12px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
 834         [activeTab === "security"] Download "w-3.5 h-3.5 text-studio-accent"
 835         [activeTab === "security"] span  → {t("exportProfile")}
 837       [activeTab === "security"] button type="button" "h-9 px-3.5 rounded-xl glass-card hover:border-studio-accent/50 text-[12px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
 842         [activeTab === "security"] Upload "w-3.5 h-3.5 text-studio-accent"
 843         [activeTab === "security"] span  → {t("importProfile")}
 847     [activeTab === "security"] button type="button" "h-9 px-3.5 rounded-xl bg-white/[0.05] hover:bg-white/[0.1] border border-white/15 text-[12px] font-medium text-studio-text flex items-center gap-1.5 transition-colors"
 852       [activeTab === "security"] LogOut "w-3.5 h-3.5"
 853       [activeTab === "security"] span  → {t("signOutAndLock")}
 858   [activeTab === "security"] form "p-4 rounded-2xl bg-studio-crimson/[0.06] border border-studio-crimson/35 space-y-3"
 862     [activeTab === "security"] div "flex items-center gap-2 text-studio-crimson"
 863       [activeTab === "security"] AlertTriangle "w-4 h-4 shrink-0"
 864       [activeTab === "security"] h3 "text-[14px] font-semibold" → {t("dangerZoneTitle")}
 866     [activeTab === "security"] p "text-[12px] text-studio-muted" → {t("dangerZoneDesc")}
 868     [activeTab === "security"] div "flex flex-col sm:flex-row items-stretch sm:items-center gap-2.5"
 869       [activeTab === "security"] input type="password" value={deletePw} placeholder={t("deleteProfileConfirmHint")} "flex-1 h-9 px-3 rounded-xl bg-black/25 border border-studio-crimson/35 text-[12.5px] text-studio-text outline-none focus:border-studio-crimson"
 876       [activeTab === "security"] button type="submit" "h-9 px-4 rounded-xl bg-studio-crimson/20 hover:bg-studio-crimson/30 border border-studio-crimson/50 text-studio-crimson text-[12px] font-semibold flex items-center justify-center gap-1.5 shrink-0 transition-colors"
 880         [activeTab === "security"] Trash2 "w-3.5 h-3.5"
 881         [activeTab === "security"] span  → {t("deleteProfileBtn")}
 886 [deleteError] div "text-[12px] text-studio-crimson" → {deleteError}
 894 [activeTab === "network"] div "space-y-4"
 895   [activeTab === "network"] div "p-4 rounded-2xl glass-panel flex items-center justify-between"
 896     [activeTab === "network"] div
 897       [activeTab === "network"] div "text-[14px] font-semibold text-studio-text" → {t("networkStatusLabel")}
 900       [activeTab === "network"] div "font-mono text-[11.5px] text-studio-muted mt-0.5" → {t("localNodeIp")} :
 901         [activeTab === "network"] span "ltr-isolate" → {selfIp || "—"}
 904     [activeTab === "network"] span {`text-[11.5px] font-medium px-2.5 py-1 rounded-lg border ${ tailscaleConnected ? "bg-studio-emerald/10 border-studio-emerald/40 text-studio-emerald" : "bg-studio-crimson/10 border-studio-crimson/40 text-studio-crimson" }`} → {tailscaleConnected ? t("tailscaleOnline") : t("tailscaleOffline")}
 915   [activeTab === "network"] div "p-4 rounded-2xl glass-panel"
 916     [activeTab === "network"] div "text-[14px] font-semibold text-studio-text" → {t("autoDiscoveryLabel")}
 919     [activeTab === "network"] p "text-[12.5px] text-studio-muted mt-1 leading-relaxed" → {t("autoDiscoveryDesc")}
 928 [activeTab === "performance"] div "space-y-4"
 929   [activeTab === "performance"] div "p-4 rounded-2xl glass-panel space-y-3"
 930     [activeTab === "performance"] div
 931       [activeTab === "performance"] h2 "text-[14px] font-semibold text-studio-text" → {t("pollIntervalLabel")}
 934       [activeTab === "performance"] p "text-[12.5px] text-studio-muted mt-0.5" → {t("pollIntervalDesc")}
 936     [activeTab === "performance"] div "grid grid-cols-3 gap-2 max-w-xs"
 938 [[5000, 10000, 20000].map] button key={ms} type="button" {`h-9 rounded-xl border font-mono text-[12px] transition-colors ltr-isolate ${ pollIntervalMs === ms ? "bg-studio-accent/15 border-studio-accent text-studio-accent" : "glass-card text-studio-muted" }`} → {ms / 1000} s
 954   [activeTab === "performance"] div "p-4 rounded-2xl glass-panel flex items-center justify-between gap-4"
 955     [activeTab === "performance"] div
 956       [activeTab === "performance"] div "text-[14px] font-semibold text-studio-text" → {t("lowResourceLabel")}
 959       [activeTab === "performance"] p "text-[12.5px] text-studio-muted mt-0.5" → {t("lowResourceDesc")}
 961     [activeTab === "performance"] button type="button" {`w-11 h-6 rounded-full p-0.5 transition-colors shrink-0 ${ lowResourceMode ? "bg-studio-accent" : "bg-studio-borderStrong" }`}
 968       [activeTab === "performance"] div {`w-5 h-5 rounded-full bg-white transition-transform ${ lowResourceMode ? "translate-x-5 rtl:-translate-x-5" : "translate-x-0" }`}
 980 [activeTab === "about"] div "p-6 rounded-2xl glass-panel space-y-5"
 981   [activeTab === "about"] div "flex items-center gap-4"
 982     [activeTab === "about"] img src={raLogo} alt="R&A Studio" "w-16 h-16 rounded-2xl border border-white/15 object-cover shadow-lg shrink-0"
 987     [activeTab === "about"] div
 988       [activeTab === "about"] div "flex items-center gap-2.5"
 989         [activeTab === "about"] h2 "text-[20px] font-bold text-studio-text ltr-isolate" → {STUDIO_NAME}
 992         [activeTab === "about"] span "font-mono text-[10px] uppercase tracking-wider px-2 py-0.5 rounded-md bg-studio-accent/15 border border-studio-accent/40 text-studio-accent ltr-isolate" → {STUDIO_VERSION}
 996       [activeTab === "about"] p "text-[12px] text-studio-muted mt-0.5" → {t("aboutTitle")}
1000   [activeTab === "about"] p "text-[13.5px] text-studio-text/90 leading-relaxed" → {t("aboutDescription")}
1004   [activeTab === "about"] div "pt-4 border-t border-white/10 grid grid-cols-1 sm:grid-cols-2 gap-3"
1005     [activeTab === "about"] div "p-3 rounded-xl glass-card"
1006       [activeTab === "about"] div "text-[11px] text-studio-subtle" → {t("aboutVersionLabel")}
1007       [activeTab === "about"] div "font-mono text-[13px] font-semibold text-studio-text mt-0.5 ltr-isolate" → {STUDIO_VERSION}
1011     [activeTab === "about"] div "p-3 rounded-xl glass-card"
1012       [activeTab === "about"] div "text-[11px] text-studio-subtle" → {t("aboutArchitectureLabel")}
1013       [activeTab === "about"] div "text-[12.5px] font-medium text-studio-text mt-0.5" → {t("aboutArchitectureValue")}
~~~~


<a id="entry-24"></a>

### SnapshotsTimelineView · studio-ui

studio-ui/src/components/views/SnapshotsTimelineView.tsx


~~~~text
  45 div "h-full overflow-y-auto p-6 space-y-5" → {/* Create New Snapshot with Version Note */} {/* Timeline List */}
  46   div
  47     h1 "text-[18px] font-semibold text-studio-text" → {t("timelineTitle")}
  48     p "text-[13px] text-studio-muted mt-0.5" → {t("timelineSubtitle")}
  52   form "p-4 rounded-2xl glass-panel flex flex-col sm:flex-row gap-2.5"
  53     input type="text" value={newNote} placeholder={t("timelineNotePlaceholder")} "flex-1 h-10 px-3.5 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
  60     button type="submit" disabled={!watchedFolder} "h-10 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[12.5px] font-semibold flex items-center justify-center gap-2 shrink-0 transition-colors disabled:opacity-40"
  65       Archive "w-4 h-4"
  66       span  → {t("timelineCreateBtn")}
  71 [snapshots.length > 0] label "block"
  72   [snapshots.length > 0] span "sr-only" → {t("timelineSearch")}
  73   [snapshots.length > 0] input type="search" value={search} placeholder={t("timelineSearch")} "w-full h-10 px-3.5 rounded-xl glass-card text-[13px] text-studio-text outline-none focus:border-studio-accent"
  84 [snapshots.length > 0] details "rounded-xl glass-card p-3.5 text-[12.5px] text-studio-muted"
  85   [snapshots.length > 0] summary "cursor-pointer font-medium text-studio-text" → {t("timelineRestoreHelpTitle")}
  86   [snapshots.length > 0] p "mt-2 leading-relaxed" → {t("timelineRestoreHelp")}
  92 [snapshots.length === 0] div "py-16 rounded-2xl glass-panel text-center space-y-2"
  93   [snapshots.length === 0] History "w-8 h-8 text-studio-accent/70 mx-auto"
  94   [snapshots.length === 0] div "text-[14px] font-semibold text-studio-text" → {t("timelineEmptyTitle")}
  97   [snapshots.length === 0] p "text-[12.5px] text-studio-muted max-w-md mx-auto" → {t("timelineEmptyDesc")}
 102 [!snapshots.length === 0 & visibleSnapshots.length === 0] p role="status" "py-10 rounded-2xl glass-panel text-center text-[13px] text-studio-muted" → {t("timelineNoSearchResults")}
 106 [!snapshots.length === 0 & !visibleSnapshots.length === 0] div "space-y-3"
 108 [visibleSnapshots.map] div key={snap.id} "p-4 rounded-2xl glass-panel flex flex-col md:flex-row md:items-center justify-between gap-4"
 112   [visibleSnapshots.map] div "space-y-1.5 min-w-0 flex-1"
 113     [visibleSnapshots.map] div "flex flex-wrap items-center gap-2"
 114       [visibleSnapshots.map] Archive "w-4 h-4 text-studio-accent shrink-0"
 115       [visibleSnapshots.map] span "font-mono text-[13px] font-semibold text-studio-text truncate ltr-isolate" → {snap.fileName}
 118       [visibleSnapshots.map] span "font-mono text-[10.5px] px-2 py-0.5 rounded bg-white/[0.06] text-studio-muted ltr-isolate" → {formatBytes(snap.sizeBytes)}
 123     [visibleSnapshots.map] div "text-[11.5px] text-studio-subtle flex flex-wrap items-center gap-2"
 124       [visibleSnapshots.map] span  → {t("timelineAuthorLabel")} : {snap.author}
 127       [visibleSnapshots.map] span  → ·
 128       [visibleSnapshots.map] span "ltr-isolate" → {new Date(snap.timestamp).toLocaleString(language === "he" ? "he-IL" : "en-US")}
 133     [visibleSnapshots.map] input type="text" value={snap.note} placeholder={t("timelineAddNoteInline")} "w-full max-w-md h-8 px-2.5 rounded-lg bg-white/[0.03] border border-white/10 text-[12px] text-studio-text placeholder:text-studio-subtle outline-none focus:border-studio-accent"
 142   [visibleSnapshots.map] div "flex items-center gap-2 shrink-0"
 143     [visibleSnapshots.map] button type="button" disabled={!snap.filePath} "h-9 px-3 rounded-xl glass-card hover:border-studio-accent/50 text-[12px] font-medium text-studio-text flex items-center gap-1.5 disabled:opacity-40 transition-colors"
 149       [visibleSnapshots.map] FolderOpen "w-3.5 h-3.5 text-studio-accent"
 150       [visibleSnapshots.map] span  → {t("timelineOpenFolder")}
~~~~


<a id="entry-25"></a>

### VoiceScreenView · studio-ui

studio-ui/src/components/views/VoiceScreenView.tsx


~~~~text
 129 div "h-full flex flex-col overflow-hidden relative" → {/* Fixed Symmetrical Floating Bottom Control Bar */}
 130   ScreenShareStage stream={activeScreenStream} peerLabel={peerDisplayName || t("teammateLabel")} isLocalPreview={isLocalScreenPreview} → {/* Fixed Symmetrical Floating Bottom Control Bar */}
 137   div "flex-1 overflow-y-auto p-6 pb-24 space-y-5" → {/* Mandatory Tailscale Prerequisite Notice */} {/* Live Participants Stage (Shown when in a call or connected to a peer) */} {/* Online Tailscale Peers */}
 138     div "flex flex-wrap items-center justify-between gap-3"
 139       div
 140         h1 "text-[18px] font-semibold text-studio-text" → {t("commsTitle")}
 141         p "text-[13px] text-studio-muted mt-0.5" → {t("commsSubtitle")}
 145 [voiceActive] div "flex items-center gap-2 px-3 py-1.5 rounded-xl bg-studio-emerald/10 border border-studio-emerald/35"
 146   [voiceActive] span "w-2 h-2 rounded-full bg-studio-emerald"
 147   [voiceActive] span "text-[12px] font-semibold text-studio-emerald" → {t("activeCallFloatingTitle")}
 150   [voiceActive] span "font-mono text-[12px] text-studio-emerald tabular-nums ltr-isolate" → {formatCallTime(callStartedAt, now)}
 155 [!voiceActive] button type="button" disabled={!tailscaleConnected} title={!tailscaleConnected ? t("tailscaleRequiredCallDesc") : undefined} "h-10 px-4 rounded-xl bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk text-[13px] font-semibold flex items-center gap-2 transition-colors disabled:opacity-40 disabled:cursor-not-allowed"
 162   [!voiceActive] Phone "w-4 h-4"
 163   [!voiceActive] span  → {t("startVoiceCall")}
 170 [!tailscaleConnected] div "p-4 rounded-2xl bg-studio-amber/10 border border-studio-amber/35 flex flex-wrap items-center justify-between gap-3"
 171   [!tailscaleConnected] div "flex items-start gap-3 min-w-0"
 172     [!tailscaleConnected] div "w-9 h-9 rounded-xl bg-studio-amber/15 border border-studio-amber/35 text-studio-amber flex items-center justify-center shrink-0"
 173       [!tailscaleConnected] AlertTriangle "w-4 h-4"
 175     [!tailscaleConnected] div "min-w-0"
 176       [!tailscaleConnected] div "text-[13.5px] font-semibold text-studio-text" → {t("tailscaleRequiredCallTitle")}
 179       [!tailscaleConnected] p "text-[12px] text-studio-muted mt-0.5" → {t("tailscaleRequiredCallDesc")}
 184   [!tailscaleConnected] div "flex items-center gap-2 shrink-0"
 185     [!tailscaleConnected] button type="button" "h-8 px-3 rounded-lg glass-card hover:border-studio-accent/50 text-[12px] text-studio-text flex items-center gap-1.5 transition-colors"
 190       [!tailscaleConnected] RefreshCw "w-3.5 h-3.5"
 191       [!tailscaleConnected] span  → {t("refreshPeers")}
 193     [!tailscaleConnected] button type="button" "h-8 px-3.5 rounded-lg bg-studio-amber/20 hover:bg-studio-amber/30 border border-studio-amber/40 text-studio-amber text-[12px] font-semibold transition-colors" → {t("openNetworkSettingsBtn")}
 206 [(voiceActive || connectedPeer)] div "grid grid-cols-1 sm:grid-cols-2 gap-3.5" → {/* Local Participant Card (You) */} {/* Remote Teammate Card */}
 208   [(voiceActive || connectedPeer)] div {`p-4 rounded-2xl glass-panel border transition-all flex items-center justify-between gap-4 ${ localSpeaking ? "border-studio-emerald/70" : "border-white/10" }`} → {/* Participant Status Icons */}
 213     [(voiceActive || connectedPeer)] div "flex items-center gap-3.5 min-w-0"
 215 [avatarDataUrl] img src={avatarDataUrl} alt={username} {`w-12 h-12 rounded-2xl object-cover border-2 shrink-0 transition-all ${ localSpeaking ? "border-studio-emerald ring-2 ring-studio-emerald/35" : "border-white/15" }`}
 225 [!avatarDataUrl] div dir="auto" {`w-12 h-12 rounded-2xl bg-studio-surface text-studio-accent font-sans text-[16px] font-bold leading-none flex items-center justify-center border-2 shrink-0 transition-all ${ localSpeaking ? "border-studio-emerald ring-2 ring-studio-emerald/35" : "border-white/15" }`} → {username.trim().slice(0, 2).toUpperCase()}
 237       [(voiceActive || connectedPeer)] div "min-w-0"
 238         [(voiceActive || connectedPeer)] div "flex items-center gap-1.5"
 239           [(voiceActive || connectedPeer)] span "text-[14px] font-semibold text-studio-text truncate" → {username}
 242           [(voiceActive || connectedPeer)] span "text-[11px] text-studio-subtle" → ( {t("youLabel")} )
 244         [(voiceActive || connectedPeer)] div "text-[11.5px] text-studio-muted mt-0.5"
 259     [(voiceActive || connectedPeer)] div "flex items-center gap-1.5 shrink-0"
 261 [isSharingScreen] span title={t("sharingScreenBadge")} "w-7 h-7 rounded-lg bg-studio-accent/15 border border-studio-accent/40 text-studio-accent flex items-center justify-center"
 265   [isSharingScreen] MonitorUp "w-3.5 h-3.5"
 269 [micMuted] span title={t("micMuted")} "w-7 h-7 rounded-lg bg-studio-crimson/15 border border-studio-crimson/40 text-studio-crimson flex items-center justify-center"
 273   [micMuted] MicOff "w-3.5 h-3.5"
 277 [deafened] span title={t("deafenActive")} "w-7 h-7 rounded-lg bg-studio-crimson/15 border border-studio-crimson/40 text-studio-crimson flex items-center justify-center"
 281   [deafened] HeadphoneOff "w-3.5 h-3.5"
 289 [connectedPeer] div "p-4 rounded-2xl glass-panel border border-white/10 flex items-center justify-between gap-4"
 290   [connectedPeer] div "flex items-center gap-3.5 min-w-0"
 291     [connectedPeer] div dir="auto" "w-12 h-12 rounded-2xl bg-studio-accent/15 border-2 border-studio-accent/40 text-studio-accent font-sans text-[16px] font-bold leading-none flex items-center justify-center shrink-0" → {peerDisplayName.trim().slice(0, 2).toUpperCase()}
 297     [connectedPeer] div "min-w-0"
 298       [connectedPeer] div "text-[14px] font-semibold text-studio-text truncate" → {peerDisplayName}
 301       [connectedPeer] div "font-mono text-[11px] text-studio-muted mt-0.5 ltr-isolate" → {connectedPeer.tailscaleIp}
 306   [connectedPeer] span "px-2.5 py-1 rounded-lg bg-studio-emerald/15 border border-studio-emerald/35 text-[11px] font-medium text-studio-emerald shrink-0" → {t("statusOnline")}
 315 [active && (camera.localStream || camera.remoteStream)] div "grid grid-cols-1 gap-3.5 sm:grid-cols-2"
 316 [camera.remoteStream] CallCameraVideo stream={camera.remoteStream} label={peerDisplayName || video.remote}
 317 [camera.localStream] CallCameraVideo stream={camera.localStream} label={video.local} local
 320 [camera.error] p role="alert" "text-[12px] text-studio-crimson" → {video.failed}
 323     div "rounded-2xl glass-panel overflow-hidden"
 324       div "px-4 py-3 border-b border-white/10 flex items-center justify-between"
 325         div "flex items-center gap-2"
 326           Radio "w-4 h-4 text-studio-accent"
 327           span "text-[13px] font-semibold text-studio-text" → {t("tailscalePeers")}
 330           span "font-mono text-[10.5px] px-1.5 py-0.5 rounded bg-studio-emerald/15 text-studio-emerald tabular-nums" → {peers.length}
 334         button type="button" "h-7 px-2.5 rounded-lg glass-card hover:border-studio-accent/50 text-[11.5px] text-studio-muted hover:text-studio-text flex items-center gap-1.5"
 339           RefreshCw "w-3 h-3"
 340           span  → {t("refreshPeers")}
 344       div "p-3.5 grid grid-cols-1 md:grid-cols-2 gap-3"
 346 [peers.length === 0] div "col-span-2 py-8 text-center space-y-1"
 347   [peers.length === 0] div "text-[13.5px] font-medium text-studio-text" → {t("noOnlinePeersTitle")}
 350   [peers.length === 0] div "text-[12px] text-studio-muted" → {t("noOnlinePeersDesc")}
 357 [!peers.length === 0 & peers.map] div key={peer.tailscaleIp} {`p-3.5 rounded-xl border flex items-center justify-between gap-3 ${ isConnected ? "bg-studio-emerald/10 border-studio-emerald/40" : "glass-card" }`}
 365   [!peers.length === 0 & peers.map] div "min-w-0"
 366     [!peers.length === 0 & peers.map] div "flex items-center gap-2"
 367       [!peers.length === 0 & peers.map] span "w-2 h-2 rounded-full bg-studio-emerald shrink-0"
 368       [!peers.length === 0 & peers.map] span "text-[13.5px] font-semibold text-studio-text truncate ltr-isolate" → {peer.displayName || peer.hostName}
 372     [!peers.length === 0 & peers.map] div "mt-1 font-mono text-[11px] text-studio-muted ltr-isolate inline-flex items-center gap-1.5"
 373       [!peers.length === 0 & peers.map] span  → {peer.tailscaleIp}
 374       [!peers.length === 0 & peers.map] span  → ·
 375       [!peers.length === 0 & peers.map] span  → {peer.os}
 380 [isConnected] button type="button" "h-8 px-3 rounded-lg bg-studio-crimson/15 border border-studio-crimson/40 text-studio-crimson text-[12px] font-medium flex items-center gap-1.5 shrink-0"
 385   [isConnected] Unplug "w-3.5 h-3.5"
 386   [isConnected] span  → {t("disconnect")}
 389 [!isConnected] button type="button" "h-8 px-3.5 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] shrink-0 transition-colors" → {t("connect")}
 406   div "pointer-events-none absolute inset-x-0 bottom-4 flex justify-center px-4 z-20"
 407     div "pointer-events-auto px-3 py-2 rounded-2xl bg-[#0B111A]/95 border border-white/15 shadow-2xl flex items-center gap-2"
 408       button type="button" title={micMuted ? t("unmuteMicAction") : t("muteMicAction")} {`h-10 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors ${ micMuted ? "bg-studio-crimson/15 border-studio-crimson/50 text-studio-crimson" : "bg-white/[0.04] hover:bg-white/[0.08] border-white/10 text-white" }`}
 418 [micMuted] MicOff "w-4 h-4 shrink-0"
 418 [!micMuted] Mic "w-4 h-4 shrink-0"
 419         span "hidden sm:inline" → {micMuted ? t("unmuteMicAction") : t("muteMicAction")}
 424       button type="button" title={deafened ? t("undeafenAction") : t("deafenAction")} {`h-10 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors ${ deafened ? "bg-studio-crimson/15 border-studio-crimson/50 text-studio-crimson" : "bg-white/[0.04] hover:bg-white/[0.08] border-white/10 text-white" }`}
 435 [deafened] HeadphoneOff "w-4 h-4 shrink-0"
 437 [!deafened] Headphones "w-4 h-4 shrink-0"
 439         span "hidden sm:inline" → {deafened ? t("undeafenAction") : t("deafenAction")}
 444       button type="button" disabled={!voiceActive} title={ !voiceActive ? t("screenShareRequiresCall") : isSharingScreen ? t("stopScreenShare") : t("shareScreen") } {`h-10 px-3.5 rounded-xl border text-[12.5px] font-medium flex items-center gap-2 transition-colors disabled:opacity-35 disabled:cursor-not-allowed ${ isSharingScreen ? "bg-studio-accent/20 border-studio-accent text-studio-accent" : "bg-white/[0.04] hover:bg-white/[0.08] border-white/10 text-white" }`}
 461         MonitorUp "w-4 h-4 shrink-0"
 462         span "hidden sm:inline" → {isSharingScreen ? t("stopScreenShare") : t("shareScreen")}
 467       button type="button" disabled={!cameraAvailable || camera.starting} aria-label={cameraButtonLabel} aria-pressed={Boolean(camera.localStream)} title={cameraAvailable ? cameraButtonLabel : video.unavailable} {`flex h-10 items-center gap-2 rounded-xl border px-3 text-[12.5px] font-medium transition-colors disabled:opacity-35 ${ camera.localStream ? "border-studio-accent bg-studio-accent/20 text-studio-accent" : "border-white/10 bg-white/[0.04] text-white hover:bg-white/[0.08]" }`}
 480 [camera.localStream] Video "w-4 h-4 shrink-0"
 480 [!camera.localStream] VideoOff "w-4 h-4 shrink-0"
 483       div "w-px h-6 bg-white/10 mx-0.5"
 485       button type="button" disabled={!voiceActive && !tailscaleConnected} title={ !voiceActive && !tailscaleConnected ? t("tailscaleRequiredCallDesc") : voiceActive ? t("endVoiceCall") : t("startVoiceCall") } {`h-10 px-4 rounded-xl border text-[12.5px] font-semibold flex items-center gap-2 transition-colors disabled:opacity-40 disabled:cursor-not-allowed ${ voiceActive ? "bg-studio-crimson hover:bg-rose-600 border-studio-crimson text-white" : "bg-studio-emerald/20 hover:bg-studio-emerald/30 border-studio-emerald/50 text-studio-emerald" }`}
 503 [voiceActive] PhoneOff "w-4 h-4 shrink-0"
 505 [!voiceActive] Phone "w-4 h-4 shrink-0"
 507         span  → {voiceActive ? t("endVoiceCall") : t("startVoiceCall")}
 512   ScreenPickerModal open={pickerOpen} sources={screenSources} loading={loadingSources} → {/* Fixed Symmetrical Floating Bottom Control Bar */}
~~~~


<a id="entry-26"></a>

### WorkspaceView · studio-ui

studio-ui/src/components/views/WorkspaceView.tsx
Bindings

~~~~text
55 columns: Array<{ id: BoardColumnId; label: string; dot: string }> = [ { id: "todo", label: t("colTodo"), dot: "bg-studio-muted" }, { id: "in_progress", label: t("colInProgress"), dot: "bg-studio-accent" }, { id: "done", label: t("colDone"), dot: "bg-studio-emerald" }, ]
~~~~



~~~~text
 100 div data-tour="workspace-main" "h-full flex overflow-hidden" → {/* Collapsible Quick Code Chat */}
 101   div "flex-1 min-w-0 flex flex-col" → {/* Header */} {/* Inline Card Composer */} {/* Clean Empty State vs. 3-Column Glass Board */}
 103     div "h-12 px-5 border-b border-white/10 bg-white/[0.015] flex items-center justify-between shrink-0"
 104       div "flex items-center gap-3"
 105         h1 "text-[14.5px] font-semibold text-studio-text" → {t("boardTitle")}
 106         span "font-mono text-[11px] text-studio-subtle tabular-nums" → {cards.length} {t("boardItemsCount")}
 111       div "flex items-center gap-2"
 112         button type="button" {`h-8 px-3 rounded-lg border text-[12px] font-medium flex items-center gap-1.5 transition-colors ${ chatOpen ? "bg-studio-accent/15 border-studio-accent/50 text-studio-accent" : "glass-card text-studio-muted hover:text-studio-text" }`}
 121           MessageSquareCode "w-3.5 h-3.5"
 122           span  → {t("quickChat")}
 125         button type="button" "h-8 px-3.5 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12px] flex items-center gap-1.5 transition-colors"
 135           Plus "w-3.5 h-3.5"
 136           span  → {t("newCard")}
 142     AnimatePresence
 144 [composerOpen] motion.form initial={{ opacity: 0, y: -8 }} animate={{ opacity: 1, y: 0 }} exit={{ opacity: 0, y: -8 }} transition={{ duration: 0.16 }} "p-4 border-b border-white/10 glass-panel border-x-0 border-t-0 space-y-2.5"
 152   [composerOpen] div "flex items-center gap-2"
 153     [composerOpen] button type="button" {`h-7 px-2.5 rounded-md border text-[11.5px] flex items-center gap-1.5 ${ kind === "note" ? "bg-studio-accent/15 border-studio-accent text-studio-accent" : "glass-card text-studio-muted" }`}
 162       [composerOpen] StickyNote "w-3 h-3"
 163       [composerOpen] span  → {t("cardNote")}
 165     [composerOpen] button type="button" {`h-7 px-2.5 rounded-md border text-[11.5px] flex items-center gap-1.5 ${ kind === "code" ? "bg-studio-accent/15 border-studio-accent text-studio-accent" : "glass-card text-studio-muted" }`}
 174       [composerOpen] Code2 "w-3 h-3"
 175       [composerOpen] span  → {t("cardCode")}
 177     [composerOpen] select value={column} "h-7 px-2.5 rounded-md bg-studio-surface border border-white/10 text-[11.5px] text-studio-text outline-none"
 182       [composerOpen] option value="todo" → {t("colTodo")}
 183       [composerOpen] option value="in_progress" → {t("colInProgress")}
 184       [composerOpen] option value="done" → {t("colDone")}
 188   [composerOpen] input type="text" autoFocus dir="auto" value={title} placeholder={t("cardTitlePlaceholder")} "w-full h-9 px-3 rounded-lg bg-studio-surface/90 border border-white/10 text-[13px] text-studio-text outline-none focus:border-studio-accent"
 197   [composerOpen] textarea rows={3} dir={kind === "code" ? "ltr" : "auto"} value={body} placeholder={kind === "code" ? t("cardBodyCodePlaceholder") : t("cardBodyNotePlaceholder")} {`w-full p-2.5 rounded-lg bg-studio-surface/90 border border-white/10 text-[12.5px] text-studio-text outline-none focus:border-studio-accent resize-none ${ kind === "code" ? "font-mono text-[11.5px] text-left" : "" }`}
 207   [composerOpen] div "flex justify-end gap-2"
 208     [composerOpen] button type="button" "h-8 px-3 rounded-lg glass-card text-[12px] text-studio-muted" → {t("cancel")}
 215     [composerOpen] button type="submit" "h-8 px-4 rounded-lg bg-studio-accent text-studio-accentInk font-semibold text-[12px]" → {editingCardId ? t("editCard") : t("createCard")}
 228 [cards.length === 0 && !composerOpen] div "flex-1 flex flex-col items-center justify-center p-8 text-center"
 229   [cards.length === 0 && !composerOpen] div "w-14 h-14 rounded-2xl glass-card flex items-center justify-center mb-4"
 230     [cards.length === 0 && !composerOpen] LayoutGrid "w-6 h-6 text-studio-accent"
 232   [cards.length === 0 && !composerOpen] h2 "text-[16px] font-semibold text-studio-text" → {t("emptyBoardTitle")}
 233   [cards.length === 0 && !composerOpen] p "text-[13px] text-studio-muted mt-1 max-w-sm leading-relaxed" → {t("emptyBoardDesc")}
 236   [cards.length === 0 && !composerOpen] button type="button" "mt-5 h-9 px-4 rounded-lg bg-studio-accent hover:bg-studio-accentHover text-studio-accentInk font-semibold text-[12.5px] flex items-center gap-1.5 transition-colors"
 241     [cards.length === 0 && !composerOpen] Plus "w-4 h-4"
 242     [cards.length === 0 && !composerOpen] span  → {t("newCard")}
 246 [!cards.length === 0 && !composerOpen] div "flex-1 min-h-0 grid grid-cols-3 gap-4 p-4 overflow-hidden"
 250 [columns.map] div key={col.id} {`flex flex-col min-h-0 rounded-2xl transition-colors ${ dragOverCol === col.id ? "glass-panel border-studio-accent/60" : "glass-panel" }`}
 269   [columns.map] div "px-4 py-3 border-b border-white/10 flex items-center justify-between"
 270     [columns.map] div "flex items-center gap-2"
 271       [columns.map] span {`w-2 h-2 rounded-full ${col.dot}`}
 272       [columns.map] span "text-[13px] font-semibold text-studio-text" → {col.label}
 274     [columns.map] span "font-mono text-[11px] text-studio-subtle tabular-nums" → {colCards.length}
 279   [columns.map] div "flex-1 overflow-y-auto p-3 space-y-2.5"
 281 [colCards.length === 0] div "h-24 rounded-xl border border-dashed border-white/10 flex items-center justify-center text-[11.5px] text-studio-subtle" → {t("emptyColumnHint")}
 286 [!colCards.length === 0 & colCards.map] div key={card.id} draggable "group rounded-xl glass-card hover:border-studio-accent/40 p-3.5 cursor-grab active:cursor-grabbing transition-colors"
 292   [!colCards.length === 0 & colCards.map] div "flex items-center justify-between gap-2 mb-1.5"
 293     [!colCards.length === 0 & colCards.map] div "flex items-center gap-1.5"
 294       [!colCards.length === 0 & colCards.map] GripVertical "w-3.5 h-3.5 text-studio-subtle"
 296 [card.kind === "code"] span "font-mono text-[9.5px] uppercase px-1.5 py-0.5 rounded bg-studio-accent/15 text-studio-accent ltr-isolate" → {card.language || "CODE"}
 301     [!colCards.length === 0 & colCards.map] div "flex items-center gap-1 opacity-100 sm:opacity-0 sm:group-hover:opacity-100 focus-within:opacity-100 transition-opacity"
 302       [!colCards.length === 0 & colCards.map] button type="button" aria-label={t("copyCardContent")} "p-1 rounded hover:bg-white/10 text-studio-muted"
 309 [copiedId === card.id] Check "w-3 h-3 text-studio-emerald"
 311 [!copiedId === card.id] Copy "w-3 h-3"
 314       [!colCards.length === 0 & colCards.map] button type="button" aria-label={t("editCard")} "p-1 rounded hover:bg-white/10 text-studio-muted"
 320         [!colCards.length === 0 & colCards.map] Pencil "w-3 h-3"
 322       [!colCards.length === 0 & colCards.map] button type="button" "p-1 rounded hover:bg-studio-crimson/20 text-studio-muted hover:text-studio-crimson"
 327         [!colCards.length === 0 & colCards.map] Trash2 "w-3 h-3"
 332   [!colCards.length === 0 & colCards.map] h3 dir="auto" "text-[13px] font-semibold text-studio-text leading-snug" → {card.title}
 338 [card.body & card.kind === "code"] pre dir="ltr" "mt-2 p-2.5 rounded-lg bg-black/35 border border-white/10 font-mono text-[11px] text-studio-text/90 text-left overflow-x-auto ltr-isolate"
 342   [card.body & card.kind === "code"] code  → {card.body}
 345 [card.body & !card.kind === "code"] p dir="auto" "mt-1.5 text-[12px] text-studio-muted leading-relaxed whitespace-pre-wrap" → {card.body}
 365 [chatOpen] div "w-[300px] shrink-0 glass-panel border-y-0 border-e-0 flex flex-col"
 366   [chatOpen] div "h-12 px-4 border-b border-white/10 flex items-center text-[12.5px] font-semibold text-studio-text" → {t("quickChat")}
 369   [chatOpen] div "flex-1 overflow-y-auto p-3 space-y-2"
 371 [messages.length === 0] div "p-4 text-center text-[12px] text-studio-subtle" → {t("emptyChatHint")}
 374 [!messages.length === 0 & messages.map] div key={m.id} "p-2.5 rounded-xl glass-card space-y-1"
 375   [!messages.length === 0 & messages.map] div "font-mono text-[10px] text-studio-accent" → {m.sender}
 377 [m.text] p dir="auto" "text-[12.5px] text-studio-text" → {m.text}
 382 [m.codeSnippet] pre dir="ltr" "p-2 rounded bg-black/30 border border-white/10 font-mono text-[10.5px] text-left overflow-x-auto ltr-isolate"
 383   [m.codeSnippet] code  → {m.codeSnippet}
 390   [chatOpen] form "p-2.5 border-t border-white/10 flex items-center gap-1.5"
 399     [chatOpen] input type="text" dir="auto" value={chatText} placeholder={t("chatPlaceholder")} "flex-1 h-8 px-2.5 rounded-lg bg-studio-surface/90 border border-white/10 text-[12px] text-studio-text outline-none focus:border-studio-accent"
 407     [chatOpen] button type="submit" "h-8 w-8 rounded-lg bg-studio-accent text-studio-accentInk flex items-center justify-center shrink-0"
 411       [chatOpen] Send "w-3.5 h-3.5"
~~~~


<a id="entry-27"></a>

### main · installer

installer/src/main.tsx


~~~~text
   7 React.StrictMode
   8   InstallerApp
~~~~


<a id="entry-28"></a>

### InstallerApp · installer

installer/src/components/InstallerApp.tsx


~~~~text
  80 div "w-screen h-screen p-2 bg-transparent select-none"
  81   motion.div initial={{ opacity: 0, scale: 0.97 }} animate={{ opacity: 1, scale: 1 }} transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }} "w-full h-full rounded-2xl bg-[#0D0F12] border border-white/10 shadow-2xl flex flex-col overflow-hidden" → {/* Minimalist Frameless Title Bar */}
  88     header "drag-region h-12 px-5 border-b border-white/[0.08] bg-[#14171C] flex items-center justify-between shrink-0"
  89       div "flex items-center gap-2.5"
  90         img src={raLogo} alt="R&A Software Studio" "w-6 h-6 rounded-md border border-white/15 object-cover"
  95         span "text-[12.5px] font-semibold tracking-tight text-[#ECF0F6]" → R&amp;A Software Studio
  98         span "font-mono text-[9.5px] tracking-wider uppercase px-1.5 py-0.5 rounded bg-[#5B9BD5]/15 border border-[#5B9BD5]/35 text-[#7BB3E8]" → 1.0.0-alpha.3
 103       div "flex items-center gap-4" → {/* Animated Step Indicator Pills */}
 105         div "flex items-center gap-1.5"
 107 [STEPS.map] motion.span key={s} layout transition={{ type: "spring", stiffness: 420, damping: 32 }} {`h-1.5 rounded-full ${ idx === currentIdx ? "w-5 bg-[#5B9BD5]" : idx < currentIdx ? "w-1.5 bg-emerald-400" : "w-1.5 bg-white/15" }`}
 122         div "no-drag flex items-center gap-1"
 123           button type="button" aria-label="Minimize" "h-7 w-7 rounded-md hover:bg-white/10 text-slate-400 hover:text-white flex items-center justify-center transition-colors"
 129             Minus "w-3.5 h-3.5"
 131           button type="button" disabled={step === "installing"} aria-label="Close" "h-7 w-7 rounded-md hover:bg-rose-500/20 text-slate-400 hover:text-rose-400 flex items-center justify-center transition-colors disabled:opacity-30"
 138             X "w-3.5 h-3.5"
 144     main "flex-1 min-h-0 p-7 overflow-hidden"
 145       AnimatePresence mode="wait"
 147 [step === "welcome"] StepWelcome key="welcome" tailscale={tailscale} checking={checkingTs}
 158 [step === "options"] StepOptions key="options" targetDir={targetDir} createDesktopShortcut={createDesktopShortcut} launchOnStartup={launchOnStartup}
 173 [step === "installing"] StepInstalling key="installing" percent={percent} stage={stage} logs={logs}
 177 [step === "complete" && installResult] StepComplete key="complete" result={installResult}
~~~~


<a id="entry-29"></a>

### StepComplete · installer

installer/src/components/StepComplete.tsx


~~~~text
  29 motion.div initial={{ opacity: 0, scale: 0.96 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.96 }} transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }} "h-full flex flex-col justify-between"
  36   div "flex-1 flex flex-col items-center justify-center text-center space-y-4"
  39 [result.success] motion.div initial={{ scale: 0.6, opacity: 0 }} animate={{ scale: 1, opacity: 1 }} transition={{ type: "spring", stiffness: 360, damping: 24 }} "w-16 h-16 rounded-2xl bg-emerald-500/15 border border-emerald-400/35 flex items-center justify-center"
  45   [result.success] CheckCircle2 "w-8 h-8 text-emerald-400"
  47 [result.success] motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.24, delay: 0.08 }}
  52   [result.success] h2 "text-[21px] font-bold text-[#ECF0F6] tracking-tight" → R&amp;A Software Studio is Ready
  55   [result.success] p "text-[13px] text-[#96A2B2] mt-1" → Installation completed cleanly. You can launch the studio right now.
  59 [result.success] div "px-3.5 py-1.5 rounded-lg bg-[#14171C] border border-white/10 font-mono text-[11px] text-[#96A2B2] max-w-md truncate" → {result.targetDir}
  65 [!result.success] div "w-16 h-16 rounded-2xl bg-rose-500/15 border border-rose-400/35 flex items-center justify-center"
  66   [!result.success] AlertTriangle "w-8 h-8 text-rose-400"
  68 [!result.success] div
  69   [!result.success] h2 "text-[20px] font-semibold text-[#ECF0F6]" → Installation Interrupted
  70   [!result.success] p "text-[12px] font-mono text-rose-400 mt-1 max-w-md" → {result.error}
  76   div "pt-4 border-t border-white/[0.08] flex items-center justify-end gap-2.5"
  77     button type="button" "h-10 px-4 rounded-xl bg-[#14171C] hover:bg-[#1A1E25] border border-white/10 text-[12.5px] text-[#96A2B2] hover:text-white transition-colors" → Close
  86 [launchFailed] p role="alert" "mr-auto text-[12px] text-rose-400" → Could not launch Studio. Try again or open it from the Start menu.
  89 [result.success] motion.button type="button" whileHover={{ scale: 1.02 }} whileTap={{ scale: 0.98 }} disabled={launching} "h-10 px-6 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13px] flex items-center gap-2 transition-colors"
  97   [result.success] Play "w-3.5 h-3.5 fill-current"
  98   [result.success] span  → Launch Studio
~~~~


<a id="entry-30"></a>

### StepInstalling · installer

installer/src/components/StepInstalling.tsx


~~~~text
  16 motion.div initial={{ opacity: 0, x: 18 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -18 }} transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }} "h-full flex flex-col justify-center items-center gap-5"
  23   motion.div animate={{ scale: [1, 1.03, 1] }} transition={{ duration: 2.2, repeat: Infinity, ease: "easeInOut" }} "p-1 rounded-2xl border border-[#5B9BD5]/35 bg-[#14171C]"
  28     img src={raLogo} alt="R&A Software Studio" "w-16 h-16 rounded-xl object-cover"
  35   div "w-full max-w-md space-y-3"
  36     div "flex items-end justify-between gap-2"
  37       div "min-w-0"
  38         div "text-[11px] font-medium text-[#7BB3E8]" → Installing R&amp;A Software Studio
  39         h2 "text-[15.5px] font-semibold text-[#ECF0F6] truncate mt-0.5" → {stage}
  41       span "font-mono text-[18px] font-bold text-[#ECF0F6] tabular-nums shrink-0" → {percent} %
  46     div "h-2.5 w-full rounded-full bg-[#14171C] border border-white/10 overflow-hidden"
  47       motion.div "h-full rounded-full bg-gradient-to-r from-[#5B9BD5] to-[#7BB3E8]" initial={{ width: 0 }} animate={{ width: `${percent}%` }} transition={{ ease: [0.22, 1, 0.36, 1], duration: 0.28 }}
  55     div "flex justify-center pt-1"
  56       button type="button" "text-[11.5px] text-[#96A2B2] hover:text-[#ECF0F6] flex items-center gap-1 transition-colors"
  61         span  → {showDetails ? "Hide Details" : "Show Details"}
  62 [showDetails] ChevronUp "w-3.5 h-3.5"
  62 [!showDetails] ChevronDown "w-3.5 h-3.5"
  66     AnimatePresence
  68 [showDetails] motion.div initial={{ opacity: 0, height: 0 }} animate={{ opacity: 1, height: 112 }} exit={{ opacity: 0, height: 0 }} transition={{ duration: 0.2 }} "rounded-xl bg-[#080A0D] border border-white/10 p-3 overflow-y-auto font-mono text-[10.5px] text-[#96A2B2] space-y-1"
  76 [logs.slice(-24).map] div key={`${idx}-${line.slice(0, 8)}`} "truncate" → {line}
~~~~


<a id="entry-31"></a>

### StepOptions · installer

installer/src/components/StepOptions.tsx


~~~~text
  29 motion.div initial={{ opacity: 0, x: 18 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -18 }} transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }} "h-full flex flex-col justify-between"
  36   div "space-y-6"
  37     div
  38       h2 "text-[18px] font-semibold text-[#ECF0F6] tracking-tight" → Install Location
  39       p "text-[12.5px] text-[#96A2B2] mt-0.5" → Choose where to install R&amp;A Software Studio and select your shortcuts.
  44     div "space-y-2"
  45       label "text-[12px] font-medium text-[#ECF0F6]" → Destination Folder
  46       div "flex items-center gap-2"
  47         input type="text" value={targetDir} "flex-1 h-10 px-3.5 rounded-xl bg-[#14171C] border border-white/10 font-mono text-[12px] text-[#ECF0F6] outline-none focus:border-[#5B9BD5]"
  53         button type="button" "h-10 px-4 rounded-xl bg-[#1A1E25] hover:bg-[#222730] border border-white/10 text-[12.5px] font-medium text-[#ECF0F6] flex items-center gap-1.5 transition-colors"
  58           FolderOpen "w-4 h-4 text-[#7BB3E8]"
  59           span  → Browse
  64     div "space-y-2.5"
  65       motion.button type="button" whileTap={{ scale: 0.99 }} {`w-full p-3.5 rounded-xl border text-left flex items-center justify-between transition-colors ${ createDesktopShortcut ? "bg-[#5B9BD5]/[0.09] border-[#5B9BD5]/45" : "bg-[#14171C] border-white/10 hover:border-white/20" }`}
  75         div
  76           div "text-[13px] font-medium text-[#ECF0F6]" → Create Desktop Shortcut
  77           div "text-[11.5px] text-[#96A2B2]" → Add a shortcut on your Desktop
  79         div {`w-5 h-5 rounded-md border flex items-center justify-center transition-colors ${ createDesktopShortcut ? "bg-[#5B9BD5] border-[#5B9BD5] text-[#0D0F12]" : "border-white/25" }`}
  86 [createDesktopShortcut] Check "w-3.5 h-3.5 stroke-[3]"
  90       motion.button type="button" whileTap={{ scale: 0.99 }} {`w-full p-3.5 rounded-xl border text-left flex items-center justify-between transition-colors ${ launchOnStartup ? "bg-[#5B9BD5]/[0.09] border-[#5B9BD5]/45" : "bg-[#14171C] border-white/10 hover:border-white/20" }`}
 100         div
 101           div "text-[13px] font-medium text-[#ECF0F6]" → Start with Windows
 102           div "text-[11.5px] text-[#96A2B2]" → Open automatically when you sign in
 104         div {`w-5 h-5 rounded-md border flex items-center justify-center transition-colors ${ launchOnStartup ? "bg-[#5B9BD5] border-[#5B9BD5] text-[#0D0F12]" : "border-white/25" }`}
 111 [launchOnStartup] Check "w-3.5 h-3.5 stroke-[3]"
 117   div "pt-4 border-t border-white/[0.08] flex items-center justify-between"
 118     button type="button" "h-10 px-4 rounded-xl bg-[#14171C] hover:bg-[#1A1E25] border border-white/10 text-[12.5px] text-[#96A2B2] hover:text-white flex items-center gap-1.5 transition-colors"
 123       ArrowLeft "w-3.5 h-3.5"
 124       span  → Back
 127     motion.button type="button" whileHover={{ scale: 1.02 }} whileTap={{ scale: 0.98 }} disabled={!targetDir.trim()} "h-10 px-6 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13px] flex items-center gap-2 transition-colors disabled:opacity-40"
 135       Download "w-4 h-4"
 136       span  → Install
~~~~


<a id="entry-32"></a>

### StepWelcome · installer

installer/src/components/StepWelcome.tsx


~~~~text
  25 motion.div initial={{ opacity: 0, x: 18 }} animate={{ opacity: 1, x: 0 }} exit={{ opacity: 0, x: -18 }} transition={{ duration: 0.24, ease: [0.22, 1, 0.36, 1] }} "h-full flex flex-col justify-between"
  32   div "flex-1 flex flex-col items-center justify-center text-center space-y-5"
  33     motion.img src={raLogo} alt="R&A Software Studio" initial={{ opacity: 0, scale: 0.88 }} animate={{ opacity: 1, scale: 1 }} transition={{ duration: 0.28, ease: [0.22, 1, 0.36, 1] }} "w-20 h-20 rounded-2xl border border-white/15 shadow-2xl object-cover"
  42     motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.24, delay: 0.06 }} "space-y-1.5"
  48       div "inline-flex items-center gap-2.5"
  49         h1 "text-[24px] font-bold tracking-tight text-[#ECF0F6]" → R&amp;A Software Studio
  52         span "font-mono text-[10px] font-semibold uppercase tracking-widest px-2 py-0.5 rounded-md bg-[#5B9BD5]/15 border border-[#5B9BD5]/35 text-[#7BB3E8]" → 1.0.0-alpha.3
  56       p "text-[13.5px] text-[#96A2B2] max-w-md mx-auto leading-relaxed" → Your unified collaborative desktop workspace for live sync, voice, and screen sharing.
  61     motion.div initial={{ opacity: 0, y: 8 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.24, delay: 0.12 }} "w-full max-w-md px-4 py-3 rounded-xl bg-[#14171C] border border-white/10 flex items-center justify-between gap-3"
  67       div "flex items-center gap-2.5 min-w-0"
  69 [checking] div "w-4 h-4 rounded-full border-2 border-[#5B9BD5] border-t-transparent animate-spin shrink-0"
  71 [!checking & isHealthy] CheckCircle2 "w-4 h-4 text-emerald-400 shrink-0"
  73 [!checking & !isHealthy] ShieldAlert "w-4 h-4 text-amber-400 shrink-0"
  75         span "text-[12.5px] font-medium text-[#ECF0F6] truncate"
  86       div "flex items-center gap-1.5 shrink-0"
  88 [!checking && !tailscale?.installed] button type="button" "h-7 px-2.5 rounded-lg bg-amber-400/15 border border-amber-400/35 text-amber-300 hover:bg-amber-400/25 text-[11px] font-semibold flex items-center gap-1.5 transition-colors"
  93   [!checking && !tailscale?.installed] Download "w-3 h-3"
  94   [!checking && !tailscale?.installed] span  → Install Tailscale
  97         button type="button" disabled={checking} aria-label="Refresh status" "h-7 w-7 rounded-lg bg-white/[0.04] hover:bg-white/10 border border-white/10 text-slate-400 hover:text-white flex items-center justify-center transition-colors disabled:opacity-40"
 104           RefreshCw {`w-3 h-3 ${checking ? "animate-spin" : ""}`}
 110   div "pt-4 border-t border-white/[0.08] flex items-center justify-between"
 111     span "text-[11.5px] text-[#667282]" → Windows 64-bit Installer
 112     motion.button type="button" whileHover={{ scale: 1.02 }} whileTap={{ scale: 0.98 }} "h-10 px-6 rounded-xl bg-[#5B9BD5] hover:bg-[#7BB3E8] text-[#0D0F12] font-semibold text-[13px] flex items-center gap-2 transition-colors"
 119       span  → Continue
 120       ArrowRight "w-4 h-4"
~~~~


## Copy and assets

English and Hebrew strings by key for measuring wrapping and truncation. Keep punctuation and case.

~~~~text
export type Language = "he" | "en";

export const TRANSLATIONS = {
  en: {
    appName: "R&A Studio",
    version: "1.0.0-alpha.3",
    searchPlaceholder: "Search files, tasks, settings, actions...",
    searchHint: "Ctrl+K",
    searchNoResults: "No matching items found.",
    engineOnline: "Engine Active",
    engineOffline: "Engine Offline",
    statusOnline: "Online",
    statusOffline: "Offline",
    tailscaleOnline: "Tailscale Connected",
    tailscaleOffline: "Tailscale Offline",

    // Sidebar
    navWorkspace: "Workspace",
    navSync: "Live Code Sync",
    navComms: "Voice & Screen",
    navSettings: "Settings",
    navDiagnostics: "Activity & Diagnostics",
    themeRaSpecial: "Special",
    floatingCallBarLabel: "Active Call Mini-Player",
    floatingCallBarDesc: "Display a draggable floating call bar when switching away from Voice & Screen during an active call.",
    tailscaleRequiredCallTitle: "Tailscale Connection Required",
    tailscaleRequiredCallDesc: "Tailscale must be open and connected on this device before starting a voice call.",
    openNetworkSettingsBtn: "Network Settings",
    screenShareRequiresCall: "Join an active voice call first to share your screen.",
    diagTitle: "Activity & Diagnostics",
    diagSubtitle: "Live service health, real-time connection logs, and one-click cache maintenance.",
    diagServicesTitle: "System Services",
    diagEngineLabel: "Studio Engine",
    diagGoCoreLabel: "Go Core Sidecar",
    diagTailscaleLabel: "Tailscale Mesh",
    diagVoiceLabel: "Voice Channel",
    diagActive: "Active",
    diagStandby: "Standby",
    diagDisconnected: "Disconnected",
    diagMemoryLabel: "Memory",
    diagGoroutinesLabel: "Routines",
    diagRefreshHealth: "Refresh Health",
    diagClearCacheBtn: "Clear Cache",
    diagCacheCleared: "Application cache cleared cleanly.",
    diagLiveLogsTitle: "Live Connection & Activity Log",
    diagClearLogsBtn: "Clear Log",
    diagNoLogs: "No diagnostic events recorded yet.",

    navVault: "Code & Command Vault",
    navTimeline: "Snapshots & Timeline",
    navDevTools: "Dev Utilities",
    activeCallFloatingTitle: "Active Call",
    callLiveStatus: "In Voice Call",
    readyToTalk: "Connected",
    speakingNow: "Speaking...",
    youLabel: "You",
    teammateLabel: "Teammate",
    sharingScreenBadge: "Sharing Screen",
    muteMicAction: "Mute Mic",
    unmuteMicAction: "Unmute Mic",
    deafenAction: "Deafen",
    undeafenAction: "Undeafen",
    returnToCall: "Return to Call",
    copyLabel: "Copy",
    copiedLabel: "Copied",
    vaultTitle: "Code & Command Vault",
    vaultSubtitle: "Shared real-time library for recurring snippets, terminal commands, and templates.",
    vaultNewItem: "New Snippet",
    vaultTitlePlaceholder: "Snippet or command title...",
    vaultBodyPlaceholder: "Paste code or terminal command...",
    vaultKindCommand: "Command",
    vaultKindCode: "Code",
    vaultKindTemplate: "Template",
    vaultSaveItem: "Save to Vault",
    vaultFilterAll: "All",
    vaultSearchPlaceholder: "Filter vault...",
    vaultEmptyTitle: "Your vault is empty",
    vaultEmptyDesc: "Save terminal commands, scripts, or code templates for 1-click access.",
    timelineTitle: "Snapshots & Timeline",
    timelineSubtitle: "Visual version history of your synced folder ZIP backups.",
    timelineNotePlaceholder: "Optional version note before saving backup...",
    timelineCreateBtn: "Create Backup",
    timelineSearch: "Search by file name, note or author",
    timelineNoSearchResults: "No backups match your search.",
    timelineEmptyTitle: "No backups recorded yet",
    timelineEmptyDesc: "Select a synced folder and create a snapshot to build your version timeline.",
    timelineAuthorLabel: "Created by",
    timelineAddNoteInline: "Add a version note...",
    timelineOpenFolder: "Open in Folder",
    timelineRestoreHelpTitle: "Restore files from a backup",
    timelineRestoreHelp: "Open the backup in File Explorer and extract the ZIP to a separate folder. Pause sync before copying the files you want to restore into your project.",
    devToolsTitle: "Dev Utilities",
    devToolsSubtitle: "Built-in offline tools for formatting, secret generation, and encoding.",
    devTabJson: "JSON Formatter",
    devTabSecrets: "Passwords & Keys",
    devTabEncoding: "Base64 & Timestamps",
    devJsonFormat: "Format",
    devJsonMinify: "Minify",
    devJsonInvalid: "Invalid JSON syntax.",
    devSecretPassword: "Strong Password",
    devSecretKeyHex: "Security Key (Hex)",
    devSecretLength: "Length",
    devBase64Title: "Base64 Encoder / Decoder",
    devPlainTextPlaceholder: "Enter plain text...",
    devEncodeBtn: "Encode",
    devDecodeBtn: "Decode",
    devBase64Error: "Invalid Base64 input.",
    devTimestampTitle: "Timestamp Converter",
    devTimestampNow: "Now",
    devTimestampLocal: "Local Date & Time",
    devTimestampInvalid: "Enter a valid Unix timestamp.",
    navSectionStudio: "STUDIO",
    navSectionSystem: "SYSTEM",
    collapseNav: "Collapse Navigation",
    expandNav: "Expand Navigation",
    connectedTo: "Connected",
    noActivePeer: "No active session",
    lockStudio: "Lock Studio",

    // Workspace Board
    boardTitle: "Workspace Board",
    boardItemsCount: "items",
    newCard: "New Card",
    colTodo: "To Do",
    colInProgress: "In Progress",
    colDone: "Done",
    cardNote: "Note",
    cardCode: "Code",
    cardTitlePlaceholder: "Task or note title...",
    cardBodyNotePlaceholder: "Write a short note...",
    cardBodyCodePlaceholder: "Paste code snippet...",
    cancel: "Cancel",
    createCard: "Add Card",
    quickChat: "Quick Chat",
    chatPlaceholder: "Message or paste code...",
    emptyBoardTitle: "Your workspace is clean",
    emptyBoardDesc: "Create your first task, note, or code snippet to get started.",
    emptyColumnHint: "Drop cards here",
    emptyChatHint: "No messages yet.",

    // Live Code Sync
    syncTitle: "Live Code Sync",
    syncSubtitle: "Real-time folder synchronization directly over Tailscale.",
    watchedDirectory: "Synced Folder",
    noFolderMounted: "No folder selected",
    mountFolder: "Select Folder",
    saveSnapshot: "Save Snapshot",
    liveFileStream: "Recent Activity",
    waitingForChanges: "Waiting for file changes...",
    syncGuideTitle: "How it works.",
    syncGuideBody: "Select one local folder, connect a trusted Tailscale peer, then watch recent file activity. Create a snapshot before a risky change so it can be restored later.",

    // Voice & Screen
    commsTitle: "Voice & Screen",
    commsSubtitle: "Direct peer-to-peer voice calls and live screen sharing.",
    startVoiceCall: "Start Voice Call",
    endVoiceCall: "End Call",
    micLive: "Mic Active",
    micMuted: "Mic Muted",
    deafenLabel: "Deafen",
    deafenActive: "Deafened",
    selectScreenTitle: "Choose Screen or Window",
    loadingScreens: "Scanning open windows and displays...",
    noScreensFound: "No screens or windows available.",
    shareScreen: "Share Screen",
    stopScreenShare: "Stop Sharing",
    tailscalePeers: "Online Tailscale Devices",
    refreshPeers: "Refresh",
    connect: "Connect",
    connecting: "Connecting...",
    disconnect: "Disconnect",
    noOnlinePeersTitle: "No online devices right now",
    noOnlinePeersDesc: "Active Tailscale teammates appear here automatically.",
    editCard: "Edit card",
    copyCardContent: "Copy card content",
    vaultGuideTitle: "Quick guide.",
    vaultGuideBody: "Save reusable commands, code, and templates. Use Copy to place an item on the clipboard; keep secrets out of snippets because shared items are sent to the connected peer.",

    // Settings Categories
    settingsTitle: "Settings",
    settingsGeneral: "General & Language",
    settingsNotifications: "Notifications",
    settingsSecurity: "Profile & Security",
    settingsNetwork: "Network & Tailscale",
    settingsPerformance: "Performance",
    settingsAbout: "About",

    // Settings — General
    languageLabel: "Interface Language",
    languageDesc: "Changes language and layout direction across Studio and System Tray.",
    themeLabel: "Appearance",
    themeDesc: "Match Windows appearance automatically or pick a fixed theme.",
    themeSystem: "System",
    themeDark: "Dark",
    themeLight: "Light",
    replayOnboarding: "Replay Interactive Tour",
    replayOnboardingDesc: "Complete the 3 hands-on missions to practice workspace tools.",

    // Settings — Desktop Overlay Notifications
    notifPositionLabel: "Desktop Overlay Position",
    notifPositionDesc: "Choose which corner of your Windows screen floating alerts appear in.",
    posTopLeft: "Top Left",
    posTopRight: "Top Right",
    posBottomLeft: "Bottom Left",
    posBottomRight: "Bottom Right",
    notifSoundLabel: "Notification Sound",
    notifSoundDesc: "Pick an alert sound preset and preview it instantly.",
    soundTactilePulse: "Tactile Pulse",
    soundCyberChime: "Cyber Chime",
    soundMinimalSoft: "Minimal Soft",
    soundMute: "Muted",
    notifAccentLabel: "Alert Accent Color",
    notifAccentDesc: "Sets the highlight bar and glow of external desktop alerts.",
    accentCyan: "Tactical Cyan",
    accentElectric: "Electric Blue",
    accentEmerald: "Emerald",
    accentAmber: "Amber",
    sendTestNotification: "Send Test Notification",
    testToastTitle: "Live Desktop Alert",
    testToastMessage: "Clean & snappy, right? This is how live alerts look over Windows.",

    // Settings — Profile & Security
    signedInAs: "Local Protected Profile",
    encryptionSpec: "Encrypted locally on this device",
    changeAvatar: "Change Avatar",
    removeAvatar: "Remove",
    changeBanner: "Change Banner",
    removeBanner: "Remove",
    saveUsername: "Save Name",
    profileUpdated: "Profile updated and encrypted.",
    imageTooLarge: "Image must be smaller than 2.5 MB.",
    changePasswordTitle: "Change Password",
    changePasswordDesc: "Verify your current password before re-encrypting your local profile.",
    currentPasswordLabel: "Current Password",
    newPasswordLabel: "New Password",
    confirmPasswordLabel: "Confirm New Password",
    updatePasswordBtn: "Update Password",
    passwordMismatch: "New passwords do not match.",
    passwordChanged: "Password updated successfully.",
    exportProfile: "Export Encrypted Profile",
    importProfile: "Import Encrypted Profile",
    exportSuccess: "Encrypted profile exported successfully.",
    importSuccess: "Profile imported. Sign in with your password to unlock.",
    importFailed: "The selected profile file is invalid.",
    signOutAndLock: "Sign Out & Lock",
    dangerZoneTitle: "Danger Zone",
    dangerZoneDesc: "Permanently delete your local encrypted profile and saved session token from this computer.",
    deleteProfileBtn: "Delete Profile Permanently",
    deleteProfileConfirmHint: "Enter your current password to confirm deletion",

    // Settings — Network
    networkStatusLabel: "Tailscale Network",
    autoDiscoveryLabel: "Automatic Peer Alerts",
    autoDiscoveryDesc: "Notifies you automatically when a Tailscale teammate comes online.",
    localNodeIp: "Device Address",

    // Settings — Performance
    pollIntervalLabel: "Background Refresh Rate",
    pollIntervalDesc: "Adjust how often background network checks run to save CPU & RAM.",
    lowResourceLabel: "Low-Resource Background Mode",
    lowResourceDesc: "Minimizes background overhead while minimized to System Tray.",

    // Settings — About R&A Studio
    aboutTitle: "About R&A Studio",
    aboutDescription:
      "A smart launcher and collaborative workspace built for R&A Studio, uniting development tools, live communication, and real-time file synchronization under one roof — engineered for speed, clean architecture, and seamless teamwork.",
    aboutVersionLabel: "Release Version",
    aboutArchitectureLabel: "Architecture",
    aboutArchitectureValue: "Direct P2P over Tailscale · Local First",

    // Auth / Login / Register
    authShowcaseTagline: "Local-first collaborative workspace built for speed, privacy, and seamless teamwork.",
    authShowcaseFoot: "Direct Peer-to-Peer · Zero Cloud",
    showPasswordLabel: "Show password",
    hidePasswordLabel: "Hide password",
    authCreateTitle: "Create Local Profile",
    authCreateSub: "Your profile is stored securely on this device with no cloud dependency.",
    authWelcomeBack: "Sign In to R&A Studio",
    authWelcomeSub: "Enter your password to unlock your workspace.",
    usernameLabel: "Username",
    usernamePlaceholder: "e.g. Adam",
    passwordLabel: "Password",
    keepSignedIn: "Keep this device signed in",
    keepSignedInHint: "Protected by your operating system credential vault",
    createAndEnter: "Create Profile",
    unlockStudio: "Sign In",
    importExisting: "Import Encrypted Profile",
    invalidPassword: "Incorrect password. Please try again.",
    rateLimitedPrefix: "Too many attempts. Try again in",
    secondsSuffix: "s",
    passwordTooShort: "Password must be at least 12 characters.",
    usernameTooShort: "Username must be at least 2 characters.",

    // Real Tailscale Peer Popout
    peerOnlineTitle: "Teammate Online",
    peerOnlineConnect: "Connect Now",
    peerOnlineDismiss: "Dismiss",

    // Custom Tray Popover
    trayActivePeer: "Active Session",
    trayNoPeer: "No active peer",
    trayMuteMic: "Mute Mic",
    trayUnmuteMic: "Unmute Mic",
    traySnapshot: "Snapshot",
    trayQueued: "Saved ZIP",
    trayOpenStudio: "Open Studio",
    trayRestart: "Restart App",
    trayQuit: "Quit",

    // Toasts
    toastSnapshotSaved: "Snapshot ZIP created successfully.",
    toastPeerConnected: "Connected to teammate.",
    toastPeerDisconnected: "Session disconnected.",

    // Action-Driven Interactive Onboarding
    tourSkip: "Skip Tour",
    tourMissionBadge: "MISSION",
    tourMissionCompleted: "Action Completed!",
    tourNextMissionLoading: "Loading next step...",
    tourAllDone: "You're all set. Welcome to R&A Studio!",
    tourMission1Title: "Step 1 — Create Your First Card",
    tourMission1Body: "Try the workspace board right now by creating a note or code snippet.",
    tourMission1Hint: "Click 'New Card' on the board and add your first item to continue.",
    tourMission2Title: "Step 2 — Drag to In Progress",
    tourMission2Body: "Organize tasks effortlessly with drag-and-drop across columns.",
    tourMission2Hint: "Drag your card into the 'In Progress' column to continue.",
    tourMission3Title: "Step 3 — Open Quick Search",
    tourMission3Body: "Jump to any file, task, or setting without touching menus.",
    tourMission3Hint: "Click the search bar at the top or press Ctrl+K to finish.",
  },
  he: {
    appName: "R&A Studio",
    version: "1.0.0-alpha.3",
    searchPlaceholder: "חפש קבצים, משימות, הגדרות ופעולות...",
    searchHint: "Ctrl+K",
    searchNoResults: "לא נמצאו תוצאות תואמות.",
    engineOnline: "מנוע פעיל",
    engineOffline: "מנוע מנותק",
    statusOnline: "מחובר",
    statusOffline: "מנותק",
    tailscaleOnline: "Tailscale מחובר",
    tailscaleOffline: "Tailscale מנותק",

    // Sidebar
    navWorkspace: "לוח עבודה",
    navSync: "סנכרון קוד חי",
    navComms: "קול ושיתוף מסך",
    navSettings: "הגדרות",
    navDiagnostics: "יומן פעילות ואבחון",
    themeRaSpecial: "מיוחד",
    floatingCallBarLabel: "חלונית שיחה צפה",
    floatingCallBarDesc: "הצגת חלונית שליטה צפה ונגררת בזמן שיחה פעילה בעת מעבר למסכים אחרים בסטודיו.",
    tailscaleRequiredCallTitle: "נדרש חיבור פעיל ל-Tailscale",
    tailscaleRequiredCallDesc: "לא ניתן לפתוח שיחה קולית כשהחיבור ל-Tailscale כבוי או מנותק.",
    openNetworkSettingsBtn: "הגדרות רשת",
    screenShareRequiresCall: "ניתן להפעיל שיתוף מסך רק בזמן שיחה קולית פעילה.",
    diagTitle: "יומן פעילות ואבחון",
    diagSubtitle: "סטטוס שירותי המערכת בזמן אמת, יומן חיבורים חי וניקוי מטמון בלחיצה.",
    diagServicesTitle: "שירותי מערכת",
    diagEngineLabel: "מנוע הסטודיו",
    diagGoCoreLabel: "מיקרו-שירות ביצועים (Go)",
    diagTailscaleLabel: "רשת Tailscale",
    diagVoiceLabel: "ערוץ קול",
    diagActive: "פעיל",
    diagStandby: "המתנה",
    diagDisconnected: "מנותק",
    diagMemoryLabel: "זיכרון",
    diagGoroutinesLabel: "תהליכונים",
    diagRefreshHealth: "רענן אבחון",
    diagClearCacheBtn: "נקה מטמון",
    diagCacheCleared: "מטמון האפליקציה נוקה בהצלחה.",
    diagLiveLogsTitle: "יומן חיבורים ופעילות בזמן אמת",
    diagClearLogsBtn: "נקה יומן",
    diagNoLogs: "עדיין לא נרשמו אירועי אבחון.",

    navVault: "כספת קוד ופקודות",
    navTimeline: "ציר זמן וגרסאות",
    navDevTools: "כלים מהירים למפתחים",
    activeCallFloatingTitle: "שיחה פעילה",
    callLiveStatus: "בשיחת קול",
    readyToTalk: "מחובר",
    speakingNow: "מדבר כעת...",
    youLabel: "אתה",
    teammateLabel: "חבר צוות",
    sharingScreenBadge: "משתף מסך",
    muteMicAction: "השתק מיקרופון",
    unmuteMicAction: "הפעל מיקרופון",
    deafenAction: "השתקה מלאה",
    undeafenAction: "בטל השתקה מלאה",
    returnToCall: "חזור למסך השיחה",
    copyLabel: "העתק",
    copiedLabel: "הועתק",
    vaultTitle: "כספת קוד ופקודות",
    vaultSubtitle: "ספרייה משותפת ומסונכרנת לקטעי קוד חוזרים, פקודות טרמינל ותבניות.",
    vaultNewItem: "פריט חדש",
    vaultTitlePlaceholder: "כותרת לפקודה או קטע הקוד...",
    vaultBodyPlaceholder: "הדבק קוד או פקודת טרמינל...",
    vaultKindCommand: "פקודה",
    vaultKindCode: "קוד",
    vaultKindTemplate: "תבנית",
    vaultSaveItem: "שמור בכספת",
    vaultFilterAll: "הכל",
    vaultSearchPlaceholder: "סנן לפי שם או שפה...",
    vaultEmptyTitle: "הכספת עדיין ריקה",
    vaultEmptyDesc: "שמור כאן פקודות טרמינל, תבניות וקטעי קוד חוזרים להעתקה בלחיצה אחת.",
    timelineTitle: "ציר זמן וגרסאות",
    timelineSubtitle: "ניהול חזותי של כל גיבויי הגרסאות עבור התיקייה המסונכרנת.",
    timelineNotePlaceholder: "הערת גרסה אופציונלית לפני יצירת הגיבוי...",
    timelineCreateBtn: "צור גיבוי גרסה",
    timelineSearch: "חיפוש לפי שם קובץ, הערה או מחבר",
    timelineNoSearchResults: "לא נמצאו גיבויים שתואמים לחיפוש.",
    timelineEmptyTitle: "עדיין לא נוצרו גיבויים",
    timelineEmptyDesc: "בחר תיקייה בסנכרון הקוד וצור גיבוי ראשון כדי להתחיל לעקוב אחר גרסאות.",
    timelineAuthorLabel: "נוצר על ידי",
    timelineAddNoteInline: "הוסף הערת גרסה...",
    timelineOpenFolder: "פתח בתיקייה",
    timelineRestoreHelpTitle: "שחזור קבצים מגיבוי",
    timelineRestoreHelp: "פתחו את הגיבוי בסייר הקבצים וחלצו את ה־ZIP לתיקייה נפרדת. עצרו את הסנכרון לפני שתעתיקו לפרויקט את הקבצים שברצונכם לשחזר.",
    devToolsTitle: "כלים מהירים למפתחים",
    devToolsSubtitle: "ארגז כלים מקומי ומהיר לעיצוב נתונים, יצירת מפתחות והמרות.",
    devTabJson: "מפרמט ומאמת JSON",
    devTabSecrets: "מחולל סיסמאות ומפתחות",
    devTabEncoding: "ממיר Base64 וחותמות זמן",
    devJsonFormat: "סדר תצוגה",
    devJsonMinify: "כווץ",
    devJsonInvalid: "מבנה ה-JSON אינו תקין.",
    devSecretPassword: "סיסמה חזקה",
    devSecretKeyHex: "מפתח אבטחה",
    devSecretLength: "אורך",
    devBase64Title: "קידוד ופענוח Base64",
    devPlainTextPlaceholder: "הזן טקסט רגיל...",
    devEncodeBtn: "קודד",
    devDecodeBtn: "פענח",
    devBase64Error: "קלט ה-Base64 אינו תקין.",
    devTimestampTitle: "ממיר חותמות זמן",
    devTimestampNow: "עכשיו",
    devTimestampLocal: "תאריך ושעה מקומיים",
    devTimestampInvalid: "הזן חותמת זמן תקינה.",
    navSectionStudio: "סטודיו",
    navSectionSystem: "מערכת",
    collapseNav: "מזער סרגל ניווט",
    expandNav: "הרחב סרגל ניווט",
    connectedTo: "מחובר אל",
    noActivePeer: "אין חיבור פעיל",
    lockStudio: "נעל סטודיו",

    // Workspace Board
    boardTitle: "לוח עבודה",
    boardItemsCount: "פריטים",
    newCard: "כרטיס חדש",
    colTodo: "לביצוע",
    colInProgress: "בתהליך",
    colDone: "הושלם",
    cardNote: "פתק",
    cardCode: "קוד",
    cardTitlePlaceholder: "כותרת משימה או פתק...",
    cardBodyNotePlaceholder: "כתוב הערה קצרה...",
    cardBodyCodePlaceholder: "הדבק קטע קוד...",
    cancel: "ביטול",
    createCard: "הוסף כרטיס",
    quickChat: "צ'אט מהיר",
    chatPlaceholder: "כתוב הודעה או הדבק קוד...",
    emptyBoardTitle: "לוח העבודה שלך נקי",
    emptyBoardDesc: "צור את המשימה, הפתק או קטע הקוד הראשון שלך כדי להתחיל לעבוד.",
    emptyColumnHint: "גרור כרטיסים לכאן",
    emptyChatHint: "עדיין אין הודעות.",

    // Live Code Sync
    syncTitle: "סנכרון קוד חי",
    syncSubtitle: "סנכרון תיקיות בזמן אמת ישירות מעל רשת Tailscale.",
    watchedDirectory: "תיקייה מסונכרנת",
    noFolderMounted: "לא נבחרה תיקייה",
    mountFolder: "בחר תיקייה",
    saveSnapshot: "שמור Snapshot",
    liveFileStream: "פעילות אחרונה",
    waitingForChanges: "ממתין לשינויים בקבצים...",
    syncGuideTitle: "איך זה עובד.",
    syncGuideBody: "בחר תיקייה מקומית אחת, התחבר לעמית Tailscale מהימן, ואז עקוב אחר פעילות הקבצים. צור תמונת מצב לפני שינוי מסוכן כדי לאפשר שחזור מאוחר יותר.",

    // Voice & Screen
    commsTitle: "קול ושיתוף מסך",
    commsSubtitle: "שיחת קול ישירה ושיתוף מסך חי מול חברי הצוות.",
    startVoiceCall: "התחל שיחת קול",
    endVoiceCall: "נתק שיחה",
    micLive: "מיקרופון פעיל",
    micMuted: "מיקרופון מושתק",
    deafenLabel: "השתק שמע",
    deafenActive: "שמע מושתק",
    selectScreenTitle: "בחר מסך או חלון לשיתוף",
    loadingScreens: "טוען מסכים וחלונות פתוחים...",
    noScreensFound: "לא נמצאו מסכים זמינים לשיתוף.",
    shareScreen: "שתף מסך",
    stopScreenShare: "עצור שיתוף",
    tailscalePeers: "מכשירים מחוברים ב-Tailscale",
    refreshPeers: "רענן",
    connect: "התחבר",
    connecting: "מתחבר...",
    disconnect: "נתק",
    noOnlinePeersTitle: "אין כרגע חברים מחוברים",
    noOnlinePeersDesc: "מכשירי Tailscale פעילים מהרשת יופיעו כאן אוטומטית.",
    editCard: "ערוך כרטיסייה",
    copyCardContent: "העתק תוכן כרטיסייה",
    vaultGuideTitle: "מדריך קצר.",
    vaultGuideBody: "שמור פקודות, קוד ותבניות לשימוש חוזר. השתמש בהעתקה כדי להעביר פריט ללוח; אל תשמור סודות בכספת, כי פריטים משותפים נשלחים לעמית המחובר.",

    // Settings Categories
    settingsTitle: "הגדרות",
    settingsGeneral: "כללי ושפה",
    settingsNotifications: "התראות",
    settingsSecurity: "פרופיל ואבטחה",
    settingsNetwork: "רשת ו-Tailscale",
    settingsPerformance: "ביצועים",
    settingsAbout: "אודות",

    // Settings — General
    languageLabel: "שפת ממשק",
    languageDesc: "מחליף שפה וכיוון ממשק בכל התוכנה ובתפריט ה-Tray.",
    themeLabel: "ערכת נושא",
    themeDesc: "מתאים אוטומטית למצב כהה/בהיר של Windows או ננעל לפי בחירתך.",
    themeSystem: "מערכת",
    themeDark: "כהה",
    themeLight: "בהיר",
    replayOnboarding: "הפעל סיור אינטראקטיבי מחדש",
    replayOnboardingDesc: "בצע שוב את 3 המשימות הקצרות להיכרות מעשית עם הסטודיו.",

    // Settings — Desktop Overlay Notifications
    notifPositionLabel: "מיקום התראות על שולחן העבודה",
    notifPositionDesc: "בחר באיזו פינה במסך של Windows יופיעו ההתראות הצפות מעל כל חלון.",
    posTopLeft: "שמאל למעלה",
    posTopRight: "ימין למעלה",
    posBottomLeft: "שמאל למטה",
    posBottomRight: "ימין למטה",
    notifSoundLabel: "צליל התראה",
    notifSoundDesc: "בחר צליל התראה והשמע אותו מיד לתצוגה מקדימה.",
    soundTactilePulse: "Tactile Pulse",
    soundCyberChime: "Cyber Chime",
    soundMinimalSoft: "Minimal Soft",
    soundMute: "השתק",
    notifAccentLabel: "צבע הדגשה להתראות",
    notifAccentDesc: "קובע את צבע המסגרת והזוהר של חלונית ההתראה החיצונית.",
    accentCyan: "ציאן טקטי",
    accentElectric: "כחול חשמלי",
    accentEmerald: "ירוק אמרלד",
    accentAmber: "כתום ענבר",
    sendTestNotification: "שלח התראת ניסיון",
    testToastTitle: "התראת שולחן עבודה חיה",
    testToastMessage: "נראה חד, אה? ככה בדיוק תקבל עדכונים בזמן אמת מעל Windows.",

    // Settings — Profile & Security
    signedInAs: "פרופיל מקומי מוגן",
    encryptionSpec: "מוצפן ומאובטח מקומית במכשיר זה",
    changeAvatar: "החלף תמונה",
    removeAvatar: "הסר",
    changeBanner: "החלף באנר",
    removeBanner: "הסר",
    saveUsername: "שמור שם",
    profileUpdated: "הפרופיל עודכן ונשמר בצורה מוצפנת.",
    imageTooLarge: "התמונה גדולה מדי (מקסימום 2.5MB).",
    changePasswordTitle: "שינוי סיסמה מאובטח",
    changePasswordDesc: "יש לאמת את הסיסמה הנוכחית לפני הצפנה מחדש של הפרופיל.",
    currentPasswordLabel: "סיסמה נוכחית",
    newPasswordLabel: "סיסמה חדשה",
    confirmPasswordLabel: "אימות סיסמה חדשה",
    updatePasswordBtn: "עדכן סיסמה",
    passwordMismatch: "הסיסמאות החדשות אינן תואמות.",
    passwordChanged: "הסיסמה עודכנה והפרופיל הוצפן מחדש.",
    exportProfile: "ייצוא פרופיל מוצפן",
    importProfile: "ייבוא פרופיל מוצפן",
    exportSuccess: "הפרופיל המוצפן יוצא בהצלחה.",
    importSuccess: "הפרופיל יובא. הזן סיסמה כדי להיכנס.",
    importFailed: "קובץ הפרופיל שנבחר אינו תקין.",
    signOutAndLock: "התנתק ונעל",
    dangerZoneTitle: "אזור סכנה",
    dangerZoneDesc: "מחיקה לצמיתות של הפרופיל המקומי המוצפן וכל טוקני ההתחברות ממחשב זה.",
    deleteProfileBtn: "מחק פרופיל לצמיתות",
    deleteProfileConfirmHint: "הזן את הסיסמה הנוכחית לאישור המחיקה",

    // Settings — Network
    networkStatusLabel: "רשת Tailscale",
    autoDiscoveryLabel: "התראות התחברות אוטומטיות",
    autoDiscoveryDesc: "מקפיץ התראה מיידית ברגע שחבר אמיתי מהרשת מתחבר.",
    localNodeIp: "כתובת המכשיר",

    // Settings — Performance
    pollIntervalLabel: "קצב בדיקת רקע",
    pollIntervalDesc: "קובע את תדירות בדיקת הרשת ברקע לשמירה על צריכת משאבים נמוכה.",
    lowResourceLabel: "מצב חיסכון משאבים ברקע",
    lowResourceDesc: "מפחית עומס רקע כשהתוכנה ממוזערת לשורת המשימות.",

    // Settings — About R&A Studio
    aboutTitle: "אודות R&A Studio",
    aboutDescription:
      "משגר וסביבת עבודה חכמה שפותחה עבור R&A Studio, במטרה לאחד את כל כלי הפיתוח, התקשורת וסנכרון הקבצים תחת קורת גג אחת — עם ביצועים מהירים, ארכיטקטורה חכמה ופיצ'רים מתקדמים לעבודה משותפת בזמן אמת.",
    aboutVersionLabel: "גרסה",
    aboutArchitectureLabel: "ארכיטקטורה",
    aboutArchitectureValue: "חיבור ישיר P2P מעל Tailscale · עבודה מקומית",

    // Auth / Login / Register
    authShowcaseTagline: "מרחב עבודה מקומי, מהיר ומאובטח לצוותי פיתוח — הכל ישירות על המחשב שלך.",
    authShowcaseFoot: "חיבור ישיר בין מכשירים · ללא תלות בענן",
    showPasswordLabel: "הצג סיסמה",
    hidePasswordLabel: "הסתר סיסמה",
    authCreateTitle: "יצירת פרופיל מקומי",
    authCreateSub: "הפרופיל נשמר בצורה מאובטחת ומוצפנת במחשב שלך, ללא שרתי ענן.",
    authWelcomeBack: "התחברות ל-R&A Studio",
    authWelcomeSub: "הזן את הסיסמה שלך כדי לפתוח את סביבת העבודה.",
    usernameLabel: "שם משתמש",
    usernamePlaceholder: "למשל: Adam",
    passwordLabel: "סיסמה",
    keepSignedIn: "השאר מחובר במכשיר זה",
    keepSignedInHint: "מוגן באמצעות מנהל האישורים של מערכת ההפעלה",
    createAndEnter: "צור פרופיל והיכנס",
    unlockStudio: "התחבר",
    importExisting: "ייבוא פרופיל מוצפן",
    invalidPassword: "סיסמה שגויה. נסה שוב.",
    rateLimitedPrefix: "יותר מדי ניסיונות. נסה שוב בעוד",
    secondsSuffix: "שניות",
    passwordTooShort: "הסיסמה חייבת להכיל לפחות 12 תווים.",
    usernameTooShort: "שם המשתמש חייב להכיל לפחות 2 תווים.",

    // Real Tailscale Peer Popout
    peerOnlineTitle: "חבר התחבר ל-Tailscale",
    peerOnlineConnect: "התחבר עכשיו",
    peerOnlineDismiss: "סגור",

    // Custom Tray Popover
    trayActivePeer: "חיבור פעיל",
    trayNoPeer: "אין חיבור פעיל",
    trayMuteMic: "השתק מיקרופון",
    trayUnmuteMic: "בטל השתקה",
    traySnapshot: "Snapshot",
    trayQueued: "נשמר ZIP",
    trayOpenStudio: "פתח סטודיו",
    trayRestart: "הפעל מחדש",
    trayQuit: "יציאה",

    // Toasts
    toastSnapshotSaved: "קובץ ה-Snapshot נשמר בהצלחה.",
    toastPeerConnected: "התחברת בהצלחה לחבר.",
    toastPeerDisconnected: "החיבור נותק.",

    // Action-Driven Interactive Onboarding
    tourSkip: "דלג על הסיור",
    tourMissionBadge: "משימה",
    tourMissionCompleted: "כל הכבוד! הפעולה הושלמה",
    tourNextMissionLoading: "עובר לשלב הבא...",
    tourAllDone: "סיימת הכל! ברוך הבא ל-R&A Studio.",
    tourMission1Title: "שלב 1 — צור את הפתק הראשון שלך",
    tourMission1Body: "נסה את לוח העבודה בזמן אמת וצור פתק או קטע קוד ראשון.",
    tourMission1Hint: "לחץ על 'כרטיס חדש' בלוח והוסף כרטיס כדי להתקדם.",
    tourMission2Title: "שלב 2 — גרור לעמודת 'בתהליך'",
    tourMission2Body: "סדר משימות בגרירה מהירה וחלקה בין העמודות.",
    tourMission2Hint: "גרור את הכרטיס שיצרת אל עמודת 'בתהליך' (In Progress) כדי להתקדם.",
    tourMission3Title: "שלב 3 — פתח את החיפוש המהיר",
    tourMission3Body: "מצא כל קובץ, משימה או הגדרה בשנייה אחת.",
    tourMission3Hint: "לחץ על שורת החיפוש למעלה או הקש Ctrl+K כדי לסיים את הסיור.",
  },
} as const;

export type TranslationKey = keyof typeof TRANSLATIONS.en;
~~~~


### studio-ui/index.html


~~~~text
<!DOCTYPE html>
<html lang="he" dir="rtl">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>R&A Studio — 1.0.0-alpha.3</title>
    <link rel="preconnect" href="https://fonts.googleapis.com" />
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
    <link href="https://fonts.googleapis.com/css2?family=Heebo:wght@400;500;600;700&family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;600&display=swap" rel="stylesheet" />
  </head>
  <body class="bg-studio-canvas text-studio-text antialiased selection:bg-studio-accent/30 overflow-hidden">
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
~~~~


### studio-ui/tray.html


~~~~text
<!DOCTYPE html>
<html lang="he" dir="rtl">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>R&A Studio Tray</title>
    <link rel="preconnect" href="https://fonts.googleapis.com" />
    <link rel="preconnect" href="https://fonts.gstatic.com" crossorigin />
    <link href="https://fonts.googleapis.com/css2?family=Heebo:wght@400;500;600;700&family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;600&display=swap" rel="stylesheet" />
  </head>
  <body class="bg-transparent text-studio-text antialiased overflow-hidden select-none">
    <div id="tray-root"></div>
    <script type="module" src="/src/trayMain.tsx"></script>
  </body>
</html>
~~~~


### studio-ui/notification.html


~~~~text
<!DOCTYPE html>
<html lang="he" dir="rtl" class="dark">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>R&amp;A Studio Notifications</title>
  </head>
  <body class="bg-transparent overflow-hidden select-none">
    <div id="notification-root"></div>
    <script type="module" src="/src/notification-main.tsx"></script>
  </body>
</html>
~~~~


### installer/index.html


~~~~text
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>R&A Studio 1.0.0-alpha.3 — Installer</title>
  </head>
  <body class="bg-transparent text-studio-text antialiased overflow-hidden select-none">
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
~~~~


### studio-ui/src/assets/ra-logo.svg


~~~~text
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" fill="none">
  <rect x="20" y="20" width="472" height="472" rx="112" fill="#0D0F12" stroke="#303846" stroke-width="10"/>
  <rect x="48" y="48" width="416" height="416" rx="86" fill="#14171C" stroke="#5B9BD5" stroke-opacity="0.38" stroke-width="4"/>
  <rect x="168" y="88" width="176" height="11" rx="5.5" fill="#5B9BD5"/>
  <text x="256" y="294" text-anchor="middle" font-family="Inter, Segoe UI, system-ui, sans-serif" font-weight="800" font-size="148" letter-spacing="-4" fill="#ECF0F6">R<tspan fill="#7BB3E8" font-size="104" dy="-8">&amp;</tspan><tspan dy="8">A</tspan></text>
  <text x="256" y="396" text-anchor="middle" font-family="JetBrains Mono, Consolas, monospace" font-weight="700" font-size="38" letter-spacing="10" fill="#8E9BAC">STUDIO</text>
</svg>
~~~~
