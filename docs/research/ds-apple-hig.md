# Apple HIG reference values for a macOS-style server list

Read on 2026-11-25 from the HIG JSON (`developer.apple.com/tutorials/data/design/human-interface-guidelines/<page>.json`) and SwiftUI/AppKit docs JSON. Raw copies are in `D:/tmp/ds-measure/apple/`.
Current platform: Apple Design Resources lists a **macOS 27** UI kit (Figma and Sketch only). The HIG pages describe Liquid Glass and have no separate Sequoia values.
HIG = `https://developer.apple.com/design/human-interface-guidelines/`. Docs = `https://developer.apple.com/documentation/`.
"not found" means the value isn't published on any page read. Pixel values that only exist inside the Figma or Sketch kit were not extracted.

## 1. macOS type styles

Source: HIG `typography` (Specifications > macOS built-in text styles; change log 16 Dec 2025)

| Style | Weight | Size pt | Line height pt | Emphasized weight | Tracking pt (from table below) |
|---|---|---|---|---|---|
| Large Title | Regular | 26 | 32 | Bold | +0.22 |
| Title 1 | Regular | 22 | 26 | Bold | -0.26 |
| Title 2 | Regular | 17 | 22 | Bold | -0.43 |
| Title 3 | Regular | 15 | 20 | Semibold | -0.23 |
| Headline | Bold | 13 | 16 | Heavy | -0.08 |
| Body | Regular | 13 | 16 | Semibold | -0.08 |
| Callout | Regular | 12 | 15 | Semibold | 0 |
| Subheadline | Regular | 11 | 14 | Semibold | +0.06 |
| Footnote | Regular | 10 | 13 | Semibold | +0.12 |
| Caption 1 | Regular | 10 | 13 | Medium | +0.12 |
| Caption 2 | Medium | 10 | 13 | Semibold | +0.12 |

macOS tracking table (HIG `typography#macOS-tracking-values`), size pt: tracking 1/1000 em (pt)

| Size | Track | Size | Track | Size | Track | Size | Track |
|---|---|---|---|---|---|---|---|
| 6 | +41 (+0.24) | 13 | -6 (-0.08) | 20 | -23 (-0.45) | 27 | +11 (+0.29) |
| 7 | +34 (+0.23) | 14 | -11 (-0.15) | 21 | -18 (-0.36) | 28 | +14 (+0.38) |
| 8 | +26 (+0.21) | 15 | -16 (-0.23) | 22 | -12 (-0.26) | 29-30 | +14 (+0.40) |
| 9 | +19 (+0.17) | 16 | -20 (-0.31) | 23 | -4 (-0.10) | 32 | +13 (+0.41) |
| 10 | +12 (+0.12) | 17 | -26 (-0.43) | 24 | +3 (+0.07) | 36 | +10 (+0.37) |
| 11 | +6 (+0.06) | 18 | -25 (-0.44) | 25 | +6 (+0.15) | 48 | +8 (+0.35) |
| 12 | 0 (0.0) | 19 | -24 (-0.45) | 26 | +8 (+0.22) | 80+ | 0 |

| Item | Value | Source |
|---|---|---|
| Default / minimum text size, macOS | 13 pt / 10 pt | HIG `typography`, `accessibility` |
| System font | SF Pro. Optical sizes are continuous, with no fixed Text/Display switch | HIG `typography` |
| Weights to prefer | Regular, Medium, Semibold, Bold. Avoid Ultralight, Thin and Light | HIG `typography` |
| Fallback when SF Pro is unavailable | not found. The HIG only says not to embed system fonts and to use the APIs | HIG `typography` |

## 2. Colours

System colours (SwiftUI `Color`), from the swatch alt text in HIG `color`. These are the values updated on 9 Jun 2025 for the Liquid Glass era. The HIG says not to hard-code them because values can change between releases.

