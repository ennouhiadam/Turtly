# App layer design: windows, widgets, and local save data

This document is the reference design for Turtly's app layer. It describes the
declarative window and widget syntax, the reactivity model, accessibility and
RTL rules, and the app-scoped save format. The syntax below is not accepted by
the current compiler; it defines the shape of the app layer so that the
compiler, host, and documentation can be built against one design. For the
shipped console language, use the [tutorial](../tutorial.md) and
[specification](spec.md); the current scope is recorded in
[limitations.md](limitations.md).

The design has two parts:

1. A declarative desktop app builder built from windows, pages, layouts,
   widgets, styles, state, and components.
2. A small, safe local save/load API.

Turtly does not include a database. Save data is app-scoped key/value data, not
a query engine.

## Contents

- [Part I: Windows and widgets](#part-i-windows-and-widgets)
  - [Goals](#goals)
  - [Non-goals](#non-goals)
  - [Program shape](#program-shape)
  - [Window](#window)
  - [Pages and tabs](#pages-and-tabs)
  - [Layouts](#layouts)
  - [Common widget options](#common-widget-options)
  - [Styles](#styles)
  - [States and animations](#states-and-animations)
  - [Reactivity](#reactivity)
  - [Components and yield](#components-and-yield)
  - [Text, fonts, and RTL](#text-fonts-and-rtl)
  - [Accessibility](#accessibility)
  - [Input](#input)
  - [Permissions and limits](#permissions-and-the-window-limiter)
  - [Core widgets](#core-widgets)
  - [Additional widgets](#additional-widgets)
  - [Optional widgets](#optional-widgets)
  - [GUI errors](#gui-errors)
- [Part II: Local save and load](#part-ii-local-save-and-load)
  - [Save goals](#save-goals)
  - [Storage permission](#storage-permission)
  - [App data location](#app-data-location)
  - [Save language API](#save-language-api)
  - [Save file format](#save-file-format)
  - [Atomic writes](#atomic-writes)
  - [Save errors and recovery](#save-errors-and-recovery)
  - [Save versioning and compatibility](#save-versioning-and-compatibility)

## Part I: Windows and widgets

### Goals

- A readable app description that looks like the rest of Turtly.
- One window and one event loop, with no hidden threads.
- Layouts that work on Linux, macOS, and Windows.
- Full right-to-left and Arabic support from the start, not as a later patch.
- Keyboard, screen-reader, and reduced-motion support from the start.
- Permissions that are explicit in the manifest and enforced by the host.
- A small number of well-tested widgets instead of a large inconsistent set.
- No arbitrary filesystem, network, process, or window access.

### Non-goals

- Databases, queries, indexes, or multi-user data.
- A general-purpose HTML, CSS, or JavaScript runtime.
- Plugins, native extensions, or arbitrary shared libraries.
- Multiple top-level windows.
- Background worker threads.
- Arbitrary filesystem paths from GUI code.
- Remote code loading.
- A visual designer in the language core. The app builder may add one later.

### Program shape

A GUI program declares state, functions, styles, components, and exactly one
window:

```text
state count = 0;
state name = "Turtly";

func greeting():
    return "Hello, " + name;

style primary:
    background "#1f6feb";
    color "#ffffff";
    radius 8;

component card(title, body):
    container card_box padding 16 background "#ffffff" radius 12:
        column card_stack spacing 8:
            text card_title title font_size 20 font_weight 600;
            text card_body body;
            yield;

window app "assets/icon.png" home:
    page home:
        column root padding 24 spacing 16:
            text title greeting();
            text counter str(count);
            button add "Add one" style primary:
                on press:
                    set count += 1;
            card welcome "Welcome" "Build something friendly.":
                button start "Start" style primary:
                    on press:
                        show game;
    page game:
        column game_root padding 24 spacing 16:
            text score str(count);
            button back "Back":
                on press:
                    go_back;
```

Rules:

- Exactly one `window` declaration is allowed. It must be a top-level block.
- `state`, `func`, `style`, and `component` declarations may appear before or
  after the window. Functions and components are hoisted.
- Top-level statements outside declarations run once before the first frame.
  Long-running work belongs in an event handler or a timer.
- The window name, page names, widget names, style names, component names, and
  state names share one namespace and must be unique.
- A name starts with a letter or underscore and continues with letters, digits,
  or underscores. Hyphens and dots are not allowed.
- Names are literal. A name cannot come from a variable. This keeps
  accessibility identifiers and test selectors stable.
- A widget name is its accessibility identifier unless `label` overrides the
  spoken name.
- Components and loops may generate many widgets. Their generated names are
  prefixed or suffixed as described below, so the source names stay unique.

### Window

Syntax:

```text
window <name> <icon-path> <home-page>:
    <page or tabs block>
```

Example:

```text
window app "assets/icon.png" home:
    page home:
        column root padding 24:
            text title "Hello";
```

Options:

- `title "..."`: window title. Defaults to the app display name.
- `width 960;`, `height 640;`: initial size in logical pixels.
- `min_width 480;`, `min_height 360;`
- `max_width 1600;`, `max_height 1200;`
- `resizable true;`: default `true`.
- `fullscreen false;`: default `false`.
- `center true;`: center on the active display. Default `true`.
- `background "#ffffff";`
- `direction auto;`: `auto`, `ltr`, or `rtl`.
- `font "Inter", "Noto Sans Arabic", "Noto Sans";`
- `theme system;`: `system`, `light`, or `dark`.
- `on close:`: runs before the window closes. A `cancel_close;` statement can
  stop the close after a confirmation dialog.
- `on resize:`, `on focus:`, `on blur:`.

The icon path is relative to the app folder. An unsupported or missing image is
a friendly compile-time error for a packaged app and a friendly runtime error
during development.

Window children are either `page` blocks or one `tabs` block. A window cannot
mix pages and tabs.

### Pages and tabs

A page is one full-window screen:

```text
window app "assets/icon.png" home:
    page home:
        column root padding 24:
            text title "Home";
            button settings "Settings":
                on press:
                    show preferences;
    page preferences:
        column root padding 24:
            text title "Preferences";
            button back "Back":
                on press:
                    go_back;
```

`home` must name an existing page or tab. `show <name>;` switches to a page or
selects a tab. `go_back;` and `go_forward;` move through page history. A
transition can be set per page:

```text
page home transition slide_start 220ms ease_out:
    ...
```

Transition names: `fade`, `slide_start`, `slide_end`, `slide_up`, `slide_down`,
`scale`, `none`. `slide_start` and `slide_end` mirror automatically in RTL.
The default is `fade 150ms ease_out`. If the operating system requests reduced
motion, page changes use `none` unless the app explicitly opts out with
`respect_reduced_motion false;`.

A `tabs` block is a window-level page group:

```text
window app "assets/icon.png" home:
    tabs main:
        tab home "Home":
            column root padding 24:
                text title "Home";
        tab settings "Settings":
            column root padding 24:
                text title "Settings";
```

Each `tab` is also a page for `show`, `go_back`, and the `home` name. The first
tab is selected initially. `show settings;` selects the settings tab. Tabs may
have a `tab_position top|bottom|start|end;` option.

### Layouts

Every layout has a unique name. Layouts contain widgets, other layouts, `if`
blocks, and `for` loops.

```text
column root padding 24 spacing 12 align center:
    text title "Hello";
    row actions spacing 8:
        button yes "Yes";
        button no "No";
    grid details columns 2 spacing 8:
        text name_label "Name";
        text name_value name;
        text score_label "Score";
        text score_value str(count);
    stack overlay:
        image background_image "assets/background.png";
        container overlay_box padding 16:
            text overlay_text "Overlay";
```

Layout kinds:

- `row`: children left to right in LTR, right to left in RTL.
- `column`: children top to bottom.
- `container`: a decorated box with one child. Use it for backgrounds, borders,
  clipping, and scrolling around a layout.
- `grid`: children fill cells in order. Options `columns`, `rows`, `spacing`,
  `column_spacing`, `row_spacing`.
- `stack`: children overlap. The last child is on top. Use `align` and
  `justify` to place each layer.

Layout options:

- `padding` and `margin`: `padding 16;`, `padding 16 24;` for vertical and
  horizontal, or `padding 8 16 8 16;` for top, right, bottom, left. Use
  `padding_start` and `padding_end` for direction-relative values.
- `spacing 12;`: gap between children.
- `align start|center|end|stretch;`: cross-axis alignment.
- `justify start|center|end|space_between|space_around|space_evenly;`:
  main-axis alignment.
- `width`, `height`, `min_width`, `max_width`, `min_height`, `max_height`.
- `scroll none|vertical|horizontal|both;`: make the layout scrollable.
- `background`, `border`, `radius`, `shadow`, `opacity`, `clip`.
- `grid_column`, `grid_row`, `grid_span`, `grid_row_span`: placement for a grid
  child. Without placement, children fill cells in source order.
- `visible true|false;`, `enabled true|false;`.

Sizes use logical pixels and accept:

- `width 320;`: 320 logical pixels.
- `width 50%;`: half of the available space.
- `width fill;`: fill the available space.
- `width auto;`: use the content size. This is the default.

Negative sizes are rejected. A percentage outside 0 to 100 is rejected. A
`min_width` greater than `max_width` is rejected.

High-DPI rules:

- All sizes, padding, margins, radii, font sizes, and input coordinates are
  logical pixels.
- The host renders at the display's native scale factor, including fractional
  scaling.
- Images should provide `1x`, `2x`, and `3x` variants through `src_set` or be
  vector icons. Missing variants are scaled with the best available image.
- Blur radii, shadows, and border widths scale with the display, not with the
  image pixels.
- Screenshots and accessibility bounds report logical pixels.

### Common widget options

Every widget accepts these options unless its section says otherwise:

- `width`, `height`, `min_width`, `max_width`, `min_height`, `max_height`.
- `padding`, `margin`, and their `_start`/`_end` variants.
- `align`, `justify`, `visible`, `enabled`, `opacity`, `clip`.
- `background`, `border`, `radius`, `shadow`.
- `font`, `font_size`, `font_weight`, `font_style`, `line_height`,
  `letter_spacing`, `color`, `text_align`, `direction`, `wrap`.
- `label`, `hint`, `role`, `focusable`, `focus_order`, `tooltip`.
- `style`.
- `hover:`, `press:`, `hold:`, `focus:`, `disabled:` state blocks.
- `on press:`, `on release:`, `on click:`, `on hold:`, `on change:`,
  `on submit:`, `on select:`, `on close:`, and widget-specific events.

A property line inside a widget body uses a name and a value, without `=`:

```text
button start "Start":
    width fill;
    height 48;
    background "#1f6feb";
    color "#ffffff";
    radius 8;
    hover:
        background "#388bfd";
    press:
        background "#1a5fd0";
    on press:
        show game;
```

A widget with no children or event body ends with `;`:

```text
text title "Hello" font_size 24;
```

A widget with options, states, events, or children ends with `:` and an
indented block. Options may also be written on the declaration line before the
colon or semicolon. Local properties override style properties.

### Styles

Styles hold shared property and state blocks:

```text
style primary:
    background "#1f6feb";
    color "#ffffff";
    radius 8;
    hover:
        background "#388bfd";
    press:
        background "#1a5fd0";
    focus:
        border 2 "#8ab4ff";
    disabled:
        opacity 0.5;

style danger extends primary:
    background "#d1242f";
```

Apply a style with `style primary;`. Styles cannot contain children, events, or
layout declarations. A style may extend one other style. Cycles are a friendly
compile error. Widget properties override the style; widget state blocks merge
with style state blocks, and the widget wins.

### States and animations

States:

- `hover`: pointer is over the widget.
- `press`: pointer button is down or the activation key is held.
- `hold`: pointer or key has been held for `hold_delay` (default 400ms).
- `focus`: keyboard focus is on the widget.
- `disabled`: `enabled false;` or `disabled true;` is set.

Animations are explicit:

```text
button start "Start":
    background "#1f6feb";
    animate background to "#388bfd" over 150ms ease_out;
    hover:
        animate background to "#388bfd" over 150ms ease_out;
    press:
        animate scale to 0.97 over 80ms ease_out;
```

`animate <property> to <value> over <duration> <easing>;` supports `from`,
`delay`, and `repeat`:

```text
text title "Hello":
    opacity 0;
    animate opacity from 0 to 1 over 300ms ease_in delay 50ms;
```

Easing names: `linear`, `ease_in`, `ease_out`, `ease_in_out`, `step_start`,
`step_end`. Durations use `ms` or `s`. Animations default to respecting the
operating system's reduced-motion setting. `respect_reduced_motion false;` is
allowed only when the animation is not essential and does not flash.

Forbidden animation behaviour:

- More than three flashes per second.
- Animation of large areas that cannot be disabled.
- Animation that blocks input or hides the focus ring.

### Reactivity

State is declared with `state` and changed with `set`:

```text
state count = 0;
state name = "Turtly";

window app "assets/icon.png" home:
    page home:
        column root padding 24 spacing 12:
            text title "Hello, " + name;
            text counter str(count);
            button add "Add one":
                on press:
                    set count += 1;
            button reset "Reset":
                on press:
                    set count = 0;
```

Rules:

- `state` declarations are app-scoped or component-instance-scoped.
- `set` changes a state variable. `set count = 0;`, `set count += 1;`, and the
  other shortcut forms are allowed. `set` on an unknown or non-state name is a
  friendly error.
- `let` inside an event handler creates a local variable. It does not change
  state unless the handler calls `set`.
- Widget properties, text, visibility, and layout conditions may read state and
  call functions. Reads are tracked.
- After an event handler finishes, all affected widgets are re-evaluated and
  the frame is redrawn. Updates are coalesced; ten `set` calls in one handler
  do not cause ten redraws.
- Dictionary `add` and `remove` on a state-owned dictionary mark dependents
  dirty. Replacing a state dictionary with `set` also notifies dependents.
- Handlers run on the UI thread in order. Long handlers block the window. A
  background task API needs a separate permission and design.
- There is no hidden global mutable UI state. State is explicit.

Conditional widgets use normal `if` blocks:

```text
if logged_in:
    text welcome "Welcome back";
else:
    button login "Log in";
```

Repeated widgets use `for`:

```text
for row in rows:
    row item_row spacing 8:
        text item_name row[1];
        text item_score str(row[2]);
```

Each generated widget name gets `_<index>` appended, for example
`item_row_0`, `item_name_0`, and `item_score_0`. Nested loops append another
suffix. This keeps names unique and usable in tests. The loop variable is local
to the generated widgets.

### Components and yield

A component is a reusable layout with parameters:

```text
component card(title, body):
    container card_box padding 16 background "#ffffff" radius 12:
        column card_stack spacing 8:
            text card_title title font_size 20 font_weight 600;
            text card_body body;
            yield;

window app "assets/icon.png" home:
    page home:
        column root padding 24 spacing 16:
            card welcome "Welcome" "Build something friendly.":
                button start "Start":
                    on press:
                        show game;
```

Rules:

- Component parameters follow function rules: positional, named, and default
  values are allowed. Missing, extra, duplicate, and unknown arguments are
  friendly compile errors.
- `yield;` marks where the caller's child widgets are inserted. It may appear
  once in a component. `yield` outside a component is an error.
- A component with no `yield` cannot receive children.
- Component instances have a unique instance name. Inner widget names are
  prefixed with the instance name and an underscore, for example
  `welcome_card_title`.
- Components may use other components, but direct or indirect recursion is a
  friendly compile error.
- A component may declare its own `state`; each instance gets a separate copy.
  `set` inside the component targets the nearest instance state.
- Component parameters are values. They may be text, numbers, booleans, null, or
  dictionaries. Functions and ranges are not valid parameters.

### Text, fonts, and RTL

Text widgets:

```text
text title "Hello" font_size 32 font_weight 700;
rich_text body "Use **bold**, *italic*, `code`, and [Settings](settings).";
```

Supported rich-text markup:

- `**bold**`
- `*italic*`
- `` `code` ``
- `[label](page_name)` for an internal page link
- line breaks written as real newlines in the text

Unknown markup is shown literally. HTML is never interpreted. External web
links require the `network` permission.

Direction and alignment:

- `direction auto|ltr|rtl`; `auto` uses the first strong character in the text
  and the surrounding layout direction.
- `text_align start|center|end|justify`; `start` and `end` are direction-
  relative.
- `row` and `column` reverse their visual order in RTL. Source order stays the
  logical order for focus, screen readers, and tests.
- `padding_start`, `padding_end`, `margin_start`, and `margin_end` are
  direction-relative.
- Directional icons mirror automatically in RTL. `mirror false;` disables this
  for an icon that must not flip.

Font fallback:

```text
font "Inter", "Noto Sans Arabic", "Noto Sans", "DejaVu Sans";
```

The host tries each font in order for each script run. If none covers a
character, the platform's last-resort font is used and the app does not crash.
Generic family names are `system_ui`, `sans_serif`, `serif`, and `monospace`.
Arabic shaping, ligatures, and bidi reordering are the host's responsibility;
the app never reverses text manually.

### Accessibility

Every interactive widget needs an accessible name. The `label` option wins.
Otherwise the visible text is used. A widget with no name uses its declaration
name. A compile-time warning is produced when an interactive widget has only an
underscore-like name.

Common accessibility options:

- `label "..."`: screen-reader name.
- `hint "..."`: additional instructions.
- `role button|link|heading|image|list|list_item|table|dialog|alert|status|progressbar|slider|checkbox|radio|tab|tab_panel|text|group`.
- `focusable true|false;`: default depends on the widget.
- `focus_order 10;`: lower numbers come first. `0` means declaration order.
- `announce "Saved";`: live-region announcement. Optional `announce_polite true;`
  or `announce_assertive true;`.
- `value_text "50 percent";`: spoken value for sliders, progress bars, and
  ratings when the raw number is not enough.

Keyboard rules:

- Tab and Shift+Tab move through focusable widgets in logical order.
- Enter activates a button; Space toggles a checkbox or switch.
- Arrow keys move within radio groups, sliders, tabs, and tables.
- Escape closes a dialog or popup and returns focus to the opener.
- Home and End move to the first or last item in a list, table, or slider.
- Page Up and Page Down scroll a focused scrollable area.
- Focus is never trapped except inside a modal dialog.
- The focus ring is always visible, including in high-contrast mode.

Screen-reader rules:

- Buttons read their label, role, and disabled state.
- Checkboxes, switches, and radios read their checked state.
- Sliders and progress bars read their value and min/max.
- Text fields read their label, placeholder, mode, and validation error.
- Tables expose row and column headers.
- Charts provide a text summary and an optional data table.
- Maps provide a place list for keyboard and screen-reader users.
- Page changes announce the page title. Dialogs announce their title.
- Toasts and errors use a live region. A toast does not steal focus.
- Decorative images and icons are hidden from screen readers. An `icon` with a
  `label` becomes meaningful.

Visual rules:

- Text contrast is at least 4.5:1; large text and UI borders at least 3:1.
- Interactive targets are at least 24 by 24 logical pixels.
- Colour is never the only way to show state.
- `system_color text|background|accent|border|error` can be used in colour
  options so the host can supply high-contrast values.
- Reduced motion follows the operating system by default.
- `theme system|light|dark` follows the system setting. Individual colours may
  provide `dark_color`, `dark_background`, and similar `dark_` variants.

### Input

The window receives keyboard and mouse events after the `input` permission is
granted. Handlers are declared on a widget, page, or window:

```text
window app "assets/icon.png" home:
    page home:
        column root:
            button start "Start":
                on press:
                    show game;
        on key press:
            if key == "Escape":
                close_dialog;
```

Event fields:

- `key` for keyboard events: a logical key name such as `"W"`, `"Enter"`,
  `"Escape"`, `"ArrowLeft"`, `"F1"`, `"Shift"`, or `"Ctrl"`.
- `key_code` for physical position, using the W3C `KeyboardEvent.code` names
  such as `"KeyW"`, `"Digit1"`, `"ArrowLeft"`, or `"F1"`.
- `mouse_button`: `"LMB"`, `"RMB"`, `"MMB"`, `"X1"`, or `"X2"`.
- `x`, `y`: logical pixel coordinates relative to the window.
- `delta_x`, `delta_y`: scroll or pointer movement.

Synthetic input functions:

```text
key.press("W");
key.hold("W");
key.release("W");
key.press("Ctrl+Shift+S");
key.code("KeyW");
key.type("Hello");

mouse.press("LMB");
mouse.hold("LMB");
mouse.release("LMB");
mouse.move(320, 200);
mouse.wheel(0, -120);

cursor.hover(start);
cursor.focus(start);
cursor.scroll(list, 0, 240);
```

Rules:

- `key.press` uses a logical key name. `key.code` uses a physical position and
  is layout-independent. `key.type` sends characters through the host input
  method and depends on the active keyboard layout.
- Modifiers can be combined with `+`: `"Ctrl+Shift+S"`, `"Alt+F4"`,
  `"Meta+Space"`. Use `"Cmd"` as an alias for `"Meta"` on macOS.
- Supported named keys include letters, digits, `Enter`, `Escape`, `Tab`,
  `Space`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`,
  `PageDown`, `ArrowUp`, `ArrowDown`, `ArrowLeft`, `ArrowRight`, `Shift`,
  `Ctrl`, `Alt`, `Meta`, `CapsLock`, `NumLock`, `ScrollLock`, `PrintScreen`,
  `Pause`, `Minus`, `Equal`, `Comma`, `Period`, `Slash`, `Semicolon`,
  `Quote`, `BracketLeft`, `BracketRight`, `Backslash`, `Grave`, and `F1` to
  `F24`. Unknown names are friendly errors that suggest the closest match.
- Mouse buttons are `LMB` (left), `RMB` (right), `MMB` (middle), `X1`, and
  `X2`.
- `cursor.hover`, `cursor.focus`, and `cursor.scroll` use a widget name. The
  name must be a literal widget name declared in the same window. They are
  intended for tests, tutorials, and accessibility checks. Synthetic input is
  allowed only with the `input` permission.
- Input events are queued in order. Only the focused window receives them. A
  widget handler runs first, then the page handler, then the window handler,
  unless a handler calls `handled;`.
- Real keyboard and mouse input require `input`; a GUI app without it can still
  show and render, but cannot read keys or pointer events.

Typed characters are deliberately separate from physical key presses: a
keyboard layout may produce a character from a different physical key.

### Permissions and the window limiter

GUI apps add these manifest permissions:

```toml
permissions = ["console", "gui", "input", "storage", "filesystem", "audio", "network"]
```

- `gui`: create and render a window. Required for every GUI app.
- `input`: read keyboard and mouse events and use synthetic input.
- `storage`: local save/load and MediaUpload.
- `filesystem`: path file methods that read, write, list, and trash files chosen
  by the program.
- `audio`: play audio with AudioPlayer.
- `network`: remote video, maps, YouTube, and remote PDFs.

`console` remains available for diagnostics but a packaged GUI app does not
need it. Each permission is off by default when the manifest lists permissions
explicitly. The host enforces every permission and returns a friendly error
that names the missing permission.

Window limiter:

- The app layer allows exactly one top-level window per app.
- `dialog`, `popup_menu`, `toast`, and `tooltip` are in-window surfaces, not
  operating-system windows.
- The manifest key `window_limit` defaults to `1` and accepts `1` to `4`.
  Values outside that range are rejected at export time. The current design
  accepts only `1`.
- The runtime refuses to create more than `window_limit` windows and reports a
  friendly error. There is no `open_window` function.
- The `window` block is a declaration, not a loop body. An app cannot create
  windows dynamically.
- A multi-window API needs a separate design, a permission, and an explicit
  user-visible reason.

Other limits:

- pages or tabs per window: 32;
- widgets per window: 10,000;
- layout nesting: 64;
- component nesting: 32;
- text value length: 1 MiB per widget;
- image size: 64 MiB per image;
- table rows: 100,000;
- chart points: 10,000;
- map markers: 1,000;
- active timers: 128;
- simultaneous audio players: 8.

Limits produce friendly errors, not panics. The numbers may be adjusted after
profiling, but they may not grow without a documented design review.

### Core widgets

The core widget set uses lowercase `snake_case` names.

#### Text

```text
text title "Hello" font_size 32 font_weight 700;
```

Options: `font`, `font_size`, `font_weight`, `font_style`, `line_height`,
`letter_spacing`, `color`, `text_align`, `direction`, `wrap`, `max_lines`,
`selectable`, `label`.

#### RichText

```text
rich_text body "Use **bold**, *italic*, `code`, and [Settings](settings).";
```

Options: the Text options plus `link_color`, `link_hover_color`, and
`on link:` with a `page` field. External links require the `network`
permission.

#### Image

```text
image logo "assets/logo.png" width 160 height 160;
```

Options: `fit contain|cover|fill|none`, `alt`, `corner_radius`, `opacity`,
`tint`, `src_set ["logo.png", "logo@2x.png", "logo@3x.png"]`.

#### Icon

```text
icon close "close" size 20 color "#333333";
```

Options: `size`, `color`, `mirror`, `label`, `hint`. The ID must exist in
`docs/icons.md`. Unknown IDs are friendly errors with a close match.

#### Button

One widget covers text, icon, image, hold, and disabled states:

```text
button start "Start" icon "play" icon_after false style primary:
    hold_delay 400ms;
    on press:
        show game;
    on hold:
        show_help;
```

Options: `icon`, `icon_after`, `image`, `image_after`, `hold_delay`,
`hold_repeat`, `enabled`, `disabled`, `on press`, `on release`, `on click`,
`on hold`.

#### ToggleSwitch

```text
toggle_switch music "Music" on true:
    on change:
        set music_on = music;
```

Options: `on`, `on_text`, `off_text`, `on change`.

#### Checkbox

```text
checkbox terms "I agree" checked false;
```

Options: `checked`, `tristate`, `on change`.

#### RadioButton

```text
radio_group size_group:
    radio_button small "Small" value "small";
    radio_button large "Large" value "large" checked true;
```

`radio_group` groups radio widgets. Options: `value`, `checked`, `group`,
`on change`.

#### Slider

```text
slider volume min 0 max 100 step 1 value 50:
    value_text str(volume) + "%";
    on change:
        set volume_value = volume;
```

Options: `min`, `max`, `step`, `value`, `orientation`, `show_value`,
`value_text`, `on change`.

#### TextField

```text
text_field name placeholder "Your name" mode single max_length 80:
    on change:
        set player_name = name;
    on submit:
        save_name;
```

Options: `value`, `placeholder`, `mode single|multi|password|pin`, `pin_length`,
`max_length`, `min_length`, `required`, `pattern`, `on change`, `on submit`.
`mode pin` shows a fixed number of boxes and only accepts digits.

#### DropdownMenu

```text
dropdown quality items ["Low", "Medium", "High"] selected 1:
    on change:
        set quality_index = selected;
```

Options: `items`, `selected`, `placeholder`, `on change`. `items` may be a
dictionary of `[value, label]` pairs.

#### PopupMenu

```text
popup_menu file_menu items ["New", "Open", "Save"]:
    on select:
        set file_action = selected;

button file "File":
    on press:
        open file_menu;
```

Options: `items`, `anchor`, `on select`. A popup is anchored to a widget or to
the pointer. `open`, `close`, and `toggle` control it.

#### NavBar

```text
nav_bar top_bar "Turtly":
    button back "Back" icon "arrow_left":
        on press:
            go_back;
    button settings "Settings" icon "settings":
        on press:
            show preferences;
```

Options: `title`, `back`, `show_back`, `height`, `background`. Children are
buttons or a title area.

#### Footer

```text
footer bottom_bar:
    text status "Ready";
    button help "Help":
        on press:
            open help_dialog;
```

Options: `height`, `background`, `text`. Children are laid out in a row.

#### Toast

```text
toast saved "Saved" duration 2500;
```

Options: `duration`, `position top|bottom|start|end`, `action`, `on action`.
Show with `show saved;`; hide with `hide saved;`. Toasts do not steal focus.

#### Tooltip

```text
tooltip help_tip "Press Enter to open";
```

Options: `delay`, `duration`, `anchor`, `position`. Most widgets can also use
the `tooltip "..."` option for a plain-text tooltip. `show help_tip;` and
`hide help_tip;` control a custom tooltip.

#### Dialog

```text
dialog confirm_delete "Delete item?" modal true:
    column dialog_body spacing 12:
        text dialog_text "This cannot be undone.";
        row dialog_actions spacing 8:
            button cancel "Cancel":
                on press:
                    close confirm_delete;
            button delete "Delete" style danger:
                on press:
                    delete_item;
                    close confirm_delete;
```

Options: `modal`, `on close`, `close_on_escape`, `initial_focus`. A modal
dialog traps focus and returns it to the opener. `open dialog_name;`,
`close dialog_name;`.

#### Table

```text
table scores columns ["Name", "Score"]:
    rows [
        ["Ada", 10],
        ["Bo", 7]
    ];
    on row_select:
        set selected_row = row;
```

Options: `columns`, `rows`, `row_height`, `header`, `sortable`, `on row_select`,
`on sort`. Values are read-only. An editable table needs a separate design.

#### ProgressBar

```text
progress_bar download value 40 max 100;
```

Options: `value`, `max`, `indeterminate`, `value_text`, `color`.

#### Timer

```text
timer refresh interval 1000ms repeat true running true:
    on tick:
        set ticks += 1;
```

Options: `interval`, `repeat`, `running`, `on tick`. `start timer_name;`,
`stop timer_name;`. Timers run on the UI thread.

#### MediaUpload

```text
media_upload photo accept ["image/png", "image/jpeg"] multiple false:
    on files:
        set selected_photo = files[1];
```

Options: `accept`, `multiple`, `max_size`, `on files`. Requires `storage`. The
host opens the platform file picker; the app never sees an arbitrary path.

#### Calendar

```text
calendar trip month 7 year 2026 selected null:
    on select:
        set trip_date = date;
```

Options: `month`, `year`, `selected`, `mode single|range`, `on select`.

#### RatingBar

```text
rating_bar stars max 5 value 3:
    on change:
        set rating = value;
```

Options: `max`, `value`, `allow_half`, `icon`, `on change`.

### Additional widgets

These widgets extend the core set.

- `chart name`: line, bar, or area chart. Options `type`, `series`, `labels`,
  `min`, `max`, `legend`, `summary`.
- `circle_chart name`: ring chart. Options `value`, `max`, `color`,
  `track_color`, `label`.
- `blur name`: backdrop blur. Options `radius`, `quality`, `clip`. It blurs the
  content painted behind it; it does not blur its own children.
- `audio_player name "assets/music.ogg"`: options `loop`, `volume`, `autoplay`,
  `on ended`, `on error`. Requires `audio`.
- `custom_map name "assets/map.png"`: options `markers`, `zoom`, `min_zoom`,
  `max_zoom`, `pan`, `on marker_press`. Markers are dictionaries with `x`, `y`,
  `label`, and `data`.
- `signature name`: canvas for a handwritten signature. Options `pen_color`,
  `pen_width`, `on change`, `on clear`.
- `freeform_drawing name`: canvas for drawing. Options `tools`, `color`,
  `width`, `on change`, `on clear`.

### Optional widgets

Optional widgets require `network` where remote content is involved.

- `video_player name "assets/movie.mp4"`: local or remote video, captions,
  `on ended`, `on error`. Requires `storage` for local media and `network` for
  remote media.
- `youtube_player name "VIDEO_ID"`: options `start`, `controls`, `privacy`,
  `on error`. Requires `network`.
- `pdf_viewer name "assets/manual.pdf"`: local or remote PDF, page navigation,
  zoom, text selection. Requires `storage` for local files and `network` for
  remote files.
- `static_map name`: a non-interactive map image with markers. Options
  `center`, `zoom`, `markers`, `attribution`. Requires `network`.
- `live_map name`: a pannable and zoomable map. Options `center`, `zoom`,
  `markers`, `on marker_press`. Requires `network`.
- `place_picker name`: search and choose a place. Options `center`, `radius`,
  `on select`. Requires `network`.

Optional widgets fail with a friendly error when the permission or platform
service is missing. They never crash the app or leave a blank window without an
explanation.

### GUI errors

GUI errors use the same friendly format as language errors and add a widget
path:

```text
Oops! Line 12: `start` is already used by another widget in this window.
  button start "Start":
```

Paths look like `window app > page home > column root > button start`.

Checked at compile time:

- duplicate names;
- missing home page;
- unknown page, widget, style, or component;
- unknown icon ID;
- invalid size, percentage, colour, or alignment;
- unlabeled interactive widget;
- component cycle or misplaced `yield`;
- unknown event for a widget;
- `set` on a name that is not state;
- `open` or `close` on a widget that is not a dialog or popup.

Checked at run time:

- missing image or font;
- permission denied;
- host window creation failure;
- platform service unavailable;
- input target not found;
- animation or timer limit exceeded.

### GUI testing plan

Implementation tests cover:

- parsing and compiling every widget and option;
- duplicate names, missing pages, and unknown icons;
- layout output at fixed sizes and under resizing;
- percentage, fill, min/max, scrolling, and grid placement;
- high-DPI scale factors including fractional scaling;
- LTR, RTL, Arabic shaping, mixed-direction text, and mirrored icons;
- keyboard focus order, focus ring, Escape handling, and modal focus traps;
- screen-reader labels, hints, roles, values, and live announcements;
- reduced motion and high-contrast system colours;
- state updates, batching, conditional widgets, and repeated widgets;
- component arguments, defaults, `yield`, and recursion errors;
- every core, additional, and optional widget;
- permission denial for `gui`, `input`, `storage`, `audio`, and `network`;
- the one-window limiter and invalid `window_limit` values;
- every limit with a friendly error;
- Linux, macOS, and Windows host implementations.

## Part II: Local save and load

Turtly needs a small, safe way for desktop apps and games to keep settings and
progress. It does not need a database. The design below keeps saving local,
app-scoped, atomic, and explicit.

### Save goals

- Save settings and progress without exposing arbitrary filesystem paths.
- Keep the data readable by the app, not executable.
- Recover safely from a crash during a save.
- Work on Linux, macOS, and Windows.
- Stay dependency-free in the Rust runtime.
- Make corruption visible with a friendly error rather than silently losing
  data.
- Be small enough to implement in the existing host boundary.

### Save non-goals

- Databases, queries, indexes, or concurrent multi-user access.
- Cloud sync.
- Encryption or secret storage.
- Arbitrary file paths chosen by the program.
- Loading Turtly source or executing saved text.
- Automatic background saving without the program asking.

### Storage permission

Saving and loading require one manifest permission:

```toml
permissions = ["console", "storage"]
```

`storage` is off by default when a manifest lists permissions explicitly. It
covers both reading and writing the app's own save file, and MediaUpload. There
is no separate path permission and no way for a program to ask for a different
directory.

A denied call raises a friendly runtime error naming the `storage` permission.
The app builder should explain the permission before an app is exported.

### App data location

The host chooses one directory per app id:

- Linux: `$XDG_DATA_HOME/turtly/<id>/` or
  `~/.local/share/turtly/<id>/` when `XDG_DATA_HOME` is unset.
- macOS: `~/Library/Application Support/Turtly/<id>/`.
- Windows: `%LOCALAPPDATA%\Turtly\<id>\`.

`<id>` is the sanitised manifest id. The runtime creates the directory on the
first successful save. A save file is named `save.bin`.

Programs cannot choose a path, a filename, or a parent folder. If a future
feature needs user-selected documents, that is a separate permission and a
separate API.

### Save language API

The API uses two namespaces, `save` and `load`, following the existing
`output.nl` and `call.name` dotted style:

```text
save.set(key, value)
save.remove(key)
load.get(key, fallback)
load.has(key)
load.keys()
```

Examples:

```text
save.set("volume", 7);
save.set("player_name", "Ada");
save.set("music", true);
save.set("slot1", player);

let volume = load.get("volume", 5);
let name = load.get("player_name", "Player");
let music = load.get("music", true);
let slot1 = load.get("slot1", []);
let has_slot = load.has("slot1");
let keys = load.keys();
```

Semantics:

- `save.set(key, value)` stores or replaces one value and writes the whole save
  file atomically. It returns `null`.
- `save.remove(key)` removes one key and writes the file. Removing a missing
  key succeeds and writes nothing if the file is unchanged.
- `load.get(key, fallback)` returns the stored value, or the fallback value
  when the key is missing. The fallback may be any value. Type is preserved; a
  stored number is not converted to text.
- `load.has(key)` returns a boolean.
- `load.keys()` returns a dictionary of text keys in sorted order.

Keys must be text and must match `[A-Za-z0-9._-]{1,64}`. A key cannot contain a
slash, backslash, colon, or whitespace. This keeps keys portable and prevents
path-like keys from being mistaken for files.

Saved values may be `null`, booleans, numbers, text, paths, or dictionaries
containing those values. Ranges, iterators, uninitialised values, and functions
cannot be saved. An attempt to save an unsupported value fails with a friendly
error before the file is changed.

Dictionaries are saved deeply. Shared references are written as independent
values; cycles are rejected with a friendly error because Turtly dictionaries
can be added to themselves through `add`.

### Why not save(path, value)

A path argument would force every app to think about filesystem layout,
traversal, permissions, and portability. It would also let a downloaded app
write anywhere the user can write. App-scoped keys cover settings and progress
without exposing the filesystem.

### Save file format

The save file is a small versioned binary format. It is not Turtly source and
must never be compiled or executed.

```text
magic       12 bytes  "TURTLYSAVE1\n"
records     u32       number of records, little endian
record      repeated, sorted by key
  key_len   u16       UTF-8 byte length, 1 to 64
  key       bytes     UTF-8 key
  value     encoded value
checksum    32 bytes  SHA-256 of every preceding byte
```

Value encoding:

```text
0x00  null
0x01  false
0x02  true
0x03  int, i64 little endian
0x04  float, f64 little endian, must be finite
0x05  text, u32 byte length, UTF-8 bytes
0x06  path, u32 byte length, UTF-8 bytes
0x07  dictionary, u32 item count, then that many values
```

Limits:

- save file size: 8 MiB;
- records: 1000;
- key length: 64 bytes;
- dictionary nesting: 32;
- dictionary items per value: 100,000;
- text or path value length: 1 MiB.

The loader checks the magic, lengths, type tags, UTF-8, limits, and checksum
before returning any value. Extra trailing bytes are an error. Unknown tags or
an unsupported version produce a friendly error.

### Atomic writes

A save writes to `save.bin.tmp` in the same app directory, flushes the file,
renames it over `save.bin`, and refreshes the directory entry where the platform
supports it. A crash leaves either the old complete file or the new complete
file, never a partially overwritten file. A stale temporary file is removed on
the next successful save.

The runtime does not keep an open handle between calls. Each `save.*` call
loads, updates, and writes the file. This is simple and safe for small data.
Apps that save every frame should batch changes and save less often.

### Save errors and recovery

- Missing file: `load.get` returns the fallback; `load.has` returns false;
  `load.keys` returns an empty dictionary.
- Missing key: `load.get` returns the fallback; `load.has` returns false.
- Corrupt file, wrong checksum, unsupported version, or limit violation: a
  friendly runtime error. The file is left untouched so the user or app can
  inspect or delete it.
- Write failure: a friendly runtime error. The old file remains in place.
- Permission denied: a friendly runtime error naming `storage`.
- Unsupported value: a friendly runtime error before any write.

A game that wants a fresh start can catch the corrupt-file error with
`suppress:` and call `save.remove` for each known key, or the app can show a
message and offer to reset. Silent resets are not allowed because they hide
data loss.

### Save versioning and compatibility

The magic includes the format version. A future version must either read the
old format or refuse it with a clear message. Unknown keys are preserved when
possible: `save.set` and `save.remove` load the current file and rewrite all
records, not only the keys the program knows about. This lets a newer version of
an app keep settings written by an older version.

The checksum is not a security signature. It detects accidental corruption, not
a determined attacker who can edit the file. The save file is plaintext and
must not contain passwords, tokens, or other secrets.

### Save testing plan

Implementation tests cover:

- round-trip of every supported value type and nested dictionaries;
- fallback behaviour for missing files and keys;
- checksum failure and unsupported version;
- limits for file size, records, nesting, dictionary items, and text length;
- atomic replace with an interrupted write simulation;
- permission denial;
- keys with invalid characters;
- saving and loading a game progress dictionary;
- Linux, macOS, and Windows path selection through a host abstraction;
- no arbitrary path argument in the public API.

## Summary

The app layer uses one top-level window, explicit `state` and `set`
reactivity, reusable components with `yield`, and a permission-gated host for
input, storage, audio, and network access. The local save API keeps app data in
an app-scoped directory, writes atomically, validates every record, and reports
corruption with a friendly error instead of resetting silently.

The design keeps the language independent of any single toolkit: a host
implements rendering, events, and platform storage, while the compiler and VM
remain free of operating-system code.
