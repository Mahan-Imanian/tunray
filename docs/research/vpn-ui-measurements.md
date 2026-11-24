# VPN desktop UI measurements (from source)

Read on 2026-11-24 from source, not screenshots. Links are pinned to the commits read:
- Mullvad `mullvad/mullvadvpn-app` @ `7906af3` (main). Paths below are relative to `desktop/packages/mullvad-vpn/`.
- Proton `ProtonVPN/win-app` @ `52b9967` (master). Paths below are relative to `src/Client/`.

"Derived" means computed from values in the source, not stated there.

## 1. Mullvad VPN desktop (Electron + React + styled-components)

### Window
| Item | Value | Source |
|---|---|---|
| Content size | 320 x 568 px (Windows, pinned/tray mode: 320 x 576) | [src/shared/constants/dimensions.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/shared/constants/dimensions.ts) |
| Minimum size | Not set: `resizable: false`, `maximizable: false`, `useContentSize: true` | [src/main/user-interface.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/main/user-interface.ts) |
| Mode | Tray popover by default (frameless, `alwaysOnTop`, `skipTaskbar` on Windows); an unpinned framed window is optional | same |
| Header height | 68 px when logged out, 80 px when logged in; height transition 0.25s ease-in-out | [dimensions.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/shared/constants/dimensions.ts), [src/renderer/lib/components/main-header/MainHeader.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/components/main-header/MainHeader.tsx) |

### Colour tokens (main ones; the full list is in [src/renderer/lib/foundations/tokens/color-tokens.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/foundations/tokens/color-tokens.ts))
| Token | Value | Use seen |
|---|---|---|
| darkBlue | rgb(25,46,69) `#192e45` | window background (macOS) |
| blue | rgb(41,77,115) | neutral button, default header |
| blue60 / blue40 | rgb(35,65,97) / rgb(31,58,87) | neutral hover / pressed and disabled |
| darkerBlue10 | rgb(16,24,35), plus alpha 0.8 and 0.4 | connection panel background |
| green / green80 / green40 | rgb(68,173,77) / rgb(59,148,75) / rgb(42,97,72) | success: base / hover / pressed and disabled |
| red / red80 / red40 | rgb(227,64,57) / rgb(187,60,59) / rgb(106,53,64) | destructive: base / hover / pressed and disabled |
| yellow | rgb(255,213,36) | warnings |
| white, whiteAlpha80/60/40/20 | rgb(255,255,255) at 1 / .8 / .6 / .4 / .2 | text, dividers |
| Map land / ocean | rgb(41,77,115) / rgb(25,46,69) (GL floats 0.16,0.302,0.45 and 0.098,0.18,0.271) | [src/renderer/lib/3dmap.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/3dmap.ts) |

### Type, spacing, radius, durations
| Scale | Values | Source |
|---|---|---|
| Font families | Titles: "Source Sans Pro" (600, 700), with Noto Sans Myanmar / Thai fallbacks. Body and labels: "Open Sans" (400, 600, 700). Bundled TTFs | [tokens/typography-tokens.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/foundations/tokens/typography-tokens.ts), [assets/css/fonts.css](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/assets/css/fonts.css) |
| Size / line height (px) | big 32/34, large 24/28, medium 18/24, small 14/20, tiny 12/18, mini 10/15 | same |
| Named styles | titleBig 32 bold, titleLarge 24 bold, titleMedium 18 semibold (Source Sans); bodySmall 14 regular, labelTiny 12, footnoteMini 10 semibold (Open Sans) | [variables/typography-variables.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/foundations/variables/typography-variables.ts) |
| Spacing | 4 (tiny), 8 (small), 16 (medium), 24 (large), 32 (big) px | [tokens/spacing-tokens.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/foundations/tokens/spacing-tokens.ts), [variables/spacing-variables.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/foundations/variables/spacing-variables.ts) |
| Layout constants | row min height 48 px; horizontal view margin 16 px; vertical view margin 24 px | [src/renderer/components/common-styles.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/common-styles.ts) |
| Radius | 4, 8, 12, 16, 20, 24, 32, 48 px, full = 1000 px | [tokens/radius-tokens.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/foundations/tokens/radius-tokens.ts) |
| Durations | instant 0s, faster 0.1s, fast 0.15s, normal 0.25s, slow 0.4s | [tokens/duration-tokens.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/foundations/tokens/duration-tokens.ts) |