| Colour | Light | Dark | Incr. contrast light | Incr. contrast dark |
|---|---|---|---|---|
| Blue (default accent) | 0,136,255 `#0088FF` | 0,145,255 `#0091FF` | 30,110,244 | 92,184,255 |
| Red | 255,56,60 | 255,66,69 | 233,21,45 | 255,97,101 |
| Orange | 255,141,40 | 255,146,48 | 197,83,0 | 255,160,86 |
| Yellow | 255,204,0 | 255,214,0 | 161,106,0 | 254,223,67 |
| Green | 52,199,89 | 48,209,88 | 0,137,50 | 74,217,104 |
| Mint | 0,200,179 | 0,218,195 | not read | not read |
| Teal | 0,195,208 | 0,210,224 | not read | not read |
| Cyan | 0,192,232 | 60,211,254 | not read | not read |
| Indigo | 97,85,245 | 109,124,255 | not read | not read |
| Purple | 203,48,224 | 219,52,242 | not read | not read |
| Pink | 255,45,85 | 255,55,95 | not read | not read |
| Brown | 172,127,94 | 183,138,102 | not read | not read |
| Gray (iOS systemGray, also SwiftUI gray) | 142,142,147 | 142,142,147 | - | - |
| iOS systemGray2-6 light | 174,174,178 / 199,199,204 / 209,209,214 / 229,229,234 / 242,242,247 | | | |
| iOS systemGray2-6 dark | 99,99,102 / 72,72,74 / 58,58,60 / 44,44,46 / 28,28,30 | | | |

macOS semantic colours (AppKit `NSColor`, HIG `color#macOS`). The HIG names each one and its purpose but publishes **no RGB values** for any of them.

| Colour | API | Use | Light / dark value |
|---|---|---|---|
| Label, secondary, tertiary, quaternary | `labelColor`, `secondaryLabelColor`, `tertiaryLabelColor`, `quaternaryLabelColor` | Primary text down to watermark text | not found |
| Separator | `separatorColor` | Between sections of content | not found |
| Grid | `gridColor` | Table gridlines | not found |
| Control background | `controlBackgroundColor` | Large elements such as a browser or table | not found |
| Window background | `windowBackgroundColor` | Window background | not found |
| Alternating rows | `alternatingContentBackgroundColors` | Alternating table rows | not found |
| Selected content background | `selectedContentBackgroundColor` | Selection in the key window | not found (follows the accent) |
| Unemphasized selection | `unemphasizedSelectedContentBackgroundColor` | Selection in a non-key window or view | not found |
| Alternate selected text | `alternateSelectedControlTextColor` | Text on a selected row | not found |
| Accent | `controlAccentColor` | The user's System Settings accent | Multicolor uses the app accent (macOS 11+) |
| Focus ring | `keyboardFocusIndicatorColor` | Keyboard focus ring | not found |

## 3. Materials and Liquid Glass

Source: HIG `materials` (9 Sep 2025), `color#Liquid-Glass-color`, `windows`, `dark-mode`

| Topic | Published guidance |
|---|---|
| Two layers | Liquid Glass is the functional layer for controls and navigation (toolbars, sidebars). Standard materials go in the content layer. Don't put Liquid Glass in the content layer. |
| Glass variants | **Regular** blurs background content and adjusts its luminosity. Use it for text-heavy parts: alerts, sidebars, popovers. **Clear** is highly translucent and only for use over media. |
| Dimming layer | For clear glass over bright content, add a dark dimming layer at **35% opacity** |
| Sidebar | Liquid Glass "appears more opaque in larger elements like sidebars". The sidebar floats above content, and content can extend beneath it (`backgroundExtensionEffect()`). |
| Toolbar | Glass with no colour of its own. Symbols and text are monochrome and flip light or dark with the content behind them. Avoid custom toolbar backgrounds. Use a scroll edge effect (`ScrollEdgeEffectStyle`) instead. |
| Colour on glass | Use sparingly. Put colour on the background of the primary action (prominent button), not on several controls |
| Standard macOS materials | `NSVisualEffectView.Material` (sidebar, window background, header view, popover, etc.). The HIG names no values. Blending modes are behind-window and within-window. |
| Blur radius or opacity per material | not found |
| Inactive windows | Don't use materials, so they look subdued |
| Desktop tinting | With the graphite accent, window backgrounds pick up colour from the wallpaper. Add slight transparency only to neutral custom backgrounds. |
| Reduce Transparency | Use opaque backgrounds when `accessibilityDisplayShouldReduceTransparency` is true (Docs `appkit/nsworkspace/accessibilitydisplayshouldreducetransparency`) |
| Toolbar corners | Standard toolbar controls have corner radii concentric with the bar. Custom controls should match. (HIG `toolbars`) |

