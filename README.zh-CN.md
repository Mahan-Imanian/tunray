<div align="center">

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/wordmark-dark.png">
    <img alt="TunRay" src="docs/assets/wordmark-light.png" width="340">
  </picture>
</p>

<h1>TunRay：极速的 Xray 与 OpenVPN 客户端</h1>

<p>v2rayN 等常用客户端测试服务器要花一秒以上，切换服务器时还会断开连接。TunRay 是用 Rust 编写的轻量客户端，支持 Windows、Linux、macOS 和 Android。它约十分之一秒就能测完 20 台服务器，切换只需约 15&nbsp;毫秒（测试中途也一样），支持 VLESS、VMess、Trojan、Shadowsocks、Hysteria2、WireGuard、OpenVPN 以及 SOCKS5 和 HTTP 代理。</p>

[![Latest release](https://img.shields.io/github/v/release/Mahan-Imanian/tunray?label=release&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases/latest)
[![Downloads](https://img.shields.io/github/downloads/Mahan-Imanian/tunray/total?label=downloads&color=0a7b77)](https://github.com/Mahan-Imanian/tunray/releases)
[![License: PolyForm Shield 1.0.0](https://img.shields.io/badge/license-PolyForm%20Shield%201.0.0-3ec9be)](LICENSE)
![Windows, Linux, macOS and Android](https://img.shields.io/badge/Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Android-1c1c1e)

[**下载**](https://github.com/Mahan-Imanian/tunray/releases/latest) ·
[网站](https://mahan-imanian.github.io/tunray/) ·
[使用指南（英文）](docs/user-guide.md) ·
[故障排查（英文）](docs/troubleshooting.md) ·
[赞助](https://github.com/sponsors/Mahan-Imanian) ·
[English](README.md) ·
[فارسی](README.fa.md) ·
[Русский](README.ru.md)

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/hero-dark.webp">
    <img src="docs/assets/hero-light.webp" alt="电脑和安卓手机上的 TunRay：电脑显示服务器列表和延迟，手机在地图上显示服务器。" width="900">
  </picture>
</p>

</div>

> [!NOTE]
> **源代码公开，但不是开源软件。** 你可以使用 TunRay、阅读和修改代码，但不能用它的代码去开发或改进与它竞争的应用。详见[许可证](LICENSE)和[代码使用政策](AI_USAGE_POLICY.md)（英文）。

> 本页是[英文 README](README.md) 的精简版，两者如有出入，以英文版为准。中文翻译还没有经过母语者审校，欢迎指正。

## 亮点

- **转眼间找到最快的服务器。** 大约十分之一秒测完 20 个服务器，比 v2rayN 快最多 28 倍。
- **切换快到察觉不到。** 更换服务器时连接只中断约 15 毫秒，而 v2rayN 约需四分之三秒。
- **多项操作同时进行。** 测试全部服务器时照常上网，还能同时测试另一个分组，测试中途也能切换服务器，修改规则无需重连。即使在完整测试中切换，连接也只中断约 15 毫秒。
- **带上你的服务器。** 几次点击即可从 v2rayN、NekoRay 或 Throne 导入全部内容，这些应用保持原样。
- **上手即会。** 测试进度实时显示，随时可以停止。列表自动把最快的排在前面，按 Ctrl K 即可找到任何服务器或命令。应用提供中文、英文、波斯语和俄语界面。
- **一眼看出哪些服务器真的能用。** 每个服务器都用真实请求检测，在你的网络中被封锁的服务器会在你选择之前就显示为失败。
- **规则立即生效。** 让某个网站或整个应用直连、走服务器或被屏蔽。连接中修改即可生效，连已经打开的标签页也一样。
- **网银照常使用。** 一键让银行、税务和政府网站看到你的真实连接。伊朗网站有现成的预设。
- **Xray 与 OpenVPN 并存。** 把 `.ovpn` 文件和其他链接放在一起，两者共用同一套规则。
- **始终保持连接。** 服务器不再响应时，会同时测试几台可能的替代服务器，并切换到有响应的一台，优先选择同一分组，不会关闭应用正在使用的本地端口或 VPN 适配器。睡眠或切换 Wi-Fi 后会自动重连。
- **默认保护隐私。** 无需账号，不做追踪，每次更新都带签名。

## 性能测试

<p align="center">
  <img src="docs/assets/benchmark.svg" alt="Bar chart. Testing 20 servers: TunRay 81 to 120 ms, Throne 1.4.6 268 to 288 ms, v2rayN 8.0.2 1,399 to 2,266 ms. Offline while switching: TunRay 12 to 18 ms, Throne 216 to 249 ms, v2rayN 740 to 778 ms." width="820">
</p>

<p align="center"><sub>同一台 Windows 11 电脑，同样的 20 个服务器，TunRay 0.2.6 每项运行 3 到 6 次。数值越低越好。</sub></p>

想自己验证？[docs/benchmark.md](docs/benchmark.md)（英文）说明了测试方法，[benchmarks/](benchmarks/) 里有在你自己电脑上运行所需的一切。

## 下载

| 文件 | 用途 |
|---|---|
| [`TunRay_0.3.1_x64-setup.exe`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x64-setup.exe) | **安装程序。** 大多数人选这个就行，它会一并安装 VPN 模式需要的服务。 |
| [`TunRay_0.3.1_x64-portable.zip`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x64-portable.zip) | 便携版，免安装。「应用」和「整台电脑」模式可以用，VPN 模式和 OpenVPN 需要安装版。 |
| [`arm64-setup.exe`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64-setup.exe), [`x86-setup.exe`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x86-setup.exe) | **ARM64 版 Windows** 和 **32 位 Windows 10**（测试版）。便携版：[ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64-portable.zip)、[32 位](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_x86-portable.zip)。 |
| [`TunRay_0.3.1_amd64.deb`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_amd64.deb), [`TunRay-0.3.1-1.x86_64.rpm`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay-0.3.1-1.x86_64.rpm) | **Linux（测试版）**，适用于 Intel 和 AMD 处理器。arm64 请选 [`_arm64.deb`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_arm64.deb) 或 [`.aarch64.rpm`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay-0.3.1-1.aarch64.rpm)。 |
| [`TunRay_0.3.1_amd64.AppImage`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_amd64.AppImage) | Linux 免安装版。VPN 模式和 OpenVPN 需要 deb 或 rpm。arm64 请选 [`_aarch64.AppImage`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_aarch64.AppImage)。 |
| [`TunRay_0.3.1_universal.dmg`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_universal.dmg) | **macOS（测试版）**，同时支持 Apple 芯片和 Intel。 |
| [`TunRay_0.3.1_android-universal.apk`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-universal.apk) | **Android（测试版）**，一个文件适用于所有手机和平板。不支持 OpenVPN 服务器。 |
| [ARM64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-arm64.apk) · [ARMv7](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-armv7.apk) · [x86_64](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-x86_64.apk) · [x86](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/TunRay_0.3.1_android-x86.apk) | **Android（测试版）**，按处理器类型分开的较小文件。不确定选哪个，就用 universal。 |
| [`SHA256SUMS.txt`](https://github.com/Mahan-Imanian/tunray/releases/download/v0.3.1/SHA256SUMS.txt) | 所有文件的校验值，用来核对下载是否完整。 |

也可以用 winget 安装，装的是同一个安装程序：

```powershell
winget install MahanImanian.TunRay
```

Windows 系统要求：Windows 10 或 11。

> 安装程序暂时还没有代码签名，Windows 可能会提示「Windows protected your PC」。点 **More info**，再点 **Run anyway** 即可。请只从本仓库的 [Releases](https://github.com/Mahan-Imanian/tunray/releases) 页面下载 TunRay。

Android 应用使用同一个引擎，需要 Android 7.0 或更高版本。目前是测试版。安装时，Android 会请你允许打开 APK 的那个应用安装软件。[详情（英文）](docs/android.md)

Linux 应用同样有三种模式、断网保护（kill switch）和 OpenVPN 支持。目前是测试版，需要 systemd 和 glibc 2.35 或更高版本，也就是 Ubuntu 22.04 或更新的系统。[详情（英文）](docs/linux.md)

macOS 应用需要 macOS 13.3 或更高版本。目前是测试版，只在 GitHub 的测试用 Mac 上运行过。它没有 Apple 签名，第一次打开会被 macOS 拦下：请到 **System Settings › Privacy & Security** 点 **Open Anyway**。[详情（英文）](docs/macos.md)

## 快速上手

1. **添加服务器。** 在程序里任意位置按 <kbd>Ctrl</kbd> <kbd>V</kbd>，就能粘贴分享链接、订阅地址或二维码截图。.ovpn 文件可以直接拖进窗口。点「添加服务器」还能从 v2rayN、NekoRay 或手机导入。
2. **测试。** 新加的服务器会自动测试，最快的会排到最前面。
3. **连接。** 双击服务器，或者按 <kbd>Enter</kbd>。
4. **选择谁走这条连接。** **VPN** 覆盖所有程序，**整台电脑** 使用 Windows 系统代理，**应用** 只给你手动指向本地端口的程序用。

## 功能

### 看清流量的去向

一个页面就能看到从电脑经过服务器的路径、连接状态，以及应用访问过的网站。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/overview-dark.webp">
    <img src="docs/assets/overview-light.webp" alt="TunRay 的“概览”页面，正通过 Frankfurt 1 连接" width="820">
  </picture>
</p>

### 决定哪些流量走服务器

让某个网站或整个应用直连、走服务器，或直接屏蔽。更改立即生效，无需断开连接。

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/rules-dark.webp">
    <img src="docs/assets/rules-light.webp" alt="TunRay 的“规则”页面，共有四条规则" width="820">
  </picture>
</p>

### 在安卓手机上使用

同样的引擎，同样的 Xray。地图显示服务器所在的国家，以及每个国家最快服务器的延迟。

<div align="center">
<table>
  <tr>
    <td align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/assets/android-home-dark.png">
        <img src="docs/assets/android-home-light.png" alt="地图上的服务器" width="270">
      </picture>
    </td>
    <td align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/assets/android-servers-dark.png">
        <img src="docs/assets/android-servers-light.png" alt="最快的排在最前" width="270">
      </picture>
    </td>
  </tr>
  <tr>
    <td align="center"><sub>地图上的服务器</sub></td>
    <td align="center"><sub>最快的排在最前</sub></td>
  </tr>
</table>
</div>

<p align="center"><sub>所有图片均为示例数据。</sub></p>

<details>
<summary><b>完整功能列表</b></summary>

- 支持 VLESS（REALITY、XHTTP）、VMess、Trojan、Shadowsocks、Hysteria2 和 WireGuard，以及 SOCKS5 和 HTTP 代理。HTTP 代理只传输 TCP，所以通话、游戏和其他使用 UDP 的应用无法通过它工作。
- 一键设置 Cloudflare WARP：TunRay 会在你的网络上通过 WireGuard、HTTP/2 和 HTTP/3 尝试多个地址、端口和网站名，用真实数据检查最佳方式，并加入服务器列表，无需自备服务器。它还会自动保持可用：TunRay 会记住每个网络上能通过的方式，WARP 失效时在后台寻找新的路线，包括能通过移动网络过滤的端口和地址。点“更换 IP”可换一个 IP 地址（国家/地区不变）。也可手动设置传输方式、地址、端口和 SNI（如 `chatgpt.com`）。
- 订阅的入口服务器（其他应用称为“前置代理”）：通过另一台服务器（如 WARP）连接该订阅的服务器，适用于拒绝你所在国家地址的提供商。
- 真实测试还会通过每台有响应的服务器下载 64 KB、上传 32 KB，数据在最初几个包之后就停住的服务器会显示为失败。测试结果按网络分别保存。
- TLS 或 REALITY 服务器测试失败时，会原样和加拆分再各试一次，TLS 服务器还会用 F&F 和诱饵各试一次。诱饵（Windows 10 1703 及以上、Windows 11、Linux 和 macOS）用于按名称封锁服务器的网络：网络先看到一个允许访问的网站，随后真正的连接通过。不需要驱动或管理员权限（macOS 上需要由 VPN 模式安装的服务），方法来自 patterniha 和 parsa222（PattN 中的 Decoy222）。可用的方式会为这台服务器在当前网络上保存下来，并在连接时使用。
- 详情面板里的「检查服务」会通过一台服务器打开 Telegram、YouTube、Instagram 和 ChatGPT，显示哪些能打开、哪些拒绝服务器所在的国家、哪些打不开。只在你点击时运行。
- 「查找干净的 Cloudflare 地址…」适用于通过域名经 Cloudflare 连接的服务器：TunRay 保留服务器的域名，用 96 个随机的 Cloudflare 地址测试它，并把它换到你从可用地址中选的那个。
- 直接申请 WARP 密钥没有回应时，TunRay 会拆分 TLS hello 并用诱饵再次申请，因为伊朗有些网络通过读取它来封锁 WARP 注册。如果仍然失败，则通过你自己的一台可用服务器获取密钥。WARP 搜索也会用诱饵尝试 HTTP/2。
- 针对有过滤的网络，在 **设置 › 审查** 中：「拆分 TLS hello」（默认关闭）会把每个基于 TCP 的 TLS 或 REALITY 连接的开头分成小段发送，让读取服务器名称的过滤更难生效。「适用于 Cloudflare 服务器的 F&F」（默认关闭）进行两次连续分片，并使用 Go 自带 TLS 和固定的密码套件列表；据报告，这种方法在 Irancell 类网络上对 Cloudflare 前置的服务器有效。PattN 和 Free-Configs 的链接会保留自带的分片（`fm`）、密码套件（`cs`）和 `unsafe` 指纹。「默认 TLS 指纹」用于没有指定指纹的链接。
- Hysteria2 端口跳跃：带端口列表或范围的链接，比如 `:443,20000-30000` 或 `mport=`，每 30 秒换一次端口，链接设置了 `hop-interval` 时按链接的来。服务器需要接受该范围内的所有端口。
- 使用自有证书、链接里写着 `insecure=1` 的服务器，Xray 已不再接受这一设置，现在失败时会说明原因。右键点击这类服务器并选择「信任证书…」，可以看到它的证书的 SHA-256 并信任它。之后 TunRay 只接受这一张证书。读取证书时只会连接这台服务器。此功能适用于基于 TCP 的服务器，带 `insecure=1` 的 Hysteria2 链接需要向提供商要一个带 `pinSHA256` / `pcs` 的新链接。
- 支持 OpenVPN 的 .ovpn 文件，可以一次拖入多个（仅限 VPN 模式，内置 OpenVPN）。连接所需的时间和 OpenVPN 自身的握手差不多，完全没有响应的服务器约 8 秒后判定失败。配置里会运行程序或读写文件的选项会在导入时移除，TunRay 会列出移除了哪些。如果 .ovpn 引用了单独的证书或密钥文件（`ca ca.crt`），把它们和 .ovpn 一起选择或拖入，TunRay 会把内容写进配置。每个文件最大 64 KB，并且在配置里只能写文件名，不能带文件夹。
- 下载速度测试：可以测所选服务器、一键测某个分组的所有可用服务器，也可以测当前连接，能看出哪些服务器虽然能连通但被限速。每次通过 Cloudflare 的测速服务（`speed.cloudflare.com`，或你自己设置的地址）下载 1 到 10 MB，一次测一个服务器，只在你运行测速时才会下载。
- 后台重新测试（默认开启，每 15 分钟一次）：连接期间每 15、30 或 60 分钟测试一次当前服务器所在的分组，最多 200 台，每次 4 台。如果同时打开“切换到快得多的服务器”，当另一台服务器的响应至少快一倍且快 150 ms 时，TunRay 会切换过去，最多每 10 分钟一次。不会检查网络是否按流量计费（例如手机热点），每次测试会用掉少量流量。
- “概览”页显示实时下载和上传速度以及连接以来用掉的流量，也可以显示在托盘图标的提示中。TunRay 在本机从 Xray 读取这些数据，不会向外发送。Xray 只在 127.0.0.1 上提供这些计数，但这台电脑上任何账户下的任何程序都能读取，VPN 模式下也是如此。OpenVPN 服务器的流量不统计。
- 可以从分享链接（包括 `socks://`）、base64 列表、Clash、sing-box 或 Xray JSON 配置、JSON 订阅、订阅地址和二维码导入。HTTP 代理只能从配置导入，因为 `http://` 地址会被当作订阅。
- 一键导入本机 v2rayN、NekoRay 和 Throne 里的服务器和订阅，不会改动它们。
- 以链接或二维码分享服务器，可以一次一个或多个，在右键菜单或选择栏中操作。链接和二维码包含服务器密码。“编辑链接…”通过链接修改服务器，例如新的地址或 SNI，名称和分组保持不变。OpenVPN 服务器和 HTTP 代理没有链接。
- 订阅可以手动更新（<kbd>Ctrl</kbd> <kbd>U</kbd>），也可以定时更新。所有线路会同时尝试，订阅地址被封也不会拖慢速度。每个订阅都可以发送自己的 User-Agent，并只保留名称匹配某个规则的服务器。
- 对于限制设备数量的服务商，订阅可以发送设备 ID。默认关闭，需要你自己打开。
- 可以像普通链接一样粘贴服务商页面上的“在应用中打开”链接（`hiddify://`、`clash://`、`sing-box://` 等）。
- TunRay 自动选择的服务器没有响应时，它会测试其他服务器并连接下一台可用的。你自己选的服务器不会被替换。
- 你可以决定 TunRay 自动切换时能去哪里：任何国家/地区、同一国家/地区或仅限你选择的，还有禁止的国家/地区和允许的分组。默认情况下，它不会自行切换到显示你所在国家/地区的服务器。
- 名称带有国旗或国家代码的服务器，可以按国家搜索。
- 服务器列表可按延迟、速度或名称排序。名称中的数字按数值比较，因此“Server 100”和“Server 20”会排在正确的位置。
- 路由规则，内置中国、伊朗、俄罗斯网站直连预设（包括其他域名上的大型网站），以及常见广告和跟踪拦截。
- 规则也可以针对整个应用：从正在运行的应用中选择（显示应用本身的图标和名称），或浏览选择它的 `.exe`。规则对 OpenVPN 服务器同样有效。
- 修改规则后远不到 100 毫秒即作用于当前连接，不会断开。已经打开的网页也会立刻改走新的线路。
- 连接过程中随时可以取消：「连接」按钮会变成「取消」，连接立刻停止。连接或切换时，服务器在列表中的位置保持不变。
- 窗口不在前台时，连接、切换或断开都会弹出 Windows 通知。
- 托盘菜单使用你选择的语言，可以连接或断开、连接最近用过或最快的服务器，以及切换模式。
- 窗口会在上次关闭的位置以相同大小打开。如果那个位置已经不在了，比如拔掉了一台显示器，它会在屏幕中央打开。
- 可选的全局快捷键，用来连接或断开以及显示窗口，TunRay 在托盘中时也能用。
- 如果连接失败是本机的原因，比如端口被占用、防火墙拦截或服务已停止，提示会说明发生了什么以及下一步怎么做。
- 把服务器、订阅、规则和设置备份到一个文件，并在另一台电脑上恢复，可以添加到现有列表，也可以替换它。文件以明文保存服务器密码，请妥善保管。OpenVPN 密码不会包含在内，TunRay 也从不把这个文件发送到任何地方。
- 可选的 VPN 模式断网保护：VPN 模式断开时，应用在重新连上或你断开连接之前都无法上网，TunRay 会一直尝试重新连接。本地网络可以保持可用，TunRay 服务停止时拦截也会随之解除。开启期间，服务会通过 HTTPS 向 Cloudflare 或 Google 查询服务器地址。它还没有在真实电脑上测试过。想用自己的网络测试某台服务器时，可以只放行这一台 10 分钟。
- 「整台电脑」模式下，原来的 Windows 代理设置会在断开时恢复，崩溃后会在下次启动时恢复。如果 Windows 在此模式下关机，设置会在你下次登录 Windows 时恢复。
- 自动更新：新版本在后台下载并校验签名，点一下就会重启到新版本，并自动重新连接。
- 界面支持简体中文、English、فارسی 和 Русский。
- 浅色和深色主题。默认跟随 Windows 设置，也可以在 **设置 › 常规** 或用 Ctrl K 选择。

</details>

## 帮助与反馈

遇到问题，先看[故障排查](docs/troubleshooting.md)（英文）。报告问题请[提交 issue](https://github.com/Mahan-Imanian/tunray/issues/new/choose)，并附上 **设置 › 内核 › 保存报告** 生成的诊断报告。报告会去掉服务器名称、地址、ID 和 IP 地址。请不要在 issue 里贴服务器链接或订阅地址。

## 支持 TunRay

TunRay 可以免费使用。如果它对你有帮助，欢迎通过 [GitHub Sponsors](https://github.com/sponsors/Mahan-Imanian) 或 [Buy Me a Coffee](https://buymeacoffee.com/mahan.imanian) 支持后续开发。

## 许可证

TunRay 的源代码以 [PolyForm Shield 1.0.0 许可证](LICENSE) 公开。你可以使用它、阅读代码、自己构建和修改，在家或在公司都可以。许可证唯一不允许的，是用 TunRay 的代码去做一款与它竞争的产品，不论免费还是收费，比如换个名字的同款应用。

0.2.4 及更早的版本以 GPL-3.0 发布，这些版本仍然适用 GPL-3.0。