### Home screen: connection panel and buttons
| Item | Value | Source |
|---|---|---|
| Structure | Header, full-bleed 3D map, notification area on top, connection panel pinned to the bottom. While connecting/disconnecting, a 48 px spinner sits 94 px from the top of the map area | [src/renderer/components/views/main/MainView.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/MainView.tsx), [lib/components/spinner/Spinner.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/components/spinner/Spinner.tsx) |
| Panel | margin 16 px (sides and bottom), padding 16 px, radius 12 px, `backdrop-filter: blur(6px)`, background darkerBlue10 at 0.4 alpha (collapsed) or 0.8 (expanded); background-color 0.25s ease-out | [views/main/components/connection-panel/ConnectionPanel.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/ConnectionPanel.tsx) |
| Panel order | status line, then location, hostname, feature indicators and an expandable details accordion; then a button stack (16 px gap, 16 px top margin): location button, then the connect/disconnect button | same |
| Expand control | chevron at top 16 / right 16; expanding only allowed while connected or connecting; 1 px whiteAlpha20 divider when expanded; height accordion 0.25s ease-out | same, [views/main/styles.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/styles.ts) |
| Status text | Source Sans Pro 18/24 semibold, min height 24 px, 4 px bottom margin, uppercase strings | [connection-status/ConnectionStatus.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/connection-status/ConnectionStatus.tsx) |
| Location | Source Sans Pro 18/24 semibold, white, marquee scroll on overflow. Connected/connecting: "Country, City"; disconnected: country only; error: hidden | [location/Location.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/location/Location.tsx) |
| Hostname | Open Sans 14/20 regular, whiteAlpha60, "relay via entry"; shown only while connecting or connected | [hostname/Hostname.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/hostname/Hostname.tsx) |
| Button base | min height 32 px, min width 60 px, padding 4 px / 8 px, gap 8 px, radius 1000 px (pill), full width by default. Text: Open Sans 14/20 semibold, white (whiteAlpha40 when disabled). Focus: 2 px white outline, 2 px offset | [lib/components/button/Button.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/components/button/Button.tsx), [button-text/ButtonText.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/components/button/components/button-text/ButtonText.tsx) |
| Button motion | background 0.15s `ease`; hover and press switch instantly (0s); wrapped in `prefers-reduced-motion: no-preference` | same |
| Reconnect split button | while connecting/connected the location button splits: main part (44 px left padding) plus a reconnect icon button (min width 40 px), 1 px gap, inner corners squared | [multi-button/MultiButton.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/select-location-buttons/components/multi-button/MultiButton.tsx), [reconnect-button/ReconnectButton.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/select-location-buttons/components/reconnect-button/ReconnectButton.tsx) |

### Mullvad per-state mapping
| State | Status text and colour | Action button | Header colour | Map marker |
|---|---|---|---|---|
| Disconnected | "DISCONNECTED", red (white if lockdown is on) | "Connect", green | red | red rgb(227,64,57) |
| Connecting | "CONNECTING...", white | "Cancel", red | green | not found per state |
| Connected | "CONNECTED", green | "Disconnect", red | green | green rgb(68,173,77) |
| Disconnecting | "DISCONNECTING...", white | "Connect", disabled (green40) | green if blocking or reconnecting, otherwise red | not found |
| Error | "BLOCKED CONNECTION", white; "FAILED TO SECURE CONNECTION", red if the block failed | "Cancel", red | green if blocking, red if the block failed | not found |