## 4. Layout values

| Item | Value | Source |
|---|---|---|
| Window corner radius | not found | HIG `windows` |
| Toolbar height, unified / compact | not found. HIG `toolbars` shows Standard and Compact tabs as images only | HIG `toolbars` |
| Toolbar title | Under 15 characters. Never the app name | HIG `toolbars` |
| Toolbar groups | Leading, center, trailing. At most 3 groups. One `.prominent` primary action on the trailing side. The system adds the overflow menu | HIG `toolbars` |
| Sidebar width range | not found in the HIG. SwiftUI doc example: `navigationSplitViewColumnWidth(min:150, ideal:200, max:400)` (example only, not a default) | Docs `swiftui/view/navigationsplitviewcolumnwidth(min:ideal:max:)` |
| Sidebar row height | Depends on the small, medium or large sidebar icon size the user sets in General settings. Exact values not found | HIG `sidebars#macOS` |
| Table row heights S/M/L | `NSTableView.RowSizeStyle` small, medium and large exist. Heights not published | Docs `appkit/nstableview/rowsizestyle-swift.enum` |
| Table styles | automatic, fullWidth, inset, sourceList, plain | Docs `appkit/nstableview/style-swift.enum` |
| Control sizes | mini, small, regular (default), large, extraLarge (`NSControl.ControlSize`, SwiftUI `ControlSize`). Pixel heights per control not found | Docs `appkit/nscontrol/controlsize-swift.enum` |
| Default / minimum control size, macOS | **28x28 pt / 20x20 pt** | HIG `accessibility#Mobility` |
| Padding around controls | About **12 pt** around bezeled elements and about **24 pt** around borderless ones | HIG `accessibility#Mobility` |
| Image button padding | About 10 px between the image and the button edge | HIG `buttons#Image-buttons` |
| Mini switch | Height similar to other controls. Use it for single rows in grouped forms | HIG `toggles#macOS` |
| Split-view divider | Thin divider is **1 pt** | HIG `split-views#macOS` |
| Inspector width | Doc example: `inspectorColumnWidth(min:150, ideal:225, max:400)`. Collapses below the minimum | Docs `swiftui/view/inspectorcolumnwidth(min:ideal:max:)` |
| Standard margins and spacing | not found for macOS. The HIG points to the layout guides and the Design Resources kit | HIG `layout` |
| Bottom of window | Keep critical controls out of bottom bars and the bottom of the sidebar | HIG `layout`, `windows`, `sidebars` |

## 5. Behaviour

| Pattern | Guidance | Source |
|---|---|---|
| Inspector | Trailing pane showing details of the current selection, updating when the selection changes. Opened by a trailing toolbar button. Show Inspector shortcut is Option-Command-I. A segmented control suits an inspector | HIG `panels`, `toolbars`, `keyboards`, `segmented-controls` |
| SwiftUI inspector | `.inspector(isPresented:)` is a trailing column in regular width and becomes a sheet in compact width | Docs `swiftui/view/inspector(ispresented:content:)` |
| Source list / sidebar | At most 2 levels, with disclosure for deeper levels. Use SF Symbols in the accent colour, which follows the user's accent. Can auto-collapse when the window narrows. Search goes at the top of the sidebar when it filters the sidebar | HIG `sidebars`, `search-fields` |
| Search field | On the trailing side of the toolbar for searches across split-view panes | HIG `search-fields#iPadOS-macOS` |
| Tables | Click a header to sort and click again to reverse. Columns are resizable. Alternating rows for wide tables. Truncate in the middle to keep the start and end | HIG `lists-and-tables#macOS`, `outline-views` |
| Selection highlight | A focused list shows **white text on an accent-colour fill**. An unfocused list shows normal text on a **gray** fill (emphasized vs unemphasized) | HIG `focus-and-selection` |
| Navigation lists | Keep the selected row highlighted so the path stays visible | HIG `lists-and-tables` |
| Sheets | Card with rounded corners over a dimmed parent. Use a reasonable fixed size. Don't block other windows | HIG `sheets#macOS` |
| Popovers | Can be detachable and become a panel. A detached popover should look almost the same | HIG `popovers#macOS` |
| Window states | Key, main or inactive. Only the key window shows coloured traffic lights. Inactive windows are gray with no materials | HIG `windows` |
| Push buttons | Add a trailing ellipsis when the button opens another view. Square buttons sit under tables for add/remove | HIG `buttons#macOS` |