Sources: [ConnectionStatus.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/connection-status/ConnectionStatus.tsx), [ConnectionActionButton.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/connection-action-button/ConnectionActionButton.tsx), [ConnectButton.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/connect-button/ConnectButton.tsx), [DisconnectButton.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/views/main/components/connection-panel/components/disconnect-button/DisconnectButton.tsx), [app-main-header/AppMainHeader.tsx](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/components/app-main-header/AppMainHeader.tsx), [3dmap.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/3dmap.ts).

Map transition ([3dmap.ts](https://github.com/mullvad/mullvadvpn-app/blob/7906af37edc1e6640cc99d2fcd09c5b5cc017460/desktop/packages/mullvad-vpn/src/renderer/lib/3dmap.ts)): camera zoom is 1.35 when disconnected and 1.25 when connected. A move to a new location takes path length / 20, clamped to 1.3-2.5 s. Moves over 1.7 s zoom out to 1.5x and back in. Easing is `0.5 - 0.5*cos(pi*x)` (cosine ease-in-out).

## 2. Proton VPN for Windows (WinUI 3 XAML)

### Window
| Item | Value | Source |
|---|---|---|
| Default size | 1016 x 659 (login window uses the same size) | [Settings/ProtonVPN.Client.Settings.Contracts/DefaultSettings.cs](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Settings/ProtonVPN.Client.Settings.Contracts/DefaultSettings.cs), [ProtonVPN.Client/Services/Activation/MainWindowActivator.cs](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/Services/Activation/MainWindowActivator.cs) |
| Minimum size | MinWidth 566, MinHeight 609. A comment says the real size differs by +16 w / +9 h | [ProtonVPN.Client/MainWindow.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/MainWindow.xaml) |
| Default theme / sidebar | "Dark"; sidebar 280 px | [DefaultSettings.cs](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Settings/ProtonVPN.Client.Settings.Contracts/DefaultSettings.cs) |
| Content width | max 856 (800 plus 28 px padding on each side); home padding 28,0 | [ProtonVPN.Client/App.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/App.xaml) |

### Colours (Light and Dark ThemeDictionaries in [Common/ProtonVPN.Client.Common.UI/Styles/Colors.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Common/ProtonVPN.Client.Common.UI/Styles/Colors.xaml); brushes in [Styles/Brushes.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Common/ProtonVPN.Client.Common.UI/Styles/Brushes.xaml))
| Key | Dark | Light |
|---|---|---|
| InteractionNorm / Hover / Active | #6D4AFF / #7C5CFF / #8A6EFF | #6D4AFF / #6243E6 / #573BCC |
| BackgroundNorm / Weak / Strong | #16141C / #292733 / #3F3B4C | #FFFFFF / #F5F4F2 / not recorded |
| TextNorm / TextWeak | #FFFFFF / #B3FFFFFF (70%) | #0C0C14 / #B30C0C14 |
| SignalDanger / Warning / Success | #F7607B / #FFAD33 / #4BB99D | #B71432 / #FF9900 / #1EA885 |
| VpnGreen (protected) | #2CFFCC | #1C9C7C |
| WeakDanger hover / active (Disconnect button) | #995B70 / #A4667A | #E1C1C7 / #D1B1B8 |
| BorderNorm / BorderWeak (dark) | #33FFFFFF / #1AFFFFFF | not recorded |
| Status gradient start (both themes): Unprotected / Connecting / Protected | #80F7607B / #80FFFFFF / #802CFFCC, each fading to alpha 0 | same |

### Typography ([Styles/Typography.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Common/ProtonVPN.Client.Common.UI/Styles/Typography.xaml); Windows 10 version: [Typography_W10.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Common/ProtonVPN.Client.Common.UI/Styles/Typography_W10.xaml))
| Item | Value |
|---|---|
| Family | `XamlAutoFontFamily` (system font). The W10 file names "Segoe UI, Segoe UI Variable" plus Noto Sans Tagalog |
| Size / line height, weight | TitleLarge 40/52 SemiBold; Title 28/36 SemiBold; Subtitle 20/28 SemiBold; BodyLarge 18/24; BodyMedium 16/20; Body 14/20; Caption 12/16 (each Normal and SemiBold "Strong" variants) |
| Spacing scale | not found as tokens. Values seen: 4, 8, 12, 16, 28 px |

### Home screen: connection card
| Item | Value | Source |
|---|---|---|
| Layout | No card surface: the card is centred over the map and has no background or radius. A status gradient 332 px tall sits behind the top; a 264 px fade sits at the bottom behind the details | [ProtonVPN.Client/UI/Main/Home/HomeComponentView.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/UI/Main/Home/HomeComponentView.xaml) |
| Title row | flag 54 x 36, then title in TitleTextBlockStyle (28/36 SemiBold), 8 px column gap | [UI/Main/Home/Card/ConnectionCardComponentView.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/UI/Main/Home/Card/ConnectionCardComponentView.xaml) |
| Subtitle | BodyMediumStrong 16/20, TextWeak, 8 px top margin; P2P / Tor / Smart routing tags beside it | same |
| Buttons | 16 px top margin. Button area min width 250; each button min width 180, stretched. 12 px row and column gap. Two columns at window width 1000 or more, one column below that | same |
| Button style | Large: padding 24,8,24,10; font 16 SemiBold. Corner radius is not set in the repo (inherits WinUI `ControlCornerRadius`). Height not set; derived ~38 px (8 + 20 + 10) | [Common/ProtonVPN.Client.Common.UI/Styles/Controls/ButtonStyles.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Common/ProtonVPN.Client.Common.UI/Styles/Controls/ButtonStyles.xaml) |
| Motion | Disruptive button background BrushTransition 0.083 s. Status gradient ColorAnimation 1 s, no easing set (linear). Card fades to 0.4 opacity when you leave the home page | ButtonStyles.xaml, [UI/Main/Home/Status/ConnectionStatusGradientView.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/UI/Main/Home/Status/ConnectionStatusGradientView.xaml), HomeComponentView.xaml |
| Status header | 20 px progress ring or lock icon, then the title (Body Strong 14/20) and "• description" (Body 14/20, TextWeak), 8 px gaps | [UI/Main/Home/Status/ConnectionStatusHeaderView.xaml](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/UI/Main/Home/Status/ConnectionStatusHeaderView.xaml) |

### Proton per-state mapping (en-US strings from [Localization/.../Strings/en-US/Resources.resw](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/Localization/ProtonVPN.Client.Localization/Strings/en-US/Resources.resw); logic in [ConnectionStatusHeaderViewModel.cs](https://github.com/ProtonVPN/win-app/blob/52b9967ae9b196117adce7a52774dc148672b72c/src/Client/ProtonVPN.Client/UI/Main/Home/Status/ConnectionStatusHeaderViewModel.cs))
| State | Status title, colour, icon | Description | Button (style) | Gradient |
|---|---|---|---|---|
| Disconnected | "Unprotected", SignalDanger, open lock | "Encrypt your online activity by connecting to VPN." | "Connect" (LargePrimary, InteractionNorm #6D4AFF) | unprotected (red) |
| Disconnected, advanced kill switch on | "Advanced kill switch activated" | "Connect to VPN to restore your internet connection." | "Connect" | unprotected |
| Connecting | "Connecting", TextNorm, progress ring | "Protecting your digital identity..." | "Cancel" (LargeDisruptiveSecondary) | connecting (white) |
| Connected | "Protected", VpnGreen, filled lock | session length | "Disconnect" (LargeDisruptiveSecondary) | protected (green) |
| No internet / 2FA | SignalWarning title, no-Wi-Fi icon; "2FA expired" | not recorded | not found | warning (amber) for 2FA; connecting style for no internet |
| Error | not found as a separate card state (a separate ConnectionErrorComponent sits below the card) | n/a | n/a | n/a |

The card title is the country or server when connected, otherwise the connection intent. Disruptive button: normal background inherits the secondary background; only hover and press are tinted. Its normal foreground colour was not found in the fetched files.