## 6. Motion

| Item | Value | Source |
|---|---|---|
| HIG guidance | Use motion only with a purpose. Keep it optional and never the only signal. Avoid it on frequent interactions. Let people cancel it. The HIG publishes no curve or duration values for macOS | HIG `motion` |
| `Animation.default` (macOS 14+) | spring, `response 0.55`, `dampingFraction 1.0`, `blendDuration 0` | Docs `swiftui/animation/default` |
| `.spring(response:dampingFraction:blendDuration:)` defaults | `0.5`, `0.825`, `0` | Docs `swiftui/animation/spring(response:dampingfraction:blendduration:)` |
| `.spring(duration:bounce:blendDuration:)` defaults | `0.5`, `0.0`, `0` | Docs `swiftui/animation/spring(duration:bounce:blendduration:)` |
| `.interactiveSpring` defaults | response `0.15`, dampingFraction `0.86`, blendDuration `0.25` | Docs `swiftui/animation/interactivespring(...)` |
| `.smooth` / `.snappy` / `.bouncy` | All `duration 0.5`, `extraBounce 0.0`. Bounce described as none / small / higher. The exact bounce numbers aren't published | Docs `swiftui/animation/smooth(duration:extrabounce:)` etc. |
| Spring conversion example | `Spring(duration:0.5, bounce:0.3)` gives mass 1, stiffness 157.9, damping 17.6 | Docs `swiftui/spring` |
| Reduce Motion | Cut automatic and repeating animation (zoom, scale, parallax). Tighten springs to reduce bounce. Replace x/y/z movement with fades. Don't animate into or out of blur or depth | HIG `accessibility#Cognitive` |
| AppKit flag | `NSWorkspace.accessibilityDisplayShouldReduceMotion`: avoid large animations, especially 3D ones | Docs `appkit/nsworkspace/accessibilitydisplayshouldreducemotion` |

## 7. Accessibility

| Item | Value | Source |
|---|---|---|
| Contrast minimum | Text up to 17 pt: **4.5:1**. 18 pt and up: **3:1**. Bold at any size: **3:1**. Check light and dark modes. If you can't meet this by default, provide it under Increase Contrast | HIG `accessibility#Vision` |
| Colour alone | Never the only signal. Add a shape, icon or text | HIG `accessibility`, `color` |
| Full Keyboard Access | Support it. Ctrl-F1 toggles it. Ctrl-F5 moves to the toolbar. Ctrl-Tab moves to the next group or table. Ctrl-arrows move between cells. Don't use Control as a modifier | HIG `keyboards` |
| What takes focus | With Full Keyboard Access, only content (list items, text and search fields) needs custom focus. Controls get it from the system | HIG `focus-and-selection` |
| Focus ring | Use a ring for text and search fields and a row highlight for lists. Colour is `keyboardFocusIndicatorColor` (value not found). Style is `NSFocusRingType.exterior`, the "standard Aqua focus ring". Width and offset not found | HIG `focus-and-selection`, Docs `appkit/nsfocusringtype` |
| Dynamic Type on macOS | **Not supported** ("macOS doesn't support Dynamic Type"). The sidebar icon size (S/M/L) is the only text-size setting found | HIG `typography#macOS` |
| VoiceOver | Give custom elements descriptive labels and keep them current. Skip decorative images. Give each view a unique title and accurate headings. Group related elements. Announce layout changes. Support the rotor | HIG `voiceover` |
| Hit target (general) | 44x44 pt general rule on the buttons page. The macOS-specific minimum is 20x20 pt | HIG `buttons`, `accessibility` |
